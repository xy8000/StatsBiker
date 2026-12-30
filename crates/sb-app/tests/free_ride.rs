//! BE-22 — free ride: a SIM session with manual resistance and no target
//! (WKT-26, LIVE-11, WKT-23, DATA-01, DATA-02), extended by the operator
//! decision 2026-12-20 to switch SIM ↔ ERG with a manual watt target.
//!
//! What these tests pin:
//! * a free ride opens a ride in SIM with no plan and no target, records
//!   samples through the same append path and finalises once;
//! * the live graph is the ride's own sample series (no plan band) and the
//!   manual resistance stat is reported while SIM is in force;
//! * SIM → ERG writes the manual free-ride target (the effective FTP default
//!   on the first switch) through the setpoint machine / retry ladder, the
//!   target is kept across ERG → SIM → ERG and the manual resistance is kept
//!   for the way back;
//! * `set_free_target` validates the domain bounds (`25..=1500 W`) in the
//!   core, runs the §9.4 retry and the §9.7 diagnosis, and refuses SIM, a
//!   planned ride and the paused hold;
//! * the 20 % pause hold works like a planned workout's;
//! * a record-only free ride (DEV-05 no device, DEV-01 read-only) switches to
//!   ERG and shows the target with no port write;
//! * the manual resistance setter goes through the trainer port
//!   (`TrainerPort::set_gear`), is bounded to 0…=9 and updates the
//!   live readout's `gearLevel`; a planned ride refuses it;
//! * the live readout is the free-ride shape: `freeRide = true`, no zone, no
//!   overview, no remaining times and no progress;
//! * the summary of the stored free ride has `free_ride = true`, empty zones
//!   and intervals and no Sweet Spot line;
//! * a workout started after the free ride is a new ride with a new id, never
//!   an append to it, and the mode memory of WKT-17 is untouched.

use sb_app::{
    AppError, SessionHost, SessionPorts, SessionSettings, SessionSnapshot, SessionState,
    WorkoutLibrary,
};
use sb_domain::{
    ControlMode, DomainError, Fault, GearLevel, InterventionKind, NoticeCause, Segment,
    SegmentKind, SetpointState, StartModeSource, Target, TargetSpec, TemplatePart, Watt, WorkoutId,
    WorkoutTemplate, summarize_ride,
};
use sb_ports::{Capabilities, MissingCharacteristic, PortError, RideLogPort};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

/// A controllable trainer with simulation, resistance and power: the
/// fixture a free ride runs against.
fn free_ride_trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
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

fn steady_template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-free-steady").unwrap(),
        "Free Ride Steady",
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

fn host() -> SessionHost {
    SessionHost::new(
        WorkoutLibrary::new([steady_template()]).unwrap(),
        SessionSettings::default(),
    )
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

fn start_free_ride(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> SessionSnapshot {
    with_ports(trainer, log, clock, |ports| host.start_free_ride(ports)).unwrap()
}

fn snapshot(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> SessionSnapshot {
    with_ports(trainer, log, clock, |ports| host.snapshot(ports))
}

#[test]
fn a_free_ride_opens_in_sim_with_no_target_records_and_finalises_once() {
    let mut host = host();
    let mut trainer = free_ride_trainer().with_samples(6);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    let running = start_free_ride(&mut host, &mut trainer, &mut log, &clock);
    let ride = running
        .ride_id
        .clone()
        .expect("the free ride has a ride id");
    assert_eq!(running.state, SessionState::Running);
    assert_eq!(running.workout_id, None, "a free ride has no workout");
    assert_eq!(running.name, None);
    assert_eq!(running.description, None);
    assert_eq!(running.plan, None, "a free ride has no plan");
    assert_eq!(running.repeat, None);
    assert_eq!(running.total_work_kj, None);
    assert_eq!(running.target_w, None, "WKT-26: no target");
    assert_eq!(running.written_target_w, None, "no setpoint was written");
    assert_eq!(running.block_index, None);
    assert_eq!(running.block_count, 0);
    assert_eq!(running.setpoint, SetpointState::Idle);
    assert!(!running.enforcing);
    assert_eq!(running.control_mode, ControlMode::Sim);
    assert!(!running.can_scale_up && !running.can_scale_down);
    assert_eq!(running.samples, 0);

    let live = running
        .live
        .as_ref()
        .expect("a running free ride has a readout");
    assert!(live.free_ride);
    assert_eq!(live.gear_level, Some(0), "the neutral baseline is in force");
    assert_eq!(live.block_remaining_ms, 0);
    assert_eq!(live.workout_remaining_ms, 0);
    assert_eq!(live.progress_permille, 0);
    assert_eq!(live.target_zone, None);
    assert_eq!(live.tolerance_w, None);
    assert!(live.overview.is_empty(), "no plan, no overview");
    assert!(
        live.graph.is_empty(),
        "no sample yet, so the live graph series is empty"
    );

    // SIM entry is one release; the baseline resistance goes through the
    // port's resistance command; no ERG setpoint is ever written.
    assert_eq!(trainer.releases, 1, "one release enters SIM");
    assert!(
        trainer.writes.is_empty(),
        "no setpoint write on a free ride"
    );
    assert_eq!(
        trainer.resistance_writes,
        vec![GearLevel::new(0).unwrap()],
        "the baseline resistance is written through the port"
    );

    // The header records the free ride, SIM as its start mode and never the
    // workout's mode memory.
    let header = log
        .headers
        .iter()
        .find(|header| header.ride_id == ride)
        .expect("the header is written at start");
    assert!(header.free_ride);
    assert_eq!(header.start_mode, ControlMode::Sim);
    assert_eq!(header.start_mode_source, StartModeSource::Override);
    assert_eq!(
        host.start_mode(),
        Some((ControlMode::Sim, StartModeSource::Override))
    );
    assert_eq!(
        host.settings().control_mode,
        ControlMode::Erg,
        "a free ride neither reads nor writes the workout mode memory"
    );

    // Recording works exactly as in a workout: three 1 Hz samples land in
    // the ride record with their averages on the readout.
    for _ in 0..3 {
        assert_eq!(
            with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
            1
        );
        clock.advance_ms(1_000);
    }
    let after = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(after.samples, 3);
    let live = after.live.as_ref().unwrap();
    assert_eq!(live.power.value, Some(watts(200)));
    assert_eq!(live.cadence.value, Some(90));
    assert_eq!(
        live.interval_avg.power_w,
        Some(watts(200)),
        "the AVG column is the whole ride's mean"
    );
    assert_eq!(
        live.graph.len(),
        3,
        "operator decision 2026-12-20: the free ride draws its ridden watts"
    );
    assert!(
        live.graph
            .iter()
            .all(|sample| sample.power_w == Some(watts(200))),
        "the series is the ride's own samples, no plan band"
    );
    assert!(
        live.graph.iter().all(|sample| sample.plan_t_ms.is_none()),
        "ISSUE-274: a free ride has no plan, so the graph carries no plan clock"
    );
    assert!(trainer.writes.is_empty());

    // A tick past a block boundary of the template changes nothing: the
    // free ride has no plan, so no boundary moves and no target is written.
    clock.advance_ms(600_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let after = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(after.target_w, None);
    assert!(trainer.writes.is_empty());
    assert!(log.interventions.is_empty(), "no boundary or mode rows");

    // Pause freezes the clock with no step-down write; resume runs its
    // lead-in with no write either.
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused.paused);
    assert_eq!(paused.written_target_w, None);
    assert!(trainer.writes.is_empty());
    clock.advance_ms(1_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1,
        "recording continues while paused"
    );
    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert!(!resumed.paused && resumed.in_lead_in);
    assert_eq!(resumed.target_w, None);
    assert_eq!(resumed.written_target_w, None);
    assert!(trainer.writes.is_empty());
    assert_eq!(
        log.interventions
            .iter()
            .filter(|(id, _)| id == &ride)
            .map(|(_, row)| row.kind.clone())
            .collect::<Vec<_>>(),
        vec![
            InterventionKind::Pause,
            InterventionKind::Resume { lead_in_ms: 5_000 }
        ],
        "pause and resume are recorded like in a workout"
    );

    // Finish: finalised exactly once, gaps closed, nothing appends after.
    let finalised = with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports)).unwrap();
    assert_eq!(finalised.ride, ride);
    assert_eq!(log.finalised, vec![ride.clone()], "finalised once");
    let appended = log.samples.iter().map(|(_, s)| s.len()).sum::<usize>();
    assert_eq!(appended, 4, "three running samples and one paused sample");

    // The stored record summarises as a free ride: no zones, no intervals,
    // no Sweet Spot — the stats and the graph are still there.
    let record = log.read_record(&ride).unwrap().expect("the ride is stored");
    assert!(record.header.free_ride);
    let summary = summarize_ride(&record, None, true);
    assert!(summary.free_ride);
    assert!(summary.zones.is_empty());
    assert_eq!(summary.sweet_spot, None);
    assert!(summary.intervals.is_empty());
    assert_eq!(summary.avg_power_w, Some(watts(200)));
    assert!(!summary.graph.points.is_empty());
    assert!(summary.duration_ms > 0);
    assert!(
        trainer.writes.is_empty(),
        "still no setpoint write after finish"
    );
}

#[test]
fn a_free_ride_refuses_scale_and_next_and_a_second_free_ride() {
    let mut host = host();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_free_ride(&mut host, &mut trainer, &mut log, &clock);

    // Requesting SIM again is a no-op: no second release.
    let same = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Sim)
    })
    .unwrap();
    assert_eq!(same.control_mode, ControlMode::Sim);
    assert_eq!(trainer.releases, 1);

    // No scale, no next block.
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 5)
    })
    .unwrap_err();
    assert!(matches!(err, AppError::FreeRideHasNoPlan(_)), "got {err:?}");
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap_err();
    assert!(matches!(err, AppError::NoNextBlock), "got {err:?}");

    // Gears are bounded to 0…=9: 10 never reaches the port.
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 10)
    })
    .unwrap_err();
    assert!(
        matches!(err, AppError::Domain(DomainError::GearOutOfRange(10))),
        "got {err:?}"
    );
    assert_eq!(
        trainer.resistance_writes.len(),
        1,
        "only the baseline write"
    );

    // A second free ride while one runs is a wrong-state refusal and leaves
    // the ride, its record and the trainer untouched.
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.start_free_ride(ports)
    })
    .unwrap_err();
    assert!(
        matches!(err, AppError::WrongSessionState { .. }),
        "got {err:?}"
    );
    assert_eq!(trainer.releases, 1);
    assert_eq!(log.headers.len(), 1);
    assert!(trainer.writes.is_empty());
}

#[test]
fn the_resistance_setter_goes_through_the_port_on_both_ride_kinds_and_refuses_erg() {
    let mut host = host();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_free_ride(&mut host, &mut trainer, &mut log, &clock);

    // The setter writes through the port and shows up as the live stat.
    let set = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 4)
    })
    .unwrap();
    assert_eq!(
        set.live.as_ref().and_then(|live| live.gear_level),
        Some(4),
        "the accepted resistance is the displayed stat"
    );
    assert_eq!(
        trainer.resistance_writes,
        vec![GearLevel::new(0).unwrap(), GearLevel::new(4).unwrap()]
    );
    assert!(trainer.writes.is_empty(), "still no setpoint write");

    // A refused port write leaves the value in force unchanged.
    trainer.fail_next_resistance = Some(PortError::Rejected {
        code: 4,
        permanent: true,
    });
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 5)
    })
    .unwrap_err();
    assert!(matches!(err, AppError::Port(_)), "got {err:?}");
    let after = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(
        after.live.as_ref().and_then(|live| live.gear_level),
        Some(4)
    );

    // A planned ride in SIM has the same gear control (WKT-26, #346): the
    // ERG → SIM switch selects the rule gear (unknown map → 2) and writes it,
    // and the athlete's step goes through the port as well.
    let mut planned_host = host_with_planned_ride();
    let mut planned_log = InMemoryLog::default();
    let planned_clock = ManualClock::new(EPOCH_MS);
    with_ports(&mut trainer, &mut planned_log, &planned_clock, |ports| {
        planned_host.go(ports)
    })
    .unwrap();
    let writes_before = trainer.resistance_writes.len();
    let sim = with_ports(&mut trainer, &mut planned_log, &planned_clock, |ports| {
        planned_host.set_control_mode(ports, ControlMode::Sim)
    })
    .unwrap();
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(2),
        "an unknown watt/gear relation answers gear 2"
    );
    assert_eq!(trainer.resistance_writes.len(), writes_before + 1);
    let stepped = with_ports(&mut trainer, &mut planned_log, &planned_clock, |ports| {
        planned_host.set_gear(ports, 3)
    })
    .unwrap();
    assert_eq!(
        stepped.live.as_ref().and_then(|live| live.gear_level),
        Some(3),
        "the accepted gear is the displayed stat"
    );
    assert_eq!(
        trainer.resistance_writes.last(),
        Some(&GearLevel::new(3).unwrap())
    );

    // In ERG the gear control is refused and the live gear is empty again.
    let erg = with_ports(&mut trainer, &mut planned_log, &planned_clock, |ports| {
        planned_host.set_control_mode(ports, ControlMode::Erg)
    })
    .unwrap();
    assert_eq!(erg.live.as_ref().and_then(|live| live.gear_level), None);
    let writes_before = trainer.resistance_writes.len();
    let err = with_ports(&mut trainer, &mut planned_log, &planned_clock, |ports| {
        planned_host.set_gear(ports, 4)
    })
    .unwrap_err();
    assert!(matches!(err, AppError::GearUnavailableInErg), "got {err:?}");
    assert_eq!(
        trainer.resistance_writes.len(),
        writes_before,
        "a refused setter never reaches the port"
    );
}

#[test]
fn a_free_ride_switches_to_erg_sets_a_target_and_keeps_it_across_the_round_trip() {
    let mut host = host();
    let mut trainer = free_ride_trainer().with_samples(4);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let started = start_free_ride(&mut host, &mut trainer, &mut log, &clock);
    let ride = started.ride_id.clone().expect("ride id");
    let sim = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 4)
    })
    .unwrap();
    assert_eq!(sim.live.as_ref().and_then(|live| live.gear_level), Some(4));

    // Two recorded samples build the live graph of the free ride.
    for _ in 0..2 {
        assert_eq!(
            with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
            1
        );
        clock.advance_ms(1_000);
    }

    // SIM → ERG: the first switch opens at the effective FTP (200 W), writes
    // it through the setpoint path and shows no resistance stat in ERG.
    let erg = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Erg)
    })
    .unwrap();
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert_eq!(erg.target_w, Some(watts(200)));
    assert_eq!(erg.written_target_w, Some(watts(200)));
    assert!(erg.enforcing);
    assert_eq!(erg.setpoint, SetpointState::Requested);
    assert_eq!(trainer.writes, vec![watts(200)]);
    assert_eq!(trainer.releases, 1, "ERG needs no release");
    let live = erg.live.as_ref().expect("readout");
    assert!(live.free_ride);
    assert_eq!(live.gear_level, None, "SIM resistance is not in force");
    assert_eq!(
        live.tolerance_w,
        Some(watts(10)),
        "the ERG-02 band of the manual target (200 W -> max(10, 5 %) = 10 W)"
    );
    assert_eq!(live.graph.len(), 2, "the live graph keeps the ridden watts");
    assert_eq!(
        live.graph[0].power_w,
        Some(watts(200)),
        "the graph is the ride's actual power, no plan band"
    );
    assert_eq!(mode_switches(&log, &ride), vec![ControlMode::Erg]);

    // The manual target goes through the same ERG setpoint path.
    let target = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_free_target(ports, 250)
    })
    .unwrap();
    assert_eq!(target.target_w, Some(watts(250)));
    assert_eq!(target.written_target_w, Some(watts(250)));
    assert_eq!(target.setpoint, SetpointState::Requested);
    assert_eq!(
        target.live.as_ref().and_then(|live| live.tolerance_w),
        Some(watts(13)),
        "the band follows the new target (250 W -> 13 W)"
    );
    assert_eq!(trainer.writes, vec![watts(200), watts(250)]);
    assert_eq!(
        mode_switches(&log, &ride),
        vec![ControlMode::Erg],
        "a target change is no mode switch"
    );
    // A tick with no retry due writes nothing (the free-ride retry path is
    // idle when no target is pending).
    clock.advance_ms(500);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(trainer.writes, vec![watts(200), watts(250)]);

    // The domain bounds (25…=1500 W) are the core's check: out-of-range
    // values change nothing and never reach the trainer.
    for bad in [0u16, 24, 1_501, u16::MAX] {
        let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
            host.set_free_target(ports, bad)
        })
        .unwrap_err();
        assert!(
            matches!(err, AppError::Domain(DomainError::FreeTargetOutOfRange(v)) if v == bad),
            "got {err:?}"
        );
    }
    assert_eq!(trainer.writes, vec![watts(200), watts(250)]);
    let still = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(still.target_w, Some(watts(250)));

    // ERG → SIM: one release and the remembered gear rewritten, the target
    // stays as the reference, nothing is enforced and the gear is back in
    // force.
    let sim = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Sim)
    })
    .unwrap();
    assert_eq!(sim.control_mode, ControlMode::Sim);
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, SetpointState::Idle);
    assert_eq!(sim.target_w, Some(watts(250)), "target kept as reference");
    assert_eq!(sim.written_target_w, None);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.tolerance_w),
        Some(watts(13)),
        "the SIM reference target keeps the ERG-02 band (LIVE-01, #348)"
    );
    assert_eq!(trainer.releases, 2);
    assert_eq!(
        trainer.resistance_writes,
        vec![
            GearLevel::new(0).unwrap(),
            GearLevel::new(4).unwrap(),
            GearLevel::new(4).unwrap()
        ],
        "the remembered gear is written back on the way to SIM"
    );
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(4),
        "the manual gear is kept for the way back"
    );

    // In SIM there is no watt target to set: refused before the port.
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_free_target(ports, 300)
    })
    .unwrap_err();
    assert_eq!(err, AppError::FreeTargetUnavailable);
    assert_eq!(trainer.writes, vec![watts(200), watts(250)]);
    assert_eq!(
        mode_switches(&log, &ride),
        vec![ControlMode::Erg, ControlMode::Sim]
    );

    // Returning to SIM keeps a changed gear, and SIM → ERG again keeps
    // the manual target instead of reopening at the FTP default.
    let resistance = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 5)
    })
    .unwrap();
    assert_eq!(
        resistance.live.as_ref().and_then(|live| live.gear_level),
        Some(5)
    );
    let erg_again = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Erg)
    })
    .unwrap();
    assert_eq!(erg_again.control_mode, ControlMode::Erg);
    assert_eq!(erg_again.target_w, Some(watts(250)));
    assert_eq!(erg_again.written_target_w, Some(watts(250)));
    assert!(erg_again.enforcing);
    assert_eq!(trainer.releases, 2, "no second release on the way to ERG");
    assert_eq!(trainer.writes, vec![watts(200), watts(250), watts(250)]);
    assert_eq!(
        mode_switches(&log, &ride),
        vec![ControlMode::Erg, ControlMode::Sim, ControlMode::Erg]
    );
}

#[test]
fn a_free_ride_erg_pause_holds_twenty_percent_and_refuses_a_target_while_paused() {
    let mut host = host();
    let mut trainer = free_ride_trainer().with_samples(1);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_free_ride(&mut host, &mut trainer, &mut log, &clock);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Erg)
    })
    .unwrap();
    assert_eq!(trainer.writes, vec![watts(200)]);

    // Pause steps the manual target to 20 % (40 W) like a planned ride.
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused.paused);
    assert_eq!(
        paused.target_w,
        Some(watts(200)),
        "full target is restored on resume"
    );
    assert_eq!(paused.written_target_w, Some(watts(40)), "20 % of 200 W");
    assert_eq!(paused.setpoint, SetpointState::Diverted);
    assert!(!paused.enforcing);
    assert_eq!(trainer.writes, vec![watts(200), watts(40)]);

    // The paused hold owns the setpoint: a target change is refused.
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_free_target(ports, 300)
    })
    .unwrap_err();
    assert_eq!(err, AppError::Domain(DomainError::RidePaused));
    assert_eq!(trainer.writes, vec![watts(200), watts(40)]);

    // Resume restores the full target at once and runs the 5 s lead-in.
    clock.advance_ms(1_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1,
        "recording continues while paused"
    );
    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert!(!resumed.paused && resumed.in_lead_in);
    assert_eq!(resumed.target_w, Some(watts(200)));
    assert_eq!(resumed.written_target_w, Some(watts(200)));
    assert_eq!(resumed.setpoint, SetpointState::Requested);
    assert_eq!(trainer.writes, vec![watts(200), watts(40), watts(200)]);
    // Through the resume lead-in the free-ride retry path writes nothing.
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(trainer.writes, vec![watts(200), watts(40), watts(200)]);
}

#[test]
fn a_free_ride_target_retry_waits_while_paused() {
    let mut host = host();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_free_ride(&mut host, &mut trainer, &mut log, &clock);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Erg)
    })
    .unwrap();
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let retrying = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_free_target(ports, 300)
    })
    .unwrap();
    assert_eq!(retrying.setpoint, SetpointState::Retrying);

    clock.advance_ms(400);
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused.paused);
    let writes_at_pause = trainer.writes.clone();
    clock.advance_ms(600);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(
        trainer.writes, writes_at_pause,
        "the §9.4 retry waits while the ride is paused"
    );
}

#[test]
fn a_free_ride_target_refusal_uses_the_erg_retry_ladder_and_warns_when_permanent() {
    let mut host = host();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_free_ride(&mut host, &mut trainer, &mut log, &clock);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Erg)
    })
    .unwrap();
    assert_eq!(trainer.writes, vec![watts(200)]);

    // Transient refusal: the target stays pending on the §9.4 ladder and the
    // previous written target stays displayed until the retry lands.
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let retrying = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_free_target(ports, 300)
    })
    .unwrap();
    assert_eq!(retrying.target_w, Some(watts(300)));
    assert_eq!(retrying.written_target_w, Some(watts(200)));
    assert_eq!(retrying.setpoint, SetpointState::Retrying);
    assert!(retrying.enforcing);
    assert_eq!(trainer.writes, vec![watts(200)]);

    // 400 ms is before the 500 ms backoff; 100 ms later the tick writes the
    // identical target through the free-ride retry path.
    clock.advance_ms(400);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(trainer.writes, vec![watts(200)]);
    clock.advance_ms(100);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(trainer.writes, vec![watts(200), watts(300)]);
    let settled = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(settled.target_w, Some(watts(300)));
    assert_eq!(settled.written_target_w, Some(watts(300)));
    assert_eq!(settled.setpoint, SetpointState::Applied);
    let attempts = host.setpoint_attempts();
    assert_eq!(attempts.len(), 3, "switch, refused target, retry");
    assert_eq!(attempts[2].write, 2);
    assert!(host.notices().is_empty(), "a repaired refusal is no notice");

    // Permanent refusal: the ride warns and raises the §9.7 notice; the
    // previous written target stays in force and nothing retries.
    trainer.fail_next = Some(PortError::Rejected {
        code: 2,
        permanent: true,
    });
    let warned = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_free_target(ports, 320)
    })
    .unwrap();
    assert_eq!(warned.target_w, Some(watts(320)));
    assert_eq!(warned.written_target_w, Some(watts(300)));
    assert_eq!(warned.setpoint, SetpointState::Warned);
    assert!(!warned.enforcing);
    assert_eq!(host.notices().len(), 1);
    assert_eq!(
        host.notices()[0].cause,
        NoticeCause::Fault(Fault::InvalidParameter)
    );
    for _ in 0..5 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    }
    assert_eq!(
        trainer.writes,
        vec![watts(200), watts(300)],
        "a permanent refusal never retries"
    );
}

#[test]
fn an_idle_or_sim_free_ride_and_a_planned_ride_refuse_the_free_target() {
    let mut host = host();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_free_target(ports, 200)
    })
    .unwrap_err();
    assert!(
        matches!(err, AppError::WrongSessionState { .. }),
        "got {err:?}"
    );

    // Free ride in SIM: no ERG target to set.
    start_free_ride(&mut host, &mut trainer, &mut log, &clock);
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_free_target(ports, 200)
    })
    .unwrap_err();
    assert_eq!(err, AppError::FreeTargetUnavailable);
    assert!(trainer.writes.is_empty());

    // Planned ride: its target is the plan's, not a manual free-ride target.
    let mut planned_host = host_with_planned_ride();
    let mut planned_log = InMemoryLog::default();
    let planned_clock = ManualClock::new(EPOCH_MS);
    with_ports(&mut trainer, &mut planned_log, &planned_clock, |ports| {
        planned_host.go(ports)
    })
    .unwrap();
    let writes_before = trainer.writes.len();
    let err = with_ports(&mut trainer, &mut planned_log, &planned_clock, |ports| {
        planned_host.set_free_target(ports, 240)
    })
    .unwrap_err();
    assert_eq!(err, AppError::FreeTargetUnavailable);
    assert_eq!(
        trainer.writes.len(),
        writes_before,
        "a refused free target never reaches the port"
    );
}

#[test]
fn a_record_only_free_ride_switches_to_erg_and_shows_its_target_without_writing() {
    // DEV-05 no device: the ERG free ride behaves like a record-only ERG —
    // the target is visible and nothing is written to the port.
    let mut host = host().with_no_device();
    let mut trainer = free_ride_trainer().with_samples(2);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let started = start_free_ride(&mut host, &mut trainer, &mut log, &clock);
    let ride = started.ride_id.clone().expect("ride id");
    assert_eq!(started.control_mode, ControlMode::Sim);
    assert_eq!(started.target_w, None);

    let erg = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Erg)
    })
    .unwrap();
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert_eq!(erg.target_w, Some(watts(200)), "the target is visible");
    assert_eq!(erg.written_target_w, None, "nothing was written");
    assert_eq!(erg.setpoint, SetpointState::Idle);
    assert!(!erg.enforcing, "record-only ERG enforces nothing");
    assert!(
        erg.live.as_ref().is_some_and(|live| live.free_ride),
        "still the free-ride readout"
    );
    assert!(trainer.writes.is_empty());
    assert_eq!(trainer.releases, 0);
    assert_eq!(mode_switches(&log, &ride), vec![ControlMode::Erg]);

    let target = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_free_target(ports, 300)
    })
    .unwrap();
    assert_eq!(target.target_w, Some(watts(300)));
    assert_eq!(target.written_target_w, None);
    assert!(trainer.writes.is_empty(), "a record-only ride never writes");

    // Back to SIM and again to ERG: the target survives, still no write.
    let sim = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Sim)
    })
    .unwrap();
    assert_eq!(sim.target_w, Some(watts(300)));
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(2),
        "without a remembered gear the rule falls back to gear 2"
    );
    let erg_again = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Erg)
    })
    .unwrap();
    assert_eq!(erg_again.target_w, Some(watts(300)));
    assert!(trainer.writes.is_empty());

    // Pause and resume hold the target with no write either way.
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert_eq!(paused.target_w, Some(watts(300)));
    assert_eq!(paused.written_target_w, None);
    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert_eq!(resumed.target_w, Some(watts(300)));
    assert_eq!(resumed.written_target_w, None);

    // Recording and the summary are unchanged by the mode switch and target.
    for _ in 0..2 {
        clock.advance_ms(1_000);
        assert_eq!(
            with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
            1
        );
    }
    let live = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(live.samples, 2);
    assert_eq!(
        live.live.as_ref().map(|readout| readout.graph.len()),
        Some(1),
        "both samples carry the same frozen ride time inside the 5 s resume \
         lead-in, so they share one 1 s update window (LIVE-02, #678)"
    );
    let finalised = with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports)).unwrap();
    assert_eq!(finalised.ride, ride);
    let record = log.read_record(&ride).unwrap().expect("stored record");
    assert!(record.header.free_ride);
    let summary = summarize_ride(&record, None, true);
    assert!(summary.free_ride);
    assert!(summary.zones.is_empty());
    assert!(summary.intervals.is_empty());
    assert!(!summary.graph.points.is_empty());
    assert!(trainer.writes.is_empty());
}

#[test]
fn the_record_only_erg_switch_is_idempotent() {
    let trainer = free_ride_trainer();
    let clock = ManualClock::new(EPOCH_MS);
    let mut ride = sb_app::RideCore::open_with_mode(
        &clock,
        sb_domain::RideId::new("ride-record-only").unwrap(),
        ControlMode::Sim,
    );
    ride.enter_erg_without_control(watts(200));
    assert_eq!(ride.mode(), ControlMode::Erg);
    ride.enter_erg_without_control(watts(200));
    assert_eq!(
        ride.mode(),
        ControlMode::Erg,
        "a repeated switch is a no-op"
    );
    assert!(trainer.writes.is_empty());
}

#[test]
fn a_read_only_trainer_free_ride_switches_to_erg_record_only() {
    let capabilities = Capabilities {
        control: false,
        simulation: false,
        resistance: false,
        power: true,
        cadence: true,
        missing: sb_ports::MissingCharacteristics::CONTROL_POINT,
        ..Capabilities::default()
    };
    let mut host = host().with_trainer_capabilities(&capabilities);
    let mut trainer = FakeTrainer::read_only().with_samples(1);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_free_ride(&mut host, &mut trainer, &mut log, &clock);

    let erg = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Erg)
    })
    .unwrap();
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert_eq!(erg.target_w, Some(watts(200)));
    assert_eq!(erg.written_target_w, None);
    assert!(!erg.enforcing);
    let target = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_free_target(ports, 275)
    })
    .unwrap();
    assert_eq!(target.target_w, Some(watts(275)));
    assert!(trainer.writes.is_empty());
    assert!(trainer.resistance_writes.is_empty());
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

fn host_with_planned_ride() -> SessionHost {
    let mut host = host();
    host.choose("test-free-steady").unwrap();
    host
}

#[test]
fn a_trainer_without_resistance_records_the_free_ride_with_no_resistance_stat() {
    let mut host = host().with_trainer_capabilities(&Capabilities {
        control: true,
        simulation: true,
        resistance: false,
        power: true,
        cadence: true,
        missing: sb_ports::MissingCharacteristics::TARGET_RESISTANCE,
        ..Capabilities::default()
    });
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    let running = start_free_ride(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(trainer.releases, 1, "SIM still enters with one release");
    assert!(
        trainer.resistance_writes.is_empty(),
        "no baseline resistance write without the capability"
    );
    assert_eq!(
        running.live.as_ref().and_then(|live| live.gear_level),
        Some(0),
        "the gear reads the neutral baseline even without the write"
    );
    assert!(running.live.as_ref().is_some_and(|live| live.free_ride));

    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 3)
    })
    .unwrap_err();
    assert_eq!(
        err,
        AppError::Port(PortError::Unsupported(
            MissingCharacteristic::TargetResistance.reason()
        )),
        "the trainer names the missing resistance target"
    );
    assert!(trainer.resistance_writes.is_empty());
    assert!(trainer.writes.is_empty());
}

#[test]
fn a_read_only_trainer_records_a_free_ride_with_no_resistance() {
    let capabilities = Capabilities {
        control: false,
        simulation: false,
        resistance: false,
        power: true,
        cadence: true,
        missing: sb_ports::MissingCharacteristics::CONTROL_POINT,
        ..Capabilities::default()
    };
    let mut host = host().with_trainer_capabilities(&capabilities);
    let mut trainer = FakeTrainer::read_only().with_samples(2);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    let running = start_free_ride(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(trainer.releases, 0, "a read-only trainer takes no release");
    assert!(trainer.writes.is_empty());
    assert!(trainer.resistance_writes.is_empty());
    assert_eq!(
        running.live.as_ref().and_then(|live| live.gear_level),
        Some(0),
        "the gear reads the neutral baseline in record-only too"
    );
    assert!(running.live.as_ref().is_some_and(|live| live.free_ride));

    // Recording still works, and the gear setter is accepted and shown with
    // no port write — a record-only ride takes the athlete's gear like the
    // free ride's ERG target (#346).
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 2)).unwrap(),
        2
    );
    let shown = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 3)
    })
    .unwrap();
    assert_eq!(
        shown.live.as_ref().and_then(|live| live.gear_level),
        Some(3),
        "the accepted gear is shown on a record-only ride"
    );
    assert!(trainer.resistance_writes.is_empty());
    assert!(trainer.writes.is_empty());
}

#[test]
fn a_workout_started_after_a_free_ride_gets_a_new_ride_id() {
    let mut host = host();
    let mut trainer = free_ride_trainer().with_samples(2);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    // A pending workout selection is dropped by the free ride.
    host.choose("test-free-steady").unwrap();
    let running = start_free_ride(&mut host, &mut trainer, &mut log, &clock);
    let free_ride_id = running.ride_id.clone().unwrap();
    assert_eq!(running.workout_id, None);
    assert!(matches!(
        host.choose("test-free-steady").unwrap_err(),
        AppError::WrongSessionState { .. }
    ));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 2)).unwrap();
    clock.advance_ms(2_000);
    let finalised = with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports)).unwrap();
    assert_eq!(finalised.ride, free_ride_id);

    // The next workout is a fresh host (the shell rebuilds it after finish)
    // and a new ride: the wall clock has moved (a later epoch), the id is
    // new, the header is not a free ride and the mode memory is still the
    // workout's ERG.
    let workout_clock = ManualClock::new(EPOCH_MS + 7_000);
    let mut next = SessionHost::new(
        WorkoutLibrary::new([steady_template()]).unwrap(),
        SessionSettings::default(),
    );
    next.choose("test-free-steady").unwrap();
    let planned = with_ports(&mut trainer, &mut log, &workout_clock, |ports| {
        next.go(ports)
    })
    .unwrap();
    let workout_id = planned.ride_id.clone().unwrap();
    assert_ne!(
        workout_id, free_ride_id,
        "WKT-26: a workout after a free ride starts a new ride, never appends"
    );
    assert_eq!(
        planned.workout_id.as_ref().map(WorkoutId::as_str),
        Some("test-free-steady")
    );
    assert_eq!(planned.plan.as_ref().map(|plan| plan.blocks.len()), Some(2));
    assert_eq!(
        planned.control_mode,
        ControlMode::Erg,
        "the free ride never changed the workout's carried mode"
    );
    assert_eq!(
        next.start_mode(),
        Some((ControlMode::Erg, StartModeSource::Carried))
    );
    let free_header = log
        .headers
        .iter()
        .find(|header| header.ride_id == free_ride_id)
        .unwrap();
    assert!(free_header.free_ride);
    let planned_header = log
        .headers
        .iter()
        .find(|header| header.ride_id == workout_id)
        .unwrap();
    assert!(!planned_header.free_ride);

    // The free ride's stored record is untouched by the workout and still
    // holds exactly its two samples.
    assert_eq!(log.read(&free_ride_id).unwrap().len(), 2);
    assert_eq!(log.read(&workout_id).unwrap().len(), 0);
}

/// ANA-12 / BE-39: a free ride's header copies the stored max HR and its
/// source at Start, exactly like a planned ride.
#[test]
fn a_free_ride_header_copies_the_max_hr_and_its_source() {
    let mut host = SessionHost::new(
        WorkoutLibrary::new([steady_template()]).unwrap(),
        SessionSettings::default().with_max_hr(Some(sb_domain::MaxHr::measured(185).unwrap())),
    );
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    start_free_ride(&mut host, &mut trainer, &mut log, &clock);

    let header = &log.headers[0];
    assert!(header.free_ride);
    assert_eq!(header.max_hr_bpm, Some(185));
    assert_eq!(header.max_hr_source, Some(sb_domain::MaxHrSource::Measured));
}
