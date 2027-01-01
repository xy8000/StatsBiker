//! The app start path (#281, #282): the window must exist before the store
//! is ready and a failed start must be said out loud.
//!
//! `Shell::open` opens the SQLite store, runs pending migrations and reads
//! the settings — milliseconds normally, up to the 3 s busy timeout when a
//! second instance holds the write lock (#282). Running it in Tauri's `setup`
//! hook would block the event loop: the window would be drawn and answer no
//! paint ("not responding"). [`Startup::open_bounded`] therefore runs the
//! open on a worker thread and waits at most [`STARTUP_BUDGET`]; if the shell
//! is not ready by then the command surface gets [`Startup::Opening`] and the
//! window paints and answers while the shell finishes. Any startup failure is
//! a [`Startup::Failed`] carrying the readable `ErrorDto` — never a silent
//! panic.
//!
//! This module compiles without the `shell` feature, so the default workspace
//! test job proves both the fast path, the opening path and the failure path
//! without a webview and without a radio.

use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use sb_ipc::ErrorDto;

use crate::service::Shell;

/// How long `setup` waits for `Shell::open` before the window is shown with
/// the shell still opening (#282).
pub const STARTUP_BUDGET: Duration = Duration::from_millis(500);

/// How long one command handler waits for the shell before it answers the
/// retryable "still opening" error (#282, #755): one SQLite busy-timeout wait
/// (`BUSY_TIMEOUT` 3 s) plus a 1 s margin. A migration-run lock wait
/// (`MIGRATION_WAIT` 30 s) legitimately outlasts one command wait and answers
/// the retryable `storeStillOpening` error; the UI retries inside its boot
/// budget instead of freezing the first read.
pub const STARTUP_WAIT: Duration = Duration::from_millis(4_000);

/// The retryable message a command gets when the shell is still opening.
pub const STILL_OPENING_MESSAGE: &str =
    "the store is still opening — another StatsBiker window may be using it";

/// The error reason word of the retryable still-opening answer (#755): the UI
/// identifies the answer by `retryable == true` plus this reason, never by
/// matching the message text.
pub const STILL_OPENING_REASON: &str = "storeStillOpening";

/// The copy key of the still-opening answer (#755): the UI prints the
/// catalogue sentence instead of the wire message.
pub const STILL_OPENING_COPY_KEY: &str = "app.error.stillOpening";

/// How many stage marks the startup trail keeps (#755).
const STARTUP_TRAIL_CAP: usize = 64;

/// One stage mark of the shell start: the stage word and the monotonic ms
/// since the startup worker started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupStage {
    pub name: String,
    pub at_ms: u64,
}

/// The progress of the one shell start of this process (#755): the state word
/// (`opening` | `ready` | `failed`), the current stage word and when it was
/// entered, and the trail of stage changes (deduped, capped at 64).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupProgress {
    pub state: String,
    pub stage: String,
    pub stage_ms: u64,
    pub trail: Vec<StartupStage>,
}

/// The latest shell start of this process (#755): the error report and the
/// diagnostics export read the stage trail from here.
static LATEST_PROGRESS: OnceLock<Mutex<Option<Arc<OpeningSlot>>>> = OnceLock::new();

/// The progress snapshot of the latest shell start in this process, or `None`
/// before any start ran (#755). Stage words only — no path, no SQL, no error
/// text, no settings value.
pub fn current_progress() -> Option<StartupProgress> {
    let guard = LATEST_PROGRESS
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(poisoned);
    guard.as_ref().map(|slot| slot.progress_snapshot())
}

enum SlotOutcome {
    Ready(Shell),
    Failed(ErrorDto),
}

impl Clone for SlotOutcome {
    fn clone(&self) -> Self {
        match self {
            SlotOutcome::Ready(shell) => SlotOutcome::Ready(shell.clone()),
            SlotOutcome::Failed(error) => SlotOutcome::Failed(error.clone()),
        }
    }
}

/// The one slot the startup worker fills; every command waits on it through
/// [`Startup::shell`].
pub struct OpeningSlot {
    outcome: Mutex<Option<SlotOutcome>>,
    ready: Condvar,
    progress: Mutex<StartupProgress>,
}

fn poisoned<T>(error: std::sync::PoisonError<T>) -> T {
    error.into_inner()
}

impl OpeningSlot {
    fn new() -> Self {
        Self {
            outcome: Mutex::new(None),
            ready: Condvar::new(),
            progress: Mutex::new(StartupProgress {
                state: "opening".to_owned(),
                stage: String::new(),
                stage_ms: 0,
                trail: Vec::new(),
            }),
        }
    }

    /// Record one stage word of the start: keeps the current stage and appends
    /// to the trail only when the word differs from the last entry and the
    /// trail is under the cap (#755).
    fn record_stage(&self, started: Instant, name: &str) {
        let at_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let mut guard = self.progress.lock().unwrap_or_else(poisoned);
        guard.stage = name.to_owned();
        guard.stage_ms = at_ms;
        let is_new = guard.trail.last().map(|last| last.name.as_str()) != Some(name);
        if is_new && guard.trail.len() < STARTUP_TRAIL_CAP {
            guard.trail.push(StartupStage {
                name: name.to_owned(),
                at_ms,
            });
        }
    }

    fn set_state(&self, state: &str) {
        let mut guard = self.progress.lock().unwrap_or_else(poisoned);
        guard.state = state.to_owned();
    }

    fn progress_snapshot(&self) -> StartupProgress {
        self.progress.lock().unwrap_or_else(poisoned).clone()
    }

    fn complete(&self, outcome: SlotOutcome) {
        let mut guard = self.outcome.lock().unwrap_or_else(poisoned);
        *guard = Some(outcome);
        self.ready.notify_all();
    }

    /// Wait at most `timeout` for the slot; `None` means still opening.
    fn wait_for(&self, timeout: Duration) -> Option<SlotOutcome> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.outcome.lock().unwrap_or_else(poisoned);
        loop {
            if let Some(outcome) = guard.as_ref() {
                return Some(outcome.clone());
            }
            let now = Instant::now();
            if now >= deadline || timeout.is_zero() {
                return None;
            }
            let remaining = deadline.saturating_duration_since(now);
            let (next, _) = self
                .ready
                .wait_timeout(guard, remaining)
                .unwrap_or_else(poisoned);
            guard = next;
        }
    }
}

/// What the app holds from `setup` on: the ready shell, the opening slot, or
/// the readable startup failure. Cloning is cheap (`Shell` is a handle).
#[derive(Clone)]
pub enum Startup {
    Ready(Shell),
    Opening(Arc<OpeningSlot>),
    Failed(ErrorDto),
}

impl Startup {
    /// Open the shell at `data_dir` on a worker thread and wait at most
    /// `budget` for it. Never panics; never blocks longer than `budget`.
    ///
    /// A finished open hands out `Ready` (or `Failed` with the real reason);
    /// an open still in flight (a second instance holding the store lock, a
    /// slow disk) hands out `Opening`, and the window is shown and answers.
    pub fn open_bounded(data_dir: impl AsRef<Path>, budget: Duration) -> Self {
        // Issue 756: the fallback process-start mark for test binaries, which
        // never call `run()`.
        crate::build_info::mark_process_start();
        let data_dir = data_dir.as_ref().to_path_buf();
        let slot = Arc::new(OpeningSlot::new());
        *LATEST_PROGRESS
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap_or_else(poisoned) = Some(Arc::clone(&slot));
        let worker_slot = Arc::clone(&slot);
        let spawned = std::thread::Builder::new()
            .name("sb-startup".into())
            .spawn(move || {
                let started = Instant::now();
                let stage = |name: &str| worker_slot.record_stage(started, name);
                stage("worker-started");
                let outcome = match Shell::open_with_stage(&data_dir, &stage) {
                    Ok(shell) => {
                        stage("shell-ready");
                        worker_slot.set_state("ready");
                        // The window exists now: the remembered devices connect
                        // in the background (#281).
                        shell.start_remembered_devices();
                        SlotOutcome::Ready(shell)
                    }
                    Err(error) => {
                        worker_slot.set_state("failed");
                        SlotOutcome::Failed(error)
                    }
                };
                worker_slot.complete(outcome);
            });
        if let Err(error) = spawned {
            return Startup::Failed(ErrorDto {
                reason: None,
                copy_key: None,
                message: format!("the start worker could not be started: {error}"),
                retryable: false,
            });
        }
        match slot.wait_for(budget) {
            Some(SlotOutcome::Ready(shell)) => Startup::Ready(shell),
            Some(SlotOutcome::Failed(error)) => Startup::Failed(error),
            None => Startup::Opening(slot),
        }
    }

    /// The shell for one command, waiting at most `timeout` while it is still
    /// opening. A failed start answers the stored non-retryable error; a
    /// timeout answers the retryable "still opening" error.
    pub fn shell(&self, timeout: Duration) -> Result<Shell, ErrorDto> {
        match self {
            Startup::Ready(shell) => Ok(shell.clone()),
            Startup::Failed(error) => Err(error.clone()),
            Startup::Opening(slot) => match slot.wait_for(timeout) {
                Some(SlotOutcome::Ready(shell)) => Ok(shell),
                Some(SlotOutcome::Failed(error)) => Err(error),
                None => Err(ErrorDto {
                    reason: Some(STILL_OPENING_REASON.to_owned()),
                    copy_key: Some(STILL_OPENING_COPY_KEY.to_owned()),
                    message: STILL_OPENING_MESSAGE.to_owned(),
                    retryable: true,
                }),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use sb_adapter_store::SqliteStore;
    use sb_domain::{DeviceId, GapCause, Metric, Millis, RideId, SourceId, Watt};
    use sb_ports::{Capabilities, ClockPort, RideLogPort, SampleTick};
    use sb_testkit::{FakeProbe, FakeTrainer, InMemorySecrets, ManualClock};

    /// The epoch of the killed ride: the ride id is `ride-<epoch>` and the
    /// header keeps the wall-clock start, so the restart time is the distance
    /// from this instant to the wall clock `Shell::open` sees (BE-27).
    const KILL_EPOCH_MS: u64 = 1_766_000_000_000;
    /// Long enough that the background tick thread never fires during a test.
    const SLOW_TICK: Duration = Duration::from_secs(600);

    /// Serialises the tests that call `open_bounded` — `current_progress()`
    /// reports the latest start of this process (#755), so two starts in
    /// parallel tests would overwrite each other's trail.
    static STARTUP_TEST_LOCK: Mutex<()> = Mutex::new(());

    fn serial_startup() -> std::sync::MutexGuard<'static, ()> {
        STARTUP_TEST_LOCK.lock().unwrap_or_else(poisoned)
    }

    /// Leave one unfinished ride with `samples` committed 1 Hz samples in
    /// `dir`: pair, choose, GO, commit the samples, then the shell shuts down
    /// without finishing the ride — the state a system-initiated kill leaves
    /// in the store (the last committed batch, DATA-01).
    fn seed_killed_ride(dir: &Path, epoch_ms: u64, samples: usize) -> String {
        let clock = Arc::new(ManualClock::new(epoch_ms));
        let mut trainer = FakeTrainer::new(Capabilities {
            control: true,
            simulation: true,
            resistance: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        });
        for _ in 0..samples {
            trainer.samples.push_back(SampleTick {
                source: SourceId::new(DeviceId::new("ble:trainer"), Metric::Power),
                at: Millis::ZERO,
                power: Some(Watt::new(200).expect("200 W is in range")),
                cadence_rpm: Some(90),
                heart_rate_bpm: None,
                speed_kmh: None,
            });
        }
        let runtime = crate::wire::Runtime {
            clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
            log: SqliteStore::open_in_data_dir(dir).expect("the store opens"),
            trainer: Box::new(trainer),
            probe: Box::new(FakeProbe::default()),
            library: sb_app::WorkoutLibrary::starter(),
            upload_base_url: crate::wire::DEFAULT_UPLOAD_BASE_URL.to_owned(),
            secrets: Box::new(InMemorySecrets::new()),
        };
        let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
        shell.pair_trainer(50).expect("the fake trainer pairs");
        shell
            .choose_workout("starter-vo2max-30-15")
            .expect("the starter is in the library");
        let running = shell.go(None).expect("GO starts the ride");
        let ride_id = running.ride_id.expect("GO opens the ride");
        for index in 0..samples {
            if index > 0 {
                clock.advance_ms(1_000);
            }
            assert_eq!(shell.pump(1).expect("a sample commits"), 1);
        }
        shell.shutdown();
        drop(shell);
        ride_id
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sb-startup-unit-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the temp dir is created");
        dir
    }

    /// How long the test waits for a fresh store (#292): the initial
    /// migrations pay one fsync per step, so a busy CI runner can take
    /// seconds. The wait only bounds a hang — `Ready` still has to appear,
    /// and a `Failed` start is still the store's real error.
    const FRESH_STORE_WAIT: Duration = Duration::from_secs(30);

    #[test]
    fn a_fresh_data_dir_is_ready_within_the_budget() {
        let _guard = serial_startup();
        let dir = temp_dir("ready");
        // `open_bounded` hands back `Ready` when the open beat the budget and
        // `Opening` when it did not; `shell` lets `Opening` resolve to `Ready`
        // within the generous wait, and keeps `Failed` an error (#292).
        let startup = Startup::open_bounded(&dir, STARTUP_BUDGET);
        let shell = startup
            .shell(FRESH_STORE_WAIT)
            .expect("a fresh store reaches ready within the generous wait");
        let home = shell.home_state().expect("home answers");
        assert!(home.devices.is_empty());
        shell.shutdown();
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unopenable_store_is_a_failed_start_not_a_panic() {
        let _guard = serial_startup();
        let dir = temp_dir("failed");
        // A directory where the database file belongs: SQLite cannot open it.
        std::fs::create_dir_all(dir.join(sb_adapter_store::DATABASE_FILE_NAME))
            .expect("the blocking directory is created");
        let startup = Startup::open_bounded(&dir, STARTUP_BUDGET);
        match &startup {
            Startup::Failed(error) => {
                assert!(!error.retryable, "a broken store is not retryable");
                assert!(!error.message.is_empty());
            }
            Startup::Ready(_) => panic!("a directory as the database file must not open"),
            Startup::Opening(_) => panic!("the failure must be known within the budget"),
        }
        let error = match startup.shell(Duration::from_millis(10)) {
            Ok(_) => panic!("a failed start must not answer a shell"),
            Err(error) => error,
        };
        assert!(!error.retryable);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BE-103 (DATA-01, DEV-06, PLT-22, CAP-07 AC5): the phone shell runs the
    /// same shared startup as the laptop — `Startup::open_bounded` →
    /// `Shell::open` → `host.recover()`. Opening a store that holds an
    /// unfinished ride with committed samples offers the same ride id on Home
    /// and records exactly one `app_restart` gap from the last committed
    /// sample to the restart wall clock; a second start writes nothing twice;
    /// `Resume` answers the same ride id.
    #[test]
    fn the_shared_startup_reopens_a_killed_ride_with_one_app_restart_gap() {
        let _guard = serial_startup();
        let dir = temp_dir("reopen-after-kill");
        let ride_id = seed_killed_ride(&dir, KILL_EPOCH_MS, 3);
        let ride = RideId::new(ride_id.clone()).expect("a ride id");

        let before_ms = crate::clock::SystemClock::new().epoch_millis();
        let startup = Startup::open_bounded(&dir, STARTUP_BUDGET);
        let shell = startup
            .shell(FRESH_STORE_WAIT)
            .expect("the recovered store is ready");
        let after_ms = crate::clock::SystemClock::new().epoch_millis();

        let home = shell.home_state().expect("home answers");
        assert_eq!(
            home.unfinished_ride_id.as_deref(),
            Some(ride_id.as_str()),
            "the phone shell offers the killed ride on Home"
        );
        assert!(
            !home.can_free_ride,
            "the free-ride entry waits for the Resume / Start fresh decision"
        );

        {
            let store = SqliteStore::open_in_data_dir(&dir).expect("the store reopens");
            let stored = RideLogPort::read_record(&store, &ride)
                .expect("the record reads back")
                .expect("the ride is stored");
            assert_eq!(
                stored.samples.len(),
                3,
                "recovered to the last committed sample"
            );
            assert_eq!(stored.gaps.len(), 1, "exactly one restart gap");
            let gap = &stored.gaps[0];
            assert_eq!(gap.cause, GapCause::AppRestart);
            assert_eq!(
                gap.start.as_millis(),
                2_000,
                "from the last committed sample"
            );
            let restart_lo = before_ms.saturating_sub(KILL_EPOCH_MS) as i64;
            let restart_hi = after_ms.saturating_sub(KILL_EPOCH_MS) as i64;
            assert!(
                gap.end.as_millis() >= restart_lo && gap.end.as_millis() <= restart_hi,
                "the gap ends at the restart wall clock ({restart_lo}..={restart_hi}), got {}",
                gap.end.as_millis()
            );
            assert!(
                gap.missed_count() > 0,
                "the silence names the missed samples"
            );
        }

        // A second start of the same store offers the same ride and writes
        // nothing twice: no duplicate gap, no second ride.
        let second_startup = Startup::open_bounded(&dir, STARTUP_BUDGET);
        let second = second_startup
            .shell(FRESH_STORE_WAIT)
            .expect("the second start is ready");
        assert_eq!(
            second
                .home_state()
                .expect("home answers")
                .unfinished_ride_id
                .as_deref(),
            Some(ride_id.as_str()),
            "restarting twice offers the same ride id"
        );
        second.shutdown();
        drop(second);
        {
            let store = SqliteStore::open_in_data_dir(&dir).expect("the store reopens");
            let record = RideLogPort::read_record(&store, &ride)
                .expect("the record reads back")
                .expect("the ride is stored");
            assert_eq!(record.gaps.len(), 1, "no duplicate gap on the second start");
            assert_eq!(
                store.unfinished_ride().expect("unfinished rides read"),
                Some(ride.clone()),
                "no second ride was opened by the second start"
            );
        }

        // Resume continues the same ride id at the restart time.
        let running = shell
            .resume_unfinished_ride(&ride_id)
            .expect("Resume continues the same ride");
        assert_eq!(running.ride_id.as_deref(), Some(ride_id.as_str()));
        assert_eq!(running.samples, 3, "the recovered samples are the ride's");
        assert_eq!(
            shell.home_state().expect("home answers").unfinished_ride_id,
            None,
            "the offer is resolved while the ride runs"
        );
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BE-103 (DATA-01, DEV-06, PLT-22): `Start fresh` through the shared
    /// startup finalises the recovered ride and creates no second ride — the
    /// store keeps the one finalised ride and nothing is offered unfinished.
    #[test]
    fn the_shared_startup_start_fresh_finalises_the_recovered_ride_and_creates_no_second_ride() {
        let _guard = serial_startup();
        let dir = temp_dir("start-fresh-after-kill");
        let ride_id = seed_killed_ride(&dir, KILL_EPOCH_MS + 100_000, 2);
        let ride = RideId::new(ride_id.clone()).expect("a ride id");

        let startup = Startup::open_bounded(&dir, STARTUP_BUDGET);
        let shell = startup
            .shell(FRESH_STORE_WAIT)
            .expect("the recovered store is ready");
        assert_eq!(
            shell
                .home_state()
                .expect("home answers")
                .unfinished_ride_id
                .as_deref(),
            Some(ride_id.as_str())
        );

        let summary = shell
            .start_fresh()
            .expect("Start fresh finalises the recovered ride");
        assert_eq!(summary.ride_id, ride_id);
        assert!(summary.finalised);
        assert_eq!(
            summary.graph.points.len(),
            2,
            "the summary is recomputed from the raw log"
        );
        {
            let store = SqliteStore::open_in_data_dir(&dir).expect("the store reopens");
            assert_eq!(
                store.unfinished_ride().expect("unfinished rides read"),
                None,
                "the recovered ride is finalised; no second ride waits"
            );
            let record = RideLogPort::read_record(&store, &ride)
                .expect("the record reads back")
                .expect("the ride is stored");
            assert_eq!(
                record.samples.len(),
                2,
                "the recovered ride's record keeps its committed samples"
            );
            assert_eq!(record.gaps.len(), 1, "the restart gap stays on record");
        }
        assert_eq!(
            shell.home_state().expect("home answers").unfinished_ride_id,
            None
        );
        let listing = shell
            .ride_history(&sb_ipc::HistoryQueryDto {
                range: "all".to_owned(),
                workout_id: None,
                sort: "newest".to_owned(),
            })
            .expect("the history reads");
        assert_eq!(
            listing.matched_count, 1,
            "exactly one ride exists — Start fresh created no second ride"
        );
        assert_eq!(listing.rides[0].ride_id, ride_id);
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corrupt_store_file_is_a_readable_failed_start() {
        let _guard = serial_startup();
        let dir = temp_dir("corrupt");
        std::fs::write(
            dir.join(sb_adapter_store::DATABASE_FILE_NAME),
            b"this is not a sqlite database",
        )
        .expect("the corrupt file is written");
        let startup = Startup::open_bounded(&dir, Duration::from_secs(2));
        match startup {
            Startup::Failed(error) => {
                assert!(
                    !error.message.is_empty() && error.message.starts_with("store error:"),
                    "the message names the store: {}",
                    error.message
                );
                assert!(!error.retryable);
            }
            Startup::Ready(_) => panic!("a corrupt file must not open"),
            Startup::Opening(_) => panic!("the refusal is known within two seconds"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_still_opening_answer_names_its_reason() {
        // An opening slot that has not been filled: the timeout arm answers the
        // retryable still-opening error naming its reason and copy key (#755).
        let startup = Startup::Opening(Arc::new(OpeningSlot::new()));
        let error = match startup.shell(Duration::ZERO) {
            Ok(_) => panic!("an unfilled slot is still opening"),
            Err(error) => error,
        };
        assert!(error.retryable);
        assert_eq!(error.reason.as_deref(), Some("storeStillOpening"));
        assert_eq!(error.copy_key.as_deref(), Some("app.error.stillOpening"));
        assert_eq!(error.reason.as_deref(), Some(STILL_OPENING_REASON));
        assert_eq!(error.copy_key.as_deref(), Some(STILL_OPENING_COPY_KEY));
        assert_eq!(error.message, STILL_OPENING_MESSAGE);
    }

    #[test]
    fn the_command_wait_covers_the_store_busy_timeout() {
        // #755: STARTUP_WAIT must cover one SQLite busy-timeout wait plus a
        // margin so a normal locked store does not answer still-opening.
        assert!(
            STARTUP_WAIT >= sb_adapter_store::BUSY_TIMEOUT + Duration::from_millis(500),
            "STARTUP_WAIT {STARTUP_WAIT:?} must cover BUSY_TIMEOUT {:?} + 500 ms",
            sb_adapter_store::BUSY_TIMEOUT
        );
    }

    #[test]
    fn the_start_stage_trail_ends_at_shell_ready() {
        let _guard = serial_startup();
        let dir = temp_dir("stage-trail");
        let startup = Startup::open_bounded(&dir, STARTUP_BUDGET);
        let shell = startup
            .shell(FRESH_STORE_WAIT)
            .expect("a fresh store reaches ready within the generous wait");
        let progress = current_progress().expect("a start registered its progress");
        assert_eq!(progress.state, "ready");
        let names: Vec<&str> = progress.trail.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names.first().copied(),
            Some("worker-started"),
            "trail starts at the worker: {names:?}"
        );
        for expected in [
            "data-dir-resolved",
            "store-open-started",
            "store-ready",
            "library-load",
            "library-opened",
            "settings-read",
        ] {
            assert!(
                names.contains(&expected),
                "trail contains {expected}: {names:?}"
            );
        }
        assert!(
            names.iter().any(|name| name.starts_with("migration-")),
            "a fresh store runs migrations and names them: {names:?}"
        );
        assert_eq!(
            names.last().copied(),
            Some("shell-ready"),
            "trail ends at shell-ready: {names:?}"
        );
        assert_eq!(progress.stage, "shell-ready");
        for pair in progress.trail.windows(2) {
            assert!(
                pair[0].at_ms <= pair[1].at_ms,
                "stage instants are non-decreasing: {pair:?}"
            );
        }
        shell.shutdown();
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_start_keeps_the_last_stage_and_state_failed() {
        let _guard = serial_startup();
        let dir = temp_dir("failed-stage");
        std::fs::write(
            dir.join(sb_adapter_store::DATABASE_FILE_NAME),
            b"this is not a sqlite database",
        )
        .expect("the corrupt file is written");
        let startup = Startup::open_bounded(&dir, Duration::from_secs(2));
        match startup {
            Startup::Failed(_) => {}
            Startup::Ready(_) => panic!("a corrupt file must not open"),
            Startup::Opening(_) => panic!("the failure is known within two seconds"),
        }
        let progress = current_progress().expect("a start registered its progress");
        assert_eq!(progress.state, "failed");
        let last = progress
            .trail
            .last()
            .expect("the failed start recorded at least one stage");
        assert_eq!(last.name, progress.stage);
        assert!(
            !progress.stage.is_empty(),
            "the last stage names where the start stopped"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_stage_trail_dedupes_and_caps_its_entries() {
        let slot = OpeningSlot::new();
        let started = Instant::now();
        slot.record_stage(started, "store-lock-wait");
        slot.record_stage(started, "store-lock-wait");
        slot.record_stage(started, "store-lock-wait");
        assert_eq!(slot.progress_snapshot().trail.len(), 1);
        for index in 0..100u32 {
            slot.record_stage(started, &format!("stage-{index}"));
        }
        let snapshot = slot.progress_snapshot();
        assert_eq!(snapshot.trail.len(), STARTUP_TRAIL_CAP);
        assert_eq!(snapshot.stage, "stage-99");
        assert_eq!(
            snapshot.stage_ms,
            snapshot.trail.last().map_or(0, |s| s.at_ms)
        );
    }
}
