//! BE-15 — DEV-05 device registry: one per-device state machine exposed.
//!
//! The registry is the one place device states live in the use-case layer:
//! every move goes through the domain's DEV-05 machine, a device can be added
//! mid-ride without ending the ride, and a ride starts with no device at all
//! and still records.

use std::time::Duration;

use sb_app::{
    DeviceRegistry, NO_DEVICE_REASON, SessionHost, SessionPorts, SessionSettings, SessionState,
    WorkoutLibrary,
};
use sb_domain::{DeviceId, DeviceRole, DeviceState, Metric, Millis, SetpointState, SourceId, Watt};
use sb_ports::{Capabilities, SampleTick};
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

fn trainer_tick(at_ms: i64) -> SampleTick {
    SampleTick {
        source: SourceId::new(DeviceId::new("fake-kickr"), Metric::Power),
        at: Millis::from_millis(at_ms),
        power: Some(Watt::new(200).unwrap()),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn strap_tick(at_ms: i64, bpm: u8) -> SampleTick {
    SampleTick {
        source: SourceId::new(DeviceId::new("fake-hr"), Metric::HeartRate),
        at: Millis::from_millis(at_ms),
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: Some(bpm),
        speed_kmh: None,
    }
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

fn host() -> SessionHost {
    SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default())
}

/// DEV-05: a device moves idle -> scanning -> connecting -> ready through the
/// registry, and every accepted move is recorded for the connection log
/// (BE-20) with its timestamp.
#[test]
fn pairing_exposes_scanning_connecting_and_ready_through_the_registry() {
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    let paired = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
    })
    .expect("the fake trainer pairs");
    assert_eq!(paired.device.as_str(), "fake-kickr");
    assert!(paired.control);
    assert!(
        host.trainer_control(),
        "a controllable trainer accepts writes"
    );

    let registry = host.devices();
    assert_eq!(registry.len(), 1);
    let entry = registry
        .get(&DeviceId::new("fake-kickr"))
        .expect("the paired trainer is one entry");
    assert_eq!(entry.name, "Fake Kickr");
    assert_eq!(entry.state, DeviceState::Ready);
    assert_eq!(entry.role, DeviceRole::Control);
    assert_eq!(entry.metrics(), vec![Metric::Power, Metric::Cadence]);
    assert!(entry.ready());

    // The transitions the pairing went through, in order, stamped with the
    // clock's epoch time.
    let chain: Vec<(DeviceState, DeviceState)> = registry
        .transitions()
        .iter()
        .map(|transition| (transition.from, transition.to))
        .collect();
    assert_eq!(
        chain,
        vec![
            (DeviceState::Idle, DeviceState::Scanning),
            (DeviceState::Scanning, DeviceState::Connecting),
            (DeviceState::Connecting, DeviceState::Ready),
        ]
    );
    assert!(
        registry
            .transitions()
            .iter()
            .all(|transition| transition.at_epoch_ms == EPOCH_MS as i64),
        "every move is stamped from the clock port"
    );

    // The snapshot carries the same entry: the DTO reads the registry.
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(snapshot.devices.len(), 1);
    assert_eq!(snapshot.devices[0].state, DeviceState::Ready);
    assert_eq!(snapshot.devices[0].role, DeviceRole::Control);
}

/// DEV-05, DEV-02: a sensor added mid-ride enters the registry and its
/// samples flow, while the ride keeps its id, its clock and the record.
#[test]
fn a_sensor_added_mid_ride_leaves_the_ride_open_and_its_samples_flowing() {
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake Strap", heart_rate_strap());
    trainer.samples.push_back(trainer_tick(0));
    trainer.samples.push_back(strap_tick(1_000, 142));
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
            .expect("the trainer pairs");
        host.choose("starter-vo2max-30-15")
            .expect("the starter is in the library");
        let running = host.go(ports).expect("GO starts the ride");
        assert_eq!(running.state, SessionState::Running);
        let ride_id = running.ride_id.clone().expect("a ride id");

        // The trainer's first sample records before the sensor exists.
        assert_eq!(host.pump(ports, 1).expect("one trainer sample"), 1);

        // The sensor connects mid-ride: one more registry entry, the ride
        // still running with the same id.
        let strap = DeviceId::new("fake-hr");
        let entry = host
            .add_device(ports, &strap)
            .expect("the sensor connects beside the trainer");
        assert_eq!(entry.state, DeviceState::Ready);
        assert_eq!(entry.role, DeviceRole::HeartRate);
        assert_eq!(entry.metrics(), vec![Metric::HeartRate]);
        assert_eq!(entry.name, "Fake Strap");

        let after_add = host.snapshot(ports);
        assert_eq!(after_add.state, SessionState::Running);
        assert_eq!(after_add.ride_id.as_ref(), Some(&ride_id));
        assert_eq!(after_add.devices.len(), 2);

        // Its reading arrives as a sample of the ride, under its own source.
        assert_eq!(host.pump(ports, 1).expect("one sensor sample"), 1);
        let after_sensor = host.snapshot(ports);
        assert_eq!(after_sensor.state, SessionState::Running);
        assert_eq!(after_sensor.ride_id.as_ref(), Some(&ride_id));
        assert_eq!(after_sensor.samples, 2);
        assert_eq!(
            after_sensor.devices.len(),
            2,
            "the registry keeps both devices"
        );
        assert_eq!(
            after_sensor.devices[0].id.as_str(),
            "fake-kickr",
            "the trainer still holds the control role"
        );
        assert_eq!(after_sensor.devices[1].state, DeviceState::Ready);

        host.finish(ports).expect("the ride finalises");
    });

    assert_eq!(log.finalised.len(), 1);
    assert_eq!(log.batches.len(), 2, "one durable batch per pump (NFR-02)");
    let batch = &log.samples;
    assert_eq!(batch.len(), 1);
    let samples = &batch[0].1;
    assert_eq!(samples.len(), 2);
    assert_eq!(
        samples[1].source,
        SourceId::new(DeviceId::new("fake-hr"), Metric::HeartRate),
        "the sensor's reading is recorded under its own source"
    );
    assert_eq!(samples[1].heart_rate_bpm, Some(142));
    assert_eq!(
        samples[0].source.device.as_str(),
        "fake-kickr",
        "the trainer's sample stays its own"
    );
}

/// DEV-05: a ride starts with no device at all and still records — no
/// setpoint write reaches the port, the clock runs and the record finalises.
#[test]
fn a_ride_with_no_device_starts_and_records() {
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host().with_no_device();
    assert!(host.devices().is_empty());
    assert!(!host.trainer_control());
    assert_eq!(host.read_only_reason(), Some(NO_DEVICE_REASON));

    host.choose("starter-vo2max-30-15")
        .expect("the starter is in the library");

    with_ports(&mut trainer, &mut log, &clock, |ports| {
        let running = host.go(ports).expect("GO starts a record-only ride");
        assert_eq!(running.state, SessionState::Running);
        assert_eq!(running.written_target_w, None, "no setpoint was written");
        assert_eq!(running.setpoint, SetpointState::Idle);
        assert!(!running.enforcing);
        assert!(running.devices.is_empty(), "the registry stays empty");

        // The fake answers "nothing arrived": the ride records nothing and
        // keeps running — no device is not an error.
        assert_eq!(host.pump(ports, 1).expect("nothing arrives"), 0);
        clock.advance_ms(5_000);
        let snapshot = host.snapshot(ports);
        assert_eq!(snapshot.state, SessionState::Running);
        assert_eq!(snapshot.samples, 0);
        assert_eq!(snapshot.elapsed_ms, 5_000, "the ride clock keeps running");

        host.finish(ports).expect("the ride finalises");
    });

    assert!(trainer.writes.is_empty(), "no write reached the port");
    assert_eq!(log.finalised.len(), 1);
    assert_eq!(log.riders_with_no_samples(), 1);
}

/// The registry itself: an illegal move is refused and changes nothing, and a
/// device the registry never saw cannot be moved.
#[test]
fn the_registry_refuses_what_the_dev_state_machine_forbids() {
    let mut registry = DeviceRegistry::new();
    registry.register(
        DeviceId::new("kickr"),
        "Wahoo Kickr",
        DeviceRole::Control,
        sb_app::DeviceKind::Trainer,
        Some(-58),
    );
    assert_eq!(
        registry.get(&DeviceId::new("kickr")).unwrap().state,
        DeviceState::Idle
    );
    assert!(
        registry
            .transition(&DeviceId::new("kickr"), DeviceState::Ready, 1)
            .is_err()
    );
    assert!(registry.transitions().is_empty());
    registry
        .transition(&DeviceId::new("kickr"), DeviceState::Scanning, 2)
        .unwrap();
    assert!(
        registry
            .transition(&DeviceId::new("kickr"), DeviceState::Ready, 3)
            .is_err()
    );
    assert_eq!(
        registry.get(&DeviceId::new("kickr")).unwrap().state,
        DeviceState::Scanning
    );
    assert_eq!(registry.transitions().len(), 1);
}

trait LogExt {
    fn riders_with_no_samples(&self) -> usize;
}

impl LogExt for InMemoryLog {
    fn riders_with_no_samples(&self) -> usize {
        self.rides
            .iter()
            .filter(|ride| {
                self.samples
                    .iter()
                    .find(|(id, _)| id == *ride)
                    .is_some_and(|(_, samples)| samples.is_empty())
            })
            .count()
    }
}
