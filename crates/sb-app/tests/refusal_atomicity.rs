//! A refused trainer write changes nothing.
//!
//! `RideCore` writes to the trainer port, and that write can be refused
//! (`PortError`). The domain state — paused, the frozen clock, the resume
//! lead-in, the setpoint machine — must be committed only once the trainer
//! acknowledged the write, so a refused `pause`, `resume`, `step_scale` or
//! `next_block` leaves the ride exactly where it was and records no
//! intervention row.
//!
//! What the tests pin:
//! * the snapshot of a running ride (`paused`, `in_lead_in`, `setpoint`,
//!   `elapsed_ms`, `written_target_w`, `target_w`, `block_index`,
//!   `scale_percent`, `effective_ftp`) is unchanged by a refused command, and
//!   the ride clock keeps running (a refused pause does not freeze it);
//! * no `Pause`, `Resume`, `ScaleStep` or `NextBlock` row is appended;
//! * the same refusal at the `RideCore` level leaves the
//!   setpoint machine's target and state untouched — nothing stays
//!   `requested` that the trainer never received — while a SIM → ERG switch
//!   refused at the write stays in ERG and hands the write to the ordinary
//!   §9.4 retry ladder (the switch itself is never retried as a mode change).

use sb_app::{
    AppError, SessionHost, SessionPorts, SessionSettings, SessionSnapshot, TargetWriteOutcome,
    WorkoutLibrary,
};
use sb_domain::{
    ControlMode, InterventionKind, Millis, RideId, Segment, SegmentKind, SetpointState, Target,
    TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ports::{Capabilities, PortError};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    })
}

fn segment(label: &str, percent: u16) -> Segment {
    Segment {
        kind: SegmentKind::Work,
        label: label.to_owned(),
        duration_s: 600,
        target: TargetSpec::Power(Target::PercentFtp(percent)),
        cadence_rpm: None,
    }
}

/// Work 10 min at 100 % FTP, then work 10 min at 80 %: 200 W and 160 W at the
/// default 200 W FTP, 210 W and 168 W at a 105 % scale.
fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-refusal").unwrap(),
        "Refusal Test",
        "Two ten-minute blocks at 100 % and 80 % FTP.",
        false,
        None,
        vec![
            TemplatePart::Segment(segment("Hundred", 100)),
            TemplatePart::Segment(segment("Eighty", 80)),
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

fn with_ports<R>(
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    call: impl FnOnce(&mut SessionPorts<'_>) -> R,
) -> R {
    let mut ports = SessionPorts::new(trainer, log, clock);
    call(&mut ports)
}

fn go(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> SessionSnapshot {
    host.choose("test-refusal").unwrap();
    with_ports(trainer, log, clock, |ports| host.go(ports)).unwrap()
}

fn interventions(log: &InMemoryLog, ride: &RideId) -> Vec<(i64, u32, InterventionKind)> {
    log.interventions
        .iter()
        .filter(|(id, _)| id == ride)
        .map(|(_, row)| (row.at.as_millis(), row.block_index, row.kind.clone()))
        .collect()
}

/// The observable ride state a refused command must leave byte-identical
/// (the live read model is excluded: it carries the per-poll signals).
fn assert_ride_state_eq(before: &SessionSnapshot, after: &SessionSnapshot, context: &str) {
    assert_eq!(after.paused, before.paused, "{context}: paused");
    assert_eq!(after.in_lead_in, before.in_lead_in, "{context}: in_lead_in");
    assert_eq!(after.setpoint, before.setpoint, "{context}: setpoint");
    assert_eq!(after.enforcing, before.enforcing, "{context}: enforcing");
    assert_eq!(
        after.written_target_w, before.written_target_w,
        "{context}: written_target_w"
    );
    assert_eq!(after.target_w, before.target_w, "{context}: target_w");
    assert_eq!(
        after.block_index, before.block_index,
        "{context}: block_index"
    );
    assert_eq!(
        after.scale_percent, before.scale_percent,
        "{context}: scale_percent"
    );
    assert_eq!(
        after.effective_ftp, before.effective_ftp,
        "{context}: effective_ftp"
    );
    assert_eq!(
        after.control_mode, before.control_mode,
        "{context}: control_mode"
    );
    assert_eq!(
        after.can_scale_up, before.can_scale_up,
        "{context}: can_scale_up"
    );
    assert_eq!(
        after.can_scale_down, before.can_scale_down,
        "{context}: can_scale_down"
    );
}

fn assert_refused(result: Result<SessionSnapshot, AppError>, context: &str) {
    let error = result.expect_err(context);
    assert!(
        matches!(error, AppError::Port(PortError::Timeout(2_000))),
        "{context}: expected the trainer timeout, got {error:?}"
    );
}

#[test]
fn a_refused_write_leaves_the_running_ride_unchanged_and_records_nothing() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    let running = go(&mut host, &mut trainer, &mut log, &clock);
    let ride = running.ride_id.clone().expect("GO opens the ride");
    assert_eq!(running.written_target_w, Some(watts(200)));
    assert_eq!(running.setpoint, SetpointState::Requested);

    // --- pause refused -----------------------------------------------------
    // 12 s into block 0 the athlete taps Pause and the trainer refuses the
    // 20 % step-down. The ride must stay running: not paused, the clock not
    // frozen, the setpoint not diverted, the last acknowledged target still
    // 200 W, and no Pause row.
    clock.advance_ms(12_000);
    let before_pause = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports));
    assert_refused(refused, "the trainer refuses the pause step-down");
    clock.advance_ms(1_000);
    let after_pause = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_ride_state_eq(&before_pause, &after_pause, "pause");
    assert!(
        !after_pause.paused,
        "a refused pause does not mark the ride paused"
    );
    assert_eq!(
        after_pause.elapsed_ms,
        before_pause.elapsed_ms + 1_000,
        "a refused pause does not freeze the clock"
    );
    assert!(
        interventions(&log, &ride).is_empty(),
        "a refused pause writes no intervention row"
    );

    // The ride is still usable: the next pause succeeds and records its row.
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused.paused);
    assert_eq!(paused.elapsed_ms, 13_000);
    assert_eq!(paused.written_target_w, Some(watts(40)));
    assert_eq!(
        interventions(&log, &ride),
        vec![(13_000, 0, InterventionKind::Pause)]
    );

    // --- resume refused ----------------------------------------------------
    // 2 s into the pause the athlete taps Continue and the trainer refuses
    // the full target. The ride must stay paused with no lead-in running, the
    // setpoint still diverted, the last acknowledged target still 40 W, and
    // no Resume row.
    let before_resume = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    clock.advance_ms(2_000);
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports));
    assert_refused(refused, "the trainer refuses the resume target");
    let after_resume = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_ride_state_eq(&before_resume, &after_resume, "resume");
    assert!(after_resume.paused, "a refused resume stays paused");
    assert!(
        !after_resume.in_lead_in,
        "a refused resume starts no lead-in"
    );
    assert_eq!(after_resume.setpoint, SetpointState::Diverted);
    assert_eq!(after_resume.written_target_w, Some(watts(40)));
    assert_eq!(after_resume.elapsed_ms, 13_000, "ride time still frozen");
    assert_eq!(
        interventions(&log, &ride),
        vec![(13_000, 0, InterventionKind::Pause)],
        "a refused resume writes no intervention row"
    );

    // The next Continue succeeds: full target restored, lead-in starts.
    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert!(!resumed.paused);
    assert!(resumed.in_lead_in);
    assert_eq!(resumed.written_target_w, Some(watts(200)));
    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    clock.advance_ms(1_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports)).elapsed_ms,
        14_000
    );

    // --- step_scale refused ------------------------------------------------
    // +5 % would write 210 W; the trainer refuses it. The scale stays at
    // 100 %, the target at 200 W, the setpoint untouched, and no ScaleStep
    // row is written.
    let before_scale = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 5)
    });
    assert_refused(refused, "the trainer refuses the scaled target");
    let after_scale = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_ride_state_eq(&before_scale, &after_scale, "step_scale");
    assert_eq!(after_scale.scale_percent, 100);
    assert_eq!(after_scale.target_w, Some(watts(200)));
    assert_eq!(after_scale.elapsed_ms, before_scale.elapsed_ms);
    assert_eq!(
        interventions(&log, &ride).len(),
        2,
        "a refused scale step writes no intervention row"
    );

    // --- next_block refused ------------------------------------------------
    // Next would write block 1's 160 W; the trainer refuses it. The block
    // does not move, its start time does not reset, the target stays 200 W,
    // and no NextBlock row is written.
    let before_next = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    });
    assert_refused(refused, "the trainer refuses the next block target");
    let after_next = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_ride_state_eq(&before_next, &after_next, "next_block");
    assert_eq!(after_next.block_index, Some(0));
    assert_eq!(after_next.target_w, Some(watts(200)));
    assert_eq!(after_next.elapsed_ms, before_next.elapsed_ms);
    assert_eq!(
        interventions(&log, &ride).len(),
        2,
        "a refused Next writes no intervention row"
    );

    // And the ride is still healthy: both commands succeed on the retry.
    let scaled = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 5)
    })
    .unwrap();
    assert_eq!(scaled.scale_percent, 105);
    assert_eq!(scaled.written_target_w, Some(watts(210)));
    let next = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    assert_eq!(next.block_index, Some(1));
    assert_eq!(next.written_target_w, Some(watts(168)));
    assert_eq!(
        interventions(&log, &ride),
        vec![
            (13_000, 0, InterventionKind::Pause),
            (13_000, 0, InterventionKind::Resume { lead_in_ms: 5_000 }),
            (
                14_000,
                0,
                InterventionKind::ScaleStep {
                    step_count: 5,
                    effective_ftp_w: watts(210),
                }
            ),
            (14_000, 1, InterventionKind::NextBlock),
        ]
    );
}

#[test]
fn a_refused_write_leaves_the_setpoint_machine_and_pause_rule_untouched() {
    let mut trainer = trainer();
    let clock = ManualClock::new(EPOCH_MS);
    let mut ride = sb_app::RideCore::open_with_mode(
        &clock,
        RideId::new("ride-refusal-0001").unwrap(),
        ControlMode::Erg,
    );

    let at = ride.ride_time(&clock);
    ride.write_target(&mut trainer, watts(200), at).unwrap();
    assert_eq!(ride.setpoint().state(), SetpointState::Requested);
    assert_eq!(ride.setpoint().target(), Some(watts(200)));
    let writes_before = ride.setpoint().writes();

    // A refused target write keeps the previous target and ladder position:
    // nothing stays `requested` that the trainer never received.
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let at = ride.ride_time(&clock);
    let refused = ride.write_target(&mut trainer, watts(220), at).unwrap_err();
    assert!(matches!(refused, AppError::Port(PortError::Timeout(2_000))));
    assert_eq!(ride.setpoint().state(), SetpointState::Requested);
    assert_eq!(
        ride.setpoint().target(),
        Some(watts(200)),
        "the setpoint machine still holds the acknowledged target"
    );
    assert_eq!(ride.setpoint().writes(), writes_before);

    // A refused pause leaves the ride running and the clock unfrozen.
    clock.advance_ms(5_000);
    let ride_time_before = ride.ride_time(&clock);
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let refused = ride.pause(&mut trainer, &clock).unwrap_err();
    assert!(matches!(refused, AppError::Port(PortError::Timeout(2_000))));
    assert!(!ride.is_paused());
    assert!(!ride.in_lead_in());
    assert!(!ride.suppresses_prompts());
    assert_eq!(ride.setpoint().state(), SetpointState::Requested);
    assert_eq!(ride.setpoint().target(), Some(watts(200)));
    assert_eq!(ride.setpoint().diverted(), None);
    clock.advance_ms(1_000);
    assert!(
        ride.ride_time(&clock) > ride_time_before,
        "a refused pause does not freeze the ride clock"
    );

    // A successful pause commits the 20 % hold and the diversion.
    assert_eq!(ride.pause(&mut trainer, &clock).unwrap(), watts(40));
    assert!(ride.is_paused());
    assert_eq!(ride.setpoint().state(), SetpointState::Diverted);
    assert_eq!(ride.setpoint().target(), Some(watts(200)));
    let frozen = ride.ride_time(&clock);

    // A refused resume keeps the pause: still paused, no lead-in, the
    // setpoint still diverted and the target still the resume value.
    clock.advance_ms(2_000);
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let refused = ride.resume(&mut trainer, &clock).unwrap_err();
    assert!(matches!(refused, AppError::Port(PortError::Timeout(2_000))));
    assert!(ride.is_paused());
    assert!(!ride.in_lead_in());
    assert_eq!(ride.lead_in_remaining_ms(&clock), 0);
    assert_eq!(ride.setpoint().state(), SetpointState::Diverted);
    assert_eq!(ride.setpoint().target(), Some(watts(200)));
    assert_eq!(ride.ride_time(&clock), frozen);

    // The retry commits the resume: full target, lead-in running.
    assert_eq!(
        ride.resume(&mut trainer, &clock).unwrap().target,
        watts(200)
    );
    assert!(!ride.is_paused());
    assert!(ride.in_lead_in());
    assert_eq!(ride.setpoint().state(), SetpointState::Requested);
    assert_eq!(ride.lead_in_remaining_ms(&clock), 5_000);
}

#[test]
fn a_refused_sim_to_erg_switch_stays_in_erg_and_runs_the_retry_ladder() {
    let mut trainer = trainer();
    let clock = ManualClock::new(EPOCH_MS);
    // A SIM ride starts with a release; the target stays the displayed
    // reference and the setpoint machine sits idle.
    let ride_id = RideId::new("ride-refusal-sim").unwrap();
    let mut core = sb_app::RideCore::open_with_mode(&clock, ride_id, ControlMode::Sim);
    core.start_in_sim(&mut trainer, watts(200)).unwrap();
    assert_eq!(core.mode(), ControlMode::Sim);
    assert_eq!(core.setpoint().state(), SetpointState::Idle);

    // SIM → ERG is refused at the write: the switch itself is never retried as
    // a mode change (§8.8) — the ride is in ERG and the refusal runs the
    // ordinary §9.4 ladder from `retrying` with the identical target.
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let at = core.ride_time(&clock);
    let (written, outcome) = core.enter_erg(&mut trainer, watts(200), at).unwrap();
    assert_eq!(written, watts(200), "the current target stays the target");
    assert!(
        matches!(outcome, TargetWriteOutcome::Retrying { .. }),
        "a transient refusal schedules the ladder: {outcome:?}"
    );
    assert_eq!(core.mode(), ControlMode::Erg, "the switch took effect");
    assert_eq!(core.setpoint().state(), SetpointState::Retrying);
    assert_eq!(core.setpoint().target(), Some(watts(200)));
    assert!(core.setpoint().is_enforcing());
    assert!(
        trainer.writes.is_empty(),
        "the refused write is not a write"
    );
    assert_eq!(core.retry_due(), Some(Millis::from_millis(500)));

    // Before the backoff elapses nothing is written; once due the identical
    // target is re-written through the ordinary retry and the ladder ends
    // with the target in force — no second switch, no second command.
    assert_eq!(
        core.retry_if_due(&mut trainer, Millis::from_millis(499)),
        None
    );
    assert_eq!(
        core.retry_if_due(&mut trainer, Millis::from_millis(500)),
        Some(TargetWriteOutcome::Acknowledged)
    );
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "the retry wrote the target"
    );
    assert_eq!(core.mode(), ControlMode::Erg);
    assert_eq!(core.setpoint().state(), SetpointState::Applied);
    assert!(core.setpoint().is_enforcing());
    assert_eq!(core.retry_due(), None);
    let attempts = core.setpoint().attempts();
    assert_eq!(attempts.len(), 2);
    assert_eq!(
        attempts[0].write, 1,
        "the switch write was the initial write"
    );
    assert_eq!(
        attempts[1].write, 2,
        "the retry was the ladder's first retry"
    );
    assert_eq!(attempts[1].target, watts(200), "the identical target");
}
