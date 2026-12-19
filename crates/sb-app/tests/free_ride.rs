//! BE-22 — free ride: a SIM session with manual resistance and no target
//! (WKT-26, LIVE-11, WKT-23, DATA-01, DATA-02).
//!
//! What these tests pin:
//! * a free ride opens a ride in SIM with no plan and no target, records
//!   samples through the same append path and finalises once;
//! * `target_w` stays `None` and no setpoint is ever written — the executor
//!   does nothing, ticks write nothing and pause/resume write nothing;
//! * the manual resistance setter goes through the trainer port
//!   (`TrainerPort::set_resistance`), is bounded to 0…=100 % and updates the
//!   live readout's `resistanceLevel`; a planned ride refuses it;
//! * the live readout is the free-ride shape: `freeRide = true`, no zone, no
//!   overview, no graph, no remaining times and no progress;
//! * the summary of the stored free ride has `free_ride = true`, empty zones
//!   and intervals and no Sweet Spot line;
//! * a workout started after the free ride is a new ride with a new id, never
//!   an append to it, and the mode memory of WKT-17 is untouched.

use sb_app::{
    AppError, SessionHost, SessionPorts, SessionSettings, SessionSnapshot, SessionState,
    WorkoutLibrary,
};
use sb_domain::{
    ControlMode, DomainError, InterventionKind, ResistancePercent, Segment, SegmentKind,
    SetpointState, StartModeSource, Target, TargetSpec, TemplatePart, Watt, WorkoutId,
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
    assert_eq!(
        live.resistance_level,
        Some(0),
        "the neutral baseline is in force"
    );
    assert_eq!(live.block_remaining_ms, 0);
    assert_eq!(live.workout_remaining_ms, 0);
    assert_eq!(live.progress_permille, 0);
    assert_eq!(live.target_zone, None);
    assert_eq!(live.tolerance_w, None);
    assert!(live.overview.is_empty(), "no plan, no overview");
    assert!(
        live.graph.is_empty(),
        "WKT-26: no graph is drawn on a free ride"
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
        vec![ResistancePercent::new(0).unwrap()],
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
fn a_free_ride_refuses_erg_scale_and_next_and_second_free_ride() {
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

    // There is no plan target to enforce: ERG is refused and SIM stays.
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Erg)
    })
    .unwrap_err();
    assert!(matches!(err, AppError::FreeRideHasNoPlan(_)), "got {err:?}");
    let after = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(after.control_mode, ControlMode::Sim);
    assert!(!after.enforcing);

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

    // Resistance is bounded to 0…=100 %: 101 never reaches the port.
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_resistance(ports, 101)
    })
    .unwrap_err();
    assert!(
        matches!(
            err,
            AppError::Domain(DomainError::ResistanceOutOfRange(101))
        ),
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
fn the_resistance_setter_goes_through_the_port_and_a_planned_ride_refuses_it() {
    let mut host = host();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_free_ride(&mut host, &mut trainer, &mut log, &clock);

    // The setter writes through the port and shows up as the live stat.
    let set = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_resistance(ports, 42)
    })
    .unwrap();
    assert_eq!(
        set.live.as_ref().and_then(|live| live.resistance_level),
        Some(42),
        "the accepted resistance is the displayed stat"
    );
    assert_eq!(
        trainer.resistance_writes,
        vec![
            ResistancePercent::new(0).unwrap(),
            ResistancePercent::new(42).unwrap()
        ]
    );
    assert!(trainer.writes.is_empty(), "still no setpoint write");

    // A refused port write leaves the value in force unchanged.
    trainer.fail_next_resistance = Some(PortError::Rejected {
        code: 4,
        permanent: true,
    });
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_resistance(ports, 55)
    })
    .unwrap_err();
    assert!(matches!(err, AppError::Port(_)), "got {err:?}");
    let after = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(
        after.live.as_ref().and_then(|live| live.resistance_level),
        Some(42)
    );

    // A planned ride has a plan target, not a manual resistance: refused
    // before the port.
    let mut planned_host = host_with_planned_ride();
    let mut planned_log = InMemoryLog::default();
    let planned_clock = ManualClock::new(EPOCH_MS);
    with_ports(&mut trainer, &mut planned_log, &planned_clock, |ports| {
        planned_host.go(ports)
    })
    .unwrap();
    let writes_before = trainer.resistance_writes.len();
    let err = with_ports(&mut trainer, &mut planned_log, &planned_clock, |ports| {
        planned_host.set_resistance(ports, 30)
    })
    .unwrap_err();
    assert!(matches!(err, AppError::NotAFreeRide), "got {err:?}");
    assert_eq!(
        trainer.resistance_writes.len(),
        writes_before,
        "a refused setter never reaches the port"
    );
    let planned = with_ports(&mut trainer, &mut planned_log, &planned_clock, |ports| {
        planned_host.snapshot(ports)
    });
    assert_eq!(
        planned.live.as_ref().and_then(|live| live.resistance_level),
        None,
        "a planned ride carries no resistance level"
    );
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
        running.live.as_ref().and_then(|live| live.resistance_level),
        None
    );
    assert!(running.live.as_ref().is_some_and(|live| live.free_ride));

    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_resistance(ports, 30)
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
        running.live.as_ref().and_then(|live| live.resistance_level),
        None
    );
    assert!(running.live.as_ref().is_some_and(|live| live.free_ride));

    // Recording still works, and the resistance setter refuses with the
    // trainer's labelled reason before the port.
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 2)).unwrap(),
        2
    );
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_resistance(ports, 30)
    })
    .unwrap_err();
    assert!(
        matches!(&err, AppError::Port(PortError::Unsupported(reason)) if *reason == "FTMS Control Point missing"),
        "got {err:?}"
    );
    assert!(trainer.resistance_writes.is_empty());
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
