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
    ControlMode, DeviceId, EndedBy, GapCause, InterventionKind, Metric, Millis, RideGap, RideId,
    SourceId,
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
    assert_eq!(resumed.workout_id, None, "the record holds no plan");
    assert_eq!(resumed.plan, None);
    assert_eq!(resumed.target_w, None);
    assert_eq!(resumed.block_index, None);
    assert_eq!(resumed.elapsed_ms, RESTART_AT_MS);
    assert_eq!(
        restarted.unfinished_ride_id(),
        None,
        "the offer is resolved once the ride runs"
    );
    assert_eq!(
        trainer.writes.len(),
        1,
        "only the original GO write: the resumed planned ride executes no target"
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

    // Pausing a continuation with no target in force still freezes the clock.
    let paused = restarted
        .pause(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("pause freezes the clock");
    assert!(paused.paused);
    assert_eq!(paused.elapsed_ms, RESTART_AT_MS + 1_000);
    assert_eq!(paused.written_target_w, None, "nothing was stepped down");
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
