//! SYNC-18 — the short-ride end decision at the use-case layer: the wall
//! clock from the ride's start to the explicit `End workout` tap (pauses
//! included) against the fixed five-minute threshold, on all three session
//! kinds (planned workout, free ride, record-only), the `4:59.999` against
//! `5:00` boundary, the unchanged `>= 5:00` finish and crash-recovery path,
//! and the discard that leaves no trace and returns the host to `Idle`.

use sb_app::{
    AppError, SessionHost, SessionPorts, SessionSettings, SessionSnapshot, SessionState,
    WorkoutLibrary,
};
use sb_domain::EndRequirement;
use sb_ports::{Capabilities, RideLogPort};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

fn trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    })
    .with_samples(8)
}

fn host() -> SessionHost {
    SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default())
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

/// Start a planned workout (the first starter) on `host`.
fn start_planned(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> SessionSnapshot {
    host.choose("starter-vo2max-30-15")
        .expect("the starter is in the library");
    with_ports(trainer, log, clock, |ports| host.go(ports)).expect("GO starts the ride")
}

/// Start a free ride on `host`.
fn start_free(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> SessionSnapshot {
    with_ports(trainer, log, clock, |ports| host.start_free_ride(ports))
        .expect("the free ride starts")
}

/// Start a record-only planned ride: no device at all (DEV-05), the clock and
/// the record run and no control write is made.
fn start_record_only(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> SessionSnapshot {
    host.choose("starter-vo2max-30-15")
        .expect("the starter is in the library");
    with_ports(trainer, log, clock, |ports| host.go(ports)).expect("GO starts the record-only ride")
}

fn requirement(host: &SessionHost, clock: &ManualClock) -> EndRequirement {
    host.end_requirement(clock)
}

#[test]
fn sync18_a_planned_workout_under_five_minutes_asks_the_end_decision() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let mut clock = ManualClock::new(EPOCH_MS);
    let running = start_planned(&mut host, &mut trainer, &mut log, &clock);
    let ride = running.ride_id.clone().expect("GO mints the ride id");

    assert_eq!(
        requirement(&host, &clock),
        EndRequirement::DecisionRequired,
        "the tap right after the start is a ride under five minutes"
    );
    clock.epoch = EPOCH_MS + 299_999;
    assert_eq!(
        requirement(&host, &clock),
        EndRequirement::DecisionRequired,
        "4:59.999 is strictly under 5:00"
    );
    assert_eq!(
        host.wall_clock_ms(&clock),
        Some(299_999),
        "the wall clock runs from the ride start to this tap"
    );
    // Nothing is finalised while the decision is pending: the ride is still
    // recorded and can still be finished.
    assert!(log.finalised.is_empty());
    assert!(log.read_record(&ride).unwrap().is_some());
}

#[test]
fn sync18_a_free_ride_under_five_minutes_asks_the_end_decision() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let mut clock = ManualClock::new(EPOCH_MS);
    start_free(&mut host, &mut trainer, &mut log, &clock);

    assert_eq!(
        requirement(&host, &clock),
        EndRequirement::DecisionRequired,
        "a free ride gets the same dialog"
    );
    clock.epoch = EPOCH_MS + 120_000;
    assert_eq!(requirement(&host, &clock), EndRequirement::DecisionRequired);
}

#[test]
fn sync18_a_record_only_ride_under_five_minutes_asks_the_end_decision() {
    let mut host = host().with_no_device();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let mut clock = ManualClock::new(EPOCH_MS);
    let running = start_record_only(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(running.state, SessionState::Running);
    assert!(
        trainer.writes.is_empty(),
        "no device: the ride records without a setpoint write"
    );

    assert_eq!(
        requirement(&host, &clock),
        EndRequirement::DecisionRequired,
        "a record-only ride gets the same dialog"
    );
    clock.epoch = EPOCH_MS + 60_000;
    assert_eq!(requirement(&host, &clock), EndRequirement::DecisionRequired);
}

#[test]
fn sync18_exactly_five_minutes_finishes_without_the_dialog() {
    for (label, kind) in [("planned", 0), ("free", 1), ("record-only", 2)] {
        let mut host = if kind == 2 {
            host().with_no_device()
        } else {
            host()
        };
        let mut trainer = trainer();
        let mut log = InMemoryLog::default();
        let mut clock = ManualClock::new(EPOCH_MS);
        match kind {
            0 => {
                start_planned(&mut host, &mut trainer, &mut log, &clock);
            }
            1 => {
                start_free(&mut host, &mut trainer, &mut log, &clock);
            }
            _ => {
                start_record_only(&mut host, &mut trainer, &mut log, &clock);
            }
        }
        clock.epoch = EPOCH_MS + 299_999;
        assert_eq!(
            requirement(&host, &clock),
            EndRequirement::DecisionRequired,
            "{label}: 4:59.999 asks"
        );
        clock.epoch = EPOCH_MS + 300_000;
        assert_eq!(
            requirement(&host, &clock),
            EndRequirement::Finish,
            "{label}: exactly 5:00 finishes straight away"
        );
        clock.epoch = EPOCH_MS + 3_600_000;
        assert_eq!(
            requirement(&host, &clock),
            EndRequirement::Finish,
            "{label}: an hour is the unchanged path"
        );
        // The `>= 5:00` finish path is today's: finalise once and answer the
        // ride's finalisation.
        let finalised = with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports))
            .expect("the ride finalises");
        assert_eq!(finalised.ride.as_str(), format!("ride-{EPOCH_MS}"));
        assert_eq!(log.finalised.len(), 1, "{label}: finalised exactly once");
    }
}

#[test]
fn sync18_pauses_count_in_the_wall_clock() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let mut clock = ManualClock::new(EPOCH_MS);
    start_planned(&mut host, &mut trainer, &mut log, &clock);

    // Pause at 1:00: the ride clock freezes (LIVE-12), the wall clock does not.
    clock.epoch = EPOCH_MS + 60_000;
    clock.advance_ms(60_000);
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports))
        .expect("the ride pauses");
    assert!(paused.paused);
    // Four more minutes of pause: the ride clock still reads 1:00, while the
    // wall clock is at 5:00 — the threshold is the wall clock, so no dialog.
    clock.epoch = EPOCH_MS + 299_999;
    clock.advance_ms(239_999);
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(
        snapshot.elapsed_ms, 60_000,
        "the paused ride clock is frozen"
    );
    assert_eq!(
        requirement(&host, &clock),
        EndRequirement::DecisionRequired,
        "4:59.999 wall clock with a 1:00 ride clock still asks"
    );
    clock.epoch = EPOCH_MS + 300_000;
    assert_eq!(
        requirement(&host, &clock),
        EndRequirement::Finish,
        "5:00 wall clock with a 1:00 ride clock finishes straight away"
    );
}

#[test]
fn sync18_a_ride_continued_after_a_crash_never_asks_the_decision() {
    // A ride crashed 10 s after its start (well under five minutes).
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut crashed = host();
    let ride = start_planned(&mut crashed, &mut trainer, &mut log, &clock)
        .ride_id
        .expect("GO mints a ride id");
    drop(crashed);

    // The restarted process 10 s later: the ride is resumed, not started; its
    // wall clock cannot decide for it (crash recovery never asks, SYNC-18).
    let restart_clock = ManualClock::new(EPOCH_MS + 10_000);
    let mut restarted = host();
    restarted
        .recover(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("recovery reads the store")
        .expect("the crashed ride is recovered");
    let resumed = restarted
        .resume_unfinished_ride(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("the unfinished ride resumes");
    assert_eq!(resumed.ride_id.as_ref(), Some(&ride));
    assert_eq!(restarted.wall_clock_ms(&restart_clock), None);
    assert_eq!(
        restarted.end_requirement(&restart_clock),
        EndRequirement::Finish,
        "a ride continued after a crash never raises the end dialog"
    );

    // The guarded finish still works and finalises the resumed ride once.
    let finalised = restarted
        .finish(&mut SessionPorts::new(
            &mut trainer,
            &mut log,
            &restart_clock,
        ))
        .expect("the resumed ride finishes");
    assert_eq!(finalised.ride, ride);
}

#[test]
fn sync18_discarding_a_short_ride_leaves_no_trace_and_returns_to_idle() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let mut clock = ManualClock::new(EPOCH_MS);
    let running = start_planned(&mut host, &mut trainer, &mut log, &clock);
    let ride = running.ride_id.clone().expect("GO mints the ride id");
    // Record one sample and a pause so the ride wrote rows to drop.
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)),
        Ok(1)
    );
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).expect("the ride pauses");
    assert_eq!(log.headers.len(), 1);
    assert_eq!(log.samples.len(), 1);

    clock.epoch = EPOCH_MS + 100_000;
    assert_eq!(requirement(&host, &clock), EndRequirement::DecisionRequired);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.discard(ports))
        .expect("the short ride is discarded");

    // The host is back at Idle and no ride is offered.
    let idle = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(idle.state, SessionState::Idle);
    assert_eq!(idle.ride_id, None);
    assert_eq!(idle.samples, 0);
    assert_eq!(host.wall_clock_ms(&clock), None);

    // Every stored row of the ride is gone and **no** tombstone is written:
    // no header, no samples, no finalisation row, no history entry.
    assert!(log.headers.is_empty(), "no header row survives");
    assert!(log.rides.is_empty());
    assert!(log.samples.is_empty(), "no sample row survives");
    assert!(log.interventions.is_empty());
    assert!(log.gaps.is_empty());
    assert!(log.connection_entries.is_empty());
    assert!(log.plans.is_empty());
    assert!(log.finalisations.is_empty(), "no finalisation row");
    assert!(log.finalised.is_empty());
    assert!(log.deletions.is_empty(), "no tombstone");
    assert!(log.read_record(&ride).unwrap().is_none());
    assert!(log.finalisation(&ride).unwrap().is_none());
    assert!(log.unfinished_ride().unwrap().is_none());

    // A follow-up finish cannot resurrect the discarded ride.
    let resurrect = with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports));
    assert!(
        matches!(resurrect, Err(AppError::WrongSessionState { .. })),
        "{resurrect:?}"
    );
    assert!(log.finalisations.is_empty());
    assert!(log.headers.is_empty());

    // The next ride starts fresh with a new ride id.
    clock.epoch = EPOCH_MS + 120_000;
    let next = start_planned(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(
        next.ride_id.as_ref().map(|id| id.as_str()),
        Some(format!("ride-{}", EPOCH_MS + 120_000).as_str()),
        "a new ride id is minted"
    );
    assert_ne!(next.ride_id.as_ref(), Some(&ride));
    assert_eq!(log.headers.len(), 1);
    assert_eq!(log.headers[0].ride_id, next.ride_id.unwrap());
}

#[test]
fn sync18_a_discarded_free_ride_leaves_no_trace_too() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_free(&mut host, &mut trainer, &mut log, &clock);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.discard(ports))
        .expect("the short free ride is discarded");
    assert!(log.headers.is_empty());
    assert!(log.samples.is_empty());
    assert!(log.finalisations.is_empty());
    assert!(log.deletions.is_empty());
    let idle = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(idle.state, SessionState::Idle);
}

#[test]
fn sync18_discard_is_refused_when_no_ride_runs() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let error = with_ports(&mut trainer, &mut log, &clock, |ports| host.discard(ports))
        .expect_err("there is no ride to discard");
    assert!(
        matches!(error, AppError::WrongSessionState { .. }),
        "{error:?}"
    );
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports)).state,
        SessionState::Idle
    );
}
