//! LIVE-12 — the resume lead-in timing in the shell's tick loop, in the
//! default build (no trainer adapter): the workspace test and coverage jobs
//! run this target, so the loop's lead-in wake is exercised there too.
//!
//! The feature-complete flow tests live in `flow_commands.rs` behind the
//! `sim` feature; this target drives the same shell methods over
//! `sb-testkit`'s fake trainer and a manual clock. The 1 Hz rhythm is
//! shortened to the end of the lead-in so the ride clock restarts exactly
//! 5 000 ms after `Continue` (LIVE-12, 2026-12-20).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ports::Capabilities;
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeTrainer, ManualClock, test_budget};

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sb-lead-in-service-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const EPOCH_MS: u64 = 1_797_444_000_000;

/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

/// A deterministic shell: the fake trainer (with readings queued so a tick is
/// observable), the SQLite store in the temp data dir and a manual clock.
fn world(tag: &str, tick_period: Duration) -> (DataDir, Shell, Arc<ManualClock>) {
    let dir = DataDir::new(tag);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let trainer = FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    })
    // A 5 ms tick drains one scripted reading per wall-clock tick; the supply
    // must outlast the test's own schedule stalls, not just the manual-clock
    // steps it waits for. 200 readings ran dry after about a second of slow
    // runner scheduling, and the sample counter could no longer move.
    .with_samples(u16::MAX);
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn sb_ports::ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, tick_period).expect("the shell opens");
    (dir, shell, clock)
}

fn start_ride(shell: &Shell) {
    shell.pair_trainer(50).expect("the fake trainer pairs");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    shell.go(None).expect("GO starts the ride");
}

fn wait_until(condition: impl Fn() -> bool, what: &str) {
    let deadline = Instant::now() + test_budget(Duration::from_secs(2));
    while Instant::now() < deadline {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("timed out waiting until {what}");
}

#[test]
fn the_tick_thread_clears_the_lead_in_at_the_five_second_boundary() {
    // A 5 ms tick: the loop keeps its rhythm through the lead-in and the
    // thread's own clear tick ends it on the manual clock.
    let (_dir, shell, clock) = world("lead-in-thread", Duration::from_millis(5));
    start_ride(&shell);
    assert!(shell.tick_thread_running(), "the tick thread is alive");
    wait_until(
        || shell.session_state().samples >= 1,
        "the tick thread writes its first sample",
    );

    // Ride 10 s, then pause: the clock freezes at 10 000 ms.
    clock.advance_ms(10_000);
    let paused = shell.pause().expect("pause");
    assert!(paused.paused);
    clock.advance_ms(1_000);
    let paused_samples = shell.session_state().samples;
    assert_eq!(shell.session_state().elapsed_ms, 10_000);

    let resumed = shell.resume().expect("resume");
    assert!(resumed.in_lead_in, "the 5 s lead-in runs");
    assert_eq!(
        resumed.live.as_ref().map(|live| live.lead_in_remaining_ms),
        Some(5_000)
    );
    assert_eq!(
        resumed.elapsed_ms, 10_000,
        "the lead-in is not workout time"
    );

    // The thread keeps ticking during the lead-in and the clock stays frozen.
    wait_until(
        || shell.session_state().samples > paused_samples,
        "the tick thread ticks during the lead-in",
    );
    let in_lead = shell.session_state();
    assert!(in_lead.in_lead_in, "still in the lead-in");
    assert_eq!(in_lead.elapsed_ms, 10_000, "time is still frozen");

    // One millisecond before the end the lead-in still runs.
    clock.advance_ms(4_999);
    let before_early = shell.session_state().samples;
    wait_until(
        || shell.session_state().samples > before_early,
        "the tick thread ticks at 4 999 ms",
    );
    let early = shell.session_state();
    assert!(early.in_lead_in, "4 999 ms is still inside the lead-in");
    assert_eq!(
        early.live.as_ref().map(|live| live.lead_in_remaining_ms),
        Some(1)
    );
    assert_eq!(early.elapsed_ms, 10_000, "the clock is still frozen");

    // The tick at exactly 5 000 ms clears it and the clock runs from there.
    clock.advance_ms(1);
    wait_until(
        || !shell.session_state().in_lead_in,
        "the tick thread clears the lead-in at 5 000 ms",
    );
    let cleared = shell.session_state();
    assert_eq!(
        cleared.live.as_ref().map(|live| live.lead_in_remaining_ms),
        Some(0)
    );
    assert_eq!(
        cleared.elapsed_ms, 10_000,
        "the clear tick is still at the frozen time"
    );

    clock.advance_ms(1_000);
    wait_until(
        || shell.session_state().elapsed_ms == 11_000,
        "the clock runs on after the lead-in",
    );

    let _ = shell.finish_ride();
    shell.shutdown();
}

#[test]
fn resume_wakes_the_tick_thread_without_ticking() {
    // With a 600 s period the thread sleeps well past the lead-in; `resume`
    // must wake it to re-plan the wait instead of leaving it asleep, and the
    // wake itself must not tick in the middle of the lead-in.
    let (_dir, shell, clock) = world("lead-in-wake", SLOW_TICK);
    start_ride(&shell);
    assert!(shell.tick_thread_running(), "the tick thread is alive");
    std::thread::sleep(Duration::from_millis(50));

    shell.pause().expect("pause");
    clock.advance_ms(1_000);
    let resumed = shell.resume().expect("resume");
    assert!(resumed.in_lead_in, "the 5 s lead-in runs");

    // The early wake re-plans the wait; it does not tick, so no sample from
    // the fake trainer is recorded and the ride is still in the lead-in.
    std::thread::sleep(Duration::from_millis(100));
    let state = shell.session_state();
    assert!(state.in_lead_in, "the wake did not tick the lead-in away");
    assert_eq!(state.samples, 0, "the wake did not tick at all");
    assert!(shell.tick_thread_running(), "the thread is still alive");

    let _ = shell.finish_ride();
    shell.shutdown();
}
