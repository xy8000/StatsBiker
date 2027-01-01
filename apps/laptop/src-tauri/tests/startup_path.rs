//! #281 / #282 / #286 — the start path, the multi-instance behaviour and the
//! Bluetooth-contention notice, proven in the default build (no radio, no
//! desktop, no webview):
//!
//! * T1: `Shell` built with three remembered devices makes **no** device call;
//!   the shell answers commands and lists the three devices as `connecting`
//!   while the trainer's `connect` is blocked in the device lane; released,
//!   the devices settle independently (`ready` / `lost`).
//! * T2: `choose_workout` and `go` answer while the trainer is still
//!   `connecting` — the ride starts record-only, like a missing device.
//! * A3: `Startup::open_bounded` waits a bounded budget, hands out `Opening`
//!   when a second connection holds the store lock, and the ready shell after
//!   it commits; `shell(0)` answers the retryable "still opening" error; a
//!   failed open is a `Failed(ErrorDto)` with the readable reason.
//! * A5: two `Shell` instances over one data directory both open, read and
//!   write (busy_timeout path, no `database is locked`).
//! * A4: a ride belongs to one process — the second instance's `pump` is
//!   refused non-retryably while the first keeps recording.
//! * A6/#286: an adapter-classified `PortError::Busy` surfaces on the device
//!   line as the honest contention word (`busy`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_app::WorkoutLibrary;
use sb_domain::{DeviceId, DeviceRole, GearLevel, Watt};
use sb_ports::{
    Ack, Capabilities, ClockPort, DiscoveredTrainer, PortError, RememberedDevice,
    RememberedDevicesPort, SampleTick, ScanCancel, ScanHandle, TrainerPort,
};
use sb_shell_laptop::startup::{STARTUP_BUDGET, Startup};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeProbe, FakeTrainer, ManualClock, test_budget};

const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);

/// How long a command may take while the device lane is blocked on a connect.
/// The connect stays blocked until the test releases the gate, so a command
/// that waited for it would stall for the whole gate, not for this bound.
/// The limit is deliberately generous: under the llvm-cov coverage job the
/// instrumented run adds scheduling stalls and store commits (the same class
/// of flake that took `pause` to 218 ms in `shell_threading_service`), and a
/// 100 ms wall-clock budget turned that jitter into a red main run.
/// The base is scaled by `test_budget` on the instrumented coverage runner
/// (`SB_TEST_TIME_SCALE=4`), and stays 2 s everywhere else.
const BLOCKED_CONNECT_ANSWER_LIMIT: Duration = Duration::from_secs(2);

/// How long the test waits for one store open to finish (#292) — the same
/// allowance `sb-shell-core/src/startup.rs`'s own startup tests use. The
/// wait only bounds a hang: a fresh store runs the pending migrations as one
/// fsync'd transaction each (`synchronous=FULL`), which a busy shared runner
/// can stretch past the production 4 s command wait (`STARTUP_WAIT`) — the
/// `shell sim (no radio)` job proved that on the run that introduced the
/// commit handshake. `Ready` still has to appear.
const FRESH_STORE_WAIT: Duration = Duration::from_secs(30);

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-startup-path-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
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

fn remember(dir: &TempDir, devices: &[(&str, &str, DeviceRole)]) {
    let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
    for (id, name, role) in devices {
        store
            .remember_device(&RememberedDevice::new(DeviceId::new(*id), *name, *role))
            .expect("remember the device");
    }
}

#[derive(Default)]
struct GateState {
    armed: bool,
    entered: bool,
    released: bool,
}

/// A gate a blocked `connect` waits on, like `BlockingConnect` in
/// `device_pairing_service.rs`.
#[derive(Default)]
struct Gate {
    state: Mutex<GateState>,
    cv: Condvar,
}

impl Gate {
    fn arm(&self) {
        let mut state = self.state.lock().expect("gate lock");
        state.armed = true;
        state.released = false;
        state.entered = false;
    }

    fn enter(&self) {
        let mut state = self.state.lock().expect("gate lock");
        if !state.armed || state.released {
            return;
        }
        state.entered = true;
        self.cv.notify_all();
        while !state.released {
            state = self.cv.wait(state).expect("gate wait");
        }
    }

    fn wait_entered(&self, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        let mut state = self.state.lock().expect("gate lock");
        while !state.entered {
            let now = Instant::now();
            assert!(now < deadline, "the blocked connect was never entered");
            let (guard, _) = self
                .cv
                .wait_timeout(state, deadline - now)
                .expect("gate wait_timeout");
            state = guard;
        }
    }

    fn release(&self) {
        let mut state = self.state.lock().expect("gate lock");
        state.released = true;
        self.cv.notify_all();
    }
}

/// The real `FakeTrainer` behind a connect counter, a blocking gate on
/// `connect`, and a list of ids whose connect answers `NotFound` (a sleeping
/// device that must not hold the next device up).
struct CountingTrainer {
    inner: FakeTrainer,
    gate: Arc<Gate>,
    block: Arc<AtomicBool>,
    connects: Arc<AtomicUsize>,
    sleeping: Vec<&'static str>,
    busy: Vec<&'static str>,
}

impl CountingTrainer {
    fn new(inner: FakeTrainer, gate: Arc<Gate>, block: Arc<AtomicBool>) -> Self {
        Self {
            inner,
            gate,
            block,
            connects: Arc::new(AtomicUsize::new(0)),
            sleeping: Vec::new(),
            busy: Vec::new(),
        }
    }

    fn connects(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.connects)
    }

    fn with_sleeping(mut self, ids: &[&'static str]) -> Self {
        self.sleeping = ids.to_vec();
        self
    }

    fn with_busy(mut self, ids: &[&'static str]) -> Self {
        self.busy = ids.to_vec();
        self
    }
}

impl TrainerPort for CountingTrainer {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.inner.scan(timeout)
    }

    fn scan_cancellable(
        &mut self,
        timeout: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.inner.scan_cancellable(timeout, cancel)
    }

    fn scan_handle(&self) -> Option<Arc<dyn ScanHandle>> {
        self.inner.scan_handle()
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        self.connects.fetch_add(1, Ordering::SeqCst);
        if self.block.load(Ordering::SeqCst) {
            self.gate.enter();
        }
        if self.busy.contains(&id.as_str()) {
            return Err(PortError::Busy("adapter busy"));
        }
        if self.sleeping.contains(&id.as_str()) {
            return Err(PortError::NotFound(id.to_string()));
        }
        self.inner.connect(id)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.inner.request_control()
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        self.inner.set_target(target)
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.inner.release()
    }

    fn set_gear(&mut self, percent: GearLevel) -> Result<Ack, PortError> {
        self.inner.set_gear(percent)
    }

    fn state(&self) -> sb_domain::DeviceState {
        self.inner.state()
    }

    fn poll_sample(&mut self, wait: Duration) -> Result<Option<SampleTick>, PortError> {
        self.inner.poll_sample(wait)
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.inner.disconnect()
    }

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        self.inner.disconnect_device(device)
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.inner.linked_devices()
    }
}

fn runtime(
    dir: &TempDir,
    trainer: Box<dyn TrainerPort + Send>,
    clock: Arc<ManualClock>,
) -> Runtime {
    Runtime {
        clock: clock as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer,
        probe: Box::new(FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

/// #281 T1 + T2: the window exists and answers before any device connects.
#[test]
fn the_start_reconnect_does_not_block_the_shell_start() {
    let dir = TempDir::new("t1");
    remember(
        &dir,
        &[
            ("fake-hr", "Fake HR", DeviceRole::HeartRate),
            ("fake-kickr", "Fake Kickr", DeviceRole::Control),
            ("fake-pedals", "Fake Pedals", DeviceRole::Power),
        ],
    );
    let gate = Arc::new(Gate::default());
    gate.arm();
    let block = Arc::new(AtomicBool::new(true));
    let trainer = CountingTrainer::new(
        FakeTrainer::new(controllable()).with_samples(10),
        Arc::clone(&gate),
        Arc::clone(&block),
    )
    .with_sleeping(&["fake-pedals"]);
    let connects = trainer.connects();
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = runtime(&dir, Box::new(trainer), Arc::clone(&clock));

    let started = Instant::now();
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    let elapsed = started.elapsed();
    let open_limit = test_budget(Duration::from_millis(250));
    assert!(
        elapsed < open_limit,
        "the shell opens without any device call, took {elapsed:?} (limit {open_limit:?})"
    );
    assert_eq!(
        connects.load(Ordering::SeqCst),
        0,
        "no trainer-port call happened before the shell returned"
    );

    // The three remembered devices are listed from the first frame as
    // `connecting`, control first (the order of `reconnect_order`).
    let home = shell.home_state().expect("home answers");
    let ids: Vec<&str> = home.devices.iter().map(|line| line.id.as_str()).collect();
    assert_eq!(ids, vec!["fake-kickr", "fake-hr", "fake-pedals"]);
    assert!(
        home.devices.iter().all(|line| line.state == "connecting"),
        "all remembered devices are connecting: {:?}",
        home.devices
            .iter()
            .map(|line| line.state)
            .collect::<Vec<_>>()
    );

    // Now the background reconnect starts; the first connect blocks in the
    // device lane while the command surface keeps answering fast.
    shell.start_remembered_devices();
    gate.wait_entered(test_budget(Duration::from_secs(5)));
    let command_started = Instant::now();
    let _ = shell.home_state().expect("home answers while connecting");
    let _ = shell.devices_state().expect("the devices state answers");
    let _ = shell.session_state();
    let answer_limit = test_budget(BLOCKED_CONNECT_ANSWER_LIMIT);
    let command_elapsed = command_started.elapsed();
    assert!(
        command_elapsed < answer_limit,
        "commands answer while the trainer is connecting, took {command_elapsed:?} (limit {answer_limit:?})"
    );

    // #281 T2: choosing a workout and GO answer while the trainer is still
    // connecting; the ride starts record-only, exactly as with no device.
    let choose_started = Instant::now();
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("a workout is chosen while the trainer is connecting");
    let running = shell
        .go(None)
        .expect("GO answers while the trainer is connecting");
    let go_elapsed = choose_started.elapsed();
    assert!(
        go_elapsed < answer_limit,
        "choose + GO answer while connecting, took {go_elapsed:?} (limit {answer_limit:?})"
    );
    assert_eq!(running.state, "running");
    assert_eq!(
        running.written_target_w, None,
        "no target was written while the trainer is connecting (record-only)"
    );
    assert!(!running.enforcing, "the record-only ride enforces nothing");

    // Release the gate: the control device becomes ready, the second device
    // too, and the sleeping one ends up lost without holding the others up.
    block.store(false, Ordering::SeqCst);
    gate.release();
    assert!(
        shell.wait_io_idle(test_budget(Duration::from_secs(5))),
        "the start reconnect finishes"
    );
    let home = shell
        .home_state()
        .expect("home answers after the reconnect");
    let state_of = |id: &str| {
        home.devices
            .iter()
            .find(|line| line.id == id)
            .map(|line| line.state)
            .expect("the remembered device is listed")
    };
    assert_eq!(state_of("fake-kickr"), "ready");
    assert_eq!(state_of("fake-hr"), "ready");
    assert_eq!(
        state_of("fake-pedals"),
        "reconnecting",
        "the sleeping remembered device is retried on the DEV-07 ladder"
    );
    assert!(
        connects.load(Ordering::SeqCst) >= 3,
        "every remembered device was attempted: {}",
        connects.load(Ordering::SeqCst)
    );
    shell.shutdown();
}

/// #282 A3: the bounded startup — ready fast, `Opening` while a second
/// connection holds the store, readable failure, retryable wait error.
///
/// The lock release is a two-step **handshake**, not a budget: the holder
/// thread signals on a second `mpsc` channel only after its `COMMIT` returned
/// and the main thread waits for that signal before `startup.shell(...)`. The
/// earlier version signalled the release *sent* rather than *committed*, so on
/// the llvm-cov runner the shell's wait raced the holder's commit and failed
/// spuriously (main CI, `the shell opens once the lock is released`). Nothing
/// in the assertion changes — the lock is guaranteed held while `Opening` is
/// observed and the retryable zero-wait error is read. The budgets scale
/// through `test_budget` on the instrumented runner: `STARTUP_BUDGET` for the
/// bounded open, `FRESH_STORE_WAIT` for the wait after the commit handshake
/// (the fresh store's migrations, not the 4 s production command wait).
#[test]
fn a_slow_store_is_opening_and_a_failure_is_readable() {
    let dir = TempDir::new("slow");
    // An empty database file with a write lock held by another connection:
    // the first open's journal-mode/migration step has to wait for it.
    let path = dir.0.join(DATABASE_FILE_NAME);
    let holder = rusqlite::Connection::open(&path).expect("raw connection opens");
    holder
        .execute_batch("BEGIN IMMEDIATE;")
        .expect("hold the write lock");
    let (release_tx, release_rx) = mpsc::channel::<()>();
    // Signalled only *after* the `COMMIT` returned: the lock being released is
    // what the caller may wait on, never the release merely having been sent.
    let (committed_tx, committed_rx) = mpsc::channel::<()>();
    let release = std::thread::spawn(move || {
        release_rx
            .recv()
            .expect("the test signals the lock release");
        holder
            .execute_batch("COMMIT;")
            .expect("commit the held lock");
        committed_tx
            .send(())
            .expect("the test waits for the commit");
    });

    let startup = Startup::open_bounded(&dir.0, test_budget(STARTUP_BUDGET));
    match &startup {
        Startup::Opening(_) => {}
        Startup::Ready(_) => panic!("a locked store cannot be ready within the budget"),
        Startup::Failed(error) => panic!("a locked store is opening, not failed: {error:?}"),
    }
    // A zero wait answers the retryable "still opening" error (#282).
    let wait_error = match startup.shell(Duration::ZERO) {
        Ok(_) => panic!("the shell is not ready yet"),
        Err(error) => error,
    };
    assert!(wait_error.retryable);
    assert_eq!(
        wait_error.reason.as_deref(),
        Some("storeStillOpening"),
        "#755: the still-opening answer names its reason"
    );
    assert_eq!(
        wait_error.copy_key.as_deref(),
        Some("app.error.stillOpening"),
        "#755: the still-opening answer names its copy key"
    );
    assert!(
        wait_error.message.contains("still opening"),
        "{}",
        wait_error.message
    );
    // #755: the lock wait is a recorded start stage while the shell is still
    // opening — the diagnostics report reads it from this snapshot.
    let wait_started = std::time::Instant::now();
    let progress = loop {
        let progress = sb_shell_core::startup::current_progress()
            .expect("the locked start registered its progress");
        if progress
            .trail
            .iter()
            .any(|stage| stage.name == "store-lock-wait")
        {
            break progress;
        }
        assert!(
            wait_started.elapsed() < test_budget(FRESH_STORE_WAIT),
            "the lock wait is in the stage trail: {:?}",
            progress.trail
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(progress.state, "opening");

    // Once the other connection commits — the handshake waits for the commit
    // signal, not for the release having been sent — the same slot yields the
    // shell.
    release_tx
        .send(())
        .expect("the holder waits for the release");
    committed_rx
        .recv()
        .expect("the holder commits the held lock");
    let shell = startup
        .shell(test_budget(FRESH_STORE_WAIT))
        .expect("the shell opens once the lock is released");
    assert!(shell.home_state().is_ok());
    shell.shutdown();
    release.join().expect("the holder finishes");

    // A failed start is a readable non-retryable error, never a panic. The
    // budget is generous on purpose: the assertion is the failure kind, and a
    // loaded instrumented runner must not turn the spawn into an `Opening`.
    let broken = TempDir::new("broken");
    std::fs::write(broken.0.join(DATABASE_FILE_NAME), b"not a sqlite file")
        .expect("the corrupt file is written");
    let failed = Startup::open_bounded(&broken.0, test_budget(FRESH_STORE_WAIT));
    match &failed {
        Startup::Failed(error) => {
            assert!(!error.retryable);
            assert!(error.message.contains("store error"), "{}", error.message);
        }
        Startup::Ready(_) => panic!("a corrupt store must not open"),
        Startup::Opening(_) => panic!("the failure is known within the budget"),
    }
}

/// #282 A5: two shells on one data directory both work; writes from both
/// sides wait their turn instead of failing with `database is locked`.
#[test]
fn two_shells_share_one_data_dir_and_write_from_both_sides() {
    let dir = TempDir::new("two-shells");
    let first = Shell::open(&dir.0).expect("the first shell opens");
    let second = Shell::open(&dir.0).expect("the second shell starts beside the first");

    let first_home = first.home_state().expect("the first home reads");
    let second_home = second.home_state().expect("the second home reads");
    assert_eq!(first_home.preselected_id, second_home.preselected_id);

    let first_saved = first
        .set_ftp(230)
        .expect("the first instance writes its settings");
    assert_eq!(first_saved.state, "idle");
    let second_reads = second
        .athlete_settings()
        .expect("the second instance reads the settings");
    assert_eq!(
        second_reads.ftp_w, 230,
        "the second instance sees the write"
    );

    second
        .set_ftp(240)
        .expect("the second instance writes while the first is open");
    let seen_by_first = first
        .athlete_settings()
        .expect("the first instance reads the other write");
    assert_eq!(seen_by_first.ftp_w, 240);
    // Neither instance was blocked or refused: alternating writes succeed.
    for ftp in [245u16, 250, 255] {
        first.set_ftp(ftp).expect("the first instance writes again");
        let seen = second
            .athlete_settings()
            .expect("the second instance reads again");
        assert_eq!(seen.ftp_w, ftp);
    }
    first.shutdown();
    second.shutdown();
}

/// #282 A4: one ride belongs to one process. The second instance resuming the
/// same unfinished ride is refused non-retryably at its first sample batch;
/// the first instance keeps recording.
#[test]
fn a_ride_is_recorded_by_one_process_only() {
    let dir = TempDir::new("ride-owner");

    let clock_a = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime_a = runtime(
        &dir,
        Box::new(FakeTrainer::new(controllable()).with_samples(10)),
        Arc::clone(&clock_a),
    );
    let owner = Shell::from_runtime(runtime_a, SLOW_TICK).expect("the owner shell opens");
    owner.start_remembered_devices();
    owner.pair_device("fake-kickr").expect("the trainer pairs");
    owner
        .choose_workout("starter-vo2max-30-15")
        .expect("a workout is chosen");
    owner.go(None).expect("the ride starts");
    let first_batch = owner.pump(1).expect("the owner records its first sample");
    assert_eq!(first_batch, 1, "one sample was recorded by the owner");
    let ride_id = owner
        .home_state()
        .expect("home reads")
        .unfinished_ride_id
        .unwrap_or_default();
    let _ = ride_id;

    // A second instance opens the same data directory while the first still
    // holds the ride: it sees the unfinished ride and resumes it too.
    let clock_b = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime_b = runtime(
        &dir,
        Box::new(FakeTrainer::new(controllable()).with_samples(10)),
        Arc::clone(&clock_b),
    );
    let other = Shell::from_runtime(runtime_b, SLOW_TICK).expect("the second shell opens");
    let unfinished = other
        .home_state()
        .expect("the second home reads")
        .unfinished_ride_id
        .expect("the unfinished ride is offered in the second instance");
    other
        .resume_unfinished_ride(&unfinished)
        .expect("the second instance resumes the offered ride");

    // The owner records the next sample; the second instance's batch now
    // carries a stale sequence number and is refused non-retryably.
    assert_eq!(
        owner.pump(1).expect("the owner keeps recording"),
        1,
        "the owner's second sample was recorded"
    );
    let refused = other
        .pump(1)
        .expect_err("the second instance must not write the same ride");
    assert!(
        !refused.retryable,
        "a foreign ride sequence is a permanent refusal: {refused:?}"
    );
    assert!(
        refused
            .message
            .contains("recorded by another StatsBiker window"),
        "the refusal names the other instance: {}",
        refused.message
    );
    // The owner still records normally after the refusal.
    assert_eq!(owner.pump(1).expect("the owner's ride is undisturbed"), 1);
    owner.shutdown();
    other.shutdown();
}

/// #282 A6 / #286: an adapter-classified busy refusal is an ordinary `lost`
/// device with the honest `busy` contention word on its line, never a crash
/// and never a freeze.
#[test]
fn a_ble_busy_refusal_is_shown_on_the_device_line() {
    let dir = TempDir::new("busy");
    remember(&dir, &[("fake-kickr", "Fake Kickr", DeviceRole::Control)]);
    let gate = Arc::new(Gate::default());
    let trainer = CountingTrainer::new(
        FakeTrainer::new(controllable()).with_samples(1),
        Arc::clone(&gate),
        Arc::new(AtomicBool::new(false)),
    )
    .with_busy(&["fake-kickr"]);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = runtime(&dir, Box::new(trainer), clock);
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    shell.start_remembered_devices();
    assert!(
        shell.wait_io_idle(test_budget(Duration::from_secs(5))),
        "the busy connect is recorded"
    );

    let home = shell.home_state().expect("home answers");
    let line = &home.devices[0];
    assert_eq!(
        line.state, "reconnecting",
        "the failed start connect keeps the retried state (DEV-11)"
    );
    assert_eq!(
        line.contention,
        Some("busy"),
        "the adapter's classification reaches the device line"
    );
    let dto = shell.devices_state().expect("the devices state answers");
    assert_eq!(
        dto.devices[0].line.contention,
        Some("busy"),
        "the Devices surface carries the same word"
    );
    // The shell still answers: no panic, no freeze.
    assert!(shell.session_state().state == "idle");
    shell.shutdown();
}
