//! BE-48 — the device pairing use case over the port doubles: scan lists the
//! trainer and every sensor with its kind and paired state, and `pair_device`
//! connects exactly the named device, requests control only for a trainer
//! with a Control Point and remembers the device with its role.

use std::time::Duration;

use sb_app::{DiscoveredDevice, SessionHost, SessionPorts, SessionSettings, WorkoutLibrary};
use sb_domain::{DeviceId, DeviceRole, DeviceState};
use sb_ports::{
    Capabilities, DeviceKind, MissingCharacteristics, PortError, RememberedDevicesPort,
    SensorFacts, TrainerPort,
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

/// HR-Tracker #236 (B2): a remembered Garmin strap that is not connected
/// reads `paired: true, ready: false`; `pair_device` on that id reconnects it
/// under its remembered name with its sensor facts, and pairing an already
/// connected strap again holds one link, not two.
#[test]
fn a_remembered_strap_is_paired_but_not_ready_until_pair_device_reconnects_it() {
    let facts = SensorFacts {
        battery_percent: Some(85),
        body_location: Some(sb_ports::BodyLocation::Chest),
    };
    let mut trainer = FakeTrainer::new(controllable())
        .with_sensor("fake-hr", "HRM-Pro Plus:123456", heart_rate_strap())
        .with_sensor_facts("fake-hr", facts);
    let mut log = InMemoryLog::default();
    log.remember_device(&sb_ports::RememberedDevice::new(
        id("fake-hr"),
        "HRM-Pro Plus:123456",
        DeviceRole::HeartRate,
    ))
    .expect("seed the remembered store");
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    // Remembered, no registry entry yet: paired and not ready.
    let found = host
        .scan_devices(&mut trainer, &mut log, Duration::from_millis(50))
        .expect("scan");
    let strap = found
        .iter()
        .find(|device| device.id == id("fake-hr"))
        .expect("the strap is listed");
    assert!(strap.paired);
    assert!(
        !strap.ready,
        "a remembered strap without a link is paired but not ready"
    );

    // The reconnect: `pair_device` on the remembered id connects the strap.
    let entry = host
        .pair_device(&mut trainer, &mut log, &clock, &id("fake-hr"))
        .expect("the remembered strap reconnects");
    assert_eq!(entry.state, DeviceState::Ready);
    assert_eq!(entry.role, DeviceRole::HeartRate);
    assert_eq!(entry.kind, DeviceKind::HeartRate);
    assert_eq!(
        entry.name, "HRM-Pro Plus:123456",
        "the remembered name is kept"
    );
    assert_eq!(entry.capabilities.sensor, facts);
    assert_eq!(trainer.control_requests, 0, "no FTMS control for a strap");

    // A scan while connected reports paired and ready.
    let found = host
        .scan_devices(&mut trainer, &mut log, Duration::from_millis(50))
        .expect("scan again");
    let strap = found
        .iter()
        .find(|device| device.id == id("fake-hr"))
        .expect("the strap is listed");
    assert!(strap.paired && strap.ready);

    // Pairing again does not duplicate the link.
    host.pair_device(&mut trainer, &mut log, &clock, &id("fake-hr"))
        .expect("pairing a connected strap again is fine");
    assert_eq!(
        trainer
            .linked_devices()
            .iter()
            .filter(|linked| **linked == id("fake-hr"))
            .count(),
        1,
        "one strap, one link"
    );
}

/// HR-Tracker #236 (B1): a strap that is taken off stops its notification
/// stream; the ride tick asks the port which links it holds, marks the strap
/// `lost` — which arms its own reconnect ladder (#325, DEV-07) — and the ride
/// keeps running.
#[test]
fn a_sensor_link_loss_marks_the_strap_lost_on_the_next_ride_tick() {
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake HR", heart_rate_strap());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    host.scan_devices(&mut trainer, &mut log, Duration::from_millis(50))
        .expect("scan");
    host.pair_device(&mut trainer, &mut log, &clock, &id("fake-kickr"))
        .expect("the trainer pairs");
    host.pair_device(&mut trainer, &mut log, &clock, &id("fake-hr"))
        .expect("the strap pairs");
    host.choose("starter-vo2max-30-15")
        .expect("the starter is in the library");
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.go(&mut ports).expect("GO starts the ride");
    }
    clock.advance_ms(1_000);
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.tick(&mut ports).expect("a tick with the strap linked");
    }
    assert_eq!(
        host.devices()
            .get(&id("fake-hr"))
            .expect("strap entry")
            .state,
        DeviceState::Ready,
        "a linked strap stays ready"
    );

    // The strap is taken off: the port no longer holds its link, but the
    // trainer is still linked and the ride keeps running.
    trainer.lose_link(&id("fake-hr"));
    clock.advance_ms(1_000);
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.tick(&mut ports)
            .expect("the tick marks the strap lost");
    }
    let strap = host.devices().get(&id("fake-hr")).expect("strap entry");
    assert_eq!(
        strap.state,
        DeviceState::Reconnecting,
        "the loss arms the strap's own ladder (#325): lost, then reconnecting"
    );
    assert!(!strap.ready());
    assert!(
        host.device_reconnecting(&id("fake-hr")),
        "the strap is reconnecting in the background"
    );
    assert!(
        !host.reconnecting(),
        "the trainer's control ladder is not armed"
    );
    assert_eq!(
        host.devices()
            .get(&id("fake-kickr"))
            .expect("trainer entry")
            .state,
        DeviceState::Ready,
        "the trainer link is untouched"
    );
    assert_eq!(host.state(), sb_app::SessionState::Running);
    assert!(
        host.devices().transitions().iter().any(|transition| {
            transition.device == id("fake-hr")
                && transition.from == DeviceState::Ready
                && transition.to == DeviceState::Lost
        }),
        "the loss is logged as a device transition"
    );
    assert!(
        host.resolved_source(sb_domain::Metric::HeartRate).is_none(),
        "a lost strap resolves no heart-rate source"
    );
    let _ = host
        .finish(&mut SessionPorts::new(&mut trainer, &mut log, &clock))
        .expect("the ride finalises with the strap lost");
}

/// DEV-01 / PLT-19 (F3): a pair whose connect failed answers the named reason
/// word of the shared vocabulary — the app error's message is the vocabulary
/// sentence, and the OS text the adapter kept for the diagnostics is carried
/// as a detail only, never in the message an athlete reads.
#[test]
fn dev01_a_failed_pair_answers_the_named_reason_and_never_the_os_text() {
    let raw = "ble: D-Bus error: org.bluez.Error.InProgress";
    let mut trainer = FakeTrainer::new(controllable());
    trainer.connect_errors.push_back(PortError::Device {
        reason: sb_domain::DeviceFailure::BusyOtherProgram,
        detail: Some(raw.to_owned()),
    });
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    let error = host
        .pair_device(&mut trainer, &mut log, &clock, &id("fake-kickr"))
        .expect_err("the connect failed: the pair must reject");
    let sb_app::AppError::Port(port) = &error else {
        panic!("a port error answers the failure: {error:?}");
    };
    assert_eq!(
        port.failure_reason(),
        Some(sb_domain::DeviceFailure::BusyOtherProgram)
    );
    assert_eq!(
        error.to_string(),
        sb_domain::DeviceFailure::BusyOtherProgram.sentence()
    );
    assert!(
        error.to_string().contains("may be using"),
        "the contention suspicion keeps its honest wording: {error}"
    );
    assert!(!error.to_string().contains("D-Bus"), "{error}");
    assert!(!error.to_string().contains("org.bluez"), "{error}");
    assert_eq!(port.diagnostic_detail(), Some(raw));
    assert!(
        !host
            .devices()
            .get(&id("fake-kickr"))
            .is_some_and(|entry| entry.ready()),
        "a failed pair never leaves the device ready"
    );
    assert!(
        host.devices().is_empty() || host.devices().get(&id("fake-kickr")).is_some(),
        "the failed device is not registered as any other id"
    );
}
