//! Issue #238 — the device surface's live readings (E1–E6): the idle read
//! drains the port into the readings cache, the ride pump feeds the same cache,
//! the projection answers one row per device and the five value types, and a
//! silent or absent source reads stale/absent instead of a frozen number.
//!
//! Every test drives the public `SessionHost` API with the `sb-testkit`
//! doubles only (FakeTrainer, InMemoryLog, ManualClock) and builds the
//! `SessionPorts` bundle afresh for each call.

use std::time::Duration;

use sb_app::{
    AppError, DeviceReadings, DeviceRegistry, MAX_READINGS_PER_POLL, STALE_AFTER_MS, SessionHost,
    SessionPorts, SessionSettings, TargetMode, ValueType, WorkoutLibrary,
};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, DeviceState, Metric, Millis, SourceId, SourcePriority, Watt,
};
use sb_ports::{Capabilities, PortError, SampleTick};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("an in-range watt value")
}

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

fn power_meter() -> Capabilities {
    Capabilities {
        power: true,
        ..Capabilities::default()
    }
}

fn heart_rate_strap() -> Capabilities {
    Capabilities {
        heart_rate: true,
        ..Capabilities::default()
    }
}

/// The trainer's combined FTMS tick: labelled `Metric::Power`, carries power
/// **and** cadence (Issue #238 §1.3).
fn trainer_tick(power_w: Option<u16>, cadence_rpm: Option<u8>) -> SampleTick {
    SampleTick {
        source: SourceId::new(DeviceId::new("fake-kickr"), Metric::Power),
        at: Millis::ZERO,
        power: power_w.map(watts),
        cadence_rpm,
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn meter_tick(power_w: u16) -> SampleTick {
    SampleTick {
        source: SourceId::new(DeviceId::new("fake-power"), Metric::Power),
        at: Millis::ZERO,
        power: Some(watts(power_w)),
        cadence_rpm: None,
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn strap_tick(bpm: u8) -> SampleTick {
    SampleTick {
        source: SourceId::new(DeviceId::new("fake-hr"), Metric::HeartRate),
        at: Millis::ZERO,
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

/// A host whose per-metric priority names the meter first for power (the
/// operator's ordering of the description).
fn host_with_meter_priority() -> SessionHost {
    let mut priority = SourcePriority::new();
    priority
        .set_order(
            Metric::Power,
            vec![DeviceId::new("fake-power"), DeviceId::new("fake-kickr")],
        )
        .expect("two distinct ids");
    SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default())
        .with_source_priority(priority)
}

/// A trainer with a power meter and a heart-rate strap beside it (discovery
/// and connect answers scripted).
fn three_devices() -> FakeTrainer {
    FakeTrainer::new(controllable())
        .with_sensor("fake-power", "Fake Power", power_meter())
        .with_sensor("fake-hr", "Fake Strap", heart_rate_strap())
}

/// Pair the trainer and connect the two sensors beside it — the idle state of
/// the device surface.
fn connect_all(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) {
    with_ports(trainer, log, clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
            .expect("the trainer pairs");
        host.add_device(ports, &DeviceId::new("fake-power"))
            .expect("the power meter connects");
        host.add_device(ports, &DeviceId::new("fake-hr"))
            .expect("the strap connects");
    });
}

fn idle_reading(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> usize {
    with_ports(trainer, log, clock, |ports| {
        host.poll_readings(ports).expect("the idle read succeeds")
    })
}

fn value_of(readings: &DeviceReadings, value_type: ValueType) -> &sb_app::ValueReading {
    readings
        .values
        .iter()
        .find(|value| value.value_type == value_type)
        .expect("the five value types are always present")
}

fn row_of<'a>(readings: &'a DeviceReadings, device: &str) -> &'a sb_app::DeviceReadingRow {
    readings
        .devices
        .iter()
        .find(|row| row.device_id.as_str() == device)
        .unwrap_or_else(|| panic!("the device `{device}` has a row"))
}

fn metric_of(
    readings: &DeviceReadings,
    device: &str,
    metric: Metric,
) -> sb_app::DeviceMetricReading {
    row_of(readings, device)
        .readings
        .iter()
        .find(|reading| reading.metric == metric)
        .unwrap_or_else(|| panic!("the device `{device}` carries a `{metric:?}` reading"))
        .clone()
}

// Case 1: idle, three devices. The drain empties the port, every device row
// carries its own values (the trainer's cadence comes out of the
// Power-labelled FTMS tick), the value types resolve through the source
// priority and speed has no source.
#[test]
fn the_idle_read_drains_the_port_and_lists_every_device_with_its_own_values() {
    let mut host = host_with_meter_priority();
    let mut trainer = three_devices();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    connect_all(&mut host, &mut trainer, &mut log, &clock);

    trainer.samples.push_back(trainer_tick(Some(205), Some(88)));
    trainer.samples.push_back(meter_tick(218));
    trainer.samples.push_back(strap_tick(142));
    clock.advance_ms(1_000);

    let observed = idle_reading(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(observed, 3, "the three drained ticks were taken over");
    assert!(trainer.samples.is_empty(), "the drain emptied the port");

    let readings = host.device_readings(&clock);
    // One row per registry entry, in registration order, with the metrics
    // its capabilities name.
    let rows: Vec<(&str, DeviceState, Vec<Metric>)> = readings
        .devices
        .iter()
        .map(|row| {
            (
                row.device_id.as_str(),
                row.state,
                row.readings.iter().map(|reading| reading.metric).collect(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            (
                "fake-kickr",
                DeviceState::Ready,
                vec![Metric::Power, Metric::Cadence]
            ),
            ("fake-power", DeviceState::Ready, vec![Metric::Power]),
            ("fake-hr", DeviceState::Ready, vec![Metric::HeartRate]),
        ]
    );
    // The trainer's cadence sits under the trainer although the tick is
    // labelled `Metric::Power`.
    let trainer_power = metric_of(&readings, "fake-kickr", Metric::Power);
    assert_eq!(trainer_power.value, Some(205));
    assert_eq!(trainer_power.age_ms, Some(0));
    assert!(!trainer_power.stale);
    let trainer_cadence = metric_of(&readings, "fake-kickr", Metric::Cadence);
    assert_eq!(trainer_cadence.value, Some(88));
    assert_eq!(
        metric_of(&readings, "fake-power", Metric::Power).value,
        Some(218)
    );
    assert_eq!(
        metric_of(&readings, "fake-hr", Metric::HeartRate).value,
        Some(142)
    );

    // The value types: power through the priority (the meter), cadence the
    // trainer, heart rate the strap, speed nothing, target no ride.
    let power = value_of(&readings, ValueType::Power);
    assert_eq!(power.value, Some(218));
    assert_eq!(power.device_id, Some(DeviceId::new("fake-power")));
    assert_eq!(power.device_name.as_deref(), Some("Fake Power"));
    assert_eq!(power.age_ms, Some(0));
    assert!(!power.stale);
    let cadence = value_of(&readings, ValueType::Cadence);
    assert_eq!(cadence.value, Some(88));
    assert_eq!(cadence.device_id, Some(DeviceId::new("fake-kickr")));
    assert_eq!(cadence.device_name.as_deref(), Some("Fake Kickr"));
    let heart = value_of(&readings, ValueType::HeartRate);
    assert_eq!(heart.value, Some(142));
    assert_eq!(heart.device_id, Some(DeviceId::new("fake-hr")));
    assert_eq!(heart.device_name.as_deref(), Some("Fake Strap"));
    let speed = value_of(&readings, ValueType::Speed);
    assert_eq!(speed.value, None);
    assert_eq!(speed.device_id, None);
    assert_eq!(speed.device_name, None);
    assert_eq!(speed.age_ms, None);
    assert!(!speed.stale);
    let target = value_of(&readings, ValueType::Target);
    assert_eq!(target.value, None);
    assert_eq!(target.mode, None);
    assert_eq!(readings.erg_regulates_on, Some(DeviceId::new("fake-kickr")));
}

// Case 2: two power sources at once (DEV-04), the control trainer and the
// meter. The meter is the resolved power source; both numbers stand in the
// device rows; the ERG key stays the trainer.
#[test]
fn two_power_sources_stand_beside_each_other_and_the_meter_resolves_power() {
    let mut host = host_with_meter_priority();
    let mut trainer = three_devices();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    connect_all(&mut host, &mut trainer, &mut log, &clock);

    trainer.samples.push_back(trainer_tick(Some(205), Some(88)));
    trainer.samples.push_back(meter_tick(218));
    idle_reading(&mut host, &mut trainer, &mut log, &clock);

    let readings = host.device_readings(&clock);
    assert_eq!(
        metric_of(&readings, "fake-kickr", Metric::Power).value,
        Some(205)
    );
    assert_eq!(
        metric_of(&readings, "fake-power", Metric::Power).value,
        Some(218)
    );
    let power = value_of(&readings, ValueType::Power);
    assert_eq!(power.value, Some(218), "the priority resolves the meter");
    assert_eq!(power.device_name.as_deref(), Some("Fake Power"));
    assert_eq!(
        readings.erg_regulates_on,
        Some(DeviceId::new("fake-kickr")),
        "the ERG loop still regulates on the control trainer (DEV-04)"
    );
    // Cadence still resolves to the trainer — the trainer's own cadence.
    assert_eq!(value_of(&readings, ValueType::Cadence).value, Some(88));
    assert_eq!(
        value_of(&readings, ValueType::Cadence).device_id,
        Some(DeviceId::new("fake-kickr"))
    );
}

// Case 3: stale. Two seconds after the sample the value is still carried, the
// age is exact and `stale` turns true at the threshold — measured against the
// monotonic clock, without a poll in between.
#[test]
fn a_value_goes_stale_after_two_seconds_without_a_poll_and_keeps_its_number() {
    let mut host = host_with_meter_priority();
    let mut trainer = three_devices();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    connect_all(&mut host, &mut trainer, &mut log, &clock);

    trainer.samples.push_back(trainer_tick(Some(205), Some(88)));
    trainer.samples.push_back(meter_tick(218));
    clock.advance_ms(1_000);
    idle_reading(&mut host, &mut trainer, &mut log, &clock);

    // 1 999 ms later: one millisecond short of the threshold.
    clock.advance_ms(1_999);
    let fresh = host.device_readings(&clock);
    assert_eq!(fresh.devices[0].readings[0].age_ms, Some(1_999));
    assert!(!fresh.devices[0].readings[0].stale);
    let power = value_of(&fresh, ValueType::Power);
    assert_eq!(power.value, Some(218));
    assert_eq!(power.age_ms, Some(1_999));
    assert!(!power.stale);

    // One more millisecond: 2 000 ms old is stale; the number stays.
    clock.advance_ms(1);
    let stale = host.device_readings(&clock);
    let trainer_power = metric_of(&stale, "fake-kickr", Metric::Power);
    assert_eq!(trainer_power.value, Some(205));
    assert_eq!(trainer_power.age_ms, Some(STALE_AFTER_MS));
    assert!(trainer_power.stale);
    let power = value_of(&stale, ValueType::Power);
    assert_eq!(power.value, Some(218), "the last value stays in the read");
    assert_eq!(power.age_ms, Some(STALE_AFTER_MS));
    assert!(power.stale);
    let cadence = value_of(&stale, ValueType::Cadence);
    assert!(cadence.stale, "the trainer's cadence aged with its power");
}

// Case 4: never delivered. A metric the device supplies but has not reported
// is absent (`None`/`None`/`false`), never a zero.
#[test]
fn a_metric_the_device_never_delivered_is_absent_and_never_stale() {
    let mut host = host_with_meter_priority();
    let mut trainer = three_devices();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    connect_all(&mut host, &mut trainer, &mut log, &clock);

    // The trainer reports power but no cadence; the strap says nothing at all.
    trainer.samples.push_back(trainer_tick(Some(205), None));
    idle_reading(&mut host, &mut trainer, &mut log, &clock);

    let readings = host.device_readings(&clock);
    let cadence = metric_of(&readings, "fake-kickr", Metric::Cadence);
    assert_eq!(cadence.value, None);
    assert_eq!(cadence.age_ms, None);
    assert!(!cadence.stale);
    let heart = metric_of(&readings, "fake-hr", Metric::HeartRate);
    assert_eq!(heart.value, None);
    assert_eq!(heart.age_ms, None);
    assert!(!heart.stale);
    // The value type names its resolving device but has no number and no age.
    let cadence_value = value_of(&readings, ValueType::Cadence);
    assert_eq!(cadence_value.value, None);
    assert_eq!(cadence_value.age_ms, None);
    assert!(!cadence_value.stale);
    assert_eq!(
        cadence_value.device_id,
        Some(DeviceId::new("fake-kickr")),
        "the source is resolved although nothing arrived yet"
    );
    let heart_value = value_of(&readings, ValueType::HeartRate);
    assert_eq!(heart_value.value, None);
    assert_eq!(heart_value.age_ms, None);
    assert!(!heart_value.stale);
    // The numbers that did arrive are there.
    assert_eq!(
        metric_of(&readings, "fake-kickr", Metric::Power).value,
        Some(205)
    );
    let power = value_of(&readings, ValueType::Power);
    assert_eq!(
        power.value, None,
        "no meter sample arrived, so power is absent"
    );
    assert!(!power.stale);
}

// Case 5: no device connected. The read does not touch the port at all — the
// fake trainer's queue stays filled — and the answer has no device rows.
#[test]
fn with_no_device_connected_the_read_touches_no_port_and_answers_no_rows() {
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    trainer.samples.push_back(trainer_tick(Some(205), Some(88)));

    let observed = idle_reading(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(observed, 0);
    assert_eq!(
        trainer.samples.len(),
        1,
        "no device, no polling: the queue is untouched"
    );
    let readings = host.device_readings(&clock);
    assert!(readings.devices.is_empty());
    assert_eq!(readings.values.len(), 5);
    for value in &readings.values {
        assert_eq!(value.value, None);
        assert_eq!(value.device_id, None);
        assert_eq!(value.age_ms, None);
        assert!(!value.stale);
    }
    assert_eq!(readings.erg_regulates_on, None);
}

// Case 6: while a ride runs the idle read is a no-op — the tick thread owns
// the port — and the values come from the pumped samples; the target is the
// **written** ERG target with the control device, and a silent sensor goes
// stale after 2 s even while the ride is paused (the monotonic clock does
// not freeze, the ride clock does).
#[test]
fn while_a_ride_runs_the_read_does_not_drain_and_the_target_is_the_written_one() {
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake Strap", heart_rate_strap());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    let written_target = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
            .expect("the trainer pairs");
        host.add_device(ports, &DeviceId::new("fake-hr"))
            .expect("the strap connects");
        host.choose("starter-vo2max-30-15")
            .expect("the starter is in the library");
        let running = host.go(ports).expect("GO starts the ride");
        assert!(running.written_target_w.is_some());
        running
            .written_target_w
            .expect("the ERG target was written")
    });

    trainer.samples.push_back(trainer_tick(Some(140), Some(90)));
    trainer.samples.push_back(strap_tick(142));
    clock.advance_ms(1_000);
    let pumped = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pump(ports, 8).expect("the samples are pumped")
    });
    assert_eq!(pumped, 2);
    assert!(
        trainer.samples.is_empty(),
        "the ride pump consumed the queue, not the idle read"
    );

    // A queued tick stays queued: the read does not drain while a ride runs.
    trainer.samples.push_back(trainer_tick(Some(150), Some(91)));
    let observed = idle_reading(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(observed, 0, "no idle drain during a ride");
    assert_eq!(
        trainer.samples.len(),
        1,
        "the ride's samples are not stolen by the overview read (DATA-01)"
    );

    let readings = host.device_readings(&clock);
    assert_eq!(
        metric_of(&readings, "fake-kickr", Metric::Power).value,
        Some(140)
    );
    assert_eq!(
        metric_of(&readings, "fake-kickr", Metric::Cadence).value,
        Some(90)
    );
    assert_eq!(
        metric_of(&readings, "fake-hr", Metric::HeartRate).value,
        Some(142)
    );
    let target = value_of(&readings, ValueType::Target);
    assert_eq!(target.value, Some(written_target.value()));
    assert_eq!(target.mode, Some(TargetMode::Erg));
    assert_eq!(target.device_id, Some(DeviceId::new("fake-kickr")));
    assert_eq!(target.device_name.as_deref(), Some("Fake Kickr"));
    assert_eq!(target.age_ms, None);
    assert!(!target.stale, "a written target never goes stale");

    // Pause the ride: the ride clock freezes, the monotonic clock does not.
    // The silent strap goes stale after 2 s while the target stays — and in
    // the pause the target is the 20 % the core really wrote (LIVE-12).
    let paused_snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pause(ports).expect("the ride pauses")
    });
    let paused_written = paused_snapshot
        .written_target_w
        .expect("the pause writes 20 % of the target");
    assert!(
        paused_written < written_target,
        "the pause steps the target down"
    );
    clock.advance_ms(2_000);
    let paused = host.device_readings(&clock);
    let heart = metric_of(&paused, "fake-hr", Metric::HeartRate);
    assert_eq!(heart.value, Some(142));
    assert_eq!(heart.age_ms, Some(2_000));
    assert!(
        heart.stale,
        "silence past two seconds reads stale in the pause"
    );
    let heart_value = value_of(&paused, ValueType::HeartRate);
    assert!(heart_value.stale);
    assert_eq!(heart_value.age_ms, Some(2_000));
    let target = value_of(&paused, ValueType::Target);
    assert_eq!(
        target.value,
        Some(paused_written.value()),
        "the target is the value the core really wrote, not the plan value"
    );
    assert_eq!(target.mode, Some(TargetMode::Erg));

    // The tick queued during the ride was never touched by the overview read.
    assert_eq!(trainer.samples.len(), 1);
}

// Case 6b: a free ride in SIM reports the manual resistance in percent as the
// target, with the SIM word and the control device.
#[test]
fn a_sim_free_ride_reads_the_manual_resistance_as_the_target() {
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
            .expect("the trainer pairs");
        host.start_free_ride(ports).expect("the free ride starts");
        host.set_gear(ports, 4).expect("the gear is set");
    });

    let readings = host.device_readings(&clock);
    let target = value_of(&readings, ValueType::Target);
    assert_eq!(target.value, Some(4));
    assert_eq!(target.mode, Some(TargetMode::Sim));
    assert_eq!(target.device_id, Some(DeviceId::new("fake-kickr")));

    // No target without a ride: the same host read at idle has none.
    let idle = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default())
        .device_readings(&clock);
    let target = value_of(&idle, ValueType::Target);
    assert_eq!(target.value, None);
    assert_eq!(target.mode, None);
}

// Case 6c: a planned ride in SIM reads the gear as the target with the SIM
// word and the control device, and nothing while it is in ERG (#346).
#[test]
fn a_planned_ride_in_sim_reads_the_gear_as_the_target() {
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    host.choose("starter-vo2max-30-15")
        .expect("the starter chooses");
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
            .expect("the trainer pairs");
        host.go(ports).expect("the workout starts in ERG");
    });
    let erg = host.device_readings(&clock);
    assert_eq!(
        value_of(&erg, ValueType::Target).mode,
        Some(TargetMode::Erg),
        "in ERG the target is the written ERG setpoint, not a gear"
    );

    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Sim)
            .expect("the switch to SIM writes the gear");
        host.set_gear(ports, 5).expect("the gear is set");
    });
    let readings = host.device_readings(&clock);
    let target = value_of(&readings, ValueType::Target);
    assert_eq!(target.value, Some(5));
    assert_eq!(target.mode, Some(TargetMode::Sim));
    assert_eq!(target.device_id, Some(DeviceId::new("fake-kickr")));
}

// Case 7: the drain keeps the newest value (three samples ⇒ the third) and
// the thousand-sample guard takes over nothing until the queue is drained
// empty.
#[test]
fn the_drain_keeps_the_newest_value_and_the_guard_takes_over_nothing_until_drained_empty() {
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
            .expect("the trainer pairs");
    });

    trainer.samples.push_back(trainer_tick(Some(201), Some(85)));
    trainer.samples.push_back(trainer_tick(Some(205), Some(88)));
    trainer.samples.push_back(trainer_tick(Some(218), Some(91)));
    assert_eq!(idle_reading(&mut host, &mut trainer, &mut log, &clock), 3);
    let readings = host.device_readings(&clock);
    assert_eq!(
        metric_of(&readings, "fake-kickr", Metric::Power).value,
        Some(218)
    );
    assert_eq!(
        metric_of(&readings, "fake-kickr", Metric::Cadence).value,
        Some(91)
    );

    // A backlog past the guard: one thousand samples are drained and thrown
    // away, the newest one still queued is taken over by the next read.
    let mut backlog = FakeTrainer::new(controllable());
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    with_ports(&mut backlog, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
            .expect("the trainer pairs");
    });
    for power in 1..=MAX_READINGS_PER_POLL {
        backlog
            .samples
            .push_back(trainer_tick(Some(u16::try_from(power).unwrap()), Some(88)));
    }
    backlog.samples.push_back(trainer_tick(Some(999), Some(90)));
    assert_eq!(
        backlog.samples.len(),
        MAX_READINGS_PER_POLL + 1,
        "the backlog is one sample past the guard"
    );

    assert_eq!(
        idle_reading(&mut host, &mut backlog, &mut log, &clock),
        0,
        "the guard tripped: nothing is taken over"
    );
    let readings = host.device_readings(&clock);
    assert_eq!(
        metric_of(&readings, "fake-kickr", Metric::Power).value,
        None,
        "an old backlog never reads as a live value"
    );
    assert_eq!(backlog.samples.len(), 1, "only the newest one is left");

    assert_eq!(
        idle_reading(&mut host, &mut backlog, &mut log, &clock),
        1,
        "the next read drains the rest and takes the newest value over"
    );
    let readings = host.device_readings(&clock);
    assert_eq!(
        metric_of(&readings, "fake-kickr", Metric::Power).value,
        Some(999)
    );
    assert_eq!(
        metric_of(&readings, "fake-kickr", Metric::Cadence).value,
        Some(90)
    );
}

// Case 8: a link error during the idle read marks the device `lost` and
// answers `Ok(0)` — no ride, no error to the screen; a non-link error is
// returned after the same sync, and nothing is polled while no entry holds a
// link.
#[test]
fn a_link_error_at_the_idle_read_marks_the_device_lost_and_takes_no_value() {
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
            .expect("the trainer pairs");
    });
    trainer.samples.push_back(trainer_tick(Some(205), Some(88)));
    trainer
        .poll_errors
        .push_back(PortError::Disconnected("the trainer dropped".into()));

    assert_eq!(
        idle_reading(&mut host, &mut trainer, &mut log, &clock),
        0,
        "a link error is not an error to the screen"
    );
    let readings = host.device_readings(&clock);
    assert_eq!(readings.devices.len(), 1);
    assert_eq!(readings.devices[0].state, DeviceState::Lost);
    assert_eq!(
        metric_of(&readings, "fake-kickr", Metric::Power).value,
        None,
        "the unread sample is not taken over"
    );
    assert_eq!(
        readings.erg_regulates_on, None,
        "a lost trainer regulates nothing"
    );
    assert_eq!(
        trainer.samples.len(),
        1,
        "the queue was not drained after the error"
    );

    // No entry holds a link any more: the next read does not touch the port.
    assert_eq!(idle_reading(&mut host, &mut trainer, &mut log, &clock), 0);
    assert_eq!(trainer.samples.len(), 1);

    // A non-link error is returned (the shell swallows it), after the same
    // registry sync: the trainer reads `lost` and the read answers Err.
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    let mut trainer = FakeTrainer::new(controllable());
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
            .expect("the trainer pairs");
    });
    trainer.poll_errors.push_back(PortError::Timeout(500));
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.poll_readings(ports)
    });
    assert!(matches!(refused, Err(AppError::Port(_))), "{refused:?}");
    let readings = host.device_readings(&clock);
    assert_eq!(readings.devices[0].state, DeviceState::Lost);
}

/// The projection never shows a metric a device does not advertise: the
/// capabilities decide (`DeviceEntry::metrics`), so a trainer that reports no
/// power capability has no power reading row and never resolves power.
#[test]
fn a_metric_the_device_does_not_advertise_has_no_reading_row_and_no_value_type() {
    let mut registry = DeviceRegistry::new();
    registry
        .connected(
            &DeviceId::new("fake-kickr"),
            "Fake Kickr",
            &Capabilities {
                control: true,
                cadence: true,
                ..Capabilities::default()
            },
            1,
        )
        .expect("the trainer connects");
    assert_eq!(
        registry.get(&DeviceId::new("fake-kickr")).unwrap().role,
        DeviceRole::Control
    );

    let read = sb_app::device_readings(
        &sb_app::ReadingCache::new(),
        0,
        STALE_AFTER_MS,
        &registry,
        &sb_app::ResolvedSources::resolve(&registry, &SourcePriority::new()),
        None,
        None,
    );
    assert_eq!(
        read.devices[0]
            .readings
            .iter()
            .map(|reading| reading.metric)
            .collect::<Vec<_>>(),
        vec![Metric::Cadence],
        "no power capability, no power reading row"
    );
    let power = value_of(&read, ValueType::Power);
    assert_eq!(
        power.device_id, None,
        "no power capability, no power source"
    );
    assert_eq!(
        value_of(&read, ValueType::Cadence).device_id,
        Some(DeviceId::new("fake-kickr"))
    );
}
