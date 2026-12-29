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
use sb_domain::{DeviceId, DeviceRole, DeviceState, Metric, Millis, SourcePriority};
use sb_ports::{
    Capabilities, ClockPort, PortError, RememberedConnect, RememberedDevice, RememberedDevicesPort,
    SettingsPort, TrainerPort,
};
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

/// DEV-11, DEV-04 (#554): a trainer remembered with the `control` role
/// reconnects as the control holder — the promoted role survives the start
/// reconnect, the port's control link is requested again and the remembered
/// row keeps `control` (the reconnect never demotes it).
#[test]
fn dev_11_a_remembered_control_trainer_reconnects_as_control() {
    let mut trainer = FakeTrainer::new(controllable()).with_sensor(
        "fake-kickr-2",
        "Second Kickr",
        controllable(),
    );
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    let stored = RememberedDevice::new(
        DeviceId::new("fake-kickr-2"),
        "Second Kickr",
        DeviceRole::Control,
    );
    let entry = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reconnect_remembered(ports, &stored)
    })
    .expect("the remembered trainer answers");
    assert_eq!(
        entry.role,
        DeviceRole::Control,
        "the remembered control role comes back"
    );
    assert_eq!(
        host.devices()
            .control_entry()
            .map(|entry| entry.id.as_str()),
        Some("fake-kickr-2"),
        "the promoted trainer is the one control holder"
    );
    assert_eq!(
        trainer.control_requests, 1,
        "the control trainer re-requests FTMS control"
    );
    assert!(host.trainer_control(), "the promoted trainer is writable");
    let remembered = log.load_remembered_devices().expect("remembered loads");
    assert_eq!(
        remembered
            .iter()
            .find(|row| row.id.as_str() == "fake-kickr-2")
            .expect("the trainer is remembered")
            .role,
        DeviceRole::Control,
        "the remembered row keeps the control role"
    );
}

/// DEV-11 + DEV-07: a remembered device that does not answer stays listed and
/// named in the registry in the retried state (`reconnecting`, DEV-07 keeps
/// retrying it until it answers or is forgotten — never a terminal `lost`),
/// resolves no metric, and the other remembered devices still reconnect.
#[test]
fn a_missing_remembered_device_stays_listed_as_reconnecting_and_named() {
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
    assert_eq!(
        entry.state,
        DeviceState::Reconnecting,
        "the failed start connect is retried (DEV-07), not left lost"
    );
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
        connection_limit: None,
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

/// DEV-11 + DEV-07 (device report F1): a remembered device that does not
/// answer at start is retried on the DEV-07 backoff ladder — 1, 2, 4, 8 s and
/// then the 15 s cap — until it answers; the successful connect clears the
/// ladder so no further attempt is due.
#[test]
fn a_missing_remembered_device_is_retried_with_backoff_until_it_answers() {
    let mut trainer = FakeTrainer::new(controllable())
        .with_sensor(
            "fake-hr",
            "Garmin HR",
            Capabilities {
                heart_rate: true,
                ..Capabilities::default()
            },
        )
        .with_missing("fake-hr");
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    let device =
        RememberedDevice::new(DeviceId::new("fake-hr"), "Garmin HR", DeviceRole::HeartRate);

    let attempt = |host: &mut SessionHost, trainer: &mut FakeTrainer, log: &mut InMemoryLog| {
        let mut ports = SessionPorts::new(trainer, log, &clock);
        host.reconnect_remembered(&mut ports, &device)
    };
    let due_now = |host: &mut SessionHost| {
        host.due_remembered_retries(Millis::from_millis(clock.monotonic_millis() as i64))
    };

    let error = attempt(&mut host, &mut trainer, &mut log)
        .expect_err("the missing strap does not answer at start");
    assert!(
        matches!(error, sb_app::AppError::Port(PortError::NotFound(_))),
        "got {error:?}"
    );
    assert_eq!(
        host.devices().get(&device.id).expect("listed").state,
        DeviceState::Reconnecting,
        "the failed start connect keeps the retried state (DEV-11)"
    );

    // Attempt 1 is due 1 s after the failed start connect.
    clock.advance_ms(999);
    assert!(due_now(&mut host).is_empty(), "not due before 1 s");
    clock.advance_ms(1);
    assert_eq!(
        due_now(&mut host),
        vec![device.clone()],
        "the first retry is due 1 s later (DEV-07)"
    );
    let _ = attempt(&mut host, &mut trainer, &mut log);

    // 2 s step: due at 3 000.
    clock.advance_ms(1_999);
    assert!(due_now(&mut host).is_empty(), "not due before 2 s");
    clock.advance_ms(1);
    assert_eq!(
        due_now(&mut host).len(),
        1,
        "the second retry is due 2 s later"
    );
    let _ = attempt(&mut host, &mut trainer, &mut log);

    // 4 s step: due at 7 000.
    clock.advance_ms(3_999);
    assert!(due_now(&mut host).is_empty(), "not due before 4 s");
    clock.advance_ms(1);
    assert_eq!(
        due_now(&mut host).len(),
        1,
        "the third retry is due 4 s later"
    );
    let _ = attempt(&mut host, &mut trainer, &mut log);

    // 8 s step: due at 15 000.
    clock.advance_ms(7_999);
    assert!(due_now(&mut host).is_empty(), "not due before 8 s");
    clock.advance_ms(1);
    assert_eq!(
        due_now(&mut host).len(),
        1,
        "the fourth retry is due 8 s later"
    );
    let _ = attempt(&mut host, &mut trainer, &mut log);

    // 15 s cap: due at 30 000 and again 15 s later.
    clock.advance_ms(14_999);
    assert!(due_now(&mut host).is_empty(), "not due before 15 s");
    clock.advance_ms(1);
    assert_eq!(
        due_now(&mut host).len(),
        1,
        "the fifth retry is due at the 15 s cap"
    );
    let _ = attempt(&mut host, &mut trainer, &mut log);
    clock.advance_ms(14_999);
    assert!(due_now(&mut host).is_empty(), "the cap stays at 15 s");
    clock.advance_ms(1);
    assert_eq!(
        due_now(&mut host).len(),
        1,
        "the sixth retry is due 15 s later"
    );

    // The strap wakes: the retry answers, the device is ready and the ladder
    // is cleared — no further attempt is due.
    trainer.missing.clear();
    let entry = attempt(&mut host, &mut trainer, &mut log).expect("the strap answers");
    assert_eq!(entry.state, DeviceState::Ready);
    assert_eq!(entry.role, DeviceRole::HeartRate);
    clock.advance_ms(120_000);
    assert!(
        due_now(&mut host).is_empty(),
        "a successful connect clears the at-rest retry"
    );
    assert!(!host.remembered_work_pending());
}

/// DEV-11 + DEV-07 (device report F1): the split start-reconnect path of the
/// shell — begin, failed connect answer, retried attempt, answer — reaches
/// `ready` after the retries and clears the pending work.
#[test]
fn a_start_reconnect_reaches_ready_after_retries() {
    let mut trainer = FakeTrainer::new(controllable()).with_sensor(
        "fake-hr",
        "Garmin HR",
        Capabilities {
            heart_rate: true,
            ..Capabilities::default()
        },
    );
    trainer.missing.push(DeviceId::new("fake-hr"));
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    let device =
        RememberedDevice::new(DeviceId::new("fake-hr"), "Garmin HR", DeviceRole::HeartRate);
    let at = clock.epoch_millis() as i64;

    host.begin_reconnect_remembered(&device, at);
    assert!(
        host.remembered_work_pending(),
        "the start reconnect is pending while the device is connecting"
    );
    let error = {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.complete_reconnect_remembered(
            &device,
            Err(PortError::NotFound(device.id.to_string())),
            None,
            at,
            &mut ports,
        )
        .expect_err("the first start attempt fails")
    };
    assert!(matches!(
        error,
        sb_app::AppError::Port(PortError::NotFound(_))
    ));
    assert_eq!(
        host.devices().get(&device.id).expect("listed").state,
        DeviceState::Reconnecting
    );

    // First retry 1 s later still misses; the second one 2 s later answers.
    clock.advance_ms(1_000);
    let due = host.due_remembered_retries(Millis::from_millis(1_000));
    assert_eq!(due, vec![device.clone()]);
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.complete_reconnect_remembered(
            &device,
            Err(PortError::NotFound(device.id.to_string())),
            None,
            at,
            &mut ports,
        )
        .expect_err("the first retry still misses");
    }
    clock.advance_ms(2_000);
    let due = host.due_remembered_retries(Millis::from_millis(3_000));
    assert_eq!(due, vec![device.clone()]);
    trainer.missing.clear();
    let capabilities = trainer.connect(&device.id).expect("the strap answers");
    let entry = {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.complete_reconnect_remembered(
            &device,
            Ok(RememberedConnect {
                id: device.id.clone(),
                capabilities,
            }),
            None,
            at,
            &mut ports,
        )
        .expect("the retry reaches ready")
    };
    assert_eq!(entry.state, DeviceState::Ready);
    assert_eq!(entry.role, DeviceRole::HeartRate);
    assert!(
        host.due_remembered_retries(Millis::from_millis(500_000))
            .is_empty(),
        "no further retry is due after the device answered"
    );
    assert!(!host.remembered_work_pending());
}

/// DEV-11, DEV-13 (device report F5): a remembered device that answers under a
/// changed platform address (a random/rotating BLE address) reconnects without
/// being forgotten first — the registry entry keeps its name and role under
/// the new id, the stored remembered row takes the new id (one row, no stale
/// one) and the stored source priority still names the device. The next start
/// therefore asks for the new address.
#[test]
fn a_remembered_device_that_answers_under_a_new_address_reconnects_and_updates_its_id() {
    let old = DeviceId::new("aa:bb:cc:dd:ee:01");
    let new = DeviceId::new("aa:bb:cc:dd:ee:02");
    let mut trainer = FakeTrainer::new(controllable())
        .with_sensor(
            new.as_str(),
            "Garmin HR",
            Capabilities {
                heart_rate: true,
                ..Capabilities::default()
            },
        )
        .with_address_change(old.as_str(), new.as_str());
    let mut log = InMemoryLog::default();
    {
        let mut memory = DeviceMemory::new(&mut log);
        memory
            .remember_device(&RememberedDevice::new(
                old.clone(),
                "Garmin HR",
                DeviceRole::HeartRate,
            ))
            .expect("the strap was remembered under the old address");
    }
    log.save_metric_priority(Metric::HeartRate, std::slice::from_ref(&old))
        .expect("the operator had the strap first");
    let clock = ManualClock::new(EPOCH_MS);
    let mut priority = SourcePriority::new();
    priority
        .set_order(Metric::HeartRate, vec![old.clone()])
        .unwrap();
    let mut host = host().with_source_priority(priority);

    let device = RememberedDevice::new(old.clone(), "Garmin HR", DeviceRole::HeartRate);
    let entry = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reconnect_remembered(ports, &device)
    })
    .expect("the remembered strap answers under its new address");

    assert_eq!(
        entry.id, new,
        "the entry takes the address the device answered under"
    );
    assert_eq!(entry.name, "Garmin HR", "the remembered name is kept");
    assert_eq!(entry.state, DeviceState::Ready);
    assert_eq!(entry.role, DeviceRole::HeartRate);
    assert!(
        host.devices().get(&old).is_none(),
        "the stale address is no longer listed"
    );
    assert_eq!(host.resolved_source(Metric::HeartRate), Some(new.clone()));
    assert_eq!(
        trainer.connect_calls,
        vec![new.clone()],
        "the port connected the address the device answers under"
    );

    let rows = log.load_remembered_devices().expect("the rows load");
    assert_eq!(
        rows.len(),
        1,
        "one remembered row, not a stale and a new one"
    );
    assert_eq!(rows[0].id, new);
    assert_eq!(rows[0].name, "Garmin HR");
    assert_eq!(rows[0].role, DeviceRole::HeartRate);
    assert_eq!(
        host.source_priority().order(Metric::HeartRate),
        std::slice::from_ref(&new),
        "the operator's source order follows the device"
    );
    assert_eq!(
        log.load_source_priority()
            .expect("the priority loads")
            .order(Metric::HeartRate),
        std::slice::from_ref(&new),
        "the stored priority follows the device"
    );
    assert!(
        !host.remembered_work_pending(),
        "the answered device has no pending retry left"
    );
}

/// DEV-11, DEV-07 (device report F5): a remembered sensor that drops while no
/// ride runs does not read `ready` until the next read — the at-rest
/// reconciliation moves it to `lost`, arms the DEV-07 retry ladder, and the due
/// attempt reconnects it and brings it back `ready`.
#[test]
fn a_remembered_sensor_drop_at_rest_moves_to_lost_and_is_retried() {
    let hr = DeviceId::new("fake-hr");
    let mut trainer = FakeTrainer::new(controllable()).with_sensor(
        hr.as_str(),
        "Garmin HR",
        Capabilities {
            heart_rate: true,
            ..Capabilities::default()
        },
    );
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    let device = RememberedDevice::new(hr.clone(), "Garmin HR", DeviceRole::HeartRate);
    let entry = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reconnect_remembered(ports, &device)
    })
    .expect("the strap reconnects at start");
    assert_eq!(entry.state, DeviceState::Ready);
    assert!(trainer.linked.contains(&hr));

    // The strap is taken off at rest: the port's live links drop it.
    trainer.linked.retain(|linked| linked != &hr);
    let now = Millis::from_millis(clock.monotonic_millis() as i64);
    let at = clock.epoch_millis() as i64;
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reconcile_at_rest(ports, now, at)
    });

    let entry = host.devices().get(&hr).expect("still listed").clone();
    assert_ne!(
        entry.state,
        DeviceState::Ready,
        "a dropped strap is not ready until the next read"
    );
    assert_eq!(
        entry.state,
        DeviceState::Reconnecting,
        "the dropped strap is armed on the DEV-07 retry ladder"
    );
    let moved: Vec<DeviceState> = host
        .devices()
        .transitions()
        .iter()
        .filter(|transition| transition.device == hr)
        .map(|transition| transition.to)
        .collect();
    assert!(
        moved.contains(&DeviceState::Lost),
        "the drop edge is recorded as lost: {moved:?}"
    );
    assert_eq!(host.resolved_source(Metric::HeartRate), None);
    assert!(
        host.remembered_work_pending(),
        "the dropped sensor is retried, not abandoned"
    );

    // The first retry is due 1 s later; it reconnects the strap.
    let due_at = |host: &mut SessionHost, at_ms: i64| {
        host.due_remembered_retries(Millis::from_millis(at_ms))
    };
    let base = clock.monotonic_millis() as i64;
    assert!(
        due_at(&mut host, base + 999).is_empty(),
        "not due before 1 s"
    );
    let due = due_at(&mut host, base + 1_000);
    assert_eq!(due, vec![device.clone()], "the retry is due 1 s later");
    let entry = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reconnect_remembered(ports, &due[0])
    })
    .expect("the retry reconnects the strap");
    assert_eq!(entry.state, DeviceState::Ready);
    assert_eq!(host.resolved_source(Metric::HeartRate), Some(hr.clone()));
    assert!(trainer.linked.contains(&hr));
    assert!(!host.remembered_work_pending());
}

/// DEV-11: forgetting a remembered device clears its at-rest retry — no
/// attempt is due after the forget.
#[test]
fn forgetting_a_device_clears_its_remembered_retry() {
    let mut trainer = FakeTrainer::new(controllable()).with_missing("fake-hr");
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    let device =
        RememberedDevice::new(DeviceId::new("fake-hr"), "Garmin HR", DeviceRole::HeartRate);
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let _ = host.reconnect_remembered(&mut ports, &device);
    }
    assert_eq!(
        host.devices().get(&device.id).expect("listed").state,
        DeviceState::Reconnecting
    );

    let _ = host.forget_device(&mut trainer, &mut log, &clock, &device.id);
    assert!(
        !host.remembered_work_pending(),
        "forget clears the pending retry"
    );
    clock.advance_ms(30_000);
    assert!(
        host.due_remembered_retries(Millis::from_millis(30_000))
            .is_empty(),
        "no attempt is due after forgetting the device"
    );
}

/// DEV-11 + BE-49 (device report F1): forgetting a remembered device that is
/// still reconnecting — it holds no link of its own — never asks the port to
/// disconnect, so the live trainer link stays up and ready.
#[test]
fn forgetting_a_reconnecting_device_does_not_disconnect_the_live_trainer() {
    let mut trainer = FakeTrainer::new(controllable())
        .with_sensor(
            "fake-hr",
            "Garmin HR",
            Capabilities {
                heart_rate: true,
                ..Capabilities::default()
            },
        )
        .with_missing("fake-hr");
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    let kickr = DeviceId::new("fake-kickr");
    let hr = RememberedDevice::new(DeviceId::new("fake-hr"), "Garmin HR", DeviceRole::HeartRate);
    host.pair_device(&mut trainer, &mut log, &clock, &kickr)
        .expect("the trainer pairs");
    assert_eq!(trainer.state(), DeviceState::Ready);
    assert!(trainer.linked.contains(&kickr));

    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reconnect_remembered(ports, &hr)
    })
    .expect_err("the missing strap does not answer");
    assert_eq!(
        host.devices().get(&hr.id).expect("listed").state,
        DeviceState::Reconnecting
    );

    host.forget_device(&mut trainer, &mut log, &clock, &hr.id)
        .expect("the reconnecting strap is forgotten");
    assert_eq!(
        trainer.state(),
        DeviceState::Ready,
        "the live trainer link was not dropped by the forget"
    );
    assert!(trainer.linked.contains(&kickr));
    assert_eq!(
        host.devices().get(&kickr).expect("trainer listed").state,
        DeviceState::Ready
    );
}
