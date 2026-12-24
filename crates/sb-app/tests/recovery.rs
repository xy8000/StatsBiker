//! Recovery of an unfinished ride at the application layer (DATA-01, DATA-02,
//! BE-27): the ride a crash left behind is recovered to its last committed
//! sample, the restart gap is recorded with cause, the ride is offered until
//! the athlete resumes it or starts fresh, and no second ride is created
//! beside it — all behind the ports through `sb-testkit` doubles.

use sb_app::{
    AppError, RecoveredRide, SessionHost, SessionPorts, SessionSettings, SessionSnapshot,
    SessionState, WorkoutLibrary,
};
use sb_domain::{
    ControlMode, DeviceId, EndedBy, GapCause, InterventionKind, Metric, Millis, PlanChecksum,
    RideGap, RideHeader, RideId, RidePlanSnapshot, Sample, SourceId, StartModeSource, Watt,
    build_plan, starter_templates,
};
use sb_ports::{Capabilities, Finalised, RideLogPort};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_766_000_000_000;
/// The wall clock of the restarted process: 10 s after the ride started.
const RESTART_EPOCH_MS: u64 = EPOCH_MS + 10_000;
/// The ride's own clock at the restart (wall clock since the header start).
const RESTART_AT_MS: i64 = 10_000;

fn trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Default::default()
    })
    .with_samples(8)
}

fn host() -> SessionHost {
    SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default())
}

fn power_source() -> SourceId {
    SourceId::new(DeviceId::new("fake-kickr"), Metric::Power)
}

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("in range")
}

/// The plan of the first starter (VO₂max 30/15): 5 min warm-up ramp 55→65 %
/// at 200 W base FTP (110→130 W), then 30 s at 125 % (250 W) ...
fn vo2max_plan() -> sb_domain::Plan {
    build_plan(&starter_templates()[0], None).expect("the starter plan builds")
}

/// One process: GO, `samples` committed 1 Hz samples (at 0, 1 000, … ms), then
/// the process dies without finishing the ride. Returns the ride id.
fn crashed_ride(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    samples: usize,
) -> RideId {
    host.choose("starter-vo2max-30-15")
        .expect("the first starter is in the library");
    let mut ports = SessionPorts::new(trainer, log, clock);
    let running = host.go(&mut ports).expect("GO opens the ride");
    let ride_id = running.ride_id.clone().expect("GO mints a ride id");
    assert_eq!(ride_id.as_str(), format!("ride-{EPOCH_MS}"));
    for index in 0..samples {
        if index > 0 {
            clock.advance_ms(1_000);
        }
        assert_eq!(host.pump(&mut ports, 1).expect("a sample commits"), 1);
    }
    ride_id
}

#[test]
fn a_crashed_ride_is_recovered_with_its_restart_gap_and_offered() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let ride_id = crashed_ride(&mut host(), &mut trainer, &mut log, &clock, 3);
    let plan = vo2max_plan();
    {
        let record = log.read_record(&ride_id).unwrap().unwrap();
        let stored = record
            .plan
            .as_ref()
            .expect("a planned ride stores the plan it executes");
        assert_eq!(
            stored,
            &RidePlanSnapshot::from_plan(&plan),
            "the stored plan is the snapshot of the executed plan object"
        );
        assert_eq!(
            Some(stored.plan_checksum),
            record.header.plan_checksum,
            "the stored plan and the header's plan checksum agree"
        );
    }
    let last_sample_at = Millis::from_millis(2_000);
    assert_eq!(
        log.read(&ride_id).unwrap().last().map(|s| s.at),
        Some(last_sample_at)
    );

    // The restarted process: a new clock (10 s of wall clock later), the same
    // store. Recovery reads the ride back and records the silence.
    let restart_clock = ManualClock::new(RESTART_EPOCH_MS);
    let mut restarted = host();
    let recovered: RecoveredRide = restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("recovery reads the store")
        .expect("the crashed ride is recovered");
    assert_eq!(recovered.ride_id, ride_id, "the same ride, no second ride");
    assert_eq!(recovered.restart_at_ms, RESTART_AT_MS);
    assert_eq!(
        recovered.last_seq, 3,
        "recovered to the last committed sample"
    );
    assert!(!recovered.free_ride);
    assert_eq!(restarted.unfinished_ride_id(), Some(&ride_id));

    // The gap between the last sample and the restart is recorded with cause.
    let expected_gap = RideGap::new(
        power_source(),
        last_sample_at,
        Millis::from_millis(RESTART_AT_MS),
        GapCause::AppRestart,
        1_000,
    );
    assert_eq!(
        expected_gap.missed_count(),
        7,
        "1 s missed at 3 000 … 9 000 ms"
    );
    assert_eq!(
        log.read_record(&ride_id).unwrap().unwrap().gaps,
        vec![expected_gap],
        "the restart gap is on record beside the samples"
    );
    assert_eq!(
        log.read(&ride_id).unwrap().len(),
        3,
        "the gap inserts no synthetic sample"
    );

    // Recovering twice offers the same ride and writes no second gap.
    let again = restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("a second recovery is idempotent")
        .expect("still the same unfinished ride");
    assert_eq!(again, recovered);
    assert_eq!(
        log.read_record(&ride_id).unwrap().unwrap().gaps.len(),
        1,
        "no duplicate gap mark"
    );
    assert_eq!(log.headers.len(), 1, "no duplicate ride");

    // While it waits, neither GO nor a free ride opens a second ride.
    restarted
        .choose("starter-vo2max-30-15")
        .expect("the chooser still works");
    let refused = restarted
        .go(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect_err("GO is refused while the crash-left ride waits");
    assert!(matches!(&refused, AppError::UnfinishedRide(id) if id == ride_id.as_str()));
    assert!(!refused.is_retryable());
    let free_refused = restarted
        .start_free_ride(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect_err("a free ride is refused while the unfinished ride waits");
    assert!(matches!(free_refused, AppError::UnfinishedRide(_)));
    assert_eq!(log.rides.len(), 1, "still exactly one ride");

    // Resume continues the same ride id: the clock picks up at the restart,
    // the samples continue the sequence, nothing is re-planned or rewritten.
    let resumed: SessionSnapshot = restarted
        .resume_unfinished_ride(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("Resume continues the ride");
    assert_eq!(resumed.state, SessionState::Running);
    assert_eq!(resumed.ride_id.as_ref(), Some(&ride_id));
    assert_eq!(resumed.samples, 3);
    assert_eq!(
        resumed.workout_id,
        Some(plan.workout_id.clone()),
        "Resume of a planned ride restores the stored plan's workout"
    );
    assert_eq!(resumed.name.as_deref(), Some(plan.name.as_str()));
    assert_eq!(resumed.plan, Some(plan.clone()));
    assert_eq!(resumed.block_index, Some(0), "still in the 5 min warm-up");
    assert_eq!(resumed.block_count, plan.len());
    assert_eq!(
        resumed.target_w,
        Some(watts(111)),
        "the ramp is 10 s in: 55 % + 10/300 of 55→65 % of 200 W = 110.67 → 111 W"
    );
    assert_eq!(
        resumed.written_target_w,
        Some(watts(111)),
        "the ERG setpoint is written at resume as the live path would"
    );
    assert_eq!(resumed.elapsed_ms, RESTART_AT_MS);
    let live = resumed
        .live
        .as_ref()
        .expect("a resumed planned ride has a live readout");
    assert_eq!(live.block_remaining_ms, 290_000, "300 s block, 10 s done");
    assert_eq!(
        live.workout_remaining_ms, 1_790_000,
        "1 800 s plan, 10 s of ride time"
    );
    assert!(!live.overview.is_empty(), "the interval queue is restored");
    assert_eq!(
        restarted.unfinished_ride_id(),
        None,
        "the offer is resolved once the ride runs"
    );
    assert_eq!(
        &trainer.writes[..],
        &[watts(110), watts(111)],
        "GO wrote the ramp start (110 W); Resume writes where the plan stands now (111 W)"
    );

    // The next sample follows the restart gap on the same ride.
    restart_clock.advance_ms(1_000);
    assert_eq!(
        restarted
            .pump(
                &mut SessionPorts::new(&mut trainer, &mut log, &restart_clock),
                1
            )
            .unwrap(),
        1
    );
    {
        let samples = log.read(&ride_id).unwrap();
        assert_eq!(samples.len(), 4);
        assert_eq!(samples[3].seq, 4, "the sequence carries on");
        assert_eq!(
            samples[3].at,
            Millis::from_millis(RESTART_AT_MS + 1_000),
            "after the gap's end, never inside it"
        );
    }

    // Pausing the resumed planned ride still freezes the clock and steps the
    // ERG target down; the full target stays on the snapshot for the resume.
    let paused = restarted
        .pause(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("pause freezes the clock");
    assert!(paused.paused);
    assert_eq!(paused.elapsed_ms, RESTART_AT_MS + 1_000);
    assert_eq!(
        paused.target_w,
        Some(watts(111)),
        "the full target stays on the snapshot while paused"
    );
    assert_eq!(
        paused.written_target_w,
        paused
            .target_w
            .map(|target| Watt::saturating(target.value() / 5)),
        "the paused write is 20 % of the target"
    );
    restart_clock.advance_ms(2_000);
    let frozen = restarted.snapshot(&mut SessionPorts::new(
        &mut trainer,
        &mut log,
        &restart_clock,
    ));
    assert_eq!(
        frozen.elapsed_ms,
        RESTART_AT_MS + 1_000,
        "the clock is frozen while paused"
    );
    let resuming = restarted
        .resume(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("resume starts the lead-in");
    assert!(resuming.in_lead_in);
    assert_eq!(
        resuming.written_target_w,
        Some(watts(111)),
        "the resumed write is the full plan target"
    );
    restart_clock.advance_ms(5_000);
    assert_eq!(
        restarted
            .tick(&mut SessionPorts::new(
                &mut trainer,
                &mut log,
                &restart_clock
            ))
            .expect("the lead-in clears"),
        Some(sb_domain::PauseEvent::LeadInComplete)
    );
    restart_clock.advance_ms(500);
    let running = restarted.snapshot(&mut SessionPorts::new(
        &mut trainer,
        &mut log,
        &restart_clock,
    ));
    assert_eq!(
        running.elapsed_ms,
        RESTART_AT_MS + 1_500,
        "the clock runs again from the frozen value"
    );

    // Finishing the resumed ride finalises the same ride exactly once; a third
    // process is offered nothing.
    let finalised: Finalised = restarted
        .finish(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("the resumed ride ends");
    assert_eq!(finalised.ride, ride_id);
    assert!(log.finalised.contains(&ride_id));
    assert_eq!(
        restarted
            .resume_unfinished_ride(&mut SessionPorts::new(
                &mut trainer,
                &mut log,
                &restart_clock
            ))
            .unwrap_err(),
        AppError::NoUnfinishedRide,
        "a resolved ride is not offered again"
    );
    let mut third = host();
    assert_eq!(
        third
            .recover(&mut SessionPorts::new(
                &mut trainer,
                &mut log,
                &restart_clock
            ))
            .unwrap(),
        None
    );
}

#[test]
fn start_fresh_finalises_the_recovered_ride_before_a_new_ride_is_minted() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let ride_id = crashed_ride(&mut host(), &mut trainer, &mut log, &clock, 2);

    let restart_clock = ManualClock::new(RESTART_EPOCH_MS);
    let mut restarted = host();
    let recovered = restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .unwrap()
        .expect("the crashed ride is recovered");
    assert_eq!(recovered.ride_id, ride_id);

    // Start fresh finalises the recovered ride: it ends at the restart moment
    // with one ended-by mark, and the finalisation marker is written once.
    let finalised = restarted
        .start_fresh(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("Start fresh");
    assert_eq!(finalised.ride, ride_id);
    assert_eq!(finalised.last_seq, 2);
    assert!(log.finalised.contains(&ride_id));
    assert_eq!(
        restarted
            .start_fresh(&mut SessionPorts::new(
                &mut trainer,
                &mut log,
                &restart_clock
            ))
            .unwrap_err(),
        AppError::NoUnfinishedRide,
        "a second Start fresh has nothing to finalise"
    );
    assert_eq!(
        log.read_record(&ride_id).unwrap().unwrap().interventions,
        vec![sb_domain::RideIntervention::new(
            Millis::from_millis(RESTART_AT_MS),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        )],
        "the ride ends where the app came back, marked ended by the athlete"
    );
    assert_eq!(restarted.unfinished_ride_id(), None);

    // A new ride is allowed only now, and it gets a new id (the restarted
    // clock's epoch), never the recovered one.
    restarted
        .choose("starter-vo2max-30-15")
        .expect("choose the next workout");
    let next = restarted
        .go(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("a new ride starts");
    let next_id = next.ride_id.expect("the new ride has its own id");
    assert_eq!(next_id.as_str(), format!("ride-{RESTART_EPOCH_MS}"));
    assert_ne!(next_id, ride_id);
    assert_eq!(log.headers.len(), 2, "the old ride plus the new one");
    assert_eq!(
        log.unfinished_ride().unwrap(),
        Some(next_id),
        "the new ride is the only unfinished one; the recovered one stays finalised"
    );
}

#[test]
fn a_restart_without_a_missed_tick_records_no_gap() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let ride_id = crashed_ride(&mut host(), &mut trainer, &mut log, &clock, 3);

    // The app is back 1.5 s after the ride started — before twice the expected
    // period passed since the last sample at 2 s: no tick was missed.
    let restart_clock = ManualClock::new(EPOCH_MS + 1_500);
    let mut restarted = host();
    let recovered = restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .unwrap()
        .unwrap();
    assert_eq!(
        recovered.restart_at_ms,
        Millis::from_millis(2_000).as_millis(),
        "the restart time is never earlier than the last committed sample"
    );
    assert!(
        log.read_record(&ride_id).unwrap().unwrap().gaps.is_empty(),
        "a silence that missed no expected sample is no gap"
    );
}

#[test]
fn a_free_ride_resumes_in_sim_on_the_same_ride_with_one_release() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let ride_id = {
        let mut host = host();
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let started = host.start_free_ride(&mut ports).expect("free ride opens");
        let ride_id = started.ride_id.clone().expect("a free ride has an id");
        assert_eq!(ride_id.as_str(), format!("ride-{EPOCH_MS}"));
        assert_eq!(host.pump(&mut ports, 1).unwrap(), 1);
        clock.advance_ms(1_000);
        assert_eq!(host.pump(&mut ports, 1).unwrap(), 1);
        ride_id
    };
    let releases_before = trainer.releases;
    let resistance_before = trainer.resistance_writes.len();

    let restart_clock = ManualClock::new(RESTART_EPOCH_MS);
    let mut restarted = host();
    let recovered = restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .unwrap()
        .unwrap();
    assert_eq!(recovered.ride_id, ride_id);
    assert!(
        recovered.free_ride,
        "the header's free-ride flag is recovered"
    );
    assert_eq!(restarted.unfinished_ride_id(), Some(&ride_id));

    let resumed = restarted
        .resume_unfinished_ride(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("Resume continues the free ride");
    assert_eq!(resumed.ride_id.as_ref(), Some(&ride_id));
    assert_eq!(resumed.control_mode, ControlMode::Sim);
    assert_eq!(resumed.workout_id, None, "a free ride carries no plan");
    assert_eq!(resumed.plan, None);
    assert_eq!(resumed.block_index, None);
    assert_eq!(resumed.written_target_w, None);
    assert!(
        trainer.writes.is_empty(),
        "a free ride writes no setpoint at start or at resume"
    );
    assert_eq!(
        trainer.releases,
        releases_before + 1,
        "one release re-arms the free ride's SIM session"
    );
    assert_eq!(
        trainer.resistance_writes.len(),
        resistance_before,
        "resume writes no resistance"
    );
    let live = resumed
        .live
        .as_ref()
        .expect("a resumed ride has a live readout");
    assert!(live.free_ride, "a free ride keeps its free-ride shape");
    assert_eq!(resumed.target_w, None);
}

#[test]
fn a_finished_ride_is_not_offered_again() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    {
        let mut host = host();
        host.choose("starter-vo2max-30-15").unwrap();
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.go(&mut ports).unwrap();
        assert_eq!(host.pump(&mut ports, 1).unwrap(), 1);
        let finalised = host.finish(&mut ports).expect("the ride finishes");
        assert_eq!(finalised.last_seq, 1);
    }
    let mut restarted = host();
    assert_eq!(
        restarted
            .recover(&mut SessionPorts::new(&mut trainer, &mut log, &clock))
            .expect("recovery reads the store"),
        None,
        "a finished ride is nothing to recover"
    );
    assert_eq!(restarted.unfinished_ride_id(), None);
    assert_eq!(
        restarted
            .start_fresh(&mut SessionPorts::new(&mut trainer, &mut log, &clock))
            .unwrap_err(),
        AppError::NoUnfinishedRide
    );
    assert_eq!(
        restarted
            .resume_unfinished_ride(&mut SessionPorts::new(&mut trainer, &mut log, &clock))
            .unwrap_err(),
        AppError::NoUnfinishedRide
    );
}

/// The recovered record is the one the store held: header and samples read
/// back unchanged, and the app's recovered description names what the home
/// screen needs.
#[test]
fn recovery_reads_the_ride_record_back_with_header_and_samples() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let ride_id = crashed_ride(&mut host(), &mut trainer, &mut log, &clock, 4);
    let restart_clock = ManualClock::new(RESTART_EPOCH_MS);
    let mut restarted = host();
    let recovered: RecoveredRide = restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .unwrap()
        .unwrap();
    assert_eq!(recovered.ride_id_str(), ride_id.as_str());
    let record = log.read_record(&ride_id).unwrap().unwrap();
    assert_eq!(record.samples.len(), 4);
    assert_eq!(record.header.ride_id, ride_id);
    assert_eq!(record.header.base_ftp_w.value(), 200);
    assert_eq!(record.gaps.len(), 1, "the single app_restart gap");
    assert_eq!(record.gaps[0].cause, GapCause::AppRestart);
}

/// The restart crosses the 5 min warm-up of VO₂max 30/15: `Resume` lands on
/// block 1 (30 s at 125 %), writes that steady target and shows the remaining
/// block and workout time from the stored plan and the restart time.
#[test]
fn a_resumed_planned_ride_restores_the_block_target_and_remaining_time() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let _ride_id = crashed_ride(&mut host(), &mut trainer, &mut log, &clock, 3);
    let plan = vo2max_plan();

    // 310 s of wall clock since the header start: block 0 ended at 300 s,
    // block 1 (30 s) is 10 s in. The 3 recovered samples end at 2 s, so the
    // 308 s silence is one app_restart gap.
    let restart_clock = ManualClock::new(EPOCH_MS + 310_000);
    let mut restarted = host();
    let recovered = restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .unwrap()
        .expect("the crashed ride is recovered");
    assert_eq!(recovered.restart_at_ms, 310_000);

    let writes_before = trainer.writes.len();
    let resumed = restarted
        .resume_unfinished_ride(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("Resume continues the planned ride");
    assert_eq!(resumed.block_index, Some(1), "block 0 (300 s) is behind");
    assert_eq!(resumed.block_count, plan.len());
    assert_eq!(resumed.plan, Some(plan.clone()));
    assert_eq!(resumed.target_w, Some(watts(250)), "30 s at 125 % of 200 W");
    assert_eq!(
        resumed.written_target_w,
        Some(watts(250)),
        "the first resumed write matches where the plan stands at the restart"
    );
    assert_eq!(
        &trainer.writes[writes_before..],
        &[watts(250)],
        "Resume writes the target of the block executing at 310 s"
    );
    let live = resumed.live.as_ref().expect("a live readout");
    assert_eq!(
        live.block_remaining_ms, 20_000,
        "10 s of the 30 s block are done, 20 s remain"
    );
    assert_eq!(
        live.workout_remaining_ms, 1_490_000,
        "1 800 s plan minus 310 s of ride time"
    );

    // The next tick does not write the same target twice.
    restart_clock.advance_ms(1_000);
    let mut ports = SessionPorts::new(&mut trainer, &mut log, &restart_clock);
    restarted.tick(&mut ports).unwrap();
    assert_eq!(
        trainer.writes.len(),
        writes_before + 1,
        "the steady block writes once at resume"
    );
}

/// A resumed planned ride follows the interventions on record: the manual
/// `Next` moved the block cursor (and restarted its interval), the `ScaleStep`
/// restored the ride's step count, and the mode switch is in force.
#[test]
fn a_resumed_planned_ride_follows_the_recorded_next_and_scale_step() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let ride_id = {
        let mut host = host();
        host.choose("starter-vo2max-30-15").unwrap();
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let running = host.go(&mut ports).expect("GO opens the ride");
        let ride_id = running.ride_id.clone().expect("GO mints a ride id");
        assert_eq!(host.pump(&mut ports, 1).unwrap(), 1);
        clock.advance_ms(1_000);
        let next = host.next_block(&mut ports).expect("Next moves to block 1");
        assert_eq!(next.block_index, Some(1));
        clock.advance_ms(1_000);
        let stepped = host.step_scale(&mut ports, 1).expect("one scale step");
        assert_eq!(stepped.scale_percent, 101);
        assert_eq!(stepped.effective_ftp, watts(202));
        ride_id
    };

    // Restart 6 s into the ride: block 1 began with Next at 1 s, so 5 s of its
    // 30 s are done; the scale is still 101 % (d = 1).
    let restart_clock = ManualClock::new(EPOCH_MS + 6_000);
    let mut restarted = host();
    restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .unwrap()
        .expect("the crashed ride is recovered");
    let resumed = restarted
        .resume_unfinished_ride(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("Resume continues the planned ride");
    assert_eq!(resumed.block_index, Some(1), "Next moved to block 1");
    assert_eq!(resumed.scale_percent, 101, "the ride's step count d = 1");
    assert_eq!(resumed.effective_ftp, watts(202));
    assert_eq!(
        resumed.target_w,
        Some(watts(253)),
        "125 % of 202 W, the target of block 1 at the restored scale"
    );
    assert_eq!(resumed.written_target_w, Some(watts(253)));
    assert_eq!(
        trainer.writes.last(),
        Some(&watts(253)),
        "the first resumed write uses the restored block and scale"
    );
    let live = resumed.live.as_ref().expect("a live readout");
    assert_eq!(
        live.block_remaining_ms, 25_000,
        "block 1 began at 1 s; at 6 s, 5 s of 30 s are done"
    );
    assert_eq!(
        live.workout_remaining_ms, 1_495_000,
        "the skipped 300 s warm-up is behind: 1 500 s from block 1 minus 5 s"
    );
    assert_eq!(
        log.read_record(&ride_id).unwrap().unwrap().plan,
        Some(RidePlanSnapshot::from_plan(&vo2max_plan())),
        "the stored plan is unchanged by the resume"
    );
}

/// A mode switch to SIM before the crash is restored: the resumed ride stays
/// in SIM, shows the plan target as a reference and writes no ERG setpoint.
#[test]
fn a_resumed_planned_ride_in_sim_restores_the_mode_without_a_write() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let ride_id = {
        let mut host = host();
        host.choose("starter-vo2max-30-15").unwrap();
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let running = host.go(&mut ports).expect("GO opens the ride");
        let ride_id = running.ride_id.clone().expect("GO mints a ride id");
        assert_eq!(host.pump(&mut ports, 1).unwrap(), 1);
        clock.advance_ms(1_000);
        let sim = host
            .set_control_mode(&mut ports, ControlMode::Sim)
            .expect("switch to SIM");
        assert_eq!(sim.control_mode, ControlMode::Sim);
        ride_id
    };
    let writes_before = trainer.writes.len();

    let restart_clock = ManualClock::new(EPOCH_MS + 10_000);
    let mut restarted = host();
    restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .unwrap()
        .expect("the crashed ride is recovered");
    let resumed = restarted
        .resume_unfinished_ride(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("Resume continues the planned ride");
    assert_eq!(resumed.control_mode, ControlMode::Sim);
    assert_eq!(resumed.block_index, Some(0));
    assert_eq!(
        resumed.target_w,
        Some(watts(111)),
        "the plan target stays on the snapshot as a reference"
    );
    assert_eq!(resumed.written_target_w, None);
    assert_eq!(
        trainer.writes.len(),
        writes_before,
        "Resume in SIM writes no ERG setpoint"
    );
    assert!(log.read_record(&ride_id).unwrap().unwrap().plan.is_some());
}

/// A record that carries an `EndedBy` mark (the ride ended before the crash,
/// the finalisation never landed) resumes without re-executing the plan: the
/// displayed target and remaining times stay where the ride ended and no
/// setpoint is written.
#[test]
fn a_resumed_ride_with_an_ended_by_mark_writes_no_target_and_keeps_its_position() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let ride_id = crashed_ride(&mut host(), &mut trainer, &mut log, &clock, 3);
    log.append_intervention(
        &ride_id,
        &sb_domain::RideIntervention::new(
            Millis::from_millis(2_000),
            0,
            InterventionKind::EndedBy(EndedBy::WorkoutComplete),
        ),
    )
    .unwrap();
    let writes_before = trainer.writes.len();

    let restart_clock = ManualClock::new(RESTART_EPOCH_MS);
    let mut restarted = host();
    restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .unwrap()
        .expect("the crashed ride is recovered");
    let resumed = restarted
        .resume_unfinished_ride(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("Resume continues the ride");
    assert_eq!(resumed.block_index, Some(0));
    assert_eq!(
        resumed.target_w,
        Some(watts(110)),
        "the ramp position at the EndedBy moment (2 s), not at the restart"
    );
    assert_eq!(resumed.written_target_w, None);
    assert_eq!(
        trainer.writes.len(),
        writes_before,
        "no target is written after an EndedBy mark"
    );
    let live = resumed.live.as_ref().expect("a live readout");
    assert_eq!(live.block_remaining_ms, 298_000, "300 s block, 2 s done");
    assert_eq!(
        live.workout_remaining_ms, 1_798_000,
        "1 800 s plan, 2 s done"
    );

    // Ticks after the resume still write nothing and move no block.
    restart_clock.advance_ms(1_000);
    let after = {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &restart_clock);
        restarted.tick(&mut ports).unwrap();
        restarted.snapshot(&mut ports)
    };
    assert_eq!(trainer.writes.len(), writes_before);
    assert_eq!(after.block_index, Some(0));
    assert_eq!(after.target_w, Some(watts(110)));
}

/// A planned ride stored before the plan was persisted (migration 14) has
/// `plan: None` in its record and resumes exactly as BE-27 shipped it:
/// recording continues, no plan is restored and no target is written.
#[test]
fn a_pre_migration_ride_without_a_stored_plan_resumes_as_before() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let ride_id = RideId::new(format!("ride-{EPOCH_MS}")).unwrap();
    let plan = vo2max_plan();
    let header = RideHeader::at_start(
        ride_id.clone(),
        EPOCH_MS,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_plan_checksum(PlanChecksum::parse(&plan.checksum().to_string()).unwrap());
    log.open_ride(&header).expect("a pre-migration ride opens");
    for seq in 1..=3u64 {
        let sample = Sample {
            seq,
            at: Millis::from_millis((seq as i64 - 1) * 1_000),
            source: power_source(),
            power: Some(watts(110)),
            cadence_rpm: Some(90),
            heart_rate_bpm: Some(140),
            speed_kmh: None,
        };
        log.append(&ride_id, &[sample]).unwrap();
    }
    assert_eq!(
        log.read_record(&ride_id).unwrap().unwrap().plan,
        None,
        "the record carries no stored plan"
    );

    let restart_clock = ManualClock::new(RESTART_EPOCH_MS);
    let mut restarted = host();
    let recovered = restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .unwrap()
        .expect("a plan-less unfinished ride is still recovered");
    assert!(!recovered.free_ride);
    assert_eq!(log.read_record(&ride_id).unwrap().unwrap().gaps.len(), 1);

    let resumed = restarted
        .resume_unfinished_ride(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("Resume continues the plan-less ride");
    assert_eq!(resumed.ride_id.as_ref(), Some(&ride_id));
    assert_eq!(resumed.workout_id, None);
    assert_eq!(resumed.plan, None);
    assert_eq!(resumed.target_w, None);
    assert_eq!(resumed.block_index, None);
    assert_eq!(resumed.written_target_w, None);
    assert!(
        trainer.writes.is_empty(),
        "a pre-migration ride writes no target on resume"
    );

    // Without a plan in memory a SIM → ERG switch stays EmptyTemplate and
    // changes nothing (WKT-18, §8.8): no silent mode change on a plan-less
    // continuation.
    let sim = restarted
        .set_control_mode(
            &mut SessionPorts::new(&mut trainer, &mut log, &restart_clock),
            ControlMode::Sim,
        )
        .expect("the plan-less ride switches to SIM");
    assert_eq!(sim.control_mode, ControlMode::Sim);
    let refused = restarted
        .set_control_mode(
            &mut SessionPorts::new(&mut trainer, &mut log, &restart_clock),
            ControlMode::Erg,
        )
        .unwrap_err();
    assert_eq!(
        refused,
        AppError::Domain(sb_domain::DomainError::EmptyTemplate)
    );
    assert_eq!(
        restarted
            .snapshot(&mut SessionPorts::new(
                &mut trainer,
                &mut log,
                &restart_clock
            ))
            .control_mode,
        ControlMode::Sim,
        "the refused switch leaves the ride in SIM"
    );
}

#[test]
fn a_planned_ride_resumed_in_sim_carries_the_baseline_gear_and_writes_nothing() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut first = host();
    first
        .choose("starter-vo2max-30-15")
        .expect("the first starter is in the library");
    let ride_id = {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let running = first.go(&mut ports).expect("GO opens the ride");
        let ride_id = running.ride_id.clone().expect("GO mints a ride id");
        // The athlete switches to SIM before the crash (records the
        // ModeSwitch intervention; the unknown gear map picks gear 2).
        let sim = first
            .set_control_mode(&mut ports, ControlMode::Sim)
            .expect("the planned ride switches to SIM");
        assert_eq!(sim.live.as_ref().and_then(|live| live.gear_level), Some(2));
        for index in 0..2 {
            if index > 0 {
                clock.advance_ms(1_000);
            }
            assert_eq!(first.pump(&mut ports, 1).expect("a sample commits"), 1);
        }
        ride_id
    };

    // The restarted process: the ride comes back in SIM with the baseline
    // gear 0 shown and no write (WKT-26, #346 — the baseline is not a choice).
    let restart_clock = ManualClock::new(RESTART_EPOCH_MS);
    let mut restarted = host();
    let recovered = restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("recovery reads the store")
        .expect("the crashed ride is recovered");
    assert_eq!(recovered.ride_id, ride_id);
    let writes_before = trainer.resistance_writes.clone();
    let releases_before = trainer.releases;
    let prep = restarted
        .prepare_resume_unfinished_ride(&mut log, &restart_clock)
        .expect("the resume is prepared");
    let resumed = restarted
        .complete_resume_unfinished_ride(prep, Ok(()), None, &mut log, &restart_clock)
        .expect("the ride resumes");
    assert_eq!(resumed.control_mode, ControlMode::Sim);
    assert_eq!(
        resumed.live.as_ref().and_then(|live| live.gear_level),
        Some(0),
        "a ride resumed in SIM shows the baseline gear 0"
    );
    assert_eq!(
        trainer.resistance_writes, writes_before,
        "the resume writes no gear"
    );
    assert_eq!(trainer.releases, releases_before);

    // The baseline is not a choice: an ERG → SIM switch after the resume
    // selects the rule gear (unknown map → gear 2) and writes it.
    let erg = restarted
        .set_control_mode(
            &mut SessionPorts::new(&mut trainer, &mut log, &restart_clock),
            ControlMode::Erg,
        )
        .expect("the resumed ride switches to ERG");
    assert_eq!(erg.live.as_ref().and_then(|live| live.gear_level), None);
    let sim = restarted
        .set_control_mode(
            &mut SessionPorts::new(&mut trainer, &mut log, &restart_clock),
            ControlMode::Sim,
        )
        .expect("the resumed ride returns to SIM");
    assert_eq!(sim.live.as_ref().and_then(|live| live.gear_level), Some(2));
}
