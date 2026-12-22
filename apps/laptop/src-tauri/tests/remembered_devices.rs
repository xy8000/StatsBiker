//! BE-17 — DEV-11: remembered devices, connected before the first tap.
//!
//! These tests drive the laptop shell over the simulator and a temporary
//! SQLite store across a cold start:
//! * a remembered device is `ready` in `HomeDto.devices` after `wire()` +
//!   start, before any tap and without a scan;
//! * the remembered role assignment comes back (and a refused assignment does
//!   not overwrite it);
//! * a remembered device that is missing stays listed and named as `lost` and
//!   the pre-ride check states the §8.6 "one more step" condition;
//! * a fresh store has no remembered device.
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a); without the
//! feature this target compiles to zero tests, like `three_tap.rs`.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_sim::{SimSensorKind, SimTrainer};
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{DeviceId, DeviceRole};
use sb_ports::{ClockPort, RememberedDevice, RememberedDevicesPort};
use sb_shell_laptop::{Runtime, Shell, wire};
use sb_testkit::ManualClock;

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sb-remembered-{tag}-{}", std::process::id()));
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

/// A tick period long enough that the background thread never fires during the
/// deterministic command calls.
const SLOW_TICK: Duration = Duration::from_secs(600);

fn runtime_with(dir: &DataDir, clock: Arc<ManualClock>, trainer: SimTrainer) -> Runtime {
    let clock_port: Arc<dyn ClockPort + Send + Sync> = clock;
    Runtime {
        clock: clock_port,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

fn csc_sensor() -> SimSensorKind {
    SimSensorKind::SpeedCadence {
        cadence_rpm: 90,
        speed_kmh: 32,
    }
}

/// DEV-11: a fresh store has no remembered device.
#[test]
fn a_fresh_store_has_no_remembered_device() {
    let dir = DataDir::new("fresh");
    let shell = Shell::open(&dir.0).expect("the shell opens on a fresh store");
    let home = shell.home_state().expect("home reads");
    assert!(home.devices.is_empty(), "a fresh store remembers no device");
    shell.shutdown();
    drop(shell);

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    assert!(
        store
            .load_remembered_devices()
            .expect("remembered devices load")
            .is_empty(),
        "the remembered_devices table is empty on a fresh store"
    );
}

/// DEV-11, acceptance: with a remembered device in the store, `wire()` +
/// start reports it `ready` in `HomeDto.devices` before the first tap, and
/// the pre-ride check carries the same state — no scan, no pairing call.
#[test]
fn after_wire_and_start_the_remembered_device_is_ready_before_the_first_tap() {
    let dir = DataDir::new("wire-start");
    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
        store
            .remember_device(&RememberedDevice::new(
                DeviceId::new("sim-trainer"),
                "Sim Trainer",
                DeviceRole::Control,
            ))
            .expect("remember the trainer");
    }

    // `wire()` is the production composition root (sim build: the simulator);
    // `from_runtime` is the app start. No `pair_trainer`/scan is called.
    let runtime = wire(&dir.0).expect("the composition root wires");
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell starts");
    shell.start_remembered_devices();
    assert!(
        shell.wait_io_idle(Duration::from_secs(5)),
        "the start reconnect completed"
    );

    let home = shell.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 1, "the remembered trainer is listed");
    let device = &home.devices[0];
    assert_eq!(device.id, "sim-trainer");
    assert_eq!(device.name, "Sim Trainer");
    assert_eq!(device.role, "control");
    assert_eq!(device.state, "ready", "ready, not scanning");
    assert!(device.ready);
    assert!(
        home.devices.iter().all(|line| line.state != "scanning"),
        "no remembered device is left scanning before the first tap"
    );

    // The pre-ride check carries the ready state too; heart rate is the only
    // metric the simulator does not supply.
    let chosen = shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    assert_eq!(chosen.devices.len(), 1);
    assert_eq!(chosen.devices[0].state, "ready");
    assert_eq!(chosen.devices[0].role, "control");
    assert!(chosen.devices[0].ready);
    assert_eq!(chosen.missing_metrics, vec!["heartRate"]);

    shell.shutdown();
}

/// DEV-11: the paired trainer and the connected sensor come back at start
/// with their last successful role assignment — the trainer writable again
/// without pairing, the sensor `speed` (the stored role), not the `cadence`
/// its capabilities would derive — and a refused reassignment never
/// overwrites the stored role.
#[test]
fn remembered_devices_and_their_role_assignment_come_back_across_a_restart() {
    let dir = DataDir::new("roles");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));

    // First run: pair the trainer, connect the sensor, assign it `speed`.
    {
        let trainer = SimTrainer::new().with_sensor("sim-csc", csc_sensor());
        let runtime = runtime_with(&dir, Arc::clone(&clock), trainer);
        let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
        assert!(
            shell.home_state().expect("home reads").devices.is_empty(),
            "fresh store"
        );
        let paired = shell.pair_trainer(50).expect("the trainer pairs");
        assert_eq!(paired.device_id, "sim-trainer");
        let lines = shell
            .connect_device("sim-csc")
            .expect("the sensor connects");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].id, "sim-csc");
        assert_eq!(
            lines[1].role, "cadence",
            "the connect answer derives cadence first"
        );

        let lines = shell
            .set_device_role("sim-csc", "speed")
            .expect("the role assignment succeeds");
        assert_eq!(lines[1].role, "speed");

        // A refused assignment (control belongs to the trainer) is not a
        // successful assignment and must not overwrite the stored role.
        assert!(
            shell.set_device_role("sim-csc", "control").is_err(),
            "control cannot move to a second device"
        );
        shell.shutdown();
    }

    // Second run: a fresh runtime/store connection over the same data dir.
    let trainer = SimTrainer::new().with_sensor("sim-csc", csc_sensor());
    let runtime = runtime_with(&dir, clock, trainer);
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell restarts");
    shell.start_remembered_devices();
    assert!(
        shell.wait_io_idle(Duration::from_secs(5)),
        "the start reconnect completed"
    );

    let home = shell.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 2, "both remembered devices reconnected");
    let control = home
        .devices
        .iter()
        .find(|line| line.id == "sim-trainer")
        .expect("the remembered trainer");
    assert_eq!(control.role, "control");
    assert_eq!(control.state, "ready");
    assert!(control.ready);
    let sensor = home
        .devices
        .iter()
        .find(|line| line.id == "sim-csc")
        .expect("the remembered sensor");
    assert_eq!(
        sensor.role, "speed",
        "the remembered role assignment came back"
    );
    assert_eq!(sensor.state, "ready");
    assert!(sensor.ready);

    // The trainer's control capability survived: GO writes the first target
    // without a pairing step.
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("choose the starter");
    let check = shell.pre_ride_check().expect("the pre-ride check reads");
    assert_eq!(check.devices.len(), 2);
    assert!(check.devices.iter().all(|line| line.ready));
    assert_eq!(check.missing_metrics, vec!["heartRate"]);
    let running = shell.go(None).expect("GO reaches the reconnected trainer");
    assert_eq!(running.state, "running");
    assert_eq!(running.written_target_w, Some(110));
    assert_eq!(running.devices.len(), 2);
    let _ = shell.finish_ride();
    shell.shutdown();
}

/// DEV-11: a remembered device that is not found stays listed and named as
/// `lost`, and the pre-ride check states the §8.6 "one more step" condition
/// for the metric it supplied.
#[test]
fn a_missing_remembered_device_is_named_and_costs_one_more_step() {
    let dir = DataDir::new("missing");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));

    // First run: pair the trainer and connect a heart-rate strap.
    {
        let trainer =
            SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 142 });
        let runtime = runtime_with(&dir, Arc::clone(&clock), trainer);
        let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
        shell.start_remembered_devices();
        assert!(
            shell.wait_io_idle(Duration::from_secs(5)),
            "the start reconnect completed"
        );
        shell.pair_trainer(50).expect("the trainer pairs");
        let lines = shell.connect_device("sim-hr").expect("the strap connects");
        assert_eq!(lines[1].role, "heartRate");
        shell.shutdown();
    }

    // Second run: the simulator has the trainer but the strap is gone.
    let runtime = runtime_with(&dir, clock, SimTrainer::new());
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell restarts");
    shell.start_remembered_devices();
    assert!(
        shell.wait_io_idle(Duration::from_secs(5)),
        "the start reconnect completed"
    );

    let home = shell.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 2, "the missing device is still listed");
    let trainer = home
        .devices
        .iter()
        .find(|line| line.id == "sim-trainer")
        .expect("the trainer is back");
    assert_eq!(trainer.state, "ready");
    let strap = home
        .devices
        .iter()
        .find(|line| line.id == "sim-hr")
        .expect("the missing strap is named on home");
    assert_eq!(strap.name, "Sim Heart Rate");
    assert_eq!(strap.role, "heartRate");
    assert!(
        matches!(strap.state, "lost" | "idle"),
        "a missing remembered device is lost/idle, got {}",
        strap.state
    );
    assert!(!strap.ready);

    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("choose the starter");
    let check = shell.pre_ride_check().expect("the pre-ride check reads");
    assert_eq!(check.devices.len(), 2);
    let strap_line = check
        .devices
        .iter()
        .find(|line| line.id == "sim-hr")
        .expect("the pre-ride check names the missing strap");
    assert_eq!(strap_line.name, "Sim Heart Rate");
    assert!(!strap_line.ready);
    assert_eq!(
        check.missing_metrics,
        vec!["heartRate"],
        "§8.6: one metric is missing, so one more step is stated; GO still starts"
    );
    shell.shutdown();
}
