//! BE-09 — block execution in the running session (WKT-11, WKT-19, LIVE-12,
//! ERG-01, ERG-04), driven through `sb-testkit` doubles and a `ManualClock`:
//! no wall clock, no trainer, no webview.
//!
//! The acceptance cases:
//! * a 3-block plan writes exactly one target per boundary and none inside a
//!   block;
//! * a ramp writes its momentary targets;
//! * a refused write leaves the previous target in force and the ride open;
//! * the boundary write lands at the boundary tick, never a tick later;
//! * a transient refusal runs the ERG-01 retry ladder (0.5, 1, 2, 4, 8 s,
//!   six writes per target) and every attempt is recorded on the setpoint
//!   machine;
//! * `pause`, `Next` and the SIM mode are respected at a boundary.

use sb_app::{SessionHost, SessionPorts, SessionSettings, SessionState, WorkoutLibrary};
use sb_domain::{
    AttemptOutcome, BOUNDARY_WRITE_BOUND_MS, CadenceWindow, ControlMode, ErgPolicy, PauseEvent,
    Segment, SegmentKind, SetpointState, SmoothingPolicy, Target, TargetSpec, TemplatePart, Watt,
    WorkoutId, WorkoutTemplate,
};
use sb_ports::{Capabilities, PortError};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn fake_trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        cadence: true,
        ..Default::default()
    })
}

fn segment(label: &str, duration_s: u32, percent: u16) -> Segment {
    Segment {
        kind: SegmentKind::Work,
        label: label.to_owned(),
        duration_s,
        target: TargetSpec::Power(Target::PercentFtp(percent)),
        cadence_rpm: None,
    }
}

fn template(id: &str, segments: Vec<Segment>) -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new(id).unwrap(),
        "Execution test",
        "Blocks for the BE-09 executor tests.",
        false,
        None,
        segments.into_iter().map(TemplatePart::Segment).collect(),
    )
    .unwrap()
}

/// Three 10 s steady blocks: 50 % (100 W), 100 % (200 W), 75 % (150 W) at the
/// 200 W default FTP.
fn three_block_template() -> WorkoutTemplate {
    template(
        "test-three-blocks",
        vec![
            segment("Warm-up", 10, 50),
            segment("Work", 10, 100),
            segment("Cool-down", 10, 75),
        ],
    )
}

fn with_ports<T>(
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    action: impl FnOnce(&mut SessionPorts<'_>) -> T,
) -> T {
    let mut ports = SessionPorts::new(trainer, log, clock);
    action(&mut ports)
}

/// Start a host over the template at the manual clock's origin.
fn host_with(template: WorkoutTemplate, settings: SessionSettings) -> SessionHost {
    SessionHost::new(WorkoutLibrary::new([template]).unwrap(), settings)
}

#[test]
fn a_three_block_plan_writes_once_per_boundary_and_none_inside_a_block() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = host_with(three_block_template(), SessionSettings::default());

    host.choose("test-three-blocks").unwrap();
    let started = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(started.state, SessionState::Running);
    assert_eq!(started.block_index, Some(0));
    assert_eq!(started.target_w, Some(watts(100)));
    assert_eq!(started.written_target_w, Some(watts(100)));
    assert_eq!(trainer.writes, vec![watts(100)], "GO writes block 0 once");

    // Inside block 0: ticks at 1..=9 s write nothing.
    for _ in 0..9 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    }
    let inside = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(inside.block_index, Some(0), "9 s is still block 0");
    assert_eq!(
        trainer.writes,
        vec![watts(100)],
        "no target is written inside a steady block"
    );

    // Boundary 1 at exactly 10 s: one write, resolved against the effective
    // FTP (100 % of 200 W = 200 W).
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let boundary_one = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(boundary_one.block_index, Some(1));
    assert_eq!(boundary_one.target_w, Some(watts(200)));
    assert_eq!(boundary_one.written_target_w, Some(watts(200)));
    assert_eq!(trainer.writes, vec![watts(100), watts(200)]);

    // Inside block 1 (11..=19 s): no further write.
    for _ in 0..9 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    }
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(200)],
        "still one write for block 1"
    );

    // Boundary 2 at exactly 20 s: one write for the 75 % block (150 W).
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let boundary_two = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(boundary_two.block_index, Some(2));
    assert_eq!(boundary_two.target_w, Some(watts(150)));
    assert_eq!(boundary_two.written_target_w, Some(watts(150)));
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(200), watts(150)],
        "exactly one target per boundary and none inside a block"
    );

    // Past the last block's end the ride records on; no fourth write.
    for _ in 0..10 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    }
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(200), watts(150)],
        "the last block keeps its target while the ride runs on"
    );

    // Every write attempt went through the setpoint machine (ERG-01, ERG-04).
    assert_eq!(host.setpoint_attempts().len(), 3);
    assert!(
        host.setpoint_attempts()
            .iter()
            .all(|attempt| attempt.outcome == AttemptOutcome::Acknowledged)
    );
    assert_eq!(
        host.setpoint_attempts()
            .iter()
            .map(|attempt| attempt.target)
            .collect::<Vec<_>>(),
        vec![watts(100), watts(200), watts(150)]
    );
}

#[test]
fn the_boundary_write_lands_on_the_boundary_tick_never_a_tick_later() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(three_block_template(), SessionSettings::default());
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // One millisecond before the 10 s boundary: still block 0, no write.
    clock.advance_ms(9_999);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let before = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(before.block_index, Some(0));
    assert_eq!(trainer.writes, vec![watts(100)]);

    // The boundary tick itself writes the next block's target.
    clock.advance_ms(1);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let at = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(at.block_index, Some(1));
    assert_eq!(trainer.writes, vec![watts(100), watts(200)]);
}

#[test]
fn a_ramp_writes_its_momentary_targets() {
    let ramp = WorkoutTemplate::new(
        WorkoutId::new("test-ramp").unwrap(),
        "Ramp",
        "Ten second ramp from 50 to 100 percent.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Warmup,
            label: "Warm-up".into(),
            duration_s: 10,
            target: TargetSpec::Ramp {
                from: Target::PercentFtp(50),
                to: Target::PercentFtp(100),
            },
            cadence_rpm: None,
        })],
    )
    .unwrap();
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(ramp, SessionSettings::default());
    host.choose("test-ramp").unwrap();
    let started = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(started.target_w, Some(watts(100)), "ramp starts at 50 %");

    // 100 W -> 200 W over 10 s is 10 W per second: every tick writes the
    // momentary target of the ramp.
    let mut expected = vec![watts(100)];
    for second in 1..=9_u16 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
        let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
        let want = watts(100 + second * 10);
        assert_eq!(snapshot.target_w, Some(want), "t = {second} s");
        assert_eq!(snapshot.written_target_w, Some(want));
        expected.push(want);
    }
    // Past the ramp's end the momentary target is its end value (200 W).
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    expected.push(watts(200));
    assert_eq!(trainer.writes, expected);

    // The zone follows the momentary target, not the ramp's start (LIVE-01).
    let live = with_ports(&mut trainer, &mut log, &clock, |ports| {
        let snapshot = host.snapshot(ports);
        snapshot.live.expect("a running ride has a live readout")
    });
    assert_eq!(
        live.target_zone,
        Some(sb_domain::zone_of_permille(1_000)),
        "200 W on a 200 W base FTP is 100 %, not the ramp's 50 % start"
    );
}

#[test]
fn a_permanent_refusal_keeps_the_previous_target_and_the_ride_open() {
    let mut trainer = fake_trainer().with_samples(3);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(three_block_template(), SessionSettings::default());
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // The boundary target (200 W) is refused permanently (FTMS invalid
    // parameter, code 2): the trainer keeps the previous 100 W target.
    clock.advance_ms(10_000);
    trainer.fail_next = Some(PortError::Rejected {
        code: 2,
        permanent: true,
    });
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();

    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(refused.state, SessionState::Running, "the ride stays open");
    assert_eq!(refused.block_index, Some(1), "the plan moved on");
    assert_eq!(refused.target_w, Some(watts(200)), "the block's target");
    assert_eq!(
        refused.written_target_w,
        Some(watts(100)),
        "WKT-11: the previous target is retained"
    );
    assert_eq!(refused.setpoint, SetpointState::Warned);
    assert_eq!(
        trainer.writes,
        vec![watts(100)],
        "the refused write never reached the trainer's accepted targets"
    );

    // The refusal is recorded through the setpoint machine (ERG-01, ERG-04).
    let attempts = host.setpoint_attempts();
    assert_eq!(
        attempts.len(),
        2,
        "GO's ack plus the refused boundary write"
    );
    assert_eq!(attempts[0].outcome, AttemptOutcome::Acknowledged);
    assert_eq!(attempts[1].target, watts(200));
    assert_eq!(attempts[1].write, 1);
    assert_eq!(
        attempts[1].outcome,
        AttemptOutcome::Refused {
            code: Some(2),
            permanent: true
        }
    );

    // A permanent fault does not retry, and recording continues.
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(host.setpoint_attempts().len(), 2, "no blind retry");
    let recorded = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pump(ports, 1).expect("samples still append")
    });
    assert_eq!(recorded, 1, "recording continues after the refusal");
    let open = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(open.state, SessionState::Running);
    assert_eq!(open.samples, 1);
    assert_eq!(open.written_target_w, Some(watts(100)));
    let finished = with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports))
        .expect("the ride can still be finished");
    assert_eq!(finished.last_seq, 1);
}

#[test]
fn a_transient_refusal_runs_the_erg_01_ladder_and_repairs_silently() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(three_block_template(), SessionSettings::default());
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // The boundary write times out: first retry due 0.5 s later (§9.4).
    clock.advance_ms(10_000);
    trainer.fail_next = Some(PortError::Timeout(2_000));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let after_first = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(after_first.setpoint, SetpointState::Retrying);
    assert_eq!(after_first.written_target_w, Some(watts(100)));
    assert_eq!(host.setpoint_attempts().len(), 2);

    // 499 ms later nothing is due yet; the next millisecond fires attempt 2.
    clock.advance_ms(499);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(host.setpoint_attempts().len(), 2, "not due before 0.5 s");

    trainer.fail_next = Some(PortError::Timeout(2_000));
    clock.advance_ms(1);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(
        host.setpoint_attempts().len(),
        3,
        "the 0.5 s retry wrote the identical target and failed"
    );
    assert_eq!(
        host.setpoint_attempts()[2].write,
        2,
        "write 2 is the first retry"
    );

    // The next backoff doubles to 1 s: due at 11.5 s, not at 11.499 s.
    clock.advance_ms(999);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(host.setpoint_attempts().len(), 3, "1 s has not elapsed");
    clock.advance_ms(1);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();

    let repaired = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(repaired.state, SessionState::Running);
    assert_eq!(repaired.setpoint, SetpointState::Applied);
    assert_eq!(
        repaired.written_target_w,
        Some(watts(200)),
        "the retry applied the pending target"
    );
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(200)],
        "the identical target was re-written once the trainer answered"
    );

    let attempts = host.setpoint_attempts();
    assert_eq!(attempts.len(), 4);
    assert_eq!(
        attempts
            .iter()
            .map(|attempt| attempt.at.as_millis())
            .collect::<Vec<_>>(),
        vec![0, 10_000, 10_500, 11_500],
        "attempts follow the 0.5 s, 1 s ladder on the domain clock"
    );
    assert_eq!(
        attempts
            .iter()
            .skip(1)
            .map(|attempt| attempt.write)
            .collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert_eq!(
        attempts.last().map(|attempt| attempt.outcome),
        Some(AttemptOutcome::Acknowledged)
    );
    assert_eq!(
        attempts[1].outcome,
        AttemptOutcome::Refused {
            code: None,
            permanent: false
        }
    );
    assert_eq!(
        attempts[2].outcome,
        AttemptOutcome::Refused {
            code: None,
            permanent: false
        }
    );
}

#[test]
fn the_six_write_budget_ends_in_advisory_and_keeps_the_previous_target() {
    // One-minute blocks so the whole 15.5 s ladder stays inside the block
    // that failed; a boundary is a new target and resets the ladder (§9.2).
    let long_blocks = template(
        "test-long-blocks",
        vec![
            segment("Warm-up", 60, 50),
            segment("Work", 60, 100),
            segment("Cool-down", 60, 75),
        ],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(long_blocks, SessionSettings::default());
    host.choose("test-long-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // The boundary target fails on every write: initial + five retries at
    // 0.5, 1, 2, 4 and 8 s (§9.4), six writes in total.
    clock.advance_ms(60_000);
    for wait_ms in [0_i64, 500, 1_000, 2_000, 4_000, 8_000] {
        if wait_ms > 0 {
            clock.advance_ms(wait_ms as u64);
        }
        trainer.fail_next = Some(PortError::Timeout(2_000));
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    }
    // Timestamps of the six attempts: 60.0, 60.5, 61.5, 63.5, 67.5, 75.5 s.
    let attempts = host.setpoint_attempts();
    let ladder: Vec<i64> = attempts.iter().skip(1).map(|a| a.at.as_millis()).collect();
    assert_eq!(ladder, vec![60_000, 60_500, 61_500, 63_500, 67_500, 75_500]);
    assert_eq!(
        attempts.len(),
        7,
        "GO ack + six writes for the boundary target"
    );
    assert!(
        attempts
            .iter()
            .skip(1)
            .all(|attempt| matches!(attempt.outcome, AttemptOutcome::Refused { .. })),
    );
    assert_eq!(
        attempts
            .iter()
            .skip(1)
            .map(|attempt| attempt.write)
            .collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5, 6],
        "six writes per target"
    );

    let exhausted = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(exhausted.setpoint, SetpointState::Advisory);
    assert_eq!(exhausted.written_target_w, Some(watts(100)));
    assert_eq!(trainer.writes, vec![watts(100)]);

    // Advisory cadence: the seventh write waits the 15 s cap (§9.4), then
    // repairs the target silently (ERG-01).
    clock.advance_ms(14_999);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(
        host.setpoint_attempts().len(),
        7,
        "no write before the 15 s advisory cap"
    );
    clock.advance_ms(1);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(host.setpoint_attempts().len(), 8);
    let repaired = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(repaired.state, SessionState::Running);
    assert_eq!(repaired.setpoint, SetpointState::Requested);
    assert_eq!(
        repaired.written_target_w,
        Some(watts(200)),
        "the 15 s-capped advisory retry re-wrote the identical target"
    );
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(200)],
        "the retry was the identical target"
    );
    let last = host.setpoint_attempts().last().cloned().unwrap();
    assert_eq!(last.at.as_millis(), 90_500, "75.5 s + 15 s cap");
    assert_eq!(last.outcome, AttemptOutcome::Acknowledged);
}

#[test]
fn pause_next_and_mode_are_respected_at_a_boundary() {
    // -- pause: the frozen clock moves no boundary and writes nothing -------
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(three_block_template(), SessionSettings::default());
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert_eq!(trainer.writes, vec![watts(100), watts(20)], "20 % of 100 W");
    clock.advance_ms(20_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(20)],
        "a paused ride writes nothing at a boundary"
    );
    with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(20), watts(100)],
        "resume restores the full target"
    );
    clock.advance_ms(5_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap(),
        Some(PauseEvent::LeadInComplete)
    );
    // The lead-in is not workout time: still 5 s into block 0.
    let still_block_zero = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(still_block_zero.block_index, Some(0));
    assert_eq!(still_block_zero.elapsed_ms, 5_000);
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(20), watts(100)],
        "clearing the lead-in does not move the boundary"
    );
    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let boundary = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(boundary.block_index, Some(1));
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(20), watts(100), watts(200)],
        "the boundary arrives after the clock resumes at its frozen point"
    );

    // -- Next: the manual skip restarts the interval clock ------------------
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(three_block_template(), SessionSettings::default());
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let skipped = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    assert_eq!(skipped.block_index, Some(1));
    assert_eq!(trainer.writes, vec![watts(100), watts(200)]);

    // At the old block 0 boundary (10 s) block 1 has run only 5 s: no write.
    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let between = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(between.block_index, Some(1));
    assert_eq!(trainer.writes, vec![watts(100), watts(200)]);

    // Block 1's own boundary is at 5 s + 10 s = 15 s: written once there.
    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let after_next = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(after_next.block_index, Some(2));
    assert_eq!(trainer.writes, vec![watts(100), watts(200), watts(150)]);

    // -- SIM: the block advances but no setpoint is written at a boundary ---
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let sim_settings = SessionSettings::default().with_control_mode(ControlMode::Sim);
    let mut host = host_with(three_block_template(), sim_settings);
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert!(
        trainer.writes.is_empty(),
        "WKT-17: a SIM start releases instead of writing a first target"
    );
    assert_eq!(trainer.releases, 1, "one release at GO");

    clock.advance_ms(10_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let sim_boundary = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(sim_boundary.block_index, Some(1));
    assert_eq!(sim_boundary.target_w, Some(watts(200)));
    assert_eq!(
        sim_boundary.written_target_w, None,
        "WKT-18: SIM never writes a setpoint at a boundary"
    );
    assert_eq!(
        trainer.writes,
        Vec::<Watt>::new(),
        "no setpoint was written in SIM"
    );
    assert_eq!(
        host.setpoint_attempts().len(),
        0,
        "no write attempt was made in SIM"
    );
}

#[test]
fn the_host_carries_the_wkt_11_domain_parameters() {
    let policy = ErgPolicy {
        smoothing: SmoothingPolicy::Off,
        cadence_window: CadenceWindow::new(70, 95).unwrap(),
        ..ErgPolicy::default()
    };
    assert_eq!(policy.boundary_write_bound_ms, BOUNDARY_WRITE_BOUND_MS);
    let host =
        host_with(three_block_template(), SessionSettings::default()).with_erg_policy(policy);
    assert_eq!(host.erg_policy(), policy);
    assert_eq!(
        host.erg_policy().ramp,
        sb_domain::RampPolicy::LinearMomentary
    );
    assert!(host.erg_policy().cadence_window.contains(80));
    assert!(!host.erg_policy().cadence_window.contains(60));
    assert_eq!(host.erg_policy().smoothing.window_seconds(), 0);
}
