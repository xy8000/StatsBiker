//! BE-10 — the transition sequence of the two ERG-02 rules against
//! `sb-adapter-sim`'s scripted faults (delay, malformed frame, drop) on a
//! hand-advanced clock: no wall clock, no radio, no webview.
//!
//! Only the `sim` build has the deterministic simulator (Q9 = a). Without the
//! feature this target compiles to zero tests.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::time::Duration;

use sb_adapter_sim::{Fault, SimTrainer};
use sb_app::{SessionHost, SessionPorts, SessionSettings, WorkoutLibrary, pair};
use sb_domain::{
    FaultClass, FaultEvent, Millis, Segment, SegmentKind, SetpointState, Target, TargetSpec,
    TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_testkit::{InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn blocks() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-fault-sim").unwrap(),
        "Fault sim",
        "One steady block for the scripted-fault transitions.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Work,
            label: "Steady".into(),
            duration_s: 120,
            target: TargetSpec::Power(Target::PercentFtp(100)),
            cadence_rpm: None,
        })],
    )
    .unwrap()
}

fn host() -> SessionHost {
    SessionHost::new(
        WorkoutLibrary::new([blocks()]).unwrap(),
        SessionSettings::default(),
    )
}

fn connected() -> SimTrainer {
    let mut trainer = SimTrainer::new();
    with_ports(
        &mut trainer,
        &mut InMemoryLog::default(),
        &ManualClock::new(0),
        |ports| pair(ports.trainer, Duration::from_millis(50)).expect("the simulator pairs"),
    );
    trainer
}

fn with_ports<T>(
    trainer: &mut SimTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    action: impl FnOnce(&mut SessionPorts<'_>) -> T,
) -> T {
    let mut ports = SessionPorts::new(trainer, log, clock);
    action(&mut ports)
}

fn go(
    host: &mut SessionHost,
    trainer: &mut SimTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) {
    host.choose("test-fault-sim").unwrap();
    with_ports(trainer, log, clock, |ports| host.go(ports)).unwrap();
}

fn tick(
    host: &mut SessionHost,
    trainer: &mut SimTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) {
    clock.advance_ms(1_000);
    with_ports(trainer, log, clock, |ports| host.tick(ports)).unwrap();
}

fn pump(
    host: &mut SessionHost,
    trainer: &mut SimTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> Result<usize, sb_app::AppError> {
    with_ports(trainer, log, clock, |ports| host.pump(ports, 1))
}

#[test]
fn a_delayed_and_a_malformed_frame_do_not_open_a_fault_and_settle_to_applied() {
    for (name, fault) in [
        ("delay", Fault::Delay { ms: 500 }),
        ("malformed", Fault::Malformed),
    ] {
        let mut trainer = connected().with_faults([fault]);
        let mut log = InMemoryLog::default();
        let clock = ManualClock::new(0);
        let mut host = host();
        go(&mut host, &mut trainer, &mut log, &clock);
        let started = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
        assert_eq!(
            started.setpoint,
            SetpointState::Requested,
            "{name}: acknowledged, waiting"
        );

        // First poll consumes the scripted fault: no sample this second, no
        // fault decision and the ride stays requested.
        tick(&mut host, &mut trainer, &mut log, &clock);
        let count = pump(&mut host, &mut trainer, &mut log, &clock).unwrap();
        assert_eq!(count, 0, "{name}: the fault slot produced no sample");
        let gap = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
        assert_eq!(gap.setpoint, SetpointState::Requested);
        assert_eq!(gap.samples, 0);
        assert!(
            host.fault_events().is_empty(),
            "{name}: a gap is not a fault"
        );

        // The stream continues; after the 6 s settling window the in-band
        // target is applied and still no fault was decided.
        for _ in 0..5 {
            tick(&mut host, &mut trainer, &mut log, &clock);
            assert_eq!(pump(&mut host, &mut trainer, &mut log, &clock).unwrap(), 1);
        }
        let applied = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
        assert_eq!(
            applied.setpoint,
            SetpointState::Applied,
            "{name}: requested → applied at the end of settling"
        );
        assert_eq!(
            applied.samples, 5,
            "{name}: one slot was skipped, none fabricated"
        );
        assert!(host.fault_events().is_empty(), "{name}: no fault decision");
        assert_eq!(trainer.writes(), &[watts(200)], "{name}: no target rewrite");
    }
}

#[test]
fn a_scripted_drop_transitions_an_applied_target_to_warned_with_a_link_lost_decision() {
    let mut trainer = connected();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host();
    go(&mut host, &mut trainer, &mut log, &clock);

    // Healthy until the target settles at 6 s: requested → applied.
    for _ in 0..6 {
        tick(&mut host, &mut trainer, &mut log, &clock);
        assert_eq!(pump(&mut host, &mut trainer, &mut log, &clock).unwrap(), 1);
    }
    let applied = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(applied.setpoint, SetpointState::Applied);
    assert_eq!(applied.samples, 6);
    assert!(host.fault_events().is_empty());

    // Script a link drop: the next poll errors; applied → drift → warned,
    // the ride stays open and a link_lost fault decision is recorded.
    trainer.script_fault(Fault::Drop);
    tick(&mut host, &mut trainer, &mut log, &clock);
    let error = pump(&mut host, &mut trainer, &mut log, &clock).unwrap_err();
    assert!(error.is_retryable(), "a link loss is transient");

    let dropped = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(dropped.state, sb_app::SessionState::Running);
    assert_eq!(dropped.setpoint, SetpointState::Warned);
    assert_eq!(dropped.samples, 6, "no sample was fabricated for the drop");
    assert_eq!(dropped.written_target_w, Some(watts(200)));

    match host.fault_events() {
        [
            FaultEvent::Detected {
                at,
                fault,
                class,
                target,
                ..
            },
        ] => {
            assert_eq!(*at, Millis::from_millis(7_000));
            assert_eq!(*fault, sb_domain::Fault::LinkLost);
            assert_eq!(*class, FaultClass::Transient);
            assert_eq!(*target, watts(200));
        }
        other => panic!("expected exactly one link_lost decision, got {other:?}"),
    }

    // A second failing poll while the fault is already open adds nothing.
    tick(&mut host, &mut trainer, &mut log, &clock);
    assert!(pump(&mut host, &mut trainer, &mut log, &clock).is_err());
    assert_eq!(host.fault_events().len(), 1, "no duplicate fault decision");
}
