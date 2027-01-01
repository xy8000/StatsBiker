//! SYNC-18 — the end-workout decision at the shell boundary: `end_workout`
//! answers the decision requirement on a ride under five minutes and finishes
//! a ride of five minutes or more; `resolve_end_decision` either runs today's
//! finish path (`save`) or drops the ride with no trace (`discard`), back at
//! Idle with no `last_finished` ride offered — a follow-up `finish_ride`
//! cannot resurrect it and the next ride starts fresh.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::RideId;
use sb_ipc::{EndDecisionAnswerDto, EndDecisionDto, EndWorkoutDto, HistoryQueryDto};
use sb_ports::{Capabilities, ClockPort, RetentionPort, RideLogPort};
use sb_shell_core::service::Shell;
use sb_shell_core::wire::{DEFAULT_UPLOAD_BASE_URL, Runtime};
use sb_testkit::{FakeProbe, FakeTrainer, InMemorySecrets};

const EPOCH_MS: u64 = 1_797_444_000_000;
/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-short-ride-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A wall clock and monotonic clock the test advances by hand: the ride start
/// stamps the epoch it opens on, the `End workout` tap reads the epoch later.
struct SteppingClock {
    epoch: AtomicU64,
    mono: AtomicU64,
}

impl SteppingClock {
    fn new(epoch_ms: u64) -> Self {
        Self {
            epoch: AtomicU64::new(epoch_ms),
            mono: AtomicU64::new(0),
        }
    }

    fn advance_ms(&self, ms: u64) {
        self.epoch.fetch_add(ms, Ordering::SeqCst);
        self.mono.fetch_add(ms, Ordering::SeqCst);
    }
}

impl ClockPort for SteppingClock {
    fn epoch_millis(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }

    fn monotonic_millis(&self) -> u64 {
        self.mono.load(Ordering::SeqCst)
    }
}

fn controllable() -> Capabilities {
    Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    }
}

fn world(tag: &str) -> (DataDir, Arc<SteppingClock>, Shell) {
    let dir = DataDir::new(tag);
    let clock = Arc::new(SteppingClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(controllable()).with_samples(4)),
        probe: Box::new(FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    (dir, clock, shell)
}

fn all_rides() -> HistoryQueryDto {
    HistoryQueryDto {
        range: "all".to_owned(),
        workout_id: None,
        sort: "newest".to_owned(),
    }
}

fn start_planned(shell: &Shell) -> String {
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    assert_eq!(running.state, "running");
    running.ride_id.expect("GO mints a ride id")
}

#[test]
fn sync18_end_workout_under_five_minutes_asks_and_discard_leaves_no_trace() {
    let (dir, clock, shell) = world("discard");
    shell.pair_trainer(50).expect("the fake trainer pairs");
    let ride_id = start_planned(&shell);
    assert_eq!(ride_id, format!("ride-{EPOCH_MS}"));

    // 4:59.999 wall clock: the core answers the decision requirement and
    // finalises nothing — the ride is still running while the dialog is up.
    clock.advance_ms(299_999);
    assert_eq!(
        shell.end_workout().expect("the end answer"),
        EndWorkoutDto::DecisionRequired
    );
    assert_eq!(
        shell.session_state().state,
        "running",
        "nothing is finalised before the athlete chooses"
    );
    assert!(
        shell.ride_summary().is_err(),
        "no summary is offered while the decision is pending"
    );

    let answer = shell
        .resolve_end_decision(EndDecisionDto::Discard)
        .expect("the discard answers");
    let EndDecisionAnswerDto::Discarded { session } = answer else {
        panic!("discard must answer Discarded, got {answer:?}");
    };
    assert_eq!(session.state, "idle");
    assert_eq!(session.ride_id, None);
    assert_eq!(shell.session_state().state, "idle");

    // No trace: no summary, no history entry, no unfinished ride, no rows.
    assert!(
        shell.finish_ride().is_err(),
        "a follow-up finish cannot resurrect the discarded ride"
    );
    assert!(
        shell.ride_summary().is_err(),
        "no last_finished ride is offered after a discard"
    );
    let history = shell
        .ride_history(&all_rides())
        .expect("the history answers");
    assert!(history.rides.is_empty(), "no history entry");
    assert_eq!(history.matched_count, 0);

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let ride = RideId::new(ride_id.clone()).expect("a valid ride id");
    assert!(store.read_record(&ride).expect("read").is_none());
    assert!(store.finalisation(&ride).expect("read").is_none());
    assert!(store.unfinished_ride().expect("read").is_none());
    assert!(store.ride_deletion(&ride).expect("read").is_none());
    drop(store);

    // The next ride starts fresh with a new ride id.
    clock.advance_ms(60_000);
    let next = start_planned(&shell);
    assert_eq!(next, format!("ride-{}", EPOCH_MS + 299_999 + 60_000));
    assert_ne!(next, ride_id);
    assert_eq!(shell.session_state().state, "running");
    shell.shutdown();
}

#[test]
fn sync18_end_workout_at_five_minutes_finishes_straight_away() {
    let (_dir, clock, shell) = world("long");
    shell.pair_trainer(50).expect("the fake trainer pairs");
    let ride_id = start_planned(&shell);

    clock.advance_ms(300_000);
    let answer = shell.end_workout().expect("the ride finishes");
    let EndWorkoutDto::Finished { summary } = answer else {
        panic!("5:00 must finish straight away, got {answer:?}");
    };
    assert_eq!(summary.ride_id, ride_id);
    assert!(summary.finalised, "finalised exactly once (DATA-02)");
    assert_eq!(shell.session_state().state, "idle");

    // A second tap answers the same finalisation (idempotent, DATA-02).
    let again = shell.end_workout().expect("a second tap answers");
    let EndWorkoutDto::Finished { summary: second } = again else {
        panic!("a repeated end_workout answers the finished ride, got {again:?}");
    };
    assert_eq!(second.ride_id, summary.ride_id);
    assert_eq!(second.ended_at_epoch_ms, summary.ended_at_epoch_ms);

    let history = shell
        .ride_history(&all_rides())
        .expect("the history answers");
    assert_eq!(history.rides.len(), 1, "the ride is in the history");
    shell.shutdown();
}

#[test]
fn sync18_save_at_the_dialog_finalises_like_todays_finish_path() {
    let (_dir, clock, shell) = world("save");
    shell.pair_trainer(50).expect("the fake trainer pairs");
    let running = shell.start_free_ride().expect("the free ride starts");
    let ride_id = running.ride_id.expect("the free ride has a ride id");

    clock.advance_ms(60_000);
    assert_eq!(
        shell.end_workout().expect("the end answer"),
        EndWorkoutDto::DecisionRequired,
        "a one-minute free ride asks first"
    );
    let answer = shell
        .resolve_end_decision(EndDecisionDto::Save)
        .expect("the save answers");
    let EndDecisionAnswerDto::Saved { summary } = answer else {
        panic!("save must answer Saved, got {answer:?}");
    };
    assert_eq!(summary.ride_id, ride_id);
    assert!(summary.finalised);
    assert!(summary.free_ride);
    assert_eq!(shell.session_state().state, "idle");

    // Today's finish path: the history entry is there; with every `ride
    // upload` switch off (the default, SYNC-16) nothing was queued.
    let history = shell
        .ride_history(&all_rides())
        .expect("the history answers");
    assert_eq!(history.rides.len(), 1);
    assert_eq!(history.rides[0].ride_id, ride_id);
    let status = shell.sync_status().expect("the sync status answers");
    assert!(
        status.queue.is_empty(),
        "ride upload is off by default: nothing is queued (SYNC-16)"
    );
    shell.shutdown();
}

#[test]
fn sync18_a_discard_answers_an_error_when_no_ride_runs() {
    let (_dir, _clock, shell) = world("idle");
    let error = shell
        .resolve_end_decision(EndDecisionDto::Discard)
        .expect_err("there is no ride to discard");
    assert!(!error.retryable, "{error:?}");
    assert_eq!(shell.session_state().state, "idle");
    // `end_workout` without a ride answers the same refusal, never a summary.
    assert!(shell.end_workout().is_err());
    shell.shutdown();
}

/// DATA-15 (issue 788): the finished ride's summary, `ride_summary` and
/// `ride_detail` all carry the all-workouts Max power curve — the store's
/// counted rides only: the just-finished ride is included (with it the only
/// counted ride, the Max equals its own curve) and an unfinished ride
/// contributes nothing.
#[test]
fn data_15_the_finished_ride_and_its_detail_carry_the_all_workouts_max_curve() {
    let (_dir, clock, shell) = world("power-curve-max");
    shell.pair_trainer(50).expect("the fake trainer pairs");
    let ride_id = start_planned(&shell);
    shell.pump(2).expect("samples pump");
    shell.tick().expect("the ride ticks");
    clock.advance_ms(1_000);
    shell.pump(2).expect("samples pump");
    shell.tick().expect("the ride ticks");
    clock.advance_ms(300_000);
    let summary = shell.finish_ride().expect("the ride finishes");
    assert!(
        !summary.power_curve.is_empty(),
        "the ride recorded power and carries its own curve"
    );
    assert_eq!(
        summary.power_curve_max, summary.power_curve,
        "with this the only counted ride, the Max curve is the ride's own curve"
    );

    let after = shell.ride_summary().expect("ride_summary answers");
    assert_eq!(
        after.power_curve_max, summary.power_curve_max,
        "ride_summary carries the same Max curve"
    );
    let detail = shell.ride_detail(&ride_id).expect("the detail answers");
    assert_eq!(
        detail.power_curve_max, summary.power_curve_max,
        "ride_detail carries the same Max curve"
    );

    // An unfinished ride must not move the Max.
    let _second = shell.start_free_ride().expect("a second ride starts");
    shell.pump(2).expect("samples pump");
    shell.tick().expect("the second ride ticks");
    let detail = shell.ride_detail(&ride_id).expect("the detail answers");
    assert_eq!(
        detail.power_curve_max, summary.power_curve_max,
        "an unfinished ride contributes nothing to the Max curve"
    );
    shell.shutdown();
}
