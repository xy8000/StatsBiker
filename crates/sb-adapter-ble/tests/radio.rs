//! Radio-level behaviour of the BLE adapter over the fake transport (BE-45,
//! A-BLE-8): a simulated link loss moves the port to `Lost`, and a following
//! reconnect succeeds; release is a no-op with no trainer link and a write
//! fault on the connected link stays an error (WKT-18, DEV-08).

use std::time::Duration;

use sb_adapter_ble::{
    BleTrainer, FakeBehavior, FakeCharacteristicScript, FakePeripheralScript, FakeRadio, ftms,
    sensor,
};
use sb_domain::{DeviceFailure, DeviceId, DeviceState, GearLevel, Metric, SourceId, Watt};
use sb_ports::{
    BodyLocation, DeviceKind, PortError, RememberedConnect, RememberedIdentity, SampleTick,
    ScanCancel, SensorFacts, TrainerPort,
};

/// The remembered identity of a fixture strap (DEV-11, DEV-13, report F5).
fn remembered(id: &str, name: &str, kind: DeviceKind) -> RememberedIdentity {
    RememberedIdentity {
        id: DeviceId::new(id),
        name: name.to_owned(),
        kind,
    }
}

fn watt(value: u16) -> Watt {
    Watt::new(value).expect("in-range watt")
}

/// One FTMS Indoor Bike Data notification: flags `0x0044` (cadence and power
/// present, speed present because bit 0 is clear), speed 0, cadence 90 rpm in
/// 0.5 rpm units, power in W — the layout the fake's scripted trainer sends.
fn indoor_bike(power_w: u16) -> Vec<u8> {
    let flags: u16 = 0x0044;
    let mut value = flags.to_le_bytes().to_vec();
    value.extend_from_slice(&0u16.to_le_bytes());
    value.extend_from_slice(&(90u16 * 2).to_le_bytes());
    value.extend_from_slice(&(power_w as i16).to_le_bytes());
    value
}

/// DEV-11 + DEV-07 (device report F1): a failed connect of ONE device never
/// resets the radio and never drops another device's live link — the trainer
/// stays linked, the port stays `ready` and keeps streaming while the
/// remembered strap's connect fails with a transport error.
#[test]
fn a_failed_connect_does_not_reset_the_radio_or_clear_other_links() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let trainer = DeviceId::new("ble-fake-kickr");
    let strap = DeviceId::new("ble-fake-hr");
    port.connect(&trainer).expect("connect the trainer");
    let tick = port
        .poll_sample(Duration::ZERO)
        .expect("poll")
        .expect("a trainer reading");
    assert_eq!(
        tick.source,
        SourceId::new(trainer.clone(), Metric::Power),
        "the trainer streams before the failed connect"
    );

    radio.fail_connect(
        strap.as_str(),
        PortError::Disconnected("ble: d-bus call failed".into()),
    );
    let error = port.connect(&strap).expect_err("the strap's connect fails");
    assert!(matches!(error, PortError::Disconnected(_)), "got {error:?}");
    assert_eq!(
        radio.resets(),
        0,
        "one device's failed connect never resets the radio"
    );
    assert_eq!(
        port.linked_devices(),
        vec![trainer.clone()],
        "the trainer's link is kept"
    );
    assert_eq!(
        port.state(),
        DeviceState::Ready,
        "the live link still reads ready"
    );
    let tick = port
        .poll_sample(Duration::ZERO)
        .expect("poll")
        .expect("the trainer keeps streaming after the failed connect");
    assert_eq!(tick.source, SourceId::new(trainer.clone(), Metric::Power));
}

/// DEV-07/DEV-11 (device report F1): only a transport that really died (the
/// cached adapter proxies answer errors too — a bluetoothd restart) resets the
/// radio, and the other linked devices are re-armed from the worker's own
/// registry afterwards instead of waiting for their own ladders.
#[test]
fn a_real_transport_death_rearms_the_other_links_after_the_reset() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let trainer = DeviceId::new("ble-fake-kickr");
    let strap = DeviceId::new("ble-fake-hr");
    port.connect(&trainer).expect("connect the trainer");
    port.connect(&strap).expect("connect the strap");
    assert_eq!(port.linked_devices().len(), 2);
    let trainer_connects = radio.connects(trainer.as_str());
    let strap_connects = radio.connects(strap.as_str());

    radio.restart_bluetooth();
    port.connect(&trainer)
        .expect("the trainer reconnects after the reset");
    assert_eq!(radio.resets(), 1, "the dead transport is reset once");
    let linked = port.linked_devices();
    assert_eq!(linked.len(), 2, "both links are back: {linked:?}");
    assert!(linked.contains(&trainer) && linked.contains(&strap));
    assert_eq!(
        radio.connects(trainer.as_str()),
        trainer_connects + 1,
        "the trainer was reconnected once"
    );
    assert_eq!(
        radio.connects(strap.as_str()),
        strap_connects + 1,
        "the strap was re-armed from the registry"
    );

    // Both links stream again, without a second reconnect.
    let mut sources = Vec::new();
    for _ in 0..3 {
        if let Ok(Some(tick)) = port.poll_sample(Duration::ZERO) {
            sources.push(tick.source);
        }
    }
    assert!(sources.contains(&SourceId::new(trainer.clone(), Metric::Power)));
    assert!(
        sources
            .iter()
            .any(|source| source.device == strap && source.metric == Metric::HeartRate)
    );
    assert_eq!(port.state(), DeviceState::Ready);
}

/// DEV-11 (device report F1): a remembered connect only hands a device to the
/// radio's `connect` once it actually advertises. A device that is still in
/// the adapter's cache but switched off answers `NotFound` after the short
/// lookup instead of holding the radio for its 30 s call timeout.
#[test]
fn a_remembered_connect_of_an_adapter_cached_absent_device_does_not_call_connect() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let strap = DeviceId::new("ble-fake-hr");
    // Still in the adapter's cache (`peripherals()` lists it) but no longer
    // advertising: a radio connect would sit in its 30 s timeout.
    radio.stop_advertising(strap.as_str());

    let started = std::time::Instant::now();
    let identity = remembered(strap.as_str(), "Fake Heart Rate", DeviceKind::HeartRate);
    let error = port
        .connect_remembered(&identity)
        .expect_err("the absent strap does not answer");
    assert!(
        matches!(error, PortError::NotFound(_)),
        "a cached, absent remembered device is NotFound, got {error:?}"
    );
    assert_eq!(
        radio.connects(strap.as_str()),
        0,
        "the radio connect is never called for a cached, absent remembered device"
    );
    assert_eq!(radio.resets(), 0);
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "the lookup is bounded well below the 30 s radio timeout, took {:?}",
        started.elapsed()
    );

    // A remembered device that advertises again connects on the same call.
    radio.wake(strap.as_str());
    let started = std::time::Instant::now();
    let answer: RememberedConnect = port
        .connect_remembered(&identity)
        .expect("the advertising strap connects");
    assert_eq!(answer.id, strap);
    assert_eq!(radio.connects(strap.as_str()), 1);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "an advertising strap connects at once, took {:?}",
        started.elapsed()
    );
    assert_eq!(port.linked_devices(), vec![strap]);
}

/// DEV-11, DEV-13 (device report F5): a remembered strap that answers under a
/// changed platform address (a random/rotating BLE address) is resolved by its
/// remembered name and kind. The old address is never handed to the radio and
/// the answer names the id it actually answered under, so the caller can
/// update the stored identity.
#[test]
fn a_remembered_connect_resolves_the_peripheral_by_name_when_the_address_changed() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    let old = "ble-fake-hr";
    let new = "ble-fake-hr-new-address";
    radio.rekey(old, new);
    let mut port = BleTrainer::with_radio(Box::new(fake));

    let answer = port
        .connect_remembered(&remembered(old, "Fake Heart Rate", DeviceKind::HeartRate))
        .expect("the strap answers under its new address");
    assert_eq!(answer.id, DeviceId::new(new));
    assert!(answer.capabilities.heart_rate);
    assert_eq!(
        radio.connects(old),
        0,
        "the changed address is never asked to connect"
    );
    assert_eq!(radio.connects(new), 1);
    assert_eq!(port.linked_devices(), vec![DeviceId::new(new)]);
}

/// DEV-13, DEV-11 (device report F5): a name match never merges a peripheral
/// of another kind — the remembered name advertised by a power meter is not
/// the remembered heart-rate strap.
#[test]
fn a_remembered_connect_never_matches_a_peripheral_of_another_kind_by_name() {
    let fake = FakeRadio::scripted(vec![FakePeripheralScript {
        id: "ble-fake-power".into(),
        name: "Fake HR".into(),
        services: vec![sensor::CYCLING_POWER_SERVICE.to_string()],
        characteristics: vec![FakeCharacteristicScript {
            uuid: sensor::CYCLING_POWER_MEASUREMENT.to_string(),
            value: Vec::new(),
        }],
        rssi: Some(-60),
        behavior: FakeBehavior::CyclingPower { watts: 200 },
    }]);
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));

    let error = port
        .connect_remembered(&remembered("ble-fake-hr", "Fake HR", DeviceKind::HeartRate))
        .expect_err("a peripheral of another kind is not the remembered device");
    assert!(matches!(error, PortError::NotFound(_)), "got {error:?}");
    assert_eq!(radio.connects("ble-fake-power"), 0);
}

/// DEV-11 (device report F5): a remembered device whose displayed name is
/// only its old platform address (it advertised no GAP name) is not matched
/// by that address under a new one.
#[test]
fn a_remembered_connect_with_an_address_as_name_never_matches_a_new_address() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    radio.rekey("ble-fake-hr", "ble-fake-hr-moved");
    let mut port = BleTrainer::with_radio(Box::new(fake));

    let error = port
        .connect_remembered(&remembered(
            "ble-fake-hr",
            "ble-fake-hr",
            DeviceKind::HeartRate,
        ))
        .expect_err("an address is no identity");
    assert!(matches!(error, PortError::NotFound(_)), "got {error:?}");
    assert_eq!(radio.connects("ble-fake-hr-moved"), 0);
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

/// ISSUE-250 — a trainer that notifies at 4 Hz while the ride tick polls once
/// a second. The poll must answer the newest reading, not the oldest queued
/// one, and the radio's queue must not grow: after 30 s at 4 Hz the live
/// reading is the 120 W of second 30, not the 1 W of second 1.
#[test]
fn a_four_hertz_trainer_never_builds_a_backlog_and_every_poll_answers_the_newest_reading() {
    let fake = FakeRadio::trainer();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let trainer = port
        .scan(Duration::ZERO)
        .expect("scan")
        .into_iter()
        .next()
        .expect("the fixture advertises the trainer")
        .id;
    port.connect(&trainer).expect("connect the trainer");

    let mut recorded: Vec<SampleTick> = Vec::new();
    for second in 1u16..=30 {
        for step in 0u16..4 {
            let watts = (second - 1) * 4 + step + 1;
            radio.notify(trainer.as_str(), ftms::INDOOR_BIKE_DATA, indoor_bike(watts));
        }
        // One poll a second with no wait: what the 1 Hz ride tick does
        // (`RideCore::pump` → `poll_sample(DEFAULT_POLL_WAIT)`).
        let tick = port
            .poll_sample(Duration::ZERO)
            .expect("poll")
            .expect("a reading from the trainer");
        recorded.push(tick);
        assert_eq!(
            radio.queued_events(),
            0,
            "second {second}: the poll leaves no unread notification queued"
        );
    }
    assert_eq!(recorded.len(), 30, "one recorded sample per second");
    for (index, tick) in recorded.iter().enumerate() {
        let newest_of_second = (index as u16 + 1) * 4;
        assert_eq!(
            tick.power,
            Some(watt(newest_of_second)),
            "second {}: the poll answers that second's newest reading, not an older queued one",
            index + 1
        );
    }
    let live = recorded.last().expect("a recorded reading");
    assert_eq!(
        live.power,
        Some(watt(120)),
        "the live reading at second 30 is the newest one (120 W), not the 30 s old 1 W"
    );
}

/// ISSUE-250 — a reading is a level value: a notification that arrives before
/// the previous one was polled supersedes it instead of queueing behind it.
#[test]
fn a_newer_reading_replaces_an_unread_one_of_the_same_source() {
    let fake = FakeRadio::trainer();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let trainer = port
        .scan(Duration::ZERO)
        .expect("scan")
        .into_iter()
        .next()
        .expect("the fixture advertises the trainer")
        .id;
    port.connect(&trainer).expect("connect the trainer");

    radio.notify(trainer.as_str(), ftms::INDOOR_BIKE_DATA, indoor_bike(100));
    radio.notify(trainer.as_str(), ftms::INDOOR_BIKE_DATA, indoor_bike(140));
    let tick = port
        .poll_sample(Duration::ZERO)
        .expect("poll")
        .expect("a reading");
    assert_eq!(
        tick.power,
        Some(watt(140)),
        "the unread 100 W was superseded, not delivered"
    );
    assert_eq!(radio.queued_events(), 0, "nothing is left queued");
}

/// ISSUE-250 — coalescing per source never starves a second source: the
/// trainer's four notifications in a second keep one entry, the strap's one
/// its own, and consecutive polls answer each source in turn.
#[test]
fn coalescing_per_source_keeps_the_other_sources_reading_and_takes_turns() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let trainer = DeviceId::new("ble-fake-kickr");
    let strap = DeviceId::new("ble-fake-hr");
    port.connect(&trainer).expect("connect the trainer");
    port.connect(&strap).expect("connect the strap");
    for watts in [201u16, 202, 203, 210] {
        radio.notify(trainer.as_str(), ftms::INDOOR_BIKE_DATA, indoor_bike(watts));
    }
    radio.notify(
        strap.as_str(),
        sensor::HEART_RATE_MEASUREMENT,
        vec![0x00, 152],
    );

    let first = port
        .poll_sample(Duration::ZERO)
        .expect("poll")
        .expect("a reading");
    assert_eq!(first.source, SourceId::new(trainer.clone(), Metric::Power));
    assert_eq!(first.power, Some(watt(210)), "the trainer's newest reading");
    let second = port
        .poll_sample(Duration::ZERO)
        .expect("poll")
        .expect("a reading");
    assert_eq!(
        second.source,
        SourceId::new(strap.clone(), Metric::HeartRate)
    );
    assert_eq!(
        second.heart_rate_bpm,
        Some(152),
        "the strap's reading was kept, not overwritten by the trainer's stream"
    );
    assert_eq!(radio.queued_events(), 0, "nothing is left queued");
}

/// ISSUE-250 — a notification that carries two readings (a CSC frame:
/// cadence and speed) still delivers both, in the order the frame produced
/// them; coalescing must not drop a different metric of the same frame.
#[test]
fn a_two_reading_frame_keeps_both_metrics_under_coalescing() {
    let fake = FakeRadio::with_sensors();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let sensor_id = DeviceId::new("ble-fake-csc");
    port.connect(&sensor_id)
        .expect("connect the speed and cadence sensor");
    let first = port
        .poll_sample(Duration::ZERO)
        .expect("poll")
        .expect("a cadence reading");
    let second = port
        .poll_sample(Duration::ZERO)
        .expect("poll")
        .expect("a speed reading");
    assert_eq!(
        first.source,
        SourceId::new(sensor_id.clone(), Metric::Cadence)
    );
    assert_eq!(first.cadence_rpm, Some(90));
    assert_eq!(
        second.source,
        SourceId::new(sensor_id.clone(), Metric::Speed)
    );
    assert_eq!(second.speed_kmh, Some(34));
}

/// ISSUE-256 — the ride start's first target write after a second connect (or
/// a scan in between) must not fail on a stale characteristic cache: the
/// radio's per-object cache lost the trainer's characteristics, the adapter
/// rediscovers once and the write lands — one wire write, no extra connect.
#[test]
fn a_stale_characteristic_cache_is_rediscovered_on_the_next_write() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let trainer = DeviceId::new("ble-fake-kickr");
    let power = DeviceId::new("ble-fake-power");
    port.connect(&trainer).expect("connect the trainer");
    port.connect(&power).expect("connect the power meter");

    // What the second connect's refresh (a scan in between does the same) did
    // to the btleplug peripheral map: the trainer's characteristics were wiped.
    radio.forget_characteristics(trainer.as_str());
    port.set_target(watt(200))
        .expect("the stale cache is rediscovered and the target written");

    let writes = radio.writes();
    assert_eq!(writes.len(), 1, "{writes:?}");
    assert_eq!(writes[0].device, trainer.as_str());
    assert_eq!(writes[0].characteristic, ftms::CONTROL_POINT);
    assert_eq!(writes[0].value, vec![0x05, 0xC8, 0x00]);
    assert_eq!(radio.connects(trainer.as_str()), 1, "no extra connect");
}

/// ISSUE-256 — the shared rediscover retry also covers `request_control` and
/// the Feature read: after the cache is lost the control write reaches the
/// wire, and a wipe that lands right after the adapter's discover still yields
/// the trainer's Feature capabilities.
#[test]
fn request_control_and_a_feature_read_recover_after_the_cache_is_lost() {
    let fake = FakeRadio::trainer();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let trainer = DeviceId::new("ble-fake-kickr");
    port.connect(&trainer).expect("connect the trainer");
    radio.forget_characteristics(trainer.as_str());
    port.request_control()
        .expect("request control rediscovers the stale cache");
    let writes = radio.writes();
    assert_eq!(writes.len(), 1, "{writes:?}");
    assert_eq!(writes[0].characteristic, ftms::CONTROL_POINT);
    assert_eq!(writes[0].value, vec![ftms::OP_REQUEST_CONTROL]);

    // A wipe between the adapter's discover and its Feature read: the read is
    // retried after one rediscover and the capabilities are complete.
    let fake = FakeRadio::trainer();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    radio.forget_characteristics_after_next_discover(trainer.as_str());
    let capabilities = port
        .connect(&trainer)
        .expect("connect after the mid-connect wipe");
    assert!(
        capabilities.control,
        "the Feature read recovered instead of reporting missing capabilities"
    );
    assert!(capabilities.simulation);
    assert_eq!(port.state(), DeviceState::Ready);
}

/// #281/#282: a closed window must not hang on the BLE worker. With the
/// worker busy in a long scan, `drop(BleTrainer)` waits at most the 500 ms
/// grace and detaches the thread instead of joining a 30 s call.
#[test]
fn dropping_the_trainer_with_a_busy_worker_returns_within_the_grace() {
    use std::time::Instant;

    let fake = FakeRadio::trainer();
    let port = BleTrainer::with_radio(Box::new(fake));
    let handle = port.scan_handle().expect("the worker is alive");
    let cancel = ScanCancel::new();
    let cancel_for_thread = cancel.clone();
    let scan = std::thread::spawn(move || handle.wait(Duration::from_secs(10), cancel_for_thread));
    // Let the worker enter the long scan window.
    std::thread::sleep(Duration::from_millis(150));

    let started = Instant::now();
    drop(port);
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_millis(800),
        "drop must return within the 500 ms grace, took {elapsed:?}"
    );

    // Release the scan so the test leaves no blocked caller behind.
    cancel.cancel();
    let _ = scan.join().expect("the scan thread ends");
}

/// #325 — a sensor's link dropping is not the trainer's: the port keeps its
/// state and the poll raises no control-loss error; the strap leaves
/// `linked_devices()` so the app's own stale rule and the sensor's reconnect
/// ladder take it from there (NTC-01, DEV-07). The trainer's own drop still
/// moves the port to `Lost` and is a `Disconnected` poll error.
#[test]
fn a_sensor_link_loss_leaves_the_port_ready_and_only_the_trainer_loss_is_lost() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let trainer = DeviceId::new("ble-fake-kickr");
    let strap = DeviceId::new("ble-fake-hr");
    port.connect(&trainer).expect("connect the trainer");
    port.connect(&strap).expect("connect the strap");
    assert_eq!(port.state(), DeviceState::Ready);
    assert!(port.linked_devices().contains(&strap));

    // The strap's link goes away: no control error, the port stays ready and
    // the strap is no longer linked.
    radio.lose_link(strap.as_str());
    let polled = port.poll_sample(Duration::ZERO);
    assert!(
        polled.is_ok(),
        "a sensor drop is not a control-loss error, got {polled:?}"
    );
    assert_eq!(
        port.state(),
        DeviceState::Ready,
        "the trainer link is healthy"
    );
    assert_eq!(port.linked_devices(), vec![trainer.clone()]);

    // A following sensor reconnect succeeds without disturbing the trainer.
    port.connect(&strap).expect("reconnect the strap");
    assert_eq!(port.state(), DeviceState::Ready);
    assert!(port.linked_devices().contains(&strap));

    // A failed sensor connect leaves the port state alone too.
    radio.sleep(strap.as_str());
    assert!(
        port.connect(&strap).is_err(),
        "a sleeping strap does not answer"
    );
    assert_eq!(
        port.state(),
        DeviceState::Ready,
        "a failed strap connect is not a lost trainer"
    );

    // The trainer's own link loss is still the control loss it was (DEV-07).
    radio.lose_link(trainer.as_str());
    let error = port
        .poll_sample(Duration::ZERO)
        .expect_err("the trainer link is gone");
    assert!(
        matches!(error, PortError::Disconnected(_)),
        "a lost trainer link is Disconnected, got {error:?}"
    );
    assert_eq!(port.state(), DeviceState::Lost);
}

/// DEV-11, DEV-04 — a disconnect names one device: the forgotten peripheral
/// loses its radio link while the trainer and the other sensors keep
/// streaming, the port stays ready and the trainer still accepts a setpoint.
#[test]
fn disconnecting_one_peripheral_keeps_the_trainer_streaming() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));

    let found = port.scan(Duration::ZERO).expect("scan");
    let trainer = found
        .iter()
        .find(|device| device.controllable)
        .expect("the fixture advertises one trainer")
        .id
        .clone();
    let strap = found
        .iter()
        .find(|device| device.kind == DeviceKind::HeartRate)
        .expect("the fixture advertises a heart-rate strap")
        .id
        .clone();
    let others: Vec<DeviceId> = found
        .iter()
        .filter(|device| device.id != trainer && device.id != strap)
        .map(|device| device.id.clone())
        .collect();
    assert_eq!(others.len(), 2, "power and speed/cadence beside the strap");

    port.connect(&trainer).expect("connect the trainer");
    port.request_control().expect("request control");
    port.set_target(watt(200)).expect("set the 200 W target");
    port.connect(&strap).expect("connect the strap");
    for other in &others {
        port.connect(other).expect("connect the other sensor");
    }
    assert_eq!(port.linked_devices().len(), 4, "all four links are held");

    // Forgetting the strap drops its link only.
    port.disconnect_device(&strap)
        .expect("disconnect the strap");
    let linked = port.linked_devices();
    assert!(
        !linked.contains(&strap),
        "the forgotten strap is no longer linked: {linked:?}"
    );
    assert!(
        linked.contains(&trainer),
        "the trainer stays linked: {linked:?}"
    );
    for other in &others {
        assert!(
            linked.contains(other),
            "the other sensor stays linked: {linked:?}"
        );
    }
    assert_eq!(port.state(), DeviceState::Ready, "the port stays ready");
    assert!(
        !radio.connected(strap.as_str()),
        "the strap's radio link was dropped"
    );
    assert!(
        radio.connected(trainer.as_str()),
        "the trainer's radio link stays up"
    );
    for other in &others {
        assert!(
            radio.connected(other.as_str()),
            "the other sensor's radio link stays up"
        );
    }

    // The trainer keeps taking setpoints and keeps streaming; the forgotten
    // strap delivers no reading any more.
    port.set_target(watt(210))
        .expect("the trainer still accepts a setpoint");
    let mut ticks = Vec::new();
    for _ in 0..32 {
        if let Some(tick) = port.poll_sample(Duration::ZERO).expect("poll") {
            ticks.push(tick);
        }
    }
    assert!(
        ticks
            .iter()
            .any(|tick| tick.source.device == trainer && tick.power == Some(watt(210))),
        "the trainer keeps streaming after the strap was forgotten: {ticks:?}"
    );
    assert!(
        ticks.iter().all(|tick| tick.source.device != strap),
        "the forgotten strap delivers no reading: {ticks:?}"
    );
}

/// WKT-26 (operator decision 2026-12-23): a connected trainer's Supported
/// Resistance Level Range (`0x2AD6`) is read at connect and maps the SIM gears
/// linearly onto the UINT8 target-resistance parameter (gear 0 = min, gear 9 =
/// max); a missing or malformed range falls back to the spec range 0..=255.
#[test]
fn the_resistance_range_is_read_at_connect_and_drives_the_gear_payload() {
    fn trainer_with_range(range: Vec<u8>) -> FakeRadio {
        let feature = vec![0x82, 0x44, 0x00, 0x00, 0x0C, 0x20, 0x00, 0x00];
        FakeRadio::scripted(vec![FakePeripheralScript {
            id: "ble-fake-range-kickr".into(),
            name: "Fake Kickr".into(),
            services: vec![ftms::SERVICE.to_string()],
            characteristics: vec![
                FakeCharacteristicScript {
                    uuid: ftms::FEATURE.to_string(),
                    value: feature.clone(),
                },
                FakeCharacteristicScript {
                    uuid: ftms::INDOOR_BIKE_DATA.to_string(),
                    value: Vec::new(),
                },
                FakeCharacteristicScript {
                    uuid: ftms::CONTROL_POINT.to_string(),
                    value: Vec::new(),
                },
                FakeCharacteristicScript {
                    uuid: ftms::SUPPORTED_RESISTANCE_RANGE.to_string(),
                    value: range,
                },
            ],
            rssi: Some(-55),
            behavior: FakeBehavior::Trainer {
                feature,
                control_point: true,
            },
        }])
    }

    // min 0 / max 100 (10.0) / increment 1.
    let fake = trainer_with_range(vec![0x00, 0x00, 0x64, 0x00, 0x01, 0x00]);
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let found = port.scan(Duration::ZERO).expect("scan");
    let trainer = found[0].id.clone();
    let capabilities = port.connect(&trainer).expect("connect the trainer");
    assert!(capabilities.resistance);
    port.request_control().expect("request control");

    port.set_gear(GearLevel::new(0).unwrap())
        .expect("gear 0 writes the minimum");
    assert_eq!(radio.writes().last().unwrap().value, vec![0x04, 0]);
    port.set_gear(GearLevel::new(9).unwrap())
        .expect("gear 9 writes the maximum");
    assert_eq!(radio.writes().last().unwrap().value, vec![0x04, 100]);
    port.set_gear(GearLevel::new(6).unwrap())
        .expect("gear 6 maps linearly");
    assert_eq!(radio.writes().last().unwrap().value, vec![0x04, 67]);

    // A malformed range is never guessed: the spec UINT8 range 0..=255 is used.
    let fake = trainer_with_range(vec![0x00, 0x00]);
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let found = port.scan(Duration::ZERO).expect("scan");
    port.connect(&found[0].id).expect("connect the trainer");
    port.request_control().expect("request control");
    port.set_gear(GearLevel::new(9).unwrap())
        .expect("gear 9 writes the spec maximum");
    assert_eq!(radio.writes().last().unwrap().value, vec![0x04, 255]);
}

/// #467 — a silent drop (no `Disconnected` event: the link is still listed
/// while the device stops notifying) followed by a reconnect must not tear
/// down the fresh link. The old code disconnected the just-connected device
/// after subscribing, so the reconnect reported "connected" and delivered no
/// data for the rest of the ride.
#[test]
fn a_reconnect_while_the_stale_link_is_still_held_does_not_tear_down_the_fresh_link() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let trainer = DeviceId::new("ble-fake-kickr");
    let strap = DeviceId::new("ble-fake-hr");
    port.connect(&trainer).expect("connect the trainer");
    port.request_control().expect("request control");
    port.set_target(watt(200)).expect("set the 200 W target");
    port.connect(&strap).expect("connect the strap");
    let first = port
        .poll_sample(Duration::ZERO)
        .expect("poll")
        .expect("a reading");
    assert!(first.power.is_some() || first.heart_rate_bpm.is_some());

    // The devices go silent without a Disconnected event: the links stay
    // listed, the port stays Ready, nothing arrives.
    radio.silence(strap.as_str());
    radio.silence(trainer.as_str());
    assert_eq!(
        port.poll_sample(Duration::ZERO).expect("silent poll"),
        None,
        "a silent device delivers no reading while its link stays up"
    );
    assert_eq!(
        port.poll_sample(Duration::ZERO)
            .expect("silent trainer poll"),
        None
    );

    // The device answers again and the reconnect runs through the old-link
    // branch: it must close the old link BEFORE the fresh connect, leaving
    // the fresh link subscribed and streaming.
    radio.resume(strap.as_str());
    radio.resume(trainer.as_str());
    port.connect(&strap).expect("reconnect the strap");
    assert_eq!(radio.connects(strap.as_str()), 2);
    assert_eq!(port.linked_devices().len(), 2, "no duplicate link");
    let tick = port
        .poll_sample(Duration::ZERO)
        .expect("poll after reconnect")
        .expect("the fresh strap link streams again");
    assert!(
        tick.power.is_some() || tick.heart_rate_bpm.is_some(),
        "{tick:?}"
    );
    // Drain until the strap's own reading is seen.
    let mut saw_hr = tick.heart_rate_bpm.is_some();
    let mut saw_power = tick.power.is_some();
    for _ in 0..4 {
        if let Some(tick) = port.poll_sample(Duration::ZERO).expect("poll") {
            saw_hr |= tick.heart_rate_bpm.is_some();
            saw_power |= tick.power.is_some();
        }
    }
    assert!(saw_hr, "the reconnected strap delivers heart rate again");
    assert!(saw_power, "the old trainer link is still streaming");

    port.connect(&trainer).expect("reconnect the trainer");
    assert_eq!(radio.connects(trainer.as_str()), 2);
    assert_eq!(port.state(), DeviceState::Ready);
    port.request_control().expect("control after reconnect");
    port.set_target(watt(180)).expect("target after reconnect");
    let mut got = None;
    for _ in 0..4 {
        if let Some(tick) = port.poll_sample(Duration::ZERO).expect("poll")
            && tick.power == Some(watt(180))
        {
            got = Some(tick);
            break;
        }
    }
    assert!(
        got.is_some(),
        "the reconnected trainer streams the new target"
    );
}

/// #467 / operator observation: after a link loss the sensor's notification
/// stream is rebuilt on reconnect (no blocked pump), the sensor stays `Ready`
/// and fresh samples arrive; a long silent outage with repeated reconnects
/// also resumes delivery once the device sends again.
#[test]
fn a_sensor_reconnect_after_a_link_loss_and_a_long_silent_outage_streams_again() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let strap = DeviceId::new("ble-fake-hr");
    port.connect(&strap).expect("connect the strap");
    let tick = port
        .poll_sample(Duration::ZERO)
        .expect("poll")
        .expect("a heart-rate reading");
    assert_eq!(tick.heart_rate_bpm, Some(152));

    // A real disconnect event: the link goes away, the reconnect subscribes
    // again and the notification stream works.
    radio.lose_link(strap.as_str());
    let _ = port.poll_sample(Duration::ZERO);
    assert!(port.linked_devices().is_empty());
    port.connect(&strap).expect("reconnect after the loss");
    let tick = port
        .poll_sample(Duration::ZERO)
        .expect("poll after reconnect")
        .expect("heart rate after reconnect");
    assert_eq!(tick.heart_rate_bpm, Some(152));
    assert_eq!(radio.connects(strap.as_str()), 2);

    // A long silent outage (flap series): the device keeps the link but sends
    // nothing; several reconnect attempts happen against the stale link and
    // none of them may leave a dead subscription behind. Once it sends again,
    // samples flow without another connect.
    radio.silence(strap.as_str());
    for expected in 3..=5 {
        port.connect(&strap).expect("reconnect during the outage");
        assert_eq!(radio.connects(strap.as_str()), expected);
        assert_eq!(
            port.poll_sample(Duration::ZERO).expect("silent poll"),
            None,
            "no data while the device is silent"
        );
    }
    radio.resume(strap.as_str());
    let tick = port
        .poll_sample(Duration::ZERO)
        .expect("poll after the outage")
        .expect("heart rate is back once the device sends again");
    assert_eq!(tick.heart_rate_bpm, Some(152));
    assert_eq!(port.linked_devices(), vec![strap]);
}

/// #467 / operator Nachtrag 3: a `bluetoothd` restart / adapter power cycle
/// invalidates every cached adapter/peripheral proxy. The worker resets the
/// radio stack and rebuilds it, the trainer reconnects and the current ERG
/// target can be written again.
#[test]
fn a_bluetooth_restart_rebuilds_the_radio_and_reconnects_with_the_target() {
    let fake = FakeRadio::trainer();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let trainer = DeviceId::new("ble-fake-kickr");
    port.connect(&trainer).expect("connect the trainer");
    port.request_control().expect("request control");
    port.set_target(watt(200)).expect("set the 200 W target");
    let tick = port
        .poll_sample(Duration::ZERO)
        .expect("poll")
        .expect("a reading");
    assert_eq!(tick.power, Some(watt(200)));

    radio.restart_bluetooth();
    // The first connect hits the dead D-Bus proxies: the worker resets the
    // radio and retries in the same command, so the link and its
    // characteristic cache are rebuilt.
    let capabilities = port
        .connect(&trainer)
        .expect("the radio reset rebuilt the stack and the trainer reconnected");
    assert!(capabilities.control);
    assert_eq!(port.state(), DeviceState::Ready);
    assert_eq!(radio.resets(), 1);
    assert_eq!(radio.connects(trainer.as_str()), 2);
    assert_eq!(port.linked_devices(), vec![trainer.clone()]);

    port.request_control().expect("control after the restart");
    port.set_target(watt(250))
        .expect("the current ERG target is written after the restart");
    let tick = port
        .poll_sample(Duration::ZERO)
        .expect("poll after the restart")
        .expect("a reading after the restart");
    assert_eq!(tick.power, Some(watt(250)));
    assert_eq!(radio.writes().last().unwrap().value, vec![0x05, 250, 0]);
}

/// DEV-14 (F4): a third connect the controller refuses because it is out of
/// connection slots answers the named `outOfSlots` reason — never "another
/// program may be using it", never the raw stack text — and the refusal is
/// permanent (no reconnect-able retry).
#[test]
fn a_third_connect_refused_for_no_connection_slot_answers_the_named_reason() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let trainer = DeviceId::new("ble-fake-kickr");
    let strap = DeviceId::new("ble-fake-hr");
    let meter = DeviceId::new("ble-fake-power");
    port.connect(&trainer).expect("connect the trainer");
    port.connect(&strap).expect("connect the strap");
    radio.limit_connection_slots(2);

    let error = port
        .connect(&meter)
        .expect_err("the controller refuses the third link");
    let reason = error
        .failure_reason()
        .expect("a limit refusal answers the named reason");
    assert_eq!(reason, DeviceFailure::OutOfSlots);
    assert_eq!(reason.word(), "outOfSlots");
    assert_eq!(reason.copy_key(), "screens.pair.reason.outOfSlots");
    assert!(
        error.is_permanent(),
        "a full adapter is not retried (ERG-01): {error:?}"
    );
    assert!(
        !error.is_contention(),
        "the limit is the adapter's, never another program: {error:?}"
    );
    assert_eq!(error.to_string(), reason.sentence());
    assert!(!error.to_string().contains("another program"), "{error}");
    assert!(!error.to_string().contains("org.bluez"), "{error}");
    let detail = error
        .diagnostic_detail()
        .expect("the stack text stays the diagnostic detail (PLT-25)");
    assert!(detail.contains("Connection limit exceeded"), "{detail}");
}

/// DEV-14 (F4): a refused third connect leaves the first two links exactly as
/// they are — both stay linked, the port stays `ready`, the radio is never
/// reset and both links keep streaming.
#[test]
fn a_refused_third_connect_keeps_the_first_two_links_ready() {
    let fake = FakeRadio::with_sensors();
    let radio = fake.handle();
    let mut port = BleTrainer::with_radio(Box::new(fake));
    let trainer = DeviceId::new("ble-fake-kickr");
    let strap = DeviceId::new("ble-fake-hr");
    let meter = DeviceId::new("ble-fake-power");
    port.connect(&trainer).expect("connect the trainer");
    port.connect(&strap).expect("connect the strap");
    radio.limit_connection_slots(2);

    let error = port
        .connect(&meter)
        .expect_err("the controller refuses the third link");
    assert_eq!(error.failure_reason(), Some(DeviceFailure::OutOfSlots));
    assert_eq!(
        port.linked_devices(),
        vec![trainer.clone(), strap.clone()],
        "the two live links are untouched"
    );
    assert_eq!(
        port.state(),
        DeviceState::Ready,
        "the port still reads ready"
    );
    assert_eq!(radio.resets(), 0, "a limit refusal is no transport death");
    assert_eq!(radio.connects(meter.as_str()), 0, "no link was opened");

    // Both links still deliver their readings.
    let mut sources = Vec::new();
    for _ in 0..4 {
        if let Ok(Some(tick)) = port.poll_sample(Duration::ZERO) {
            sources.push(tick.source);
        }
    }
    assert!(
        sources.contains(&SourceId::new(trainer.clone(), Metric::Power)),
        "the trainer keeps streaming: {sources:?}"
    );
    assert!(
        sources.contains(&SourceId::new(strap.clone(), Metric::HeartRate)),
        "the strap keeps streaming: {sources:?}"
    );
}
