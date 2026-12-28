//! Review #280 (E1–E5) — the shell's threading edge in the default build:
//! the session lane answers ride commands before the setpoint ack, a blocked
//! device connect never blocks a command, five scale taps apply as five
//! intents with one write in flight, ticks never interleave with commands, and
//! a command waits at most one store commit.
//!
//! The doubles wrap the real `sb-testkit::FakeTrainer` behind a blocking gate
//! (analog `BlockingConnect` in `device_pairing_service.rs`), so these tests
//! need no trainer adapter feature and run in the default coverage build.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    DeviceId, DeviceState, GearLevel, InterventionKind, Metric, Millis, SourceId, Watt,
};
use sb_ports::{
    Ack, Capabilities, ClockPort, DiscoveredTrainer, PortError, RideLogPort, SampleTick,
    ScanCancel, ScanHandle, TrainerPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeProbe, FakeTrainer, ManualClock, test_budget};

const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);

/// How long a ride command may take while a setpoint write is blocked in the
/// device lane. It is NOT a latency budget: the write stays withheld until
/// the test calls `release_setpoint_writes`, so a command that waited for the
/// ack would stall for the whole blocked I/O lane (the old 30 s command
/// timeout), while the bound is generous enough to absorb the instrumented
/// coverage runner's scheduling and commit stalls — `pause` measured 218 ms
/// on the CI runner against a 100 ms wall-clock budget, which was a red main
/// run with no code defect behind it.
/// The base is scaled by `test_budget` on the instrumented coverage runner
/// (`SB_TEST_TIME_SCALE=4`) and stays 2 s in the plain `workspace tests` job.
const BLOCKED_WRITE_ANSWER_LIMIT: Duration = Duration::from_secs(2);

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-shell-threading-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("a valid watt value")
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

#[derive(Default)]
struct GateState {
    armed: bool,
    entered: bool,
    released: bool,
}

/// A one-shot blocking gate: when armed, [`Gate::enter`] records that it was
/// reached and waits until [`Gate::release`] is called.
#[derive(Default)]
struct Gate {
    state: Mutex<GateState>,
    cv: Condvar,
}

impl Gate {
    fn arm(&self) {
        let mut state = self.state.lock().expect("gate lock");
        state.armed = true;
        state.entered = false;
        state.released = false;
    }

    fn enter(&self) {
        let mut state = self.state.lock().expect("gate lock");
        if !state.armed {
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
            assert!(now < deadline, "the blocked port call was never entered");
            let left = deadline - now;
            let (guard, _) = self
                .cv
                .wait_timeout(state, left)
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

/// The real `FakeTrainer` behind a shared handle, with a blocking gate on
/// `set_target` (E1/E3) and `connect` (E2). Every `set_target` is counted so
/// the tests can prove one write in flight and monotonic intent order.
#[derive(Clone)]
struct ThreadedTrainer {
    inner: Arc<Mutex<FakeTrainer>>,
    setpoint_gate: Arc<Gate>,
    block_setpoints: Arc<AtomicBool>,
    connect_gate: Arc<Gate>,
    block_connects: Arc<AtomicBool>,
    observed_writes: Arc<Mutex<Vec<Watt>>>,
    in_flight: Arc<AtomicUsize>,
    max_in_flight: Arc<AtomicUsize>,
}

impl ThreadedTrainer {
    fn new(inner: FakeTrainer) -> Self {
        Self {
            inner: Arc::new(Mutex::new(inner)),
            setpoint_gate: Arc::new(Gate::default()),
            block_setpoints: Arc::new(AtomicBool::new(false)),
            connect_gate: Arc::new(Gate::default()),
            block_connects: Arc::new(AtomicBool::new(false)),
            observed_writes: Arc::new(Mutex::new(Vec::new())),
            in_flight: Arc::new(AtomicUsize::new(0)),
            max_in_flight: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn block_setpoint_writes(&self) {
        self.block_setpoints.store(true, Ordering::SeqCst);
        self.setpoint_gate.arm();
    }

    fn wait_setpoint_entered(&self) {
        self.setpoint_gate
            .wait_entered(test_budget(Duration::from_secs(5)));
    }

    fn release_setpoint_writes(&self) {
        self.block_setpoints.store(false, Ordering::SeqCst);
        self.setpoint_gate.release();
    }

    fn block_connects(&self) {
        self.block_connects.store(true, Ordering::SeqCst);
        self.connect_gate.arm();
    }

    fn wait_connect_entered(&self) {
        self.connect_gate
            .wait_entered(test_budget(Duration::from_secs(5)));
    }

    fn release_connects(&self) {
        self.block_connects.store(false, Ordering::SeqCst);
        self.connect_gate.release();
    }

    fn writes(&self) -> Vec<Watt> {
        self.observed_writes.lock().expect("writes lock").clone()
    }

    fn max_concurrent_writes(&self) -> usize {
        self.max_in_flight.load(Ordering::SeqCst)
    }

    fn with_inner<R>(&self, call: impl FnOnce(&mut FakeTrainer) -> R) -> R {
        let mut guard = self.inner.lock().expect("trainer lock");
        call(&mut guard)
    }
}

impl TrainerPort for ThreadedTrainer {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.inner.lock().expect("trainer lock").scan(timeout)
    }

    fn scan_cancellable(
        &mut self,
        timeout: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.inner
            .lock()
            .expect("trainer lock")
            .scan_cancellable(timeout, cancel)
    }

    fn scan_handle(&self) -> Option<Arc<dyn ScanHandle>> {
        self.inner.lock().expect("trainer lock").scan_handle()
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        if self.block_connects.load(Ordering::SeqCst) {
            self.connect_gate.enter();
        }
        self.inner.lock().expect("trainer lock").connect(id)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.inner.lock().expect("trainer lock").request_control()
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        let concurrent = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_in_flight.fetch_max(concurrent, Ordering::SeqCst);
        self.observed_writes
            .lock()
            .expect("writes lock")
            .push(target);
        if self.block_setpoints.load(Ordering::SeqCst) {
            self.setpoint_gate.enter();
        }
        let result = self.inner.lock().expect("trainer lock").set_target(target);
        self.in_flight.fetch_sub(1, Ordering::SeqCst);
        result
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.inner.lock().expect("trainer lock").release()
    }

    fn set_gear(&mut self, percent: GearLevel) -> Result<Ack, PortError> {
        self.inner.lock().expect("trainer lock").set_gear(percent)
    }

    fn state(&self) -> DeviceState {
        self.inner.lock().expect("trainer lock").state()
    }

    fn poll_sample(&mut self, wait: Duration) -> Result<Option<SampleTick>, PortError> {
        self.inner.lock().expect("trainer lock").poll_sample(wait)
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.inner.lock().expect("trainer lock").disconnect()
    }

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        self.inner
            .lock()
            .expect("trainer lock")
            .disconnect_device(device)
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.inner.lock().expect("trainer lock").linked_devices()
    }
}

fn power_sample(power_w: u16) -> SampleTick {
    SampleTick {
        source: SourceId::new(DeviceId::new("fake-kickr"), Metric::Power),
        at: Millis::ZERO,
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

/// Open the shell over the blocking double, pair the fake trainer and start
/// the `starter-over-under-3x12` ride (block 0 at 55 % of 200 W = 110 W).
fn start_ride(tag: &str) -> (DataDir, Shell, Arc<ManualClock>, ThreadedTrainer) {
    let dir = DataDir::new(tag);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let double = ThreadedTrainer::new(FakeTrainer::new(controllable()));
    let handle = double.clone();
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(double),
        probe: Box::new(FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    shell.pair_trainer(50).expect("the fake trainer pairs");
    shell
        .choose_workout("starter-over-under-3x12")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    assert_eq!(running.target_w, Some(110));
    assert_eq!(running.written_target_w, Some(110));
    (dir, shell, clock, handle)
}

/// Join a command thread, failing if it did not answer within `limit`.
fn join_within<T: Send + 'static>(
    handle: std::thread::JoinHandle<T>,
    limit: Duration,
    what: &str,
) -> T {
    let deadline = Instant::now() + limit;
    while !handle.is_finished() {
        assert!(
            Instant::now() < deadline,
            "{what} did not answer within {limit:?}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    handle.join().expect("the command thread finishes")
}

/// Assert one command call answers while the device lane is blocked on the
/// withheld setpoint ack (see [`BLOCKED_WRITE_ANSWER_LIMIT`]).
fn timed<T>(what: &str, call: impl FnOnce() -> T) -> (T, Duration) {
    let limit = test_budget(BLOCKED_WRITE_ANSWER_LIMIT);
    let asked = Instant::now();
    let result = call();
    let elapsed = asked.elapsed();
    assert!(
        elapsed < limit,
        "{what} took {elapsed:?} while the setpoint ack was withheld (limit {limit:?})"
    );
    (result, elapsed)
}

/// E1 — a ride command answers before the setpoint ack: `step_scale(-1)`
/// returns while the trainer's `set_target` is still blocked, with the new
/// scale/target and the old `writtenTargetW`; every other command answers fast
/// during the blocked write; once released, the confirmed target follows.
#[test]
fn a_ride_command_answers_before_the_setpoint_ack() {
    let (_dir, shell, _clock, trainer) = start_ride("e1");
    trainer.block_setpoint_writes();

    let scaling = {
        let shell = shell.clone();
        std::thread::spawn(move || shell.step_scale(-1))
    };
    trainer.wait_setpoint_entered();
    let scaled = join_within(
        scaling,
        test_budget(BLOCKED_WRITE_ANSWER_LIMIT),
        "step_scale",
    )
    .expect("the scale step is accepted");
    assert_eq!(scaled.scale_percent, 99);
    assert_eq!(
        scaled.target_w,
        Some(109),
        "55 % of 198 W = 108.9 W → 109 W"
    );
    assert_eq!(
        scaled.written_target_w,
        Some(110),
        "the confirmed target is still the last acknowledged one"
    );

    // While the write hangs, every command answers well under the old 30 s.
    let (session, _) = timed("session_state", || shell.session_state());
    assert_eq!(session.scale_percent, 99);
    timed("devices_state", || {
        shell.devices_state().expect("the devices state answers")
    });
    timed("home_state", || shell.home_state().expect("home reads"));
    let (paused, _) = timed("pause", || shell.pause().expect("pause answers"));
    assert!(paused.paused);
    let next = timed("next_block", || shell.next_block());
    assert!(next.0.is_err(), "Next is refused while paused");
    let resumed = timed("resume", || shell.resume().expect("resume answers"));
    assert!(resumed.0.in_lead_in);
    let (scaled_again, _) = timed("step_scale while busy", || {
        shell.step_scale(0).expect("a zero step answers")
    });
    assert_eq!(scaled_again.scale_percent, 99);

    trainer.release_setpoint_writes();
    assert_eq!(
        shell.pump(0).expect("pending writes settle"),
        0,
        "nothing is pumped; the call waits for the I/O lanes to settle"
    );
    let settled = shell.session_state();
    assert_eq!(
        settled.written_target_w, settled.target_w,
        "once the write is acknowledged the confirmed target follows the intent"
    );
    assert_eq!(settled.written_target_w, Some(109));
    shell.shutdown();
}

/// E2 — a blocked connect never blocks a command: the reconnect attempt of a
/// dropped link hangs on the device lane while every ride command answers.
#[test]
fn a_blocked_connect_never_blocks_a_command() {
    let (_dir, shell, clock, trainer) = start_ride("e2");
    trainer.with_inner(|inner| {
        inner
            .poll_errors
            .push_back(PortError::Disconnected("the link dropped".into()));
    });
    clock.advance_ms(1_000);
    let dropped = shell.tick().expect("the drop tick publishes");
    assert_eq!(dropped.devices[0].state, "reconnecting");
    assert!(
        shell
            .reconnect_attempts()
            .expect("the reconnect attempts answer")
            .is_empty()
    );

    // 2 s: attempt 1 (1 s backoff) is due; the connect blocks on the gate.
    trainer.block_connects();
    clock.advance_ms(1_000);
    let ticking = {
        let shell = shell.clone();
        std::thread::spawn(move || shell.tick())
    };
    trainer.wait_connect_entered();

    let (session, _) = timed("session_state", || shell.session_state());
    assert_eq!(session.state, "running");
    timed("devices_state", || {
        shell.devices_state().expect("the devices state answers")
    });
    timed("home_state", || shell.home_state().expect("home reads"));
    let (scaled, _) = timed("step_scale", || {
        shell.step_scale(-1).expect("the scale step answers")
    });
    assert_eq!(scaled.scale_percent, 99);
    let (paused, _) = timed("pause", || shell.pause().expect("pause answers"));
    assert!(paused.paused);
    let next = timed("next_block", || shell.next_block());
    assert!(next.0.is_err(), "Next is refused while paused");
    let resumed = timed("resume", || shell.resume().expect("resume answers"));
    assert!(resumed.0.in_lead_in);

    trainer.release_connects();
    let ready = join_within(
        ticking,
        test_budget(Duration::from_secs(5)),
        "the reconnect tick",
    )
    .expect("the tick publishes");
    assert_eq!(ready.devices[0].state, "ready");
    assert_eq!(ready.ride_id.as_deref(), session.ride_id.as_deref());
    assert_eq!(
        shell
            .reconnect_attempts()
            .expect("the reconnect attempts answer")
            .len(),
        1
    );
    assert_eq!(shell.pump(0).expect("pending writes settle"), 0);
    shell.shutdown();
}

/// E3 — five scale taps apply all five with one write in flight: five
/// `ScaleStep` rows in the store, never two writes at once, written targets
/// monotonic in intent order and the last written target is the 95 % target.
#[test]
fn five_scale_taps_apply_all_five_with_one_write_in_flight() {
    let (dir, shell, _clock, trainer) = start_ride("e3");
    trainer.block_setpoint_writes();

    let mut scale_after = Vec::new();
    for _ in 0..5 {
        let (snapshot, _) = timed("step_scale(-1)", || {
            shell.step_scale(-1).expect("the tap is accepted")
        });
        scale_after.push(snapshot.scale_percent);
    }
    assert_eq!(scale_after, vec![99, 98, 97, 96, 95]);
    trainer.wait_setpoint_entered();

    let ride_id = shell.session_state().ride_id.expect("the ride has an id");
    let final_target = shell
        .session_state()
        .target_w
        .expect("a target is in force");
    assert_eq!(final_target, 105, "55 % of 190 W = 104.5 W → 105 W");

    trainer.release_setpoint_writes();
    assert_eq!(shell.pump(0).expect("the pending write settles"), 0);
    let settled = shell.session_state();
    assert_eq!(settled.scale_percent, 95);
    assert_eq!(settled.written_target_w, Some(final_target));

    assert!(
        trainer.max_concurrent_writes() <= 1,
        "never two set_target calls at once, saw {}",
        trainer.max_concurrent_writes()
    );
    let writes = trainer.writes();
    assert!(
        writes.windows(2).all(|pair| pair[0] >= pair[1]),
        "written targets follow the intent order (monotonic down): {writes:?}"
    );
    assert_eq!(
        writes.last(),
        Some(&watts(final_target)),
        "the last written target is the 95 % target"
    );
    assert!(
        writes.len() <= 5,
        "a waiting target is replaced latest-wins; at most the running plus the newest write: {writes:?}"
    );

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let ride = sb_domain::RideId::new(ride_id).expect("a valid ride id");
    let record = store
        .read_record(&ride)
        .expect("the ride reads")
        .expect("the ride is stored");
    let scale_rows = record
        .interventions
        .iter()
        .filter(|row| matches!(row.kind, InterventionKind::ScaleStep { .. }))
        .count();
    assert_eq!(scale_rows, 5, "one ScaleStep row per tap");
    shell.shutdown();
}

/// E4 — the tick does not interleave with a command: commands running beside
/// the ticks see consistent snapshots and N ticks record N samples with no
/// gap, no duplicate and one transaction per tick.
#[test]
fn the_tick_does_not_interleave_with_a_command() {
    let (dir, shell, clock, trainer) = start_ride("e4");
    const TICKS: usize = 8;
    for index in 0..TICKS {
        trainer.with_inner(|inner| inner.samples.push_back(power_sample(100 + index as u16)));
    }
    let ride_id = shell.session_state().ride_id.expect("the ride has an id");

    let commands = {
        let shell = shell.clone();
        std::thread::spawn(move || {
            let mut seen = Vec::new();
            for _ in 0..TICKS * 4 {
                let session = shell.session_state();
                assert!(
                    session.samples <= TICKS,
                    "the snapshot never shows more samples than ticks"
                );
                if session.paused {
                    assert!(!session.in_lead_in, "paused and lead-in are exclusive");
                }
                let devices = shell.devices_state().expect("the devices state answers");
                assert_eq!(devices.devices.len(), 1);
                let home = shell.home_state().expect("home reads while ticking");
                assert!(home.devices.len() <= 1);
                seen.push(session.samples);
            }
            seen
        })
    };

    for expected in 1..=TICKS {
        clock.advance_ms(1_000);
        let snapshot = shell.tick().expect("the tick publishes");
        assert_eq!(snapshot.samples, expected, "one sample per tick");
    }
    let seen = join_within(
        commands,
        test_budget(Duration::from_secs(5)),
        "the read loop",
    );
    assert!(!seen.is_empty());
    assert!(
        seen.windows(2).all(|pair| pair[0] <= pair[1]),
        "commands observe the sample counter monotonically: {seen:?}"
    );
    assert!(
        shell.gaps().expect("the ride gaps answer").is_empty(),
        "no gap introduced by the commands"
    );

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let ride = sb_domain::RideId::new(ride_id).expect("a valid ride id");
    let record = store
        .read_record(&ride)
        .expect("the ride reads")
        .expect("the ride is stored");
    let sequences: Vec<u64> = record.samples.iter().map(|sample| sample.seq).collect();
    let expected: Vec<u64> = (1..=TICKS as u64).collect();
    assert_eq!(
        sequences, expected,
        "N ticks record N samples, no gap or duplicate"
    );
    shell.shutdown();
}

/// E5 — a command waits at most one store commit: 200 reads and 50 scale
/// steps against the real `SqliteStore` in a temp dir stay far below the
/// budgets (p95 < 50 ms, max < 400 ms — the base values that `test_budget`
/// scales on the instrumented coverage runner). The numbers are printed for
/// the PR body (`cargo test ... -- --nocapture`).
#[test]
fn a_command_waits_at_most_one_commit() {
    let (_dir, shell, _clock, _trainer) = start_ride("e5");
    let mut samples = Vec::new();
    for _ in 0..100 {
        let asked = Instant::now();
        let _ = shell.session_state();
        samples.push(asked.elapsed());
    }
    for _ in 0..100 {
        let asked = Instant::now();
        let _ = shell.devices_state().expect("the devices state answers");
        samples.push(asked.elapsed());
    }
    for step in 0..50 {
        let asked = Instant::now();
        shell
            .step_scale(-1)
            .unwrap_or_else(|error| panic!("step {step} failed: {error:?}"));
        samples.push(asked.elapsed());
    }
    samples.sort();
    let count = samples.len();
    let p50 = samples[count / 2];
    let p95 = samples[(count * 95) / 100];
    let max = *samples.last().expect("samples were taken");
    println!("E5 command latency: n={count} p50={p50:?} p95={p95:?} max={max:?}");
    let p95_limit = test_budget(Duration::from_millis(50));
    let max_limit = test_budget(Duration::from_millis(400));
    assert!(
        p95 < p95_limit,
        "p95 command latency {p95:?} exceeds {p95_limit:?}"
    );
    assert!(
        max < max_limit,
        "max command latency {max:?} exceeds {max_limit:?}"
    );
    shell.shutdown();
}
