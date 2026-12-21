//! Radio-level behaviour of the BLE adapter over the fake transport (BE-45,
//! A-BLE-8): a simulated link loss moves the port to `Lost`, and a following
//! reconnect succeeds; release is a no-op with no trainer link and a write
//! fault on the connected link stays an error (WKT-18, DEV-08).

use std::time::Duration;

use sb_adapter_ble::{BleTrainer, FakeRadio, ftms};
use sb_domain::{DeviceId, DeviceState, Watt};
use sb_ports::{PortError, ScanCancel, TrainerPort};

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
