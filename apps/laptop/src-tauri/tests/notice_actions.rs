//! BE-12 — the notice Pause/Sim actions against `sb-adapter-sim` on a
//! hand-advanced clock: `sim` sends one release, no further setpoint is
//! written and the switch is recorded; `pause` freezes the clock and writes
//! 20 % of the current target (ACT-02, NTC-04, WKT-18, LIVE-12).
//!
//! Only the `sim` build has the deterministic simulator (Q9 = a). Without the
//! feature this target compiles to zero tests.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::time::Duration;

use sb_adapter_sim::{Fault, SimTrainer};
use sb_app::{SessionHost, SessionPorts, SessionSettings, WorkoutLibrary, pair};
use sb_domain::{
    ControlMode, InterventionKind, Millis, NoticeAcknowledgedBy, NoticeAction, NoticeActionability,
    NoticeState, Segment, SegmentKind, SetpointState, Target, TargetSpec, TemplatePart, Watt,
    WorkoutId, WorkoutTemplate,
};
use sb_testkit::{InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-notice-actions-sim").unwrap(),
        "Notice actions sim",
        "Two steady blocks for the notice action tests over the simulator.",
        false,
        None,
        vec![
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Work 1".into(),
                duration_s: 10,
                target: TargetSpec::Power(Target::PercentFtp(100)),
                cadence_rpm: None,
            }),
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Work 2".into(),
                duration_s: 10,
                target: TargetSpec::Power(Target::PercentFtp(100)),
                cadence_rpm: None,
            }),
        ],
    )
    .unwrap()
}

fn host() -> SessionHost {
    SessionHost::new(
        WorkoutLibrary::new([template()]).unwrap(),
        SessionSettings::default(),
    )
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

/// Pair the simulator, start the ride (GO writes 200 W) and drop the link on
/// the first pumped sample. That opens a `link_lost` fault with C2 false, so
/// the next snapshot raises an actionable notice with ERG's two fixed slots.
fn ride_with_actionable_notice() -> (SessionHost, SimTrainer, InMemoryLog, ManualClock, String) {
    let mut trainer = SimTrainer::new().with_faults([Fault::Drop]);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        pair(ports.trainer, Duration::from_millis(50)).expect("the simulator pairs");
    });
    let mut host = host();
    host.choose("test-notice-actions-sim").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(
        trainer.writes(),
        &[watts(200)],
        "GO writes the 200 W target"
    );

    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let dropped = with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1));
    assert!(dropped.is_err(), "the scripted drop fails the poll");
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(snapshot.setpoint, SetpointState::Warned);

    let notice = host.notices()[0].clone();
    assert_eq!(notice.actionability, NoticeActionability::Actionable);
    assert_eq!(notice.action_slots(), Some(erg_slots()));
    assert_eq!(notice.action_slots().unwrap().primary, NoticeAction::Pause);
    assert_eq!(notice.raised_at, Millis::from_millis(1_000));

    // The simulator dropped its link; pair again (the DEV-07 reconnect shape)
    // so the action can reach the trainer.
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        pair(ports.trainer, Duration::from_millis(50)).expect("the simulator re-pairs");
    });
    (host, trainer, log, clock, notice.id)
}

#[test]
fn sim_action_releases_the_simulator_once_writes_no_further_setpoint_and_records_the_switch() {
    let (mut host, mut trainer, mut log, clock, id) = ride_with_actionable_notice();
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Sim)
    })
    .unwrap();

    assert_eq!(
        trainer.target(),
        None,
        "SIM releases the setpoint in one release command"
    );
    assert_eq!(trainer.writes(), &[watts(200)], "no setpoint by the action");
    assert_eq!(
        snapshot.target_w,
        Some(watts(200)),
        "target is the reference"
    );
    assert_eq!(snapshot.written_target_w, None);
    assert!(!snapshot.enforcing);
    let live = snapshot.live.as_ref().unwrap();
    assert_eq!(live.notices[0].notice.state, NoticeState::Acknowledged);
    assert_eq!(
        live.notices[0].notice.acknowledged_by,
        Some(NoticeAcknowledgedBy::Athlete)
    );

    assert_eq!(log.interventions.len(), 1);
    let (_, intervention) = &log.interventions[0];
    assert_eq!(intervention.at, Millis::from_millis(1_000));
    assert_eq!(intervention.block_index, 0);
    assert_eq!(
        intervention.kind,
        InterventionKind::ModeSwitch {
            to: ControlMode::Sim
        }
    );

    // Past the 10 s block boundary in SIM: still one write, no further target.
    clock.advance_ms(9_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let after_boundary = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(after_boundary.block_index, Some(1));
    assert_eq!(trainer.writes(), &[watts(200)]);
    assert_eq!(trainer.target(), None, "nothing is enforced in SIM");

    // A second Sim tap is refused: the ride is already in SIM, so Sim is no
    // longer one of the slots the notice offers (NTC-04) — no release, no
    // second intervention row.
    let releases_before = log.interventions.len();
    let again = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Sim)
    });
    assert_eq!(
        again.unwrap_err(),
        sb_app::AppError::NoticeNotActionable(id.clone())
    );
    assert_eq!(trainer.writes(), &[watts(200)]);
    let after_refusal = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(after_refusal.written_target_w, None);
    assert_eq!(after_refusal.control_mode, ControlMode::Sim);
    assert_eq!(log.interventions.len(), releases_before);
}

#[test]
fn pause_action_freezes_the_simulator_clock_and_writes_twenty_percent() {
    let (mut host, mut trainer, mut log, clock, id) = ride_with_actionable_notice();
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Pause)
    })
    .unwrap();

    assert_eq!(
        trainer.writes(),
        &[watts(200), watts(40)],
        "20 % of the 200 W target, written once"
    );
    assert!(snapshot.paused);
    assert_eq!(snapshot.written_target_w, Some(watts(40)));
    assert_eq!(snapshot.elapsed_ms, 1_000);

    assert_eq!(log.interventions.len(), 1);
    let (_, intervention) = &log.interventions[0];
    assert_eq!(intervention.at, Millis::from_millis(1_000));
    assert_eq!(intervention.kind, InterventionKind::Pause);

    clock.advance_ms(5_000);
    let frozen = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(frozen.elapsed_ms, 1_000, "the ride clock is frozen");
    assert_eq!(trainer.writes(), &[watts(200), watts(40)]);
}

#[test]
fn an_action_before_any_notice_is_not_found() {
    // Before any fault the ride has no notice and an action names nothing.
    let mut trainer = SimTrainer::new();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        pair(ports.trainer, Duration::from_millis(50)).expect("the simulator pairs");
    });
    let mut host = host();
    host.choose("test-notice-actions-sim").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, "erg-link_lost-1", NoticeAction::Pause)
    });
    assert!(matches!(refused, Err(sb_app::AppError::NoticeNotFound(_))));
    assert_eq!(trainer.writes(), &[watts(200)]);
}

fn erg_slots() -> sb_domain::NoticeActionSlots {
    sb_domain::NoticeActionSlots {
        primary: sb_domain::NoticeAction::Pause,
        secondary: Some(sb_domain::NoticeAction::Sim),
    }
}
