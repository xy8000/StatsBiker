//! WKT-18 / §8.8 — the mid-workout ERG ↔ SIM switch at the shell boundary, in
//! the default build (no trainer adapter): the coverage job runs this target,
//! so the shell's capability check and the use case's no-channel path are
//! exercised there too. The feature-complete flow tests live in
//! `flow_commands.rs` behind the `sim` feature.
//!
//! Operator report 2026-12-20: switching between ERG and SIM inside an active
//! workout failed with "disconnected no trainer connected". With no trainer or
//! no control channel there is nothing to release, so the switch to SIM is a
//! pure mode change; SIM → ERG still refuses without a control channel.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ports::Capabilities;
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeTrainer, ManualClock};

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-control-mode-service-{tag}-{}",
            std::process::id()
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

const EPOCH_MS: u64 = 1_797_444_000_000;

/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

/// A deterministic shell over the given fake trainer: the SQLite store in the
/// temp data dir and a clock the test advances by hand.
fn world(tag: &str, trainer: FakeTrainer) -> (DataDir, Shell, Arc<ManualClock>) {
    let dir = DataDir::new(tag);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn sb_ports::ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    (dir, shell, clock)
}

fn controllable_trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    })
}

#[test]
fn the_switch_to_sim_works_without_a_trainer_and_erg_stays_refused() {
    // No device paired: GO opens a record-only ride in the carried ERG mode.
    let (_dir, shell, _clock) = world("no-trainer", controllable_trainer());
    assert!(
        shell.home_state().expect("home reads").devices.is_empty(),
        "harness check: no trainer is paired"
    );
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    let running = shell.go(None).expect("GO starts the record-only ride");
    assert_eq!(running.state, "running");
    assert_eq!(running.control_mode, "erg");
    assert!(!running.enforcing, "no device: nothing is enforced");

    // ERG → SIM with no control channel: the switch succeeds, nothing is
    // enforced and no setpoint is written.
    let sim = shell
        .set_control_mode("sim")
        .expect("the switch to SIM works with no trainer");
    assert_eq!(sim.control_mode, "sim");
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, "idle");
    assert_eq!(sim.written_target_w, None);
    assert_eq!(shell.session_state().control_mode, "sim");

    // SIM → ERG without a control channel is still refused (§8.8 rule 5).
    let refused = shell
        .set_control_mode("erg")
        .expect_err("no control channel, no ERG");
    assert!(!refused.retryable);
    assert!(
        refused.message.contains("no device connected"),
        "the refusal names the missing control channel: {}",
        refused.message
    );
    assert_eq!(shell.session_state().control_mode, "sim");
    let _ = shell.finish_ride();
    shell.shutdown();
}

#[test]
fn a_read_only_trainer_switches_to_sim_without_a_release() {
    // DEV-01: a trainer without Control Point has no control channel, so the
    // carried ERG ride enforces nothing and ERG → SIM needs no release.
    let (_dir, shell, _clock) = world("read-only", FakeTrainer::read_only());
    let paired = shell
        .pair_trainer(50)
        .expect("the read-only trainer still pairs");
    assert!(!paired.control, "DEV-01: control = false");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    let running = shell.go(None).expect("GO starts the record-only ride");
    assert_eq!(running.control_mode, "erg");
    assert!(!running.enforcing);

    let sim = shell
        .set_control_mode("sim")
        .expect("the switch to SIM works on a read-only trainer");
    assert_eq!(sim.control_mode, "sim");
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, "idle");
    assert_eq!(sim.written_target_w, None);

    // Back to ERG stays refused with the labelled DEV-01 reason.
    let refused = shell
        .set_control_mode("erg")
        .expect_err("a read-only trainer cannot enter ERG");
    assert!(!refused.retryable);
    assert!(
        refused.message.contains("Control Point"),
        "the refusal names the missing characteristic: {}",
        refused.message
    );
    assert_eq!(shell.session_state().control_mode, "sim");
    let _ = shell.finish_ride();
    shell.shutdown();
}

#[test]
fn a_controllable_trainer_without_simulation_refuses_sim() {
    // §8.8 rule 5 still bites where a control channel exists: a controllable
    // trainer that does not expose the simulation control refuses SIM and the
    // ride stays in ERG.
    let trainer = FakeTrainer::new(Capabilities {
        control: true,
        simulation: false,
        power: true,
        cadence: true,
        ..Capabilities::default()
    });
    let (_dir, shell, _clock) = world("no-simulation", trainer);
    assert!(
        shell.pair_trainer(50).expect("the trainer pairs").control,
        "a controllable trainer holds the control channel"
    );
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    let running = shell.go(None).expect("GO starts the ERG ride");
    assert_eq!(running.control_mode, "erg");
    assert!(running.enforcing);

    let refused = shell
        .set_control_mode("sim")
        .expect_err("a trainer without simulation control refuses SIM");
    assert!(!refused.retryable);
    assert!(
        refused.message.contains("simulation"),
        "the refusal names the missing capability: {}",
        refused.message
    );
    let still = shell.session_state();
    assert_eq!(still.control_mode, "erg");
    assert!(still.enforcing);
    let _ = shell.finish_ride();
    shell.shutdown();
}
