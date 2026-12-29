//! BE-16 — DEV-04: device roles and per-metric source priority.
//!
//! What these tests pin:
//! * a second trainer connects beside the control trainer as a measurement
//!   source only — one device holds `control`, the other measures, and only
//!   the control link ever receives a setpoint;
//! * each metric resolves from the highest-priority ready source, and a
//!   mid-ride priority change switches the displayed source within one sample
//!   step without a reconnect, keeps the control role, keeps both devices
//!   labelled and writes one `SourceSwitch` failover marker to the ride;
//! * the raw ride log keeps both sources' samples; the resolved source is
//!   what the live readout shows;
//! * the ERG loop's regulated power stays the control device's own power
//!   (no Power Match) while the displayed power comes from the meter;
//! * role assignment follows the DEV-04 rules (no second control device, the
//!   control device keeps control, a metric role needs the capability).

use std::time::Duration;

use sb_app::{
    AppError, SessionHost, SessionPorts, SessionSettings, SessionSnapshot, SessionState,
    WorkoutLibrary,
};
use sb_domain::{
    DeviceId, DeviceRole, DomainError, InterventionKind, Metric, Millis, RideId, RoleRefusal,
    Segment, SegmentKind, SourceId, Target, TargetSpec, TemplatePart, Watt, WorkoutId,
    WorkoutTemplate,
};
use sb_ports::{Capabilities, SampleTick};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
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

fn heart_rate_strap() -> Capabilities {
    Capabilities {
        heart_rate: true,
        ..Capabilities::default()
    }
}

fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-sources").unwrap(),
        "Source priority test",
        "Ten minutes at 100 % FTP.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Work,
            label: "Hundred".to_owned(),
            duration_s: 600,
            target: TargetSpec::Power(Target::PercentFtp(100)),
            cadence_rpm: None,
        })],
    )
    .unwrap()
}

fn host() -> SessionHost {
    SessionHost::new(
        WorkoutLibrary::new([template()]).unwrap(),
        SessionSettings::default(),
    )
}

fn power_tick(device: &str, at_ms: i64, power: u16, cadence: Option<u8>) -> SampleTick {
    SampleTick {
        source: SourceId::new(DeviceId::new(device), Metric::Power),
        at: Millis::from_millis(at_ms),
        power: Some(watts(power)),
        cadence_rpm: cadence,
        heart_rate_bpm: None,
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

fn snapshot(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> SessionSnapshot {
    with_ports(trainer, log, clock, |ports| host.snapshot(ports))
}

type Marker = (i64, u32, Metric, Option<DeviceId>, Option<DeviceId>);

fn source_switches(log: &InMemoryLog, ride: &RideId) -> Vec<Marker> {
    log.interventions
        .iter()
        .filter(|(id, _)| id == ride)
        .filter_map(|(_, row)| match &row.kind {
            InterventionKind::SourceSwitch { metric, from, to } => Some((
                row.at.as_millis(),
                row.block_index,
                *metric,
                from.clone(),
                to.clone(),
            )),
            _ => None,
        })
        .collect()
}

fn pair_control(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) {
    with_ports(trainer, log, clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
            .expect("the control trainer pairs");
    });
}

fn add(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    id: &str,
) {
    with_ports(trainer, log, clock, |ports| {
        host.add_device(ports, &DeviceId::new(id))
            .expect("the device connects beside the trainer");
    });
}

fn go(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> SessionSnapshot {
    host.choose("test-sources")
        .expect("the template is in the library");
    with_ports(trainer, log, clock, |ports| {
        host.go(ports).expect("GO starts the ride")
    })
}

/// DEV-04: two trainers at once — one holds control, the other only measures.
/// Only the control device receives setpoints; role assignment refuses a
/// second control device and the control device keeps its role.
#[test]
fn two_trainers_at_once_one_controls_and_the_other_only_measures() {
    let mut trainer = FakeTrainer::new(controllable()).with_sensor(
        "fake-kickr-2",
        "Second Kickr",
        controllable(),
    );
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    pair_control(&mut host, &mut trainer, &mut log, &clock);
    let second = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.add_device(ports, &DeviceId::new("fake-kickr-2"))
            .expect("the second trainer connects beside the first")
    });
    assert_eq!(second.role, DeviceRole::Power, "it only measures (DEV-04)");
    assert_eq!(
        second.roles(),
        vec![DeviceRole::Power, DeviceRole::Cadence],
        "the second trainer holds the measurement roles it can measure"
    );
    assert_eq!(
        host.devices()
            .control_entry()
            .map(|entry| entry.id.as_str()),
        Some("fake-kickr"),
        "the first trainer keeps the one control role"
    );

    // A second device cannot take control (controlHeld) and the control
    // device cannot give it up (controlKept); a role the device cannot
    // measure is refused too.
    assert!(matches!(
        host.assign_role(&DeviceId::new("fake-kickr-2"), DeviceRole::Control),
        Err(AppError::RoleRefused {
            reason: RoleRefusal::ControlHeld,
            ..
        })
    ));
    assert!(matches!(
        host.assign_role(&DeviceId::new("fake-kickr"), DeviceRole::Power),
        Err(AppError::RoleRefused {
            reason: RoleRefusal::ControlKept,
            ..
        })
    ));
    let reassigned = host
        .assign_role(&DeviceId::new("fake-kickr-2"), DeviceRole::Cadence)
        .expect("the second trainer measures cadence");
    assert_eq!(reassigned.role, DeviceRole::Cadence);
    host.assign_role(&DeviceId::new("fake-kickr-2"), DeviceRole::Power)
        .expect("back to its measurement role");

    // Both trainers stream power and cadence.
    trainer
        .samples
        .push_back(power_tick("fake-kickr", 0, 200, Some(90)));
    trainer
        .samples
        .push_back(power_tick("fake-kickr-2", 0, 212, Some(93)));

    let running = go(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(running.state, SessionState::Running);

    // The ride header records both devices with their roles (DEV-04, DATA-14):
    // the control trainer holds control/power/cadence, the second trainer
    // power/cadence.
    let header = log.headers.last().expect("the header was written at GO");
    assert_eq!(header.devices.len(), 2);
    assert_eq!(header.devices[0].device.as_str(), "fake-kickr");
    assert_eq!(
        header.devices[0].roles,
        vec![DeviceRole::Control, DeviceRole::Power, DeviceRole::Cadence]
    );
    assert_eq!(header.devices[1].device.as_str(), "fake-kickr-2");
    assert_eq!(
        header.devices[1].roles,
        vec![DeviceRole::Power, DeviceRole::Cadence]
    );

    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host
            .pump(ports, 2)
            .expect("both readings record")),
        2
    );

    // The plan's 200 W target was written once, to the control link; the
    // second trainer's 212 W never altered it (no Power Match).
    assert_eq!(trainer.writes, vec![watts(200)]);
    assert_eq!(
        host.erg_regulates_on(),
        Some(DeviceId::new("fake-kickr")),
        "the ERG loop regulates on the control trainer's own power"
    );

    // Switching the measurement source to the second trainer writes no
    // setpoint at all: the target stays the plan's 200 W on the control
    // trainer.
    let after_switch = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_metric_priority(
            ports,
            Metric::Power,
            vec![DeviceId::new("fake-kickr-2"), DeviceId::new("fake-kickr")],
        )
        .expect("the priority switch is applied")
    });
    let live = after_switch.live.expect("a running ride has a readout");
    assert_eq!(live.power.value, Some(watts(212)));
    assert_eq!(live.power.source, Some(DeviceId::new("fake-kickr-2")));
    assert_eq!(
        live.erg_regulates_on,
        Some(DeviceId::new("fake-kickr")),
        "the screen still states which power the ERG loop regulates on"
    );
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "no setpoint depends on the non-control source"
    );
    assert_eq!(
        after_switch
            .devices
            .iter()
            .find(|entry| entry.id.as_str() == "fake-kickr")
            .map(|entry| entry.role),
        Some(DeviceRole::Control),
        "the control role is kept"
    );
    assert_eq!(
        after_switch.devices.len(),
        2,
        "both sources stay labelled in the registry"
    );

    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.finish(ports).expect("the ride finalises")
    });
}

/// DEV-04: a mid-ride priority change switches displayed and recorded power
/// within one sample step, records the failover marker, and the raw log keeps
/// every source's samples.
#[test]
fn a_mid_ride_priority_switch_switches_the_resolved_source_and_records_the_marker() {
    let mut trainer = FakeTrainer::new(controllable()).with_sensor(
        "fake-kickr-2",
        "Second Kickr",
        controllable(),
    );
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    pair_control(&mut host, &mut trainer, &mut log, &clock);
    add(&mut host, &mut trainer, &mut log, &clock, "fake-kickr-2");
    let running = go(&mut host, &mut trainer, &mut log, &clock);
    let ride_id = running.ride_id.clone().expect("a ride id");

    // Both sources stream; with no configured priority the first registered
    // ready source (the control trainer) resolves power.
    trainer
        .samples
        .push_back(power_tick("fake-kickr", 0, 200, Some(90)));
    trainer
        .samples
        .push_back(power_tick("fake-kickr-2", 0, 212, Some(93)));
    clock.advance_ms(1_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host
            .pump(ports, 2)
            .expect("two samples record")),
        2
    );

    let before = snapshot(&mut host, &mut trainer, &mut log, &clock);
    let live = before.live.expect("a readout");
    assert_eq!(live.power.value, Some(watts(200)));
    assert_eq!(live.power.source, Some(DeviceId::new("fake-kickr")));
    assert_eq!(
        host.resolved_source(Metric::Power),
        Some(DeviceId::new("fake-kickr"))
    );
    assert!(source_switches(&log, &ride_id).is_empty(), "no switch yet");

    // The operator moves the pedals ahead of the Kickr for power.
    clock.advance_ms(1_000);
    let switched = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_metric_priority(
            ports,
            Metric::Power,
            vec![DeviceId::new("fake-kickr-2"), DeviceId::new("fake-kickr")],
        )
        .expect("the priority switch is applied")
    });

    // Within the same step the displayed power comes from the new source and
    // both devices are still listed with their roles.
    let live = switched.live.expect("a readout");
    assert_eq!(live.power.value, Some(watts(212)));
    assert_eq!(live.power.source, Some(DeviceId::new("fake-kickr-2")));
    assert_eq!(
        host.resolved_source(Metric::Power),
        Some(DeviceId::new("fake-kickr-2"))
    );
    assert_eq!(switched.devices.len(), 2);
    assert_eq!(
        switched
            .devices
            .iter()
            .find(|entry| entry.id.as_str() == "fake-kickr")
            .map(|entry| entry.role),
        Some(DeviceRole::Control),
        "the trainer stays in the control role across the switch"
    );

    // The switch is written to the ride as one failover marker naming the
    // metric, the old source and the new source at the ride time.
    let markers = source_switches(&log, &ride_id);
    assert_eq!(markers.len(), 1);
    assert_eq!(markers[0].0, 2_000, "the ride time of the change");
    assert_eq!(markers[0].1, 0, "the block index");
    assert_eq!(markers[0].2, Metric::Power);
    assert_eq!(markers[0].3, Some(DeviceId::new("fake-kickr")));
    assert_eq!(markers[0].4, Some(DeviceId::new("fake-kickr-2")));

    // No reconnect happened and no setpoint was written for the switch: the
    // only write is the plan's 200 W target.
    assert_eq!(trainer.writes, vec![watts(200)]);
    assert_eq!(host.devices().len(), 2);
    assert!(host.devices().get(&DeviceId::new("fake-kickr-2")).is_some());

    // The next sample step records the new source's reading as the live
    // power; the raw log keeps the other source's samples too (DATA-14).
    clock.advance_ms(1_000);
    trainer
        .samples
        .push_back(power_tick("fake-kickr", 0, 205, Some(95)));
    trainer
        .samples
        .push_back(power_tick("fake-kickr-2", 2_000, 209, Some(94)));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host
            .pump(ports, 2)
            .expect("two samples record")),
        2
    );
    let after = snapshot(&mut host, &mut trainer, &mut log, &clock);
    let live = after.live.expect("a readout");
    assert_eq!(live.power.value, Some(watts(209)));
    assert_eq!(live.power.source, Some(DeviceId::new("fake-kickr-2")));
    assert_eq!(after.samples, 4);
    let stored = log.samples.iter().find(|(id, _)| id == &ride_id).unwrap();
    assert_eq!(stored.1.len(), 4, "both power sources stay in the raw log");
    assert!(
        stored
            .1
            .iter()
            .any(|sample| sample.source.device.as_str() == "fake-kickr"),
        "the control trainer's sample is kept"
    );
    assert!(
        stored
            .1
            .iter()
            .any(|sample| sample.source.device.as_str() == "fake-kickr-2"),
        "the meter's sample is kept"
    );

    // Repeating the same priority is a no-op: no second marker.
    let _ = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_metric_priority(
            ports,
            Metric::Power,
            vec![DeviceId::new("fake-kickr-2"), DeviceId::new("fake-kickr")],
        )
        .expect("the identical priority is accepted")
    });
    assert_eq!(
        source_switches(&log, &ride_id).len(),
        1,
        "an unchanged resolution writes no marker"
    );

    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.finish(ports).expect("the ride finalises")
    });
}

/// DEV-04: a metric resolves from its own ordered list; a device listed but
/// not ready is skipped; speed is resolved too (no value surface in v0.1,
/// ADR-0009); a duplicate priority is refused and changes nothing.
#[test]
fn priority_is_per_metric_and_refuses_a_duplicate_without_changing_anything() {
    let mut trainer = FakeTrainer::new(controllable())
        .with_sensor("fake-hr", "Fake Strap", heart_rate_strap())
        .with_sensor(
            "fake-csc",
            "Fake Speed & Cadence",
            Capabilities {
                cadence: true,
                speed: true,
                ..Capabilities::default()
            },
        );
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    pair_control(&mut host, &mut trainer, &mut log, &clock);
    add(&mut host, &mut trainer, &mut log, &clock, "fake-hr");
    add(&mut host, &mut trainer, &mut log, &clock, "fake-csc");

    // Heart rate: the strap is the only ready source; a priority naming a
    // device that is not ready or not connected falls through to it.
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_metric_priority(
            ports,
            Metric::HeartRate,
            vec![DeviceId::new("not-connected"), DeviceId::new("fake-hr")],
        )
        .expect("an unconnected device may be named in the order");
    });
    assert_eq!(
        host.resolved_source(Metric::HeartRate),
        Some(DeviceId::new("fake-hr"))
    );
    assert_eq!(
        host.resolved_source(Metric::Power),
        Some(DeviceId::new("fake-kickr")),
        "the power ordering is untouched by the heart-rate write"
    );

    // Speed is resolved as a metric of its own: the CSC sensor is the only
    // ready speed source, even though its primary role is cadence.
    assert_eq!(
        host.resolved_source(Metric::Speed),
        Some(DeviceId::new("fake-csc"))
    );
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_metric_priority(
            ports,
            Metric::Speed,
            vec![DeviceId::new("fake-kickr"), DeviceId::new("fake-csc")],
        )
        .expect("the speed order is stored");
    });
    assert_eq!(
        host.resolved_source(Metric::Speed),
        Some(DeviceId::new("fake-csc")),
        "the Kickr does not measure speed, so the CSC sensor still resolves"
    );

    // A duplicate device is refused by the domain and leaves the order as it
    // was.
    let before = host.source_priority().clone();
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_metric_priority(
            ports,
            Metric::Cadence,
            vec![DeviceId::new("fake-csc"), DeviceId::new("fake-csc")],
        )
    })
    .expect_err("a duplicate device in one metric is refused");
    assert!(matches!(
        err,
        AppError::Domain(DomainError::InvalidSourcePriority(_))
    ));
    assert_eq!(host.source_priority(), &before);
}

/// DEV-04, DEV-11 (#554, operator answer 2026-12-29): a controllable trainer
/// takes the `control` role back once no other device holds it — the refusal
/// names the holder while it does (`controlHeld`), forgetting the holder
/// frees the role, and the promotion adopts the trainer's capabilities and
/// requests control on the port so the ERG loop regulates on the promoted
/// trainer and it may be written to.
#[test]
fn dev_04_second_trainer_takes_control_when_the_holder_is_gone() {
    let mut trainer = FakeTrainer::new(controllable()).with_sensor(
        "fake-kickr-2",
        "Second Kickr",
        controllable(),
    );
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    pair_control(&mut host, &mut trainer, &mut log, &clock);
    add(&mut host, &mut trainer, &mut log, &clock, "fake-kickr-2");
    assert_eq!(
        trainer.control_requests, 1,
        "pairing requested control for the first trainer"
    );

    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_role(ports, &DeviceId::new("fake-kickr-2"), DeviceRole::Control)
    })
    .expect_err("the holder keeps control — no hand-over");
    assert!(matches!(
        refused,
        AppError::RoleRefused {
            reason: RoleRefusal::ControlHeld,
            ..
        }
    ));
    assert_eq!(
        trainer.control_requests, 1,
        "a refused promotion requests no control"
    );

    // The holder is forgotten (its link is gone): the second trainer takes
    // the free control role.
    host.forget_device(&mut trainer, &mut log, &clock, &DeviceId::new("fake-kickr"))
        .expect("the holder is forgotten");
    assert!(
        host.devices().control_entry().is_none(),
        "no device holds control after the holder is forgotten"
    );
    let promoted = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_role(ports, &DeviceId::new("fake-kickr-2"), DeviceRole::Control)
    })
    .expect("the second trainer takes the free control role");
    assert_eq!(promoted.role, DeviceRole::Control);
    assert_eq!(
        host.devices()
            .control_entry()
            .map(|entry| entry.id.as_str()),
        Some("fake-kickr-2"),
        "at most one device holds control"
    );
    assert_eq!(
        trainer.control_requests, 2,
        "the promotion requests control on the port"
    );
    assert!(
        host.trainer_control(),
        "the ERG loop may write after the promotion"
    );
    assert_eq!(
        host.erg_regulates_on(),
        Some(DeviceId::new("fake-kickr-2")),
        "ERG regulates on the promoted trainer"
    );
}

/// DEV-04: a role needs the capability it names — a heart-rate strap can
/// neither measure power (`metricMissing`) nor take control
/// (`notControllable`: no Control Point).
#[test]
fn dev_04_a_role_needs_the_matching_capability() {
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake Strap", heart_rate_strap());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    pair_control(&mut host, &mut trainer, &mut log, &clock);
    add(&mut host, &mut trainer, &mut log, &clock, "fake-hr");
    let err = host
        .assign_role(&DeviceId::new("fake-hr"), DeviceRole::Power)
        .expect_err("a strap measures no power");
    assert!(matches!(
        err,
        AppError::RoleRefused {
            reason: RoleRefusal::MetricMissing,
            ..
        }
    ));
    assert_eq!(
        host.devices().get(&DeviceId::new("fake-hr")).unwrap().role,
        DeviceRole::HeartRate,
        "the refused assignment leaves the entry untouched"
    );

    // No device holds control at all: the strap still cannot take it.
    let mut free = SessionHost::new(
        WorkoutLibrary::new([template()]).unwrap(),
        SessionSettings::default(),
    );
    add(&mut free, &mut trainer, &mut log, &clock, "fake-hr");
    let err = free
        .assign_role(&DeviceId::new("fake-hr"), DeviceRole::Control)
        .expect_err("a strap has no Control Point");
    assert!(matches!(
        err,
        AppError::RoleRefused {
            reason: RoleRefusal::NotControllable,
            ..
        }
    ));
    assert_eq!(
        free.devices().get(&DeviceId::new("fake-hr")).unwrap().role,
        DeviceRole::HeartRate,
        "the refused control role leaves the strap as it was"
    );

    assert!(matches!(
        free.assign_role(&DeviceId::new("ghost"), DeviceRole::Power),
        Err(AppError::UnknownDevice(_))
    ));
}
