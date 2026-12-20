//! BE-48 — the device pairing use case over the port doubles: scan lists the
//! trainer and every sensor with its kind and paired state, and `pair_device`
//! connects exactly the named device, requests control only for a trainer
//! with a Control Point and remembers the device with its role.

use std::time::Duration;

use sb_app::{DiscoveredDevice, SessionHost, SessionSettings, WorkoutLibrary};
use sb_domain::{DeviceId, DeviceRole, DeviceState};
use sb_ports::{
    Capabilities, DeviceKind, MissingCharacteristics, PortError, RememberedDevicesPort,
};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

fn controllable() -> Capabilities {
    Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    }
}

fn heart_rate_strap() -> Capabilities {
    Capabilities {
        heart_rate: true,
        ..Capabilities::default()
    }
}

fn host() -> SessionHost {
    SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default()).with_no_device()
}

fn id(name: &str) -> DeviceId {
    DeviceId::new(name)
}

fn kinds(found: &[DiscoveredDevice]) -> Vec<(&str, DeviceKind, bool, bool)> {
    found
        .iter()
        .map(|device| {
            (
                device.id.as_str(),
                device.kind,
                device.controllable,
                device.paired,
            )
        })
        .collect()
}

#[test]
fn a_scan_lists_the_trainer_and_the_sensor_with_their_kinds_and_connects_nothing() {
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake HR", heart_rate_strap());
    let mut log = InMemoryLog::default();
    let mut host = host();

    let found = host
        .scan_devices(&mut trainer, &mut log, Duration::from_millis(50))
        .expect("the scan succeeds");
    assert_eq!(
        kinds(&found),
        vec![
            ("fake-kickr", DeviceKind::Trainer, true, false),
            ("fake-hr", DeviceKind::HeartRate, false, false),
        ]
    );
    assert_eq!(found[0].name, "Fake Kickr");
    assert_eq!(found[1].name, "Fake HR");
    assert_eq!(trainer.scans, 1, "the scan went through TrainerPort::scan");
    assert!(
        trainer.connected.is_none(),
        "D-BLE-4: a manual scan connects nothing"
    );
    assert_eq!(trainer.control_requests, 0);
    assert!(
        host.devices().is_empty(),
        "a scan registers no device entry"
    );
}

#[test]
fn a_scan_that_finds_nothing_answers_an_empty_list_not_an_error() {
    let mut trainer = FakeTrainer::new(controllable());
    trainer.discoverable.clear();
    let mut log = InMemoryLog::default();
    let mut host = host();

    let found = host
        .scan_devices(&mut trainer, &mut log, Duration::from_millis(50))
        .expect("an empty scan is not an error");
    assert!(found.is_empty());
}

#[test]
fn pairing_sends_one_control_request_for_the_trainer_and_none_for_a_sensor() {
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake HR", heart_rate_strap());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    host.scan_devices(&mut trainer, &mut log, Duration::from_millis(50))
        .expect("scan first");

    // A sensor pairs as its measurement role and is never asked for control.
    let sensor = host
        .pair_device(&mut trainer, &mut log, &clock, &id("fake-hr"))
        .expect("the sensor pairs");
    assert_eq!(sensor.state, DeviceState::Ready);
    assert_eq!(sensor.role, DeviceRole::HeartRate);
    assert_eq!(sensor.kind, DeviceKind::HeartRate);
    assert_eq!(sensor.rssi, Some(sb_testkit::FAKE_RSSI_DBM));
    assert!(!sensor.capabilities.control);
    assert_eq!(
        trainer.control_requests, 0,
        "a sensor is never asked for FTMS control"
    );

    // The named trainer connects, gets one control request and holds control.
    let trainer_entry = host
        .pair_device(&mut trainer, &mut log, &clock, &id("fake-kickr"))
        .expect("the trainer pairs");
    assert_eq!(trainer_entry.state, DeviceState::Ready);
    assert_eq!(trainer_entry.role, DeviceRole::Control);
    assert_eq!(trainer_entry.kind, DeviceKind::Trainer);
    assert!(trainer_entry.capabilities.control);
    assert_eq!(trainer.control_requests, 1);
    assert!(host.trainer_control());

    // Both devices are remembered with the role each holds.
    let remembered = log.load_remembered_devices().expect("remembered loads");
    let roles: Vec<(&str, DeviceRole)> = remembered
        .iter()
        .map(|device| (device.id.as_str(), device.role))
        .collect();
    assert_eq!(
        roles,
        vec![
            ("fake-hr", DeviceRole::HeartRate),
            ("fake-kickr", DeviceRole::Control),
        ]
    );

    // A later scan reports the paired devices (registry and remembered set).
    let found = host
        .scan_devices(&mut trainer, &mut log, Duration::from_millis(50))
        .expect("scan again");
    assert!(found.iter().all(|device| device.paired));
    assert_eq!(kinds(&found)[0].1, DeviceKind::Trainer);
}

#[test]
fn the_paired_flag_comes_from_the_registry_or_the_remembered_set() {
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake HR", heart_rate_strap());
    let mut log = InMemoryLog::default();
    log.remember_device(&sb_ports::RememberedDevice::new(
        id("fake-hr"),
        "Fake HR",
        DeviceRole::HeartRate,
    ))
    .expect("seed the remembered store");
    let mut host = host();

    let found = host
        .scan_devices(&mut trainer, &mut log, Duration::from_millis(50))
        .expect("scan");
    assert_eq!(
        kinds(&found)[0],
        ("fake-kickr", DeviceKind::Trainer, true, false)
    );
    assert_eq!(
        kinds(&found)[1],
        ("fake-hr", DeviceKind::HeartRate, false, true),
        "a remembered device is paired before this session connected it"
    );
}

#[test]
fn pairing_a_read_only_trainer_requests_no_control_and_labels_the_host() {
    let mut trainer = FakeTrainer::read_only();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    host.scan_devices(&mut trainer, &mut log, Duration::from_millis(50))
        .expect("scan");

    let entry = host
        .pair_device(&mut trainer, &mut log, &clock, &id("fake-kickr"))
        .expect("a read-only trainer still pairs");
    assert_eq!(entry.state, DeviceState::Ready);
    assert_eq!(entry.role, DeviceRole::Control);
    assert_eq!(entry.kind, DeviceKind::Trainer);
    assert!(!entry.capabilities.control);
    assert!(
        entry
            .capabilities
            .missing
            .contains(MissingCharacteristics::CONTROL_POINT)
    );
    assert_eq!(
        trainer.control_requests, 0,
        "no Control Point: no request control"
    );
    assert!(!host.trainer_control());
    assert_eq!(host.read_only_reason(), Some("FTMS Control Point missing"));
    assert_eq!(
        log.load_remembered_devices().expect("remembered loads")[0].role,
        DeviceRole::Control
    );
}

#[test]
fn a_failed_control_request_degrades_the_device_and_returns_the_error() {
    let mut trainer = FakeTrainer::new(controllable());
    trainer
        .request_control_errors
        .push_back(PortError::Disconnected("control refused".into()));
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    let error = host
        .pair_device(&mut trainer, &mut log, &clock, &id("fake-kickr"))
        .expect_err("a refused control request fails the pair");
    assert!(matches!(error, sb_app::AppError::Port(_)));
    let entry = host.devices().get(&id("fake-kickr")).expect("entry exists");
    assert_eq!(entry.state, DeviceState::Degraded);
    assert!(
        log.load_remembered_devices()
            .expect("remembered loads")
            .is_empty(),
        "a degraded pair is not remembered"
    );
}

#[test]
fn pairing_an_unknown_id_is_the_ports_error_and_registers_nothing() {
    let mut trainer = FakeTrainer::new(controllable()).with_missing("ghost");
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    let error = host
        .pair_device(&mut trainer, &mut log, &clock, &id("ghost"))
        .expect_err("an unknown id is refused");
    assert!(matches!(
        error,
        sb_app::AppError::Port(PortError::NotFound(_))
    ));
    assert!(!error.is_retryable());
    assert!(host.devices().is_empty(), "nothing was registered");
    assert!(log.load_remembered_devices().expect("loads").is_empty());
}
