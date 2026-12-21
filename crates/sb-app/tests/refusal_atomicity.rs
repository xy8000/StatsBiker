//! A refused trainer write keeps the intent and arms the ERG retry ladder
//! (review #280, C4).
//!
//! `RideCore` writes to the trainer port, and that write can be refused
//! (`PortError`). Since #280 the ride commands answer before the device
//! acknowledgement: the driver's intent — the pause, the resume lead-in, the
//! scale step, the `Next` block — is committed at once and recorded as its
//! intervention row, while the refused write leaves `written_target_w` at the
//! last acknowledged target, sets the setpoint to `retrying` and is re-written
//! by the §9.4 ladder after the backoff.
//!
//! What the tests pin:
//! * a transient refusal of `pause`, `resume`, `step_scale` or `next_block`
//!   keeps the intent (paused, lead-in, scale, block index), records the one
//!   intervention row and schedules the retry — `target_w` is the intent's
//!   target, `written_target_w` is still the last acknowledged one;
//! * the due retry on the next tick writes the identical target and
//!   `written_target_w` follows;
//! * at the `RideCore` level a refused write leaves the setpoint machine's
//!   acknowledged target and ladder position untouched, a refused pause leaves
//!   the ride running, and a SIM → ERG switch refused at the write stays in
//!   ERG and hands the write to the ordinary §9.4 ladder.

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

#[test]
fn a_refused_write_keeps_the_intent_and_arms_the_retry_ladder() {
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
    // 20 % step-down. The intent is committed at once (paused, clock frozen,
    // one Pause row); the refused write leaves the acknowledged target at
    // 200 W and arms the retry ladder for the 40 W hold.
    clock.advance_ms(12_000);
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports))
        .expect("pause answers before the ack");
    assert!(paused.paused, "the pause intent is committed");
    assert_eq!(paused.target_w, Some(watts(200)));
    assert_eq!(
        paused.written_target_w,
        Some(watts(200)),
        "the refused hold did not reach the trainer"
    );
    assert_eq!(
        paused.setpoint,
        SetpointState::Diverted,
        "the paused ride diverts the setpoint; the hold refusal is logged"
    );
    assert_eq!(
        paused.elapsed_ms, 12_000,
        "the pause froze the clock at the tap"
    );
    assert_eq!(
        interventions(&log, &ride),
        vec![(12_000, 0, InterventionKind::Pause)]
    );

    // §9.2 rule 2: the retry clock stands still while paused — the tick writes
    // no hold retry, the resume writes the full target instead.
    let writes_before = trainer.writes.len();
    clock.advance_ms(500);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(
        trainer.writes.len(),
        writes_before,
        "the refused pause hold is not retried while paused"
    );
    let still_paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(still_paused.written_target_w, Some(watts(200)));

    // --- resume ------------------------------------------------------------
    // 2 s into the pause the athlete taps Continue: the lead-in starts at
    // once, the full target is written (200 W stays the acknowledged target).
    clock.advance_ms(1_500);
    let resumed =
        with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).expect("resume");
    assert!(!resumed.paused);
    assert!(resumed.in_lead_in, "the lead-in starts with the resume");
    assert_eq!(resumed.target_w, Some(watts(200)));
    assert_eq!(resumed.written_target_w, Some(watts(200)));
    assert_eq!(resumed.elapsed_ms, 12_000, "ride time still frozen");

    // Five seconds of lead-in clear on the tick; no write is due after it.
    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let cleared = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert!(!cleared.in_lead_in);
    clock.advance_ms(500);

    // --- step_scale refused ------------------------------------------------
    // At ride time 12 500 the athlete steps +5 % (210 W); the write times out:
    // the scale is the driver's intent and is recorded, the ladder retries.
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let scaled = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 5)
    })
    .expect("the scale step answers before the ack");
    assert_eq!(scaled.scale_percent, 105);
    assert_eq!(scaled.target_w, Some(watts(210)));
    assert_eq!(scaled.written_target_w, Some(watts(200)));
    assert_eq!(scaled.setpoint, SetpointState::Retrying);
    assert_eq!(scaled.elapsed_ms, 12_500);
    clock.advance_ms(500);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let after_scale_retry =
        with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(after_scale_retry.written_target_w, Some(watts(210)));
    assert_eq!(after_scale_retry.setpoint, SetpointState::Applied);

    // --- next_block refused ------------------------------------------------
    // At 13 000 Next moves to block 1 (80 % of 210 W = 168 W) and records the
    // row; the refused write stays at 210 W written and the ladder retries.
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let next = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .expect("Next answers before the ack");
    assert_eq!(next.block_index, Some(1));
    assert_eq!(next.target_w, Some(watts(168)));
    assert_eq!(next.written_target_w, Some(watts(210)));
    assert_eq!(next.setpoint, SetpointState::Retrying);
    clock.advance_ms(500);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let after_next_retry = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(after_next_retry.written_target_w, Some(watts(168)));
    assert_eq!(after_next_retry.setpoint, SetpointState::Applied);

    assert_eq!(
        interventions(&log, &ride),
        vec![
            (12_000, 0, InterventionKind::Pause),
            (12_000, 0, InterventionKind::Resume { lead_in_ms: 5_000 }),
            (
                12_500,
                0,
                InterventionKind::ScaleStep {
                    step_count: 5,
                    effective_ftp_w: watts(210),
                }
            ),
            (13_000, 1, InterventionKind::NextBlock),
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
