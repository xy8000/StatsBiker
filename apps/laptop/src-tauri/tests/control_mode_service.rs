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
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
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
fn the_switch_between_modes_works_without_a_trainer_record_only() {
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

    // SIM → ERG without a control channel is the symmetric record-only mode
    // change (WKT-18, §8.8): ERG with the plan target visible and no write.
    let erg = shell
        .set_control_mode("erg")
        .expect("the switch to ERG works record-only with no trainer");
    assert_eq!(erg.state, "running");
    assert_eq!(erg.control_mode, "erg");
    assert!(!erg.enforcing);
    assert_eq!(erg.setpoint, "idle");
    assert_eq!(erg.written_target_w, None);
    assert_eq!(erg.target_w, sim.target_w);
    assert_eq!(shell.session_state().control_mode, "erg");
    let _ = shell.finish_ride();
    shell.shutdown();
}

#[test]
fn a_read_only_trainer_switches_between_modes_without_a_control_write() {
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

    // Back to ERG is the symmetric record-only mode change (WKT-18, §8.8):
    // no write reaches the read-only trainer and the plan target stays.
    let erg = shell
        .set_control_mode("erg")
        .expect("the switch to ERG works record-only on a read-only trainer");
    assert_eq!(erg.control_mode, "erg");
    assert!(!erg.enforcing);
    assert_eq!(erg.setpoint, "idle");
    assert_eq!(erg.written_target_w, None);
    assert_eq!(erg.target_w, sim.target_w);
    assert_eq!(shell.session_state().control_mode, "erg");
    let _ = shell.finish_ride();
    shell.shutdown();
}

#[test]
fn a_free_ride_switches_to_erg_and_sets_its_manual_target_without_sim() {
    // WKT-26, operator decision 2026-12-20: the free-ride ERG switch and
    // manual target run through the shell's default build (FakeTrainer, no
    // sim adapter), so the service command surface is exercised here too.
    let (_dir, shell, _clock) = world("free-ride-erg", controllable_trainer());
    shell.pair_trainer(50).expect("the fake trainer pairs");

    let running = shell.start_free_ride().expect("the free ride starts");
    assert_eq!(running.control_mode, "sim");
    assert_eq!(running.target_w, None);
    assert_eq!(running.free_target_min_w, 25);
    assert_eq!(running.free_target_max_w, 1500);
    assert_eq!(running.free_target_step_w, 5);

    let erg = shell
        .set_control_mode("erg")
        .expect("the free ride switches to ERG");
    assert_eq!(erg.control_mode, "erg");
    assert_eq!(erg.target_w, Some(200));
    assert_eq!(erg.written_target_w, Some(200));
    assert!(erg.enforcing);

    let target = shell
        .set_free_target(250)
        .expect("the manual target is accepted in ERG");
    assert_eq!(target.target_w, Some(250));
    assert_eq!(shell.pump(0).expect("the target write settles"), 0);
    assert_eq!(shell.session_state().written_target_w, Some(250));

    let refused = shell
        .set_free_target(24)
        .expect_err("24 W is below the core's floor");
    assert!(!refused.retryable);
    assert!(
        refused.message.contains("free-ride target 24 W"),
        "{}",
        refused.message
    );

    let sim = shell
        .set_control_mode("sim")
        .expect("the free ride switches back to SIM");
    assert_eq!(sim.control_mode, "sim");
    assert_eq!(sim.target_w, Some(250), "target kept as the SIM reference");
    assert_eq!(sim.written_target_w, None);
    assert!(!sim.enforcing);

    let refused = shell
        .set_free_target(300)
        .expect_err("SIM has no manual ERG target");
    assert!(!refused.retryable);
    assert!(
        refused.message.contains("free ride in ERG"),
        "{}",
        refused.message
    );

    // SIM → ERG again (operator report 2026-12-20, v0.1.8: the switch back to
    // ERG must work in the running free ride): the manual target survives the
    // round trip and is written / enforced again.
    let erg_again = shell
        .set_control_mode("erg")
        .expect("the free ride switches back to ERG");
    assert_eq!(erg_again.control_mode, "erg");
    assert_eq!(erg_again.target_w, Some(250), "the manual target is kept");
    assert_eq!(erg_again.written_target_w, Some(250));
    assert!(erg_again.enforcing, "ERG enforces the manual target again");
    let _ = shell.finish_ride();
    shell.shutdown();
}

#[test]
fn a_planned_ride_round_trips_erg_sim_erg_through_the_shell() {
    // WKT-18 / §8.8 — the round trip the operator reported stuck in v0.1.8
    // ("SIM … dann nicht mehr zurück zu ERG"): GO in ERG, switch to SIM, switch
    // back to ERG with the plan's target re-written and enforced.
    let (_dir, shell, clock) = world("planned-round-trip", controllable_trainer());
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
    let target = running.target_w.expect("the plan's first target");

    clock.advance_ms(5_000);
    let sim = shell
        .set_control_mode("sim")
        .expect("the ride switches to SIM");
    assert_eq!(sim.control_mode, "sim");
    assert!(!sim.enforcing, "SIM enforces nothing");
    assert_eq!(sim.setpoint, "idle");
    assert_eq!(sim.written_target_w, None);
    assert_eq!(sim.target_w, Some(target), "the target stays the reference");

    clock.advance_ms(3_000);
    let erg = shell
        .set_control_mode("erg")
        .expect("the ride switches back to ERG");
    assert_eq!(erg.control_mode, "erg");
    assert!(erg.enforcing, "ERG enforces the plan's target again");
    assert_eq!(erg.target_w, Some(target));
    assert_eq!(erg.written_target_w, Some(target));
    assert_eq!(
        shell.session_state().control_mode,
        "erg",
        "the published snapshot follows the switch"
    );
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
