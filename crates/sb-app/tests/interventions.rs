//! WKT-12 / WKT-19 / §8.9 Record — pause, resume, `Next` and the scale
//! stepper record their own interventions, driven through the owned
//! `SessionHost` with the `sb-testkit` doubles only.
//!
//! What the tests pin:
//! * `pause` appends one `Pause` row at the frozen ride time and the current
//!   block index; pausing twice is a no-op and adds no second row;
//! * `resume` appends `Resume { lead_in_ms: 5_000 }` at `Continue` (the ride
//!   time is still frozen there — the lead-in is not workout time);
//! * `Next` appends `NextBlock` carrying the **destination** block index;
//! * `step_scale` appends `ScaleStep { step_count: d, effective_ftp_w }` with
//!   the ride's own step count `d` and the effective FTP at that moment;
//! * refused commands (wrong state, paused, last block, refused target write)
//!   and no-ops (`delta == 0`, a step clamped at the 50–200 % bound) append no
//!   row;
//! * the stored rows move what `summarize_ride` derives from the record: a
//!   mid-ride scale step shifts the zone in force from that time and the
//!   later interval's target watts (DATA-13).

use sb_app::{SessionHost, SessionPorts, SessionSettings, SessionSnapshot, WorkoutLibrary};
use sb_domain::{
    DomainError, InterventionKind, Millis, PauseEvent, RideId, Segment, SegmentKind, Target,
    TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate, summarize_ride,
};
use sb_ports::{Capabilities, PortError, RideLogPort, SampleTick};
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

/// Work 10 min at 100 % FTP, then work 10 min at 80 %: at the default 200 W
/// that is 200 W and 160 W, 210 W and 168 W once the scale steps to 105 %,
/// 220 W and 176 W at 110 %.
fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-interventions").unwrap(),
        "Intervention Test",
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

fn sample(power: u16) -> SampleTick {
    SampleTick {
        source: sb_domain::SourceId::new(
            sb_domain::DeviceId::new("fake-kickr"),
            sb_domain::Metric::Power,
        ),
        at: Millis::ZERO,
        power: Some(watts(power)),
        cadence_rpm: Some(90),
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

fn go(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> SessionSnapshot {
    host.choose("test-interventions").unwrap();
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
fn pause_resume_next_and_scale_steps_are_recorded_in_order() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    let running = go(&mut host, &mut trainer, &mut log, &clock);
    let ride = running.ride_id.clone().expect("GO opens the ride");
    assert_eq!(running.written_target_w, Some(watts(200)));

    // 12 s into block 0, the athlete pauses: one Pause row at ride time
    // 12 000 and block index 0, the 20 % hold written (LIVE-12).
    clock.advance_ms(12_000);
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused.paused);
    assert_eq!(paused.elapsed_ms, 12_000);
    assert_eq!(paused.written_target_w, Some(watts(40)));

    // A second pause while already paused is a no-op: no second row.
    let again = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(again.paused);
    assert_eq!(
        interventions(&log, &ride),
        vec![(12_000, 0, InterventionKind::Pause)]
    );

    // Resume at Continue 3 s later: the clock is still frozen at 12 000, so
    // the row carries the ride time the pause stopped at and the 5 s lead-in
    // span (WKT-12).
    clock.advance_ms(3_000);
    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert!(resumed.in_lead_in);
    assert_eq!(resumed.written_target_w, Some(watts(200)));
    assert_eq!(
        interventions(&log, &ride),
        vec![
            (12_000, 0, InterventionKind::Pause),
            (12_000, 0, InterventionKind::Resume { lead_in_ms: 5_000 }),
        ]
    );

    // Resuming a ride that is not paused is refused and records nothing.
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports))
        .expect_err("nothing is paused");
    assert!(matches!(
        refused,
        sb_app::AppError::Domain(DomainError::NoActiveTarget)
    ));
    assert_eq!(
        interventions(&log, &ride).len(),
        2,
        "the refusal wrote no row"
    );

    // The lead-in runs 5 s on the monotonic clock (not workout time); the
    // clock resumes at the frozen value once the tick clears it.
    clock.advance_ms(5_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap(),
        Some(PauseEvent::LeadInComplete)
    );
    clock.advance_ms(1_000);
    let before_step = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(before_step.elapsed_ms, 13_000);

    // +5 % in block 0: d = 5, effective FTP 210 W, block target 210 W. One
    // ScaleStep row with the step count `d` and the effective FTP (§8.9).
    let scaled = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 5)
    })
    .unwrap();
    assert_eq!(scaled.scale_percent, 105);
    assert_eq!(scaled.effective_ftp, watts(210));
    assert_eq!(scaled.target_w, Some(watts(210)));
    assert_eq!(
        interventions(&log, &ride).last(),
        Some(&(
            13_000,
            0,
            InterventionKind::ScaleStep {
                step_count: 5,
                effective_ftp_w: watts(210),
            }
        ))
    );

    // delta == 0 is a no-op: no row.
    let noop = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 0)
    })
    .unwrap();
    assert_eq!(noop.scale_percent, 105);
    assert_eq!(interventions(&log, &ride).len(), 3);

    // Next: the row carries the destination block index 1, and the next
    // block's target follows the stepped scale (80 % of 210 W = 168 W).
    let next = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    assert_eq!(next.block_index, Some(1));
    assert_eq!(next.target_w, Some(watts(168)));
    assert_eq!(
        interventions(&log, &ride).last(),
        Some(&(13_000, 1, InterventionKind::NextBlock))
    );

    // Next on the last block is refused: no row.
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .expect_err("no next block on the last block");
    assert!(matches!(refused, sb_app::AppError::NoNextBlock));
    assert_eq!(interventions(&log, &ride).len(), 4);

    // -15 % from d = 5: d = -10, effective FTP 180 W, 80 % of 180 W = 144 W.
    let down = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, -15)
    })
    .unwrap();
    assert_eq!(down.scale_percent, 90);
    assert_eq!(down.effective_ftp, watts(180));
    assert_eq!(down.target_w, Some(watts(144)));
    assert_eq!(
        interventions(&log, &ride).last(),
        Some(&(
            13_000,
            1,
            InterventionKind::ScaleStep {
                step_count: -10,
                effective_ftp_w: watts(180),
            }
        ))
    );

    // A step clamped at the 200 % bound is a change (d = 100, 400 W); the
    // next press at max is a no-op and adds no row.
    let maxed = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 500)
    })
    .unwrap();
    assert_eq!(maxed.scale_percent, 200);
    assert_eq!(maxed.effective_ftp, watts(400));
    assert_eq!(maxed.target_w, Some(watts(320)));
    assert_eq!(
        interventions(&log, &ride).last(),
        Some(&(
            13_000,
            1,
            InterventionKind::ScaleStep {
                step_count: 100,
                effective_ftp_w: watts(400),
            }
        ))
    );
    let at_max = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 1)
    })
    .unwrap();
    assert_eq!(at_max.scale_percent, 200);
    assert_eq!(interventions(&log, &ride).len(), 6, "at max is a no-op");

    // The same at the 50 % floor: one row for the clamped step, none for the
    // press at the bound.
    let minned = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, -500)
    })
    .unwrap();
    assert_eq!(minned.scale_percent, 50);
    assert_eq!(minned.effective_ftp, watts(100));
    assert_eq!(minned.target_w, Some(watts(80)));
    assert_eq!(
        interventions(&log, &ride).last(),
        Some(&(
            13_000,
            1,
            InterventionKind::ScaleStep {
                step_count: -50,
                effective_ftp_w: watts(100),
            }
        ))
    );
    let at_min = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, -1)
    })
    .unwrap();
    assert_eq!(at_min.scale_percent, 50);
    assert_eq!(interventions(&log, &ride).len(), 7, "at min is a no-op");

    // Pause again in block 1: one more Pause row. While paused the scale
    // stepper and Next are refused and record nothing.
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused.paused);
    let refused_scale = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 1)
    })
    .expect_err("the stepper is inert while paused");
    assert!(matches!(
        refused_scale,
        sb_app::AppError::Domain(DomainError::RidePaused)
    ));
    let refused_next = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .expect_err("Next is refused while paused");
    assert!(matches!(
        refused_next,
        sb_app::AppError::Domain(DomainError::RidePaused)
    ));

    assert_eq!(
        interventions(&log, &ride),
        vec![
            (12_000, 0, InterventionKind::Pause),
            (12_000, 0, InterventionKind::Resume { lead_in_ms: 5_000 }),
            (
                13_000,
                0,
                InterventionKind::ScaleStep {
                    step_count: 5,
                    effective_ftp_w: watts(210),
                }
            ),
            (13_000, 1, InterventionKind::NextBlock),
            (
                13_000,
                1,
                InterventionKind::ScaleStep {
                    step_count: -10,
                    effective_ftp_w: watts(180),
                }
            ),
            (
                13_000,
                1,
                InterventionKind::ScaleStep {
                    step_count: 100,
                    effective_ftp_w: watts(400),
                }
            ),
            (
                13_000,
                1,
                InterventionKind::ScaleStep {
                    step_count: -50,
                    effective_ftp_w: watts(100),
                }
            ),
            (13_000, 1, InterventionKind::Pause),
        ]
    );
}

#[test]
fn a_refused_command_records_nothing() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    // Wrong state before GO (idle, then selected): every ride command is
    // refused and no row is written.
    let mut idle = host();
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| idle.pause(ports)).unwrap_err();
    assert!(matches!(paused, sb_app::AppError::WrongSessionState { .. }));
    let resumed =
        with_ports(&mut trainer, &mut log, &clock, |ports| idle.resume(ports)).unwrap_err();
    assert!(matches!(
        resumed,
        sb_app::AppError::WrongSessionState { .. }
    ));
    let next = with_ports(&mut trainer, &mut log, &clock, |ports| {
        idle.next_block(ports)
    })
    .unwrap_err();
    assert!(matches!(next, sb_app::AppError::WrongSessionState { .. }));
    let scale = with_ports(&mut trainer, &mut log, &clock, |ports| {
        idle.step_scale(ports, 1)
    })
    .unwrap_err();
    assert!(matches!(scale, sb_app::AppError::WrongSessionState { .. }));
    idle.choose("test-interventions").unwrap();
    let scale = with_ports(&mut trainer, &mut log, &clock, |ports| {
        idle.step_scale(ports, 1)
    })
    .unwrap_err();
    assert!(matches!(scale, sb_app::AppError::WrongSessionState { .. }));
    assert!(
        log.interventions.is_empty(),
        "refusals before GO write no row"
    );

    // A running ride whose trainer refuses the target write keeps the intent
    // and hands the write to the ERG retry ladder (review #280, C4): the scale
    // step and the block change are committed and recorded at once, the
    // refused write leaves written_target_w at the last acknowledged target,
    // and the retry on the next tick writes the identical target.
    let mut host = host();
    let running = go(&mut host, &mut trainer, &mut log, &clock);
    let ride = running.ride_id.clone().expect("GO opens the ride");
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let stepped = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 5)
    })
    .expect("the scale step answers before the ack");
    assert_eq!(stepped.scale_percent, 105, "the step is the intent");
    assert_eq!(stepped.target_w, Some(watts(210)));
    assert_eq!(
        stepped.written_target_w,
        Some(watts(200)),
        "the refused write left the acknowledged target"
    );
    assert_eq!(stepped.setpoint, sb_domain::SetpointState::Retrying);
    clock.advance_ms(500);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let after_retry = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(
        after_retry.written_target_w,
        Some(watts(210)),
        "the retry wrote the scaled target"
    );

    trainer.fail_next = Some(PortError::Timeout(2_000));
    let next = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .expect("Next answers before the ack");
    assert_eq!(next.block_index, Some(1));
    assert_eq!(next.target_w, Some(watts(168)), "80 % of 210 W");
    assert_eq!(next.written_target_w, Some(watts(210)));
    assert_eq!(next.setpoint, sb_domain::SetpointState::Retrying);
    clock.advance_ms(500);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let after_next_retry = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(after_next_retry.written_target_w, Some(watts(168)));

    // A resume with nothing paused is refused and records nothing.
    let refused_resume = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports))
        .expect_err("nothing is paused");
    assert!(matches!(
        refused_resume,
        sb_app::AppError::Domain(DomainError::NoActiveTarget)
    ));

    assert_eq!(
        interventions(&log, &ride),
        vec![
            (
                0,
                0,
                InterventionKind::ScaleStep {
                    step_count: 5,
                    effective_ftp_w: watts(210),
                }
            ),
            (500, 1, InterventionKind::NextBlock),
        ],
        "the intent rows are recorded; a refused resume adds none"
    );
}

#[test]
fn a_mid_ride_scale_step_moves_the_stored_zone_and_interval_targets() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    let running = go(&mut host, &mut trainer, &mut log, &clock);
    let ride = running.ride_id.clone().expect("GO opens the ride");

    // 10 s at 200 W of 200 W: 100 % of FTP — Z4 for the first ten seconds.
    for _ in 0..10 {
        trainer.samples.push_back(sample(200));
        assert_eq!(
            with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
            1
        );
        clock.advance_ms(1_000);
    }

    // At ride time 10 000 the athlete steps the scale +10 %: effective FTP
    // 220 W, so the same 200 W is 909 per-mille — Z3 from that moment on
    // (§8.9 Record, DATA-13).
    let stepped = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 10)
    })
    .unwrap();
    assert_eq!(stepped.effective_ftp, watts(220));
    assert_eq!(stepped.written_target_w, Some(watts(220)));

    // 10 more seconds at the same 200 W, under the new effective FTP (the
    // eleventh sample at 20 000 carries no span but closes the ride at 20 s).
    for _ in 0..11 {
        trainer.samples.push_back(sample(200));
        assert_eq!(
            with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
            1
        );
        clock.advance_ms(1_000);
    }

    let plan = host
        .current_plan()
        .cloned()
        .expect("a running ride has a plan");
    with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports)).unwrap();

    let record = log
        .read_record(&ride)
        .expect("the record reads back")
        .expect("the ride is stored");
    assert_eq!(
        record
            .interventions
            .iter()
            .map(|row| (row.at.as_millis(), row.block_index, row.kind.clone()))
            .collect::<Vec<_>>(),
        vec![(
            10_000,
            0,
            InterventionKind::ScaleStep {
                step_count: 10,
                effective_ftp_w: watts(220),
            }
        )],
        "the step is in the stored record at its ride-relative timestamp"
    );

    let summary = summarize_ride(&record, Some(&plan), true);

    // The zone the 200 W samples fall in moves with the stored step: 10 s in
    // Z4 before it, 10 s in Z3 after it.
    assert_eq!(
        summary.zones[3].seconds, 10,
        "before the step: 200 W of 200 W"
    );
    assert_eq!(
        summary.zones[2].seconds, 10,
        "after the step: 200 W of 220 W"
    );
    assert_eq!(summary.zones[3].avg_power_w, Some(watts(200)));
    assert_eq!(summary.zones[2].avg_power_w, Some(watts(200)));

    // The interval table resolves each block's target against the effective
    // FTP stored for its start: block 0 began at 100 % (200 W), block 1
    // resolves 80 % against the stepped 220 W = 176 W, not the unstepped 160 W.
    assert_eq!(summary.intervals[0].target_w, watts(200));
    assert_eq!(summary.intervals[1].target_w, watts(176));
    assert_ne!(
        summary.intervals[1].target_w,
        watts(160),
        "the stored scale step moved the later interval's target"
    );
}
