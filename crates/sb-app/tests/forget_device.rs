//! BE-49 — the forget-a-paired-device use case over the port doubles: a
//! forgotten device leaves the registry, every metric's source priority and
//! the remembered store; a connected device is disconnected through the port
//! first and a running ride keeps its id and keeps recording; an unknown id
//! changes nothing.

use sb_app::{
    AppError, NO_DEVICE_REASON, SessionHost, SessionPorts, SessionSettings, SessionState, Settings,
    WorkoutLibrary,
};
use sb_domain::{DeviceId, DeviceRole, DeviceState, Metric, Millis, SourceId, SourcePriority};
use sb_ports::{
    Capabilities, RememberedDevice, RememberedDevicesPort, SampleTick, SettingsPort, TrainerPort,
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

fn id(name: &str) -> DeviceId {
    DeviceId::new(name)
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

/// A host carrying `priority`, with the same priority already stored in
/// `log` through `SettingsPort` — the state after an earlier set priority.
fn host_with_priority(log: &mut InMemoryLog, priority: &SourcePriority) -> SessionHost {
    for metric in Metric::ALL {
        let order = priority.order(metric).to_vec();
        Settings::new(&mut *log)
            .set_metric_priority(metric, &order)
            .expect("the priority stores");
    }
    SessionHost::new(
        WorkoutLibrary::starter(),
        SessionSettings::default().with_source_priority(priority.clone()),
    )
    .with_no_device()
}

fn four_metric_priority(meter: &DeviceId, other: &DeviceId) -> SourcePriority {
    let mut priority = SourcePriority::new();
    priority
        .set_order(Metric::Power, vec![meter.clone(), other.clone()])
        .unwrap();
    priority
        .set_order(Metric::Cadence, vec![other.clone(), meter.clone()])
        .unwrap();
    priority
        .set_order(Metric::HeartRate, vec![meter.clone()])
        .unwrap();
    priority
        .set_order(Metric::Speed, vec![meter.clone(), other.clone()])
        .unwrap();
    priority
}

/// DEV-11, DEV-04 — forgetting one device is per device: the strap's link is
/// dropped through the port while the trainer keeps its link, its `Control`
/// role, its state and its priority entries; the forgotten device leaves the
/// registry, every metric's source priority and the remembered store.
#[test]
fn forgetting_the_strap_keeps_the_trainer_ready_and_linked() {
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake HR", heart_rate_strap());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let priority = four_metric_priority(&id("fake-hr"), &id("fake-kickr"));
    let mut host = host_with_priority(&mut log, &priority);

    host.pair_device(&mut trainer, &mut log, &clock, &id("fake-kickr"))
        .expect("the trainer pairs");
    host.pair_device(&mut trainer, &mut log, &clock, &id("fake-hr"))
        .expect("the sensor pairs");
    assert_eq!(host.devices().len(), 2);
    assert_eq!(
        log.load_remembered_devices()
            .expect("remembered loads")
            .len(),
        2
    );
    assert_eq!(trainer.state(), DeviceState::Ready);

    let removed = host
        .forget_device(&mut trainer, &mut log, &clock, &id("fake-hr"))
        .expect("the sensor is forgotten")
        .expect("the registered entry is returned");
    assert_eq!(removed.id, id("fake-hr"));
    assert_eq!(removed.role, DeviceRole::HeartRate);
    assert_eq!(
        removed.state,
        DeviceState::Closed,
        "taken out through closed"
    );

    // Only the strap's link was dropped: the trainer keeps its link and the
    // port stays ready (DEV-11, DEV-04).
    assert_eq!(
        trainer.state(),
        DeviceState::Ready,
        "forgetting the strap leaves the trainer link up"
    );
    assert_eq!(
        trainer.linked_devices(),
        vec![id("fake-kickr")],
        "the trainer is still linked after the strap was forgotten"
    );
    assert_eq!(
        host.devices()
            .get(&id("fake-kickr"))
            .map(|entry| entry.state),
        Some(DeviceState::Ready),
        "the trainer entry stays ready"
    );
    assert!(
        host.trainer_control(),
        "the trainer keeps the control role and still accepts setpoints"
    );
    // The registry no longer lists it, the other device stays.
    assert_eq!(host.devices().len(), 1);
    assert!(host.devices().get(&id("fake-hr")).is_none());
    assert!(host.devices().get(&id("fake-kickr")).is_some());
    assert!(host.devices().transitions().iter().any(|transition| {
        transition.device == id("fake-hr") && transition.to == DeviceState::Closed
    }));
    // The id is stripped from every metric list; the others keep their order.
    let stored = log.load_source_priority().expect("priority reads");
    for source in [&stored, host.source_priority()] {
        assert_eq!(source.order(Metric::Power), &[id("fake-kickr")]);
        assert_eq!(source.order(Metric::Cadence), &[id("fake-kickr")]);
        assert!(source.order(Metric::HeartRate).is_empty());
        assert_eq!(source.order(Metric::Speed), &[id("fake-kickr")]);
    }
    // The remembered row is gone, the other one stays.
    let remembered = log.load_remembered_devices().expect("remembered loads");
    assert_eq!(remembered.len(), 1);
    assert_eq!(remembered[0].id, id("fake-kickr"));

    // A second forget of the gone id is an unknown device: the store is a
    // no-op and nothing changes.
    let again = host
        .forget_device(&mut trainer, &mut log, &clock, &id("fake-hr"))
        .expect_err("a forgotten id is unknown now");
    assert!(matches!(again, AppError::UnknownDevice(ref missing) if *missing == id("fake-hr")));
    assert!(!again.is_retryable());
    assert_eq!(
        log.load_remembered_devices()
            .expect("remembered loads")
            .len(),
        1
    );
}

#[test]
fn forgetting_an_unknown_id_changes_nothing_and_is_not_retryable() {
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let priority = four_metric_priority(&id("fake-kickr"), &id("fake-hr"));
    let mut host = host_with_priority(&mut log, &priority);
    host.pair_device(&mut trainer, &mut log, &clock, &id("fake-kickr"))
        .expect("the trainer pairs");
    let remembered_before = log.load_remembered_devices().expect("remembered loads");
    let priority_before = log.load_source_priority().expect("priority reads");

    let error = host
        .forget_device(&mut trainer, &mut log, &clock, &id("ghost"))
        .expect_err("an unknown id is refused");
    assert!(matches!(error, AppError::UnknownDevice(ref missing) if *missing == id("ghost")));
    assert!(!error.is_retryable(), "an unknown id is not retryable");

    assert_eq!(host.devices().len(), 1, "the registry is untouched");
    assert_eq!(
        log.load_remembered_devices().expect("remembered loads"),
        remembered_before,
        "the remembered store is a no-op"
    );
    assert_eq!(
        log.load_source_priority().expect("priority reads"),
        priority_before,
        "no priority list changed"
    );
    assert_eq!(
        trainer.state(),
        DeviceState::Ready,
        "nothing was disconnected"
    );
}

#[test]
fn forgetting_a_remembered_only_device_needs_no_port_and_no_priority_write() {
    let mut trainer = FakeTrainer::new(controllable());
    trainer
        .connect(&id("fake-kickr"))
        .expect("the trainer links");
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    log.remember_device(&RememberedDevice::new(
        id("ble:strap"),
        "Garmin HR",
        DeviceRole::HeartRate,
    ))
    .expect("remember the strap");
    // The strap is listed for heart rate only; power names another device.
    Settings::new(&mut log)
        .set_metric_priority(Metric::HeartRate, &[id("ble:strap")])
        .expect("store the priority");
    Settings::new(&mut log)
        .set_metric_priority(Metric::Power, &[id("fake-kickr")])
        .expect("store the priority");

    let removed = host
        .forget_device(&mut trainer, &mut log, &clock, &id("ble:strap"))
        .expect("the remembered-only device is forgotten");
    assert!(removed.is_none(), "there was no registry entry to return");
    assert_eq!(
        trainer.state(),
        DeviceState::Ready,
        "a remembered-only device has no link to drop"
    );
    assert!(host.devices().is_empty());
    assert!(
        log.load_remembered_devices()
            .expect("remembered loads")
            .is_empty()
    );
    let stored = log.load_source_priority().expect("priority reads");
    assert!(stored.order(Metric::HeartRate).is_empty());
    assert_eq!(stored.order(Metric::Power), &[id("fake-kickr")]);
    assert_eq!(
        host.source_priority().order(Metric::Power),
        &[id("fake-kickr")]
    );
}

#[test]
fn forgetting_the_connected_trainer_mid_ride_keeps_the_ride_id_and_keeps_recording() {
    let mut trainer = FakeTrainer::new(controllable()).with_samples(3);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());

    host.pair_device(&mut trainer, &mut log, &clock, &id("fake-kickr"))
        .expect("the trainer pairs");
    host.choose("starter-vo2max-30-15")
        .expect("choose the starter");
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports))
        .expect("GO starts the ride");
    assert_eq!(running.state, SessionState::Running);
    let ride_id = host
        .snapshot(&mut SessionPorts::new(&mut trainer, &mut log, &clock))
        .ride_id
        .expect("a ride id");
    assert_eq!(
        host.forget_device(&mut trainer, &mut log, &clock, &id("fake-kickr"))
            .expect("the trainer is forgotten")
            .map(|entry| entry.state),
        Some(DeviceState::Closed)
    );
    assert_eq!(trainer.state(), DeviceState::Closed, "disconnected first");
    assert!(host.devices().is_empty());
    assert!(
        !host.trainer_control(),
        "no trainer: control writes are refused"
    );
    assert_eq!(host.read_only_reason(), Some(NO_DEVICE_REASON));

    let after = host.snapshot(&mut SessionPorts::new(&mut trainer, &mut log, &clock));
    assert_eq!(after.state, SessionState::Running, "the ride is not ended");
    assert_eq!(after.ride_id, Some(ride_id.clone()));
    assert_eq!(
        after.devices.len(),
        0,
        "the devices read lists only the trainer"
    );
    assert_eq!(
        host.pump(&mut SessionPorts::new(&mut trainer, &mut log, &clock), 1)
            .expect("the ride keeps recording"),
        1
    );
    // The disconnect is in the ride's connection log.
    assert!(log.connection_entries.iter().any(|(ride, entry)| {
        *ride == ride_id
            && matches!(
                entry.event,
                sb_domain::ConnectionLogEvent::DeviceState {
                    ref device,
                    to: DeviceState::Closed,
                    ..
                } if *device == id("fake-kickr")
            )
    }));
    finish(&mut host, &mut trainer, &mut log, &clock);
}

/// DEV-11, DEV-04 — forgetting the trainer drops its link only: the strap
/// keeps its link and its readings (the port stays ready, the ride continues
/// record-only), while the trainer loses the control role and leaves the
/// registry, every metric priority and the remembered store.
#[test]
fn forgetting_the_trainer_leaves_the_strap_ready() {
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake HR", heart_rate_strap());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let priority = four_metric_priority(&id("fake-kickr"), &id("fake-hr"));
    let mut host = host_with_priority(&mut log, &priority);
    host.pair_device(&mut trainer, &mut log, &clock, &id("fake-kickr"))
        .expect("the trainer pairs");
    host.pair_device(&mut trainer, &mut log, &clock, &id("fake-hr"))
        .expect("the strap pairs");
    assert_eq!(trainer.linked_devices().len(), 2, "both links are held");

    let removed = host
        .forget_device(&mut trainer, &mut log, &clock, &id("fake-kickr"))
        .expect("the trainer is forgotten")
        .expect("the registered entry is returned");
    assert_eq!(removed.id, id("fake-kickr"));
    assert_eq!(removed.role, DeviceRole::Control);
    assert_eq!(
        removed.state,
        DeviceState::Closed,
        "taken out through closed"
    );

    // Only the trainer's link is gone; the strap keeps its link.
    assert_eq!(
        trainer.linked_devices(),
        vec![id("fake-hr")],
        "the strap stays linked after the trainer was forgotten"
    );
    assert_eq!(
        trainer.state(),
        DeviceState::Ready,
        "the port stays ready with the strap linked"
    );
    assert_eq!(
        host.devices().get(&id("fake-hr")).map(|entry| entry.state),
        Some(DeviceState::Ready),
        "the strap entry stays ready"
    );
    assert!(host.devices().get(&id("fake-kickr")).is_none());
    assert!(
        host.devices().control_entry().is_none(),
        "no device holds the control role after the trainer was forgotten"
    );
    assert!(
        !host.trainer_control(),
        "no trainer: control writes are refused"
    );
    assert_eq!(host.read_only_reason(), Some(NO_DEVICE_REASON));

    // A reading of the surviving strap still arrives (record-only ride).
    trainer.samples.push_back(SampleTick {
        source: SourceId::new(id("fake-hr"), Metric::HeartRate),
        at: Millis::ZERO,
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: Some(152),
        speed_kmh: None,
    });
    let recorded = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.poll_readings(ports)
    })
    .expect("the strap reading is taken");
    assert_eq!(recorded, 1, "the surviving strap keeps delivering readings");

    // The trainer left every metric list; the strap keeps its place.
    let stored = log.load_source_priority().expect("priority reads");
    for source in [&stored, host.source_priority()] {
        assert_eq!(source.order(Metric::Power), &[id("fake-hr")]);
        assert_eq!(source.order(Metric::Cadence), &[id("fake-hr")]);
        assert!(source.order(Metric::HeartRate).is_empty());
        assert_eq!(source.order(Metric::Speed), &[id("fake-hr")]);
    }
    // The remembered row of the trainer is gone, the strap stays.
    let remembered = log.load_remembered_devices().expect("remembered loads");
    assert_eq!(remembered.len(), 1);
    assert_eq!(remembered[0].id, id("fake-hr"));
}

/// Finish the ride on the same ports so the test leaves no open ride behind.
fn finish(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) {
    with_ports(trainer, log, clock, |ports| {
        host.finish(ports).expect("the ride finishes");
    });
}
