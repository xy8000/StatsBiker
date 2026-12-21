//! BE-17 — DEV-11: remembered devices, reconnected before the first tap.
//!
//! What these tests pin:
//! * a remembered device reconnects by its id without a scan (`FakeTrainer::
//!   scans` stays 0) and is `ready` with its role;
//! * the remembered role assignment comes back even when it differs from the
//!   role the connect answer would derive, and a role the device no longer
//!   supports falls back to the derived role;
//! * a remembered device that does not answer stays listed and named as `lost`
//!   and resolves no metric;
//! * the remembered control trainer sets the host's control capabilities (a
//!   read-only trainer stays record-only) and re-requests control.

use sb_app::{
    DeviceEntry, DeviceMemory, SessionHost, SessionPorts, SessionSettings, WorkoutLibrary,
    reconnect_order,
};
use sb_domain::{DeviceId, DeviceRole, DeviceState, Metric};
use sb_ports::{Capabilities, RememberedDevice};
use sb_testkit::{FakeTrainer, InMemoryLog, InMemoryRememberedDevices, ManualClock};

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

fn cadence_speed_sensor() -> Capabilities {
    Capabilities {
        cadence: true,
        speed: true,
        ..Capabilities::default()
    }
}

fn host() -> SessionHost {
    SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default()).with_no_device()
}

fn with_ports<R>(
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    call: impl FnOnce(&mut SessionPorts<'_>) -> R,
) -> R {
    let mut ports = SessionPorts::new(trainer, log, clock);
    call(&mut ports)
}

/// DEV-11: a remembered device reconnects without a scan — the control
/// trainer first, then the sensor with its remembered role restored from the
/// store (here `speed`, not the `cadence` the connect answer would derive).
#[test]
fn a_remembered_device_reconnects_without_a_scan_and_keeps_its_role() {
    let mut trainer = FakeTrainer::new(controllable()).with_sensor(
        "fake-csc",
        "Fake CSC",
        cadence_speed_sensor(),
    );
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    let remembered = vec![
        RememberedDevice::new(
            DeviceId::new("fake-kickr"),
            "Fake Kickr",
            DeviceRole::Control,
        ),
        RememberedDevice::new(DeviceId::new("fake-csc"), "Fake CSC", DeviceRole::Speed),
    ];

    let mut reconnected = Vec::new();
    for device in reconnect_order(remembered) {
        let entry = with_ports(&mut trainer, &mut log, &clock, |ports| {
            host.reconnect_remembered(ports, &device)
        })
        .expect("the remembered device answers");
        reconnected.push(entry);
    }

    assert_eq!(
        trainer.scans, 0,
        "remembered devices reconnect without a scan"
    );
    assert_eq!(
        trainer.control_requests, 1,
        "the control trainer re-requests FTMS control"
    );
    assert!(trainer.writes.is_empty(), "a reconnect writes no setpoint");

    assert_eq!(reconnected.len(), 2);
    assert_eq!(reconnected[0].id, DeviceId::new("fake-kickr"));
    assert_eq!(reconnected[0].state, DeviceState::Ready);
    assert_eq!(reconnected[0].role, DeviceRole::Control);
    assert_eq!(reconnected[1].id, DeviceId::new("fake-csc"));
    assert_eq!(reconnected[1].state, DeviceState::Ready);
    assert_eq!(
        reconnected[1].role,
        DeviceRole::Speed,
        "the remembered role assignment comes back rather than the derived cadence"
    );
    assert!(host.trainer_control(), "the control trainer is writable");
    assert_eq!(
        host.resolved_source(Metric::Speed),
        Some(DeviceId::new("fake-csc"))
    );
    assert_eq!(
        host.resolved_source(Metric::Power),
        Some(DeviceId::new("fake-kickr"))
    );
}

/// DEV-11: a remembered device that does not answer stays listed and named in
/// the registry as `lost` (so the home/pre-ride line can name it), resolves no
/// metric, and the other remembered devices still reconnect.
#[test]
fn a_missing_remembered_device_stays_listed_as_lost_and_named() {
    let mut trainer = FakeTrainer::new(controllable()).with_missing("fake-hr");
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    let ok = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reconnect_remembered(
            ports,
            &RememberedDevice::new(
                DeviceId::new("fake-kickr"),
                "Fake Kickr",
                DeviceRole::Control,
            ),
        )
    })
    .expect("the trainer reconnects");
    assert_eq!(ok.state, DeviceState::Ready);

    let missing =
        RememberedDevice::new(DeviceId::new("fake-hr"), "Garmin HR", DeviceRole::HeartRate);
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reconnect_remembered(ports, &missing)
    })
    .expect_err("the strap is not present");
    assert!(
        matches!(
            err,
            sb_app::AppError::Port(sb_ports::PortError::NotFound(_))
        ),
        "a missing remembered device is a NotFound, got {err:?}"
    );

    let entry = host
        .devices()
        .get(&DeviceId::new("fake-hr"))
        .expect("the missing remembered device is still listed");
    assert_eq!(entry.name, "Garmin HR", "the remembered name is kept");
    assert_eq!(entry.state, DeviceState::Lost);
    assert_eq!(entry.role, DeviceRole::HeartRate);
    assert!(!entry.ready());
    assert_eq!(
        host.resolved_source(Metric::HeartRate),
        None,
        "a lost device resolves no metric (§8.6 one-more-step condition)"
    );
    assert_eq!(trainer.scans, 0, "reconnecting still runs no scan");
}

/// DEV-11: the remembered role is restored when it still fits the device; a
/// role the device no longer reports falls back to the derived measurement
/// role instead of keeping a label it cannot honour.
#[test]
fn a_remembered_role_that_no_longer_fits_falls_back_to_the_derived_role() {
    let meter_caps = Capabilities {
        power: true,
        cadence: true,
        ..Capabilities::default()
    };
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-meter", "Fake Meter", meter_caps);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    // Remembered as a speed source, but the device reports no speed now: the
    // derived measurement role is power (power before cadence).
    let entry = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reconnect_remembered(
            ports,
            &RememberedDevice::new(DeviceId::new("fake-meter"), "Fake Meter", DeviceRole::Speed),
        )
    })
    .expect("the meter reconnects");
    assert_eq!(entry.state, DeviceState::Ready);
    assert_eq!(entry.role, DeviceRole::Power);
    assert!(entry.supplies(Metric::Power));
    assert!(!entry.supplies(Metric::Speed));
}

/// DEV-11: a remembered read-only trainer comes back `ready` but record-only,
/// with the labelled reason — the capabilities survive a restart.
#[test]
fn a_remembered_read_only_trainer_stays_record_only() {
    let mut trainer = FakeTrainer::read_only();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    let entry = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reconnect_remembered(
            ports,
            &RememberedDevice::new(
                DeviceId::new("fake-kickr"),
                "Fake Kickr",
                DeviceRole::Control,
            ),
        )
    })
    .expect("the read-only trainer reconnects");
    assert_eq!(entry.state, DeviceState::Ready);
    assert_eq!(entry.role, DeviceRole::Control);
    assert!(!entry.capabilities.control);
    assert!(
        !host.trainer_control(),
        "a remembered read-only trainer stays record-only"
    );
    assert_eq!(host.read_only_reason(), Some("FTMS Control Point missing"));
    assert_eq!(
        trainer.control_requests, 0,
        "no request control on a read-only trainer"
    );
}

/// BE-17: the use case remembers the last successful role assignment and
/// loads it back; `reconnect_order` puts the control device first.
#[test]
fn the_memory_use_case_remembers_the_role_and_orders_control_first() {
    let mut store = InMemoryRememberedDevices::new();
    let entry = DeviceEntry {
        id: DeviceId::new("fake-csc"),
        name: "Fake CSC".into(),
        role: DeviceRole::Speed,
        state: DeviceState::Ready,
        capabilities: cadence_speed_sensor(),
        kind: sb_app::DeviceKind::SpeedCadence,
        rssi: Some(-66),
        contention: None,
    };
    {
        let mut memory = DeviceMemory::new(&mut store);
        assert!(memory.load().expect("fresh load").is_empty());
        memory.remember(&entry).expect("remember the entry");
    }
    let loaded = {
        let memory = DeviceMemory::new(&mut store);
        memory.load().expect("reload")
    };
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].id, DeviceId::new("fake-csc"));
    assert_eq!(loaded[0].name, "Fake CSC");
    assert_eq!(loaded[0].role, DeviceRole::Speed);

    // An updated role assignment overwrites the remembered role.
    {
        let mut memory = DeviceMemory::new(&mut store);
        memory
            .remember(&DeviceEntry {
                role: DeviceRole::Cadence,
                ..entry
            })
            .expect("remember the new role");
    }
    let loaded = {
        let memory = DeviceMemory::new(&mut store);
        memory.load().expect("reload")
    };
    assert_eq!(loaded[0].role, DeviceRole::Cadence);

    // A sensor remembered before its trainer: reconnect puts control first and
    // keeps the stored order inside the two groups.
    let sensor = RememberedDevice::new(DeviceId::new("fake-hr"), "Fake HR", DeviceRole::HeartRate);
    let meter = RememberedDevice::new(DeviceId::new("fake-meter"), "Fake Meter", DeviceRole::Power);
    let trainer = RememberedDevice::new(
        DeviceId::new("fake-kickr"),
        "Fake Kickr",
        DeviceRole::Control,
    );
    let ordered = reconnect_order(vec![sensor.clone(), meter.clone(), trainer.clone()]);
    assert_eq!(ordered, vec![trainer, sensor, meter]);
}
