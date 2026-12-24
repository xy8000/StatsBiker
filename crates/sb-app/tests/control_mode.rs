//! BE-21 — control mode: start-mode memory, the ramp-aware SIM → ERG target
//! and the refusal paths (WKT-17, WKT-18, DEV-08, §8.8, §9.4, §9.7).
//!
//! What these tests pin:
//! * mode memory is what the workout **started** in, carried or overridden at
//!   Start; a mid-workout switch never rewrites it and the ride header keeps
//!   the start mode (WKT-17, §8.8 rule 4);
//! * SIM → ERG inside a ramp writes the ramp's **momentary** target against
//!   the effective FTP in force and never resets the ramp's elapsed position
//!   (§8.8 rule 1, WKT-19);
//! * a SIM → ERG write that is not taken keeps the switch and runs the
//!   ordinary §9.4 retry ladder: transient → retries through the tick, silent
//!   until the ladder is exhausted; permanent → `warned` and the §9.7 notice
//!   follows — the switch itself is never retried as a mode change;
//! * an ERG → SIM release that the trainer refuses leaves the ride in ERG and
//!   records nothing;
//! * ERG → SIM needs a control channel: with no device or a read-only trainer
//!   there is nothing to release, so the switch sends no write and the ride
//!   enters SIM;
//! * a trainer without simulation control refuses SIM with the reason and
//!   stays in ERG, the notice `Sim` slot included;
//! * a planned ride on a record-only ride (no device DEV-05, read-only trainer
//!   DEV-01) switches to ERG as a record-only mode change like the free ride:
//!   the plan target is visible, nothing is written, `enforcing` stays false
//!   and one `ModeSwitch` row is recorded (WKT-18, §8.8).

use sb_app::{
    AppError, SIM_UNSUPPORTED_REASON, SessionHost, SessionPorts, SessionSettings, SessionSnapshot,
    WorkoutLibrary,
};
use sb_domain::{
    ControlMode, Fault, InterventionKind, NoticeCause, PauseEvent, Sample, Segment, SegmentKind,
    SetpointState, StartModeSource, Target, TargetSpec, TemplatePart, Watt, WorkoutId,
    WorkoutTemplate,
};
use sb_ports::{Capabilities, PortError};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn fake_trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    })
}

fn steady_segment(label: &str, percent: u16) -> Segment {
    Segment {
        kind: SegmentKind::Work,
        label: label.to_owned(),
        duration_s: 600,
        target: TargetSpec::Power(Target::PercentFtp(percent)),
        cadence_rpm: None,
    }
}

/// Two ten-minute steady blocks at 100 % and 80 % FTP: 200 W and 160 W at the
/// default 200 W FTP.
fn steady_template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-control-steady").unwrap(),
        "Control Mode Steady",
        "Two ten-minute blocks at 100 % and 80 % FTP.",
        false,
        None,
        vec![
            TemplatePart::Segment(steady_segment("Hundred", 100)),
            TemplatePart::Segment(steady_segment("Eighty", 80)),
        ],
    )
    .unwrap()
}

/// One ten-minute ramp from 50 % to 100 % FTP: 100 W to 200 W at 200 W base,
/// 150 W halfway through.
fn ramp_template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-control-ramp").unwrap(),
        "Control Mode Ramp",
        "Ten-minute ramp from 50 % to 100 % FTP.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Warmup,
            label: "Ramp".into(),
            duration_s: 600,
            target: TargetSpec::Ramp {
                from: Target::PercentFtp(50),
                to: Target::PercentFtp(100),
            },
            cadence_rpm: None,
        })],
    )
    .unwrap()
}

fn host_with(template: WorkoutTemplate, settings: SessionSettings) -> SessionHost {
    SessionHost::new(WorkoutLibrary::new([template]).unwrap(), settings)
}

fn steady_host() -> SessionHost {
    host_with(steady_template(), SessionSettings::default())
}

fn with_ports<R>(
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    action: impl FnOnce(&mut SessionPorts<'_>) -> R,
) -> R {
    let mut ports = SessionPorts::new(trainer, log, clock);
    action(&mut ports)
}

fn switch(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    mode: ControlMode,
) -> Result<SessionSnapshot, AppError> {
    with_ports(trainer, log, clock, |ports| {
        host.set_control_mode(ports, mode)
    })
}

fn snapshot(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> SessionSnapshot {
    with_ports(trainer, log, clock, |ports| host.snapshot(ports))
}

fn mode_switches(log: &InMemoryLog, ride: &sb_domain::RideId) -> Vec<ControlMode> {
    log.interventions
        .iter()
        .filter(|(id, _)| id == ride)
        .filter_map(|(_, row)| match row.kind {
            InterventionKind::ModeSwitch { to } => Some(to),
            _ => None,
        })
        .collect()
}

#[test]
fn the_start_mode_is_the_memory_and_a_switch_never_rewrites_it() {
    // Carried mode ERG: the ride starts in ERG and the memory stays ERG even
    // after a switch to SIM.
    let mut host = steady_host();
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let ride = running.ride_id.clone().expect("GO opens the ride");
    assert_eq!(
        host.start_mode(),
        Some((ControlMode::Erg, StartModeSource::Carried))
    );
    assert_eq!(host.settings().control_mode, ControlMode::Erg);
    let sim = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim).unwrap();
    assert_eq!(sim.control_mode, ControlMode::Sim);
    assert_eq!(
        host.start_mode(),
        Some((ControlMode::Erg, StartModeSource::Carried)),
        "a switch changes the ride, not what it started in"
    );
    assert_eq!(
        host.settings().control_mode,
        ControlMode::Erg,
        "a switch writes no mode memory (WKT-17, §8.8 rule 4)"
    );
    let header = log
        .headers
        .iter()
        .find(|header| header.ride_id == ride)
        .expect("the header was written at start");
    assert_eq!(header.start_mode, ControlMode::Erg);
    assert_eq!(header.start_mode_source, StartModeSource::Carried);

    // A pre-start override to SIM: the ride starts in SIM and the memory
    // follows the start mode, not the carried one.
    let mut host = steady_host();
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    host.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.go_with_mode(ports, Some(ControlMode::Sim))
    })
    .unwrap();
    let ride = running.ride_id.clone().expect("GO opens the ride");
    assert_eq!(
        host.start_mode(),
        Some((ControlMode::Sim, StartModeSource::Override))
    );
    assert_eq!(
        host.settings().control_mode,
        ControlMode::Sim,
        "the started mode is the memory"
    );
    let header = log
        .headers
        .iter()
        .find(|header| header.ride_id == ride)
        .unwrap();
    assert_eq!(header.start_mode, ControlMode::Sim);
    assert_eq!(header.start_mode_source, StartModeSource::Override);

    // Switching back to ERG does not undo the started-in-SIM memory.
    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg).unwrap();
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert_eq!(
        host.settings().control_mode,
        ControlMode::Sim,
        "started in SIM, finished in ERG: remembered as SIM"
    );
    assert_eq!(
        host.start_mode(),
        Some((ControlMode::Sim, StartModeSource::Override))
    );
    assert_eq!(
        log.headers
            .iter()
            .find(|header| header.ride_id == ride)
            .unwrap()
            .start_mode,
        ControlMode::Sim,
        "the stored start mode is unchanged by the switch"
    );

    // The next workout carries SIM from the memory and records it as carried.
    let mut next = host_with(
        steady_template(),
        SessionSettings::default().with_control_mode(ControlMode::Sim),
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    next.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| next.go(ports)).unwrap();
    assert_eq!(running.control_mode, ControlMode::Sim);
    let header = &log.headers[0];
    assert_eq!(header.start_mode, ControlMode::Sim);
    assert_eq!(
        header.start_mode_source,
        StartModeSource::Carried,
        "the memory carries into the next Start"
    );
}

#[test]
fn sim_to_erg_inside_a_ramp_writes_the_momentary_target_and_keeps_the_position() {
    let mut host = host_with(ramp_template(), SessionSettings::default());
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-ramp").unwrap();

    // Start in SIM: one release, no setpoint write; the ramp's target is the
    // displayed reference.
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.go_with_mode(ports, Some(ControlMode::Sim))
    })
    .unwrap();
    assert_eq!(running.control_mode, ControlMode::Sim);
    assert!(trainer.writes.is_empty());
    assert_eq!(trainer.releases, 1);

    // 300 s into the 600 s ramp: the midpoint of 100 → 200 W is 150 W.
    for _ in 0..300 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    }
    let before = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(before.elapsed_ms, 300_000);
    assert_eq!(
        before.target_w,
        Some(watts(150)),
        "the reference at the midpoint"
    );
    assert!(trainer.writes.is_empty(), "SIM writes nothing in the ramp");

    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg).unwrap();
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert_eq!(
        erg.elapsed_ms, 300_000,
        "the ramp's elapsed position is kept"
    );
    assert_eq!(erg.target_w, Some(watts(150)));
    assert_eq!(erg.written_target_w, Some(watts(150)));
    assert_eq!(erg.setpoint, SetpointState::Requested);
    assert_eq!(
        trainer.writes,
        vec![watts(150)],
        "a switch inside a ramp writes the momentary target, not the ramp start"
    );

    // 60 s further into the ramp: 360 s from the start of 600 → 60 % of the
    // 100 W span on top of 100 W = 160 W. The ramp continues from where it
    // was; it was not reset to its 100 W start.
    for _ in 0..60 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    }
    let after = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(after.elapsed_ms, 360_000);
    assert_eq!(
        after.block_index,
        Some(0),
        "the switch did not move the block cursor"
    );
    assert_eq!(after.target_w, Some(watts(160)));
    assert_eq!(trainer.writes.last(), Some(&watts(160)));
    assert!(
        trainer.writes.iter().all(|written| written.value() >= 150),
        "no write jumped back to the ramp start after the switch: {:?}",
        trainer.writes
    );
    let ride = erg.ride_id.expect("ride id");
    assert_eq!(
        mode_switches(&log, &ride),
        vec![ControlMode::Erg],
        "one ModeSwitch intervention for the one switch"
    );
}

#[test]
fn a_transient_sim_to_erg_refusal_keeps_the_switch_and_retries_through_the_tick() {
    let mut host = steady_host();
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let ride = running.ride_id.clone().unwrap();
    assert_eq!(trainer.writes, vec![watts(200)]);

    // ERG → SIM at 2 s, then a transient refusal on the way back.
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim).unwrap();
    assert_eq!(trainer.releases, 1);

    trainer.fail_next = Some(PortError::Timeout(2_000));
    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg).unwrap();
    assert_eq!(erg.control_mode, ControlMode::Erg, "the switch is in force");
    assert_eq!(erg.elapsed_ms, 2_000, "the clock did not move");
    assert_eq!(erg.setpoint, SetpointState::Retrying);
    assert!(erg.enforcing);
    assert_eq!(erg.target_w, Some(watts(200)));
    assert_eq!(
        erg.written_target_w, None,
        "the refused write is not a written target"
    );
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "only GO wrote before the refusal"
    );
    assert_eq!(
        mode_switches(&log, &ride),
        vec![ControlMode::Sim, ControlMode::Erg],
        "the refused write still records the one switch"
    );

    // Not yet due at 400 ms: the ladder's backoff is 500 ms.
    clock.advance_ms(400);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "nothing is written before the backoff elapses"
    );

    // At 500 ms the ordinary retry writes the identical target and the
    // machine settles on the target in force.
    clock.advance_ms(100);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(
        trainer.writes,
        vec![watts(200), watts(200)],
        "the ladder re-wrote the identical target"
    );
    let after = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(after.control_mode, ControlMode::Erg);
    assert_eq!(after.setpoint, SetpointState::Applied);
    assert_eq!(after.written_target_w, Some(watts(200)));
    assert_eq!(
        mode_switches(&log, &ride),
        vec![ControlMode::Sim, ControlMode::Erg],
        "the switch itself was never retried as a mode change"
    );
    let attempts = host.setpoint_attempts();
    assert_eq!(
        attempts.len(),
        3,
        "GO, the refused switch write and its retry"
    );
    assert_eq!(attempts[1].write, 1);
    assert_eq!(attempts[2].write, 2);
    assert!(
        host.notices().is_empty(),
        "a repaired transient refusal is not a notice"
    );
}

#[test]
fn a_permanent_sim_to_erg_refusal_keeps_erg_warns_and_raises_the_notice() {
    let mut host = steady_host();
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let ride = running.ride_id.clone().unwrap();
    switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim).unwrap();

    trainer.fail_next = Some(PortError::Rejected {
        code: 2,
        permanent: true,
    });
    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg).unwrap();
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert_eq!(erg.setpoint, SetpointState::Warned);
    assert!(!erg.enforcing, "a warned target is not enforced");
    assert_eq!(erg.written_target_w, None);
    let notices = host.notices();
    assert_eq!(
        notices.len(),
        1,
        "the §9.7 notice follows the permanent refusal"
    );
    assert_eq!(
        notices[0].cause,
        NoticeCause::Fault(Fault::InvalidParameter)
    );
    assert!(
        matches!(
            notices[0].action_slots(),
            Some([sb_domain::NoticeAction::Pause, sb_domain::NoticeAction::Sim])
        ),
        "a permanent write refusal raises the actionable notice"
    );

    // The switch is not retried as a mode change: the following ticks write
    // nothing for the steady block and record no second ModeSwitch row.
    for _ in 0..5 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    }
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "a permanent refusal does not retry the identical write"
    );
    assert_eq!(
        mode_switches(&log, &ride),
        vec![ControlMode::Sim, ControlMode::Erg],
        "one switch row, never one per tick"
    );
    let attempts = host.setpoint_attempts();
    assert_eq!(attempts.len(), 2, "GO and the one refused switch write");
    assert!(matches!(
        attempts[1].outcome,
        sb_domain::AttemptOutcome::Refused {
            code: Some(2),
            permanent: true
        }
    ));
    assert_eq!(
        snapshot(&mut host, &mut trainer, &mut log, &clock).control_mode,
        ControlMode::Erg
    );
}

#[test]
fn an_erg_to_sim_release_refusal_keeps_erg_and_records_nothing() {
    let mut host = steady_host();
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let ride = running.ride_id.clone().unwrap();

    trainer.fail_next_release = Some(PortError::Timeout(2_000));
    let refused = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim).unwrap_err();
    assert!(matches!(refused, AppError::Port(PortError::Timeout(2_000))));
    assert_eq!(trainer.releases, 0, "no release was sent");
    let still = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(
        still.control_mode,
        ControlMode::Erg,
        "a refused release stays in ERG"
    );
    assert_eq!(still.setpoint, SetpointState::Requested);
    assert_eq!(
        still.written_target_w,
        Some(watts(200)),
        "the target is still enforced"
    );
    assert!(
        mode_switches(&log, &ride).is_empty(),
        "a refused switch leaves no ModeSwitch row"
    );

    // The retry of the switch sends the one release and records one row.
    let sim = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim).unwrap();
    assert_eq!(sim.control_mode, ControlMode::Sim);
    assert_eq!(trainer.releases, 1);
    assert_eq!(mode_switches(&log, &ride), vec![ControlMode::Sim]);
}

#[test]
fn a_trainer_without_simulation_control_refuses_sim_and_stays_in_erg() {
    let capabilities = Capabilities {
        control: true,
        simulation: false,
        power: true,
        cadence: true,
        ..Capabilities::default()
    };
    let mut host = host_with(steady_template(), SessionSettings::default())
        .with_trainer_capabilities(&capabilities);
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let ride = running.ride_id.clone().unwrap();

    let refused = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim).unwrap_err();
    assert_eq!(
        refused,
        AppError::Port(PortError::Unsupported(SIM_UNSUPPORTED_REASON)),
        "§8.8 rule 5: the refusal names the missing capability"
    );
    assert!(!refused.is_retryable());
    assert_eq!(trainer.releases, 0);
    let still = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(
        still.control_mode,
        ControlMode::Erg,
        "the ride stays in ERG"
    );
    assert!(still.enforcing);
    assert_eq!(still.written_target_w, Some(watts(200)));
    assert!(mode_switches(&log, &ride).is_empty());
}

#[test]
fn the_notice_sim_slot_meets_the_same_capability_check() {
    // A warm-up at 100 W then a work block at 200 W; the boundary write is
    // refused permanently, raising an actionable notice (Pause, Sim slots).
    let template = WorkoutTemplate::new(
        WorkoutId::new("test-control-notice").unwrap(),
        "Control Mode Notice",
        "Warm-up then work; the boundary write is refused.",
        false,
        None,
        vec![
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Warmup,
                label: "Warm-up".into(),
                duration_s: 10,
                target: TargetSpec::Power(Target::PercentFtp(50)),
                cadence_rpm: None,
            }),
            TemplatePart::Segment(steady_segment("Work", 100)),
        ],
    )
    .unwrap();
    let capabilities = Capabilities {
        control: true,
        simulation: false,
        power: true,
        cadence: true,
        ..Capabilities::default()
    };
    let mut host =
        host_with(template, SessionSettings::default()).with_trainer_capabilities(&capabilities);
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-control-notice").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    clock.advance_ms(10_000);
    trainer.fail_next = Some(PortError::Rejected {
        code: 2,
        permanent: true,
    });
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let id = host.notices()[0].id.clone();
    assert_eq!(
        host.notices()[0].action_slots(),
        Some([sb_domain::NoticeAction::Pause, sb_domain::NoticeAction::Sim])
    );

    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, sb_domain::NoticeAction::Sim)
    })
    .unwrap_err();
    assert_eq!(
        refused,
        AppError::Port(PortError::Unsupported(SIM_UNSUPPORTED_REASON))
    );
    assert_eq!(trainer.releases, 0);
    assert_eq!(
        snapshot(&mut host, &mut trainer, &mut log, &clock).control_mode,
        ControlMode::Erg
    );
    assert_eq!(
        host.notices()[0].id,
        id,
        "the notice is not touched by a refused action"
    );
    assert!(
        log.interventions.is_empty(),
        "a refused action records nothing"
    );
}

#[test]
fn a_read_only_trainer_enters_erg_record_only_after_starting_in_sim() {
    // DEV-01: FTMS without Control Point is read-only. A planned ride started
    // in SIM can switch to ERG as a record-only mode change (WKT-18, §8.8):
    // the plan target stays visible, nothing is written and the switch
    // records one ModeSwitch intervention.
    let read_only = FakeTrainer::read_only();
    let mut host = host_with(steady_template(), SessionSettings::default())
        .with_trainer_capabilities(&read_only.capabilities);
    let mut trainer = read_only;
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-steady").unwrap();
    // A record-only ride that started in SIM writes nothing.
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.go_with_mode(ports, Some(ControlMode::Sim))
    })
    .unwrap();
    let ride = running.ride_id.clone().unwrap();
    assert_eq!(running.control_mode, ControlMode::Sim);
    assert!(trainer.writes.is_empty());
    assert_eq!(
        trainer.releases, 0,
        "a read-only trainer takes no control command"
    );

    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg).unwrap();
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert!(!erg.enforcing, "record-only ERG enforces nothing");
    assert_eq!(erg.setpoint, SetpointState::Idle);
    assert_eq!(erg.written_target_w, None);
    assert_eq!(
        erg.target_w,
        Some(watts(200)),
        "the plan target stays the displayed target"
    );
    assert!(
        trainer.writes.is_empty(),
        "no setpoint write reaches a read-only trainer"
    );
    assert_eq!(
        trainer.releases, 0,
        "a read-only trainer takes no control command"
    );
    assert_eq!(mode_switches(&log, &ride), vec![ControlMode::Erg]);

    // A repeated switch to ERG is a no-op: no second row and no write.
    let again = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg).unwrap();
    assert_eq!(again.control_mode, ControlMode::Erg);
    assert!(trainer.writes.is_empty());
    assert_eq!(mode_switches(&log, &ride), vec![ControlMode::Erg]);
}

#[test]
fn a_paused_sim_to_erg_refusal_writes_no_hold_and_resume_restores_the_full_target() {
    let mut host = steady_host();
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let ride = running.ride_id.clone().unwrap();

    // ERG → SIM, pause in SIM (clock frozen, no write), then a transient
    // refusal on the paused SIM → ERG hold.
    switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim).unwrap();
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused.paused);
    assert_eq!(trainer.writes, vec![watts(200)]);

    trainer.fail_next = Some(PortError::Timeout(2_000));
    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg).unwrap();
    assert!(erg.paused, "the switch does not lift the pause");
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert_eq!(erg.setpoint, SetpointState::Retrying);
    assert_eq!(erg.written_target_w, None);
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "the refused hold was not written and GO's target is the only write"
    );
    assert_eq!(
        mode_switches(&log, &ride),
        vec![ControlMode::Sim, ControlMode::Erg]
    );

    // Resume restores the full target immediately; the refused hold never
    // stuck and the 5 s lead-in runs.
    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert!(resumed.in_lead_in);
    assert_eq!(resumed.written_target_w, Some(watts(200)));
    assert_eq!(trainer.writes, vec![watts(200), watts(200)]);
    clock.advance_ms(5_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap(),
        Some(PauseEvent::LeadInComplete)
    );
    let running = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(running.control_mode, ControlMode::Erg);
    assert!(!running.paused);
}

#[test]
fn an_erg_ride_without_a_device_switches_to_sim_with_no_release_write() {
    // DEV-05: no device connected — GO opens a record-only ERG ride and the
    // carried mode is ERG. Operator report 2026-12-20: the mid-workout switch
    // to SIM failed with "no trainer connected".
    let mut host = host_with(steady_template(), SessionSettings::default()).with_no_device();
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let ride = running.ride_id.clone().unwrap();
    assert_eq!(running.control_mode, ControlMode::Erg);
    assert!(!running.enforcing, "no device: the ride records only");
    assert!(trainer.writes.is_empty(), "no setpoint reached a trainer");

    // ERG → SIM with no control channel: nothing to release, the switch is a
    // pure mode change and sends no write at all.
    let sim = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim).unwrap();
    assert_eq!(sim.control_mode, ControlMode::Sim);
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, SetpointState::Idle);
    assert_eq!(sim.written_target_w, None);
    assert_eq!(
        sim.target_w,
        Some(watts(200)),
        "the target stays the displayed reference"
    );
    assert_eq!(
        trainer.releases, 0,
        "there is no control channel to release"
    );
    assert!(trainer.writes.is_empty());
    assert_eq!(mode_switches(&log, &ride), vec![ControlMode::Sim]);

    // SIM → ERG without a control channel is the symmetric record-only mode
    // change (WKT-18, §8.8): the plan target stays visible, nothing is written
    // and one ModeSwitch row records the switch.
    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg).unwrap();
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert!(!erg.enforcing, "record-only ERG enforces nothing");
    assert_eq!(erg.setpoint, SetpointState::Idle);
    assert_eq!(erg.written_target_w, None);
    assert_eq!(
        erg.target_w,
        Some(watts(200)),
        "the target stays the plan's displayed reference"
    );
    assert_eq!(
        trainer.releases, 0,
        "there is still no control channel to release"
    );
    assert!(trainer.writes.is_empty());
    assert_eq!(
        mode_switches(&log, &ride),
        vec![ControlMode::Sim, ControlMode::Erg]
    );

    // A second round trip adds one row per switch and still writes nothing.
    let sim = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim).unwrap();
    assert_eq!(sim.control_mode, ControlMode::Sim);
    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg).unwrap();
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert!(trainer.writes.is_empty());
    assert_eq!(trainer.releases, 0);
    assert_eq!(
        mode_switches(&log, &ride),
        vec![
            ControlMode::Sim,
            ControlMode::Erg,
            ControlMode::Sim,
            ControlMode::Erg
        ]
    );
}

#[test]
fn a_read_only_trainer_switches_from_erg_to_sim_without_a_release() {
    // DEV-01: FTMS without Control Point is read-only. The carried ERG ride
    // records only and holds no setpoint, so switching to SIM releases
    // nothing and takes no control command (operator report 2026-12-20).
    let read_only = FakeTrainer::read_only();
    let mut host = host_with(steady_template(), SessionSettings::default())
        .with_trainer_capabilities(&read_only.capabilities);
    let mut trainer = read_only;
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let ride = running.ride_id.clone().unwrap();
    assert_eq!(
        running.control_mode,
        ControlMode::Erg,
        "the ride started in the carried ERG"
    );
    assert!(!running.enforcing, "a read-only trainer enforces nothing");
    assert_eq!(trainer.releases, 0);

    let sim = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim).unwrap();
    assert_eq!(sim.control_mode, ControlMode::Sim);
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, SetpointState::Idle);
    assert_eq!(sim.written_target_w, None);
    assert_eq!(
        trainer.releases, 0,
        "a read-only trainer takes no control command"
    );
    assert!(trainer.writes.is_empty());
    assert_eq!(mode_switches(&log, &ride), vec![ControlMode::Sim]);

    // Back to ERG is the symmetric record-only mode change (WKT-18, §8.8):
    // the plan target stays visible, no write reaches the trainer and one
    // ModeSwitch row records the switch.
    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg).unwrap();
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert!(!erg.enforcing, "a read-only trainer enforces nothing");
    assert_eq!(erg.setpoint, SetpointState::Idle);
    assert_eq!(erg.written_target_w, None);
    assert_eq!(erg.target_w, Some(watts(200)));
    assert!(
        trainer.writes.is_empty(),
        "no setpoint write reaches a read-only trainer"
    );
    assert_eq!(trainer.releases, 0, "the switch sent no control command");
    assert_eq!(
        mode_switches(&log, &ride),
        vec![ControlMode::Sim, ControlMode::Erg]
    );
}

/// One record-only planned ride (DEV-05 no device) driven for twelve 1 Hz
/// steps with the given switch schedule; returns the per-step observations,
/// the stored sample log, the intervention rows and the plan checksum.
fn run_record_only_planned_ride(
    schedule: &[(usize, ControlMode)],
) -> (
    Vec<(i64, Option<Watt>, usize)>,
    Vec<Sample>,
    Vec<InterventionKind>,
    String,
) {
    let mut host = host_with(steady_template(), SessionSettings::default()).with_no_device();
    let mut trainer = fake_trainer().with_samples(12);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let ride = running.ride_id.clone().unwrap();
    assert_eq!(running.control_mode, ControlMode::Erg);
    assert!(!running.enforcing);
    let checksum = running
        .plan
        .as_ref()
        .map(|plan| plan.checksum().to_string())
        .expect("the plan is in memory");

    let mut observations = Vec::new();
    let mut mode = ControlMode::Erg;
    for step in 1..=12usize {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
        let pumped =
            with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap();
        assert_eq!(pumped, 1, "one sample per step");
        for &(_, to) in schedule.iter().filter(|(at, _)| *at == step) {
            let after = switch(&mut host, &mut trainer, &mut log, &clock, to).unwrap();
            mode = to;
            assert_eq!(after.control_mode, to);
            assert!(!after.enforcing, "record-only ERG enforces nothing");
            assert_eq!(after.setpoint, SetpointState::Idle);
            assert_eq!(after.written_target_w, None);
            assert_eq!(after.target_w, Some(watts(200)));
        }
        let after = snapshot(&mut host, &mut trainer, &mut log, &clock);
        assert_eq!(after.control_mode, mode);
        assert_eq!(
            after.plan.as_ref().map(|plan| plan.checksum().to_string()),
            Some(checksum.clone()),
            "a switch leaves the plan checksum untouched"
        );
        observations.push((
            after.elapsed_ms,
            after.target_w,
            after.block_index.unwrap_or(usize::MAX),
        ));
    }
    assert!(trainer.writes.is_empty(), "a record-only ride never writes");
    assert_eq!(
        trainer.releases, 0,
        "there is no control channel to release"
    );
    let samples = log
        .samples
        .iter()
        .find(|(id, _)| *id == ride)
        .map(|(_, samples)| samples.clone())
        .expect("the ride has a sample log");
    let interventions = log
        .interventions
        .iter()
        .filter(|(id, _)| *id == ride)
        .map(|(_, row)| row.kind.clone())
        .collect();
    (observations, samples, interventions, checksum)
}

#[test]
fn a_record_only_planned_round_trip_disturbs_neither_record_nor_clock() {
    // DEV-05: a planned ride started without a trainer in ERG round-trips
    // ERG → SIM → ERG → SIM → ERG as a record-only mode change. Against a ride
    // with no switches on the same script, the sample log, the clock and the
    // plan target are identical and only the ModeSwitch rows differ (WKT-18,
    // §8.8, NFR-58).
    let control = run_record_only_planned_ride(&[]);
    let (control_observations, control_samples, control_interventions, control_checksum) = control;
    assert!(control_interventions.is_empty());
    assert_eq!(control_samples.len(), 12);

    let schedule = [
        (2, ControlMode::Sim),
        (4, ControlMode::Erg),
        (7, ControlMode::Sim),
        (10, ControlMode::Erg),
    ];
    let (switched, switched_samples, switched_interventions, switched_checksum) =
        run_record_only_planned_ride(&schedule);

    assert_eq!(switched_checksum, control_checksum);
    assert_eq!(
        switched_samples, control_samples,
        "the round trip drops no sample and rewrites no sample"
    );
    assert_eq!(
        switched, control_observations,
        "the switch moves neither the clock, the block nor the displayed target"
    );
    let switches: Vec<ControlMode> = switched_interventions
        .iter()
        .filter_map(|kind| match kind {
            InterventionKind::ModeSwitch { to } => Some(*to),
            _ => None,
        })
        .collect();
    assert_eq!(
        switches,
        vec![
            ControlMode::Sim,
            ControlMode::Erg,
            ControlMode::Sim,
            ControlMode::Erg
        ],
        "exactly one ModeSwitch row per switch"
    );
    assert_eq!(
        switched_interventions.len(),
        4,
        "the round trip records nothing but the four ModeSwitch rows"
    );
}

#[test]
fn a_record_only_sim_to_erg_during_pause_stays_paused_and_writes_nothing() {
    // WKT-18, §8.8, LIVE-12: SIM → ERG on a paused record-only planned ride is
    // a mode change only — the pause stays, there is no 20 % hold write, the
    // plan target stays displayed and resume's 5 s lead-in writes nothing.
    let mut host = host_with(steady_template(), SessionSettings::default()).with_no_device();
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let ride = running.ride_id.clone().unwrap();
    switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim).unwrap();

    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused.paused);
    assert!(trainer.writes.is_empty());

    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg).unwrap();
    assert!(erg.paused, "the switch does not lift the pause");
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert!(!erg.enforcing);
    assert_eq!(erg.setpoint, SetpointState::Idle);
    assert_eq!(erg.written_target_w, None);
    assert_eq!(
        erg.target_w,
        Some(watts(200)),
        "the plan target stays, not a 20 % pause hold"
    );
    assert!(trainer.writes.is_empty());
    assert_eq!(trainer.releases, 0);
    assert_eq!(
        mode_switches(&log, &ride),
        vec![ControlMode::Sim, ControlMode::Erg]
    );

    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert!(resumed.in_lead_in, "resume runs the 5 s lead-in");
    assert_eq!(resumed.written_target_w, None);
    assert!(
        trainer.writes.is_empty(),
        "resume writes nothing record-only"
    );
    clock.advance_ms(5_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap(),
        Some(PauseEvent::LeadInComplete)
    );
    let running = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(running.control_mode, ControlMode::Erg);
    assert!(!running.paused);
    assert_eq!(running.written_target_w, None);
    assert!(trainer.writes.is_empty());
}

#[test]
fn a_record_only_planned_ride_steps_the_scale_and_next_without_writes() {
    // WKT-29, WKT-12 on a record-only ERG planned ride after the round trip:
    // the scale step and Next move the displayed target and record their
    // interventions, while no write reaches a trainer (WKT-18, §8.8).
    let mut host = host_with(steady_template(), SessionSettings::default()).with_no_device();
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-control-steady").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let ride = running.ride_id.clone().unwrap();
    switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim).unwrap();
    switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg).unwrap();

    let stepped = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 1)
    })
    .unwrap();
    assert_eq!(stepped.scale_percent, 101);
    assert_eq!(
        stepped.target_w,
        Some(watts(202)),
        "100 % of 200 W at 101 % is 202 W"
    );
    assert_eq!(stepped.written_target_w, None);
    assert!(trainer.writes.is_empty());

    let next = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    assert_eq!(next.block_index, Some(1));
    assert_eq!(
        next.target_w,
        Some(watts(162)),
        "80 % of 200 W at 101 % is 161.6 W → 162 W"
    );
    assert_eq!(next.written_target_w, None);
    assert!(trainer.writes.is_empty());
    assert_eq!(trainer.releases, 0);

    let kinds: Vec<InterventionKind> = log
        .interventions
        .iter()
        .filter(|(id, _)| *id == ride)
        .map(|(_, row)| row.kind.clone())
        .collect();
    assert_eq!(kinds.len(), 4);
    assert!(matches!(
        kinds[0],
        InterventionKind::ModeSwitch {
            to: ControlMode::Sim
        }
    ));
    assert!(matches!(
        kinds[1],
        InterventionKind::ModeSwitch {
            to: ControlMode::Erg
        }
    ));
    assert!(matches!(
        kinds[2],
        InterventionKind::ScaleStep { step_count: 1, .. }
    ));
    assert!(matches!(kinds[3], InterventionKind::NextBlock));
}
