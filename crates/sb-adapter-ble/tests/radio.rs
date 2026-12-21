//! Radio-level behaviour of the BLE adapter over the fake transport (BE-45,
//! A-BLE-8): a simulated link loss moves the port to `Lost`, and a following
//! reconnect succeeds; release is a no-op with no trainer link and a write
//! fault on the connected link stays an error (WKT-18, DEV-08).

use std::time::Duration;

use sb_adapter_ble::{
    BleTrainer, FakeBehavior, FakeCharacteristicScript, FakePeripheralScript, FakeRadio, ftms,
    sensor,
};
use sb_domain::{DeviceId, DeviceState, Metric, Watt};
use sb_ports::{BodyLocation, PortError, ScanCancel, SensorFacts, TrainerPort};

fn watt(value: u16) -> Watt {
    Watt::new(value).expect("in-range watt")
}

#[test]
fn a_link_loss_moves_the_adapter_to_lost_and_a_reconnect_succeeds() {
    let fake = FakeRadio::trainer();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));

    let found = port.scan(Duration::ZERO).expect("scan");
    let trainer = found
        .iter()
        .find(|device| device.controllable)
        .expect("the fixture advertises one controllable trainer")
        .id
        .clone();
    let capabilities = port.connect(&trainer).expect("connect the trainer");
    assert!(capabilities.control);
    port.request_control().expect("request control");
    port.set_target(watt(200)).expect("set the 200 W target");
    let tick = port
        .poll_sample(Duration::ZERO)
        .expect("poll")
        .expect("a reading from the trainer");
    assert_eq!(tick.power, Some(watt(200)));

    // Recorded writes, in call order: Request Control then Set Target Power.
    let writes = radio.writes();
    assert_eq!(writes.len(), 2, "{writes:?}");
    assert_eq!(writes[0].device, trainer.as_str());
    assert_eq!(writes[0].value, vec![0x00]);
    assert_eq!(writes[1].value, vec![0x05, 0xC8, 0x00]);

    // The fake transport drops the link: the adapter's own poll sees the
    // connected-state event and moves its state to lost.
    radio.lose_link(trainer.as_str());
    let error = port
        .poll_sample(Duration::ZERO)
        .expect_err("the lost link delivers no reading");
    assert!(
        matches!(error, PortError::Disconnected(_)),
        "a lost link is Disconnected, got {error:?}"
    );
    assert_eq!(port.state(), DeviceState::Lost);

    // A following reconnect succeeds and the link streams again.
    let capabilities = port.connect(&trainer).expect("reconnect the trainer");
    assert!(capabilities.control);
    assert_eq!(port.state(), DeviceState::Ready);
    port.request_control().expect("control after reconnect");
    port.set_target(watt(180))
        .expect("a target after reconnect");
    let tick = port
        .poll_sample(Duration::ZERO)
        .expect("poll after reconnect")
        .expect("a reading after reconnect");
    assert_eq!(tick.power, Some(watt(180)));
    assert_eq!(radio.connects(trainer.as_str()), 2);
}

/// WKT-18, DEV-08 — the ERG → SIM release on the BLE link: nothing to release
/// without a trainer link (never paired, or a dropped link), a real write
/// fault on the connected link is still an error.
#[test]
fn release_with_no_trainer_link_succeeds_and_a_linked_write_fault_still_fails() {
    let fake = FakeRadio::trainer();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));

    // No trainer linked at all (never paired): there is nothing to release.
    port.release()
        .expect("release with no trainer link succeeds");
    assert!(radio.writes().is_empty(), "no wire write was made");

    let trainer = port
        .scan(Duration::ZERO)
        .expect("scan")
        .into_iter()
        .find(|device| device.controllable)
        .expect("the fixture advertises one controllable trainer")
        .id;
    port.connect(&trainer).expect("connect the trainer");
    port.request_control().expect("request control");
    assert_eq!(radio.writes().len(), 1, "Request Control reached the wire");

    // A failed release write on the connected link is the error it was: it is
    // never swallowed as "no trainer".
    radio.fail_next_write(PortError::Timeout(2_000));
    assert_eq!(port.release(), Err(PortError::Timeout(2_000)));
    assert_eq!(
        radio.writes().len(),
        1,
        "the failed release write was not recorded"
    );

    // The retry sends the FTMS Stop command (opcode 0x08, pause flag 0x01).
    port.release().expect("the connected trainer releases");
    let writes = radio.writes();
    assert_eq!(writes.len(), 2, "{writes:?}");
    assert_eq!(writes[1].characteristic, ftms::CONTROL_POINT);
    assert_eq!(writes[1].value, vec![ftms::OP_STOP, 0x01]);

    // The link drops and the adapter notices: there is no trainer any more,
    // so the release succeeds without a wire write.
    radio.lose_link(trainer.as_str());
    assert!(matches!(
        port.poll_sample(Duration::ZERO),
        Err(PortError::Disconnected(_))
    ));
    assert_eq!(port.state(), DeviceState::Lost);
    port.release()
        .expect("release after the link dropped succeeds");
    assert_eq!(radio.writes().len(), 2, "no write on a lost link");
}

#[test]
fn a_radio_without_an_adapter_refuses_the_scan() {
    let mut port = BleTrainer::with_radio(Box::new(FakeRadio::without_adapter()));
    let error = port
        .scan(Duration::ZERO)
        .expect_err("no adapter means no scan");
    assert!(
        matches!(error, PortError::Unavailable(_)),
        "no Bluetooth adapter is Unavailable, got {error:?}"
    );
    assert_eq!(port.state(), DeviceState::Lost);
}

/// ISSUE-235 — the scan offers only what advertised in its window. A device
/// that is switched off stays in the adapter's known-peripheral cache (BlueZ
/// keeps the `Device1` object), so the cache still lists it; the scan result
/// must not, and the window must end with `stop_scan`.
#[test]
fn a_cached_peripheral_that_is_not_advertising_is_not_offered_by_a_scan() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    // The Kickr is unplugged and the HR strap switched off days ago: both are
    // known to the adapter, neither advertises in this window.
    radio.stop_advertising("ble-fake-kickr");
    radio.stop_advertising("ble-fake-hr");
    let mut port = BleTrainer::with_radio(Box::new(fake));

    let found = port.scan(Duration::ZERO).expect("scan");
    let ids: Vec<&str> = found.iter().map(|device| device.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["ble-fake-power", "ble-fake-csc"],
        "only the advertising peripherals are offered"
    );
    assert_eq!(
        radio.scan_stops(),
        1,
        "the adapter scan is stopped at the end of the window"
    );

    // The cache is still the connect path (DEV-11 reconnect): the unplugged
    // trainer can be connected by its remembered id without advertising.
    let trainer = DeviceId::new("ble-fake-kickr");
    let capabilities = port
        .connect(&trainer)
        .expect("a cached trainer is still connectable by id");
    assert!(capabilities.control);
}

/// ISSUE-235 — `Stop scan` ends the waiting scan promptly instead of making
/// the UI wait out the 12 s window, and the stopped scan answers the devices
/// seen so far (a short scan, not an error).
#[test]
fn stop_scan_ends_the_wait_early_and_answers_the_devices_seen_so_far() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    radio.stop_advertising("ble-fake-kickr");
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let cancel = ScanCancel::new();
    let setter = cancel.clone();
    let waiter = std::thread::spawn(move || port.scan_cancellable(Duration::from_secs(10), cancel));
    std::thread::sleep(Duration::from_millis(120));
    let asked = std::time::Instant::now();
    setter.cancel();
    let found = waiter
        .join()
        .expect("the scan thread finishes")
        .expect("a cancelled scan is not an error");
    let answered_in = asked.elapsed();
    let ids: Vec<&str> = found.iter().map(|device| device.id.as_str()).collect();
    assert_eq!(ids, vec!["ble-fake-hr", "ble-fake-power", "ble-fake-csc"]);
    assert!(
        answered_in < Duration::from_secs(2),
        "the cancelled scan answered in {answered_in:?}, not after the 10 s window"
    );
    assert_eq!(
        radio.scan_stops(),
        1,
        "the cancelled scan still stops the adapter scan"
    );
}

/// ISSUE-235 — a cancel requested before the call returns at once (no wait).
#[test]
fn a_pre_cancelled_scan_answers_at_once() {
    let fake = FakeRadio::trainer();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let cancel = ScanCancel::new();
    cancel.cancel();
    let asked = std::time::Instant::now();
    let found = port
        .scan_cancellable(Duration::from_secs(10), cancel)
        .expect("a cancelled scan answers its list");
    assert_eq!(found.len(), 1);
    assert!(asked.elapsed() < Duration::from_secs(1));
}

/// ISSUE-247 — the scan handle waits out the window without the port borrow
/// and answers the devices seen so far when cancelled; a handle whose worker
/// is gone answers `Unavailable` instead of waiting out the call timeout.
#[test]
fn the_scan_handle_waits_out_the_window_without_holding_the_port() {
    let fake = FakeRadio::trainer();
    let port = BleTrainer::with_radio(Box::new(fake));
    let handle = port
        .scan_handle()
        .expect("the BLE adapter scans out of band");
    let cancel = ScanCancel::new();
    let setter = cancel.clone();
    let waiter = std::thread::spawn(move || handle.wait(Duration::from_secs(10), cancel));
    std::thread::sleep(Duration::from_millis(120));
    let asked = std::time::Instant::now();
    setter.cancel();
    let found = waiter
        .join()
        .expect("the scan thread finishes")
        .expect("a cancelled scan answers its list");
    assert_eq!(found.len(), 1);
    assert!(asked.elapsed() < Duration::from_secs(2));

    let handle = port
        .scan_handle()
        .expect("the handle exists while the worker lives");
    drop(port);
    let error = handle
        .wait(Duration::from_secs(1), ScanCancel::new())
        .expect_err("the worker is gone");
    assert!(matches!(error, PortError::Unavailable(_)));
}

/// HR-Tracker #236 — the Garmin chest-strap profile: discovered with kind
/// `heartRate` and its advertised `HRM-…` name, paired without any FTMS
/// control write, linked while connected, streaming HR as `Metric::HeartRate`,
/// and answering its standard-GATT facts (Battery Level, Body Sensor Location).
#[test]
fn the_garmin_strap_is_discovered_linked_and_answers_its_standard_gatt_facts() {
    let fake = FakeRadio::garmin_strap();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));

    let found = port.scan(Duration::ZERO).expect("scan");
    assert_eq!(found.len(), 1);
    let strap = &found[0];
    assert_eq!(strap.id, DeviceId::new("ble-fake-garmin-hrm"));
    assert_eq!(strap.name, "HRM-Pro Plus:123456");
    assert_eq!(strap.kind, sb_ports::DeviceKind::HeartRate);
    assert!(!strap.controllable, "a strap is read-only");

    let capabilities = port.connect(&strap.id).expect("connect the strap");
    assert!(capabilities.heart_rate);
    assert!(!capabilities.control, "a strap is never controllable");
    assert_eq!(
        capabilities.sensor,
        SensorFacts {
            battery_percent: Some(85),
            body_location: Some(BodyLocation::Chest),
        }
    );
    assert_eq!(port.state(), DeviceState::Ready);
    assert_eq!(port.linked_devices(), vec![strap.id.clone()]);
    assert!(
        radio.writes().is_empty(),
        "pairing a strap writes no FTMS control or target"
    );

    let tick = port
        .poll_sample(Duration::ZERO)
        .expect("poll")
        .expect("a heart-rate reading");
    assert_eq!(
        tick.source,
        sb_domain::SourceId::new(strap.id.clone(), Metric::HeartRate)
    );
    assert_eq!(tick.heart_rate_bpm, Some(152));

    // Connecting the same strap again replaces the link instead of holding two.
    port.connect(&strap.id).expect("reconnect the strap");
    assert_eq!(port.linked_devices(), vec![strap.id.clone()]);
    assert_eq!(radio.connects(strap.id.as_str()), 2);

    port.disconnect().expect("disconnect");
    assert!(port.linked_devices().is_empty());
}

/// HR-Tracker #236 — a sleeping Garmin strap does not advertise and refuses a
/// connect until it wakes (worn / button), the normal state before a ride.
#[test]
fn a_sleeping_strap_does_not_advertise_or_connect_until_woken() {
    let fake = FakeRadio::garmin_strap();
    let radio = fake.handle();
    radio.sleep("ble-fake-garmin-hrm");
    let mut port = BleTrainer::with_radio(Box::new(fake));

    let found = port.scan(Duration::ZERO).expect("scan");
    assert!(found.is_empty(), "a sleeping strap does not advertise");
    let error = port
        .connect(&DeviceId::new("ble-fake-garmin-hrm"))
        .expect_err("a sleeping strap does not answer");
    assert!(
        matches!(error, PortError::NotFound(_)),
        "a sleeping strap is NotFound, got {error:?}"
    );

    radio.wake("ble-fake-garmin-hrm");
    let found = port.scan(Duration::ZERO).expect("scan after wake");
    assert_eq!(found.len(), 1, "the woken strap advertises again");
    port.connect(&found[0].id)
        .expect("the woken strap connects");
}

/// HR-Tracker #236 — the sensor-fact reads are optional: a strap without the
/// Battery service answers battery `None`, a failed read leaves only that fact
/// unreported, an out-of-range payload is rejected, and none of it aborts the
/// connect.
#[test]
fn sensor_fact_reads_are_optional_and_never_abort_the_connect() {
    // A plain HR strap with no Battery service and no Body Sensor Location.
    let plain = FakeRadio::scripted(vec![FakePeripheralScript {
        id: "ble-fake-hr-plain".into(),
        name: "Wahoo TICKR".into(),
        services: vec![sensor::HEART_RATE_SERVICE.to_string()],
        characteristics: vec![FakeCharacteristicScript {
            uuid: sensor::HEART_RATE_MEASUREMENT.to_string(),
            value: Vec::new(),
        }],
        rssi: Some(-64),
        behavior: FakeBehavior::HeartRate { bpm: 141 },
    }]);
    let mut port = BleTrainer::with_radio(Box::new(plain));
    let found = port.scan(Duration::ZERO).expect("scan");
    let caps = port.connect(&found[0].id).expect("plain strap connects");
    assert_eq!(caps.sensor, SensorFacts::default());

    // One read fails: the other fact still lands and the connect succeeds.
    let fake = FakeRadio::garmin_strap();
    let radio = fake.handle();
    radio.fail_next_read(PortError::Timeout(2_000));
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let found = port.scan(Duration::ZERO).expect("scan");
    let caps = port
        .connect(&found[0].id)
        .expect("connect survives a failed read");
    assert_eq!(caps.sensor.battery_percent, None);
    assert_eq!(caps.sensor.body_location, Some(BodyLocation::Chest));

    // Out-of-range payloads are rejected, never clamped or guessed.
    let invalid = FakeRadio::scripted(vec![FakePeripheralScript {
        id: "ble-fake-hr-invalid".into(),
        name: "HRM 200".into(),
        services: vec![
            sensor::HEART_RATE_SERVICE.to_string(),
            sensor::BATTERY_SERVICE.to_string(),
        ],
        characteristics: vec![
            FakeCharacteristicScript {
                uuid: sensor::HEART_RATE_MEASUREMENT.to_string(),
                value: Vec::new(),
            },
            FakeCharacteristicScript {
                uuid: sensor::BODY_SENSOR_LOCATION.to_string(),
                value: vec![9],
            },
            FakeCharacteristicScript {
                uuid: sensor::BATTERY_LEVEL.to_string(),
                value: vec![200],
            },
        ],
        rssi: Some(-61),
        behavior: FakeBehavior::HeartRate { bpm: 150 },
    }]);
    let mut port = BleTrainer::with_radio(Box::new(invalid));
    let found = port.scan(Duration::ZERO).expect("scan");
    let caps = port.connect(&found[0].id).expect("connect succeeds");
    assert_eq!(caps.sensor, SensorFacts::default());
}
