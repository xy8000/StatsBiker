//! Issue #238 — the device readings read at the shell boundary with the
//! simulated trainer and its sensors (DEV-02, E1–E6): `Shell::device_readings`
//! carries one row per device with the values it delivers, the five value
//! types with the device that resolves each and the ERG key.
//!
//! Only the `sim` build has a trainer to pair against (Q9 = a); without the
//! feature this target compiles to zero tests. The simulator never answers
//! `Ok(None)` while a device is connected, so the idle drain's thousand-sample
//! guard trips and the values come from the ride pump — the other feeder of
//! the same readings cache (E2). The idle drain itself (finite queue, link
//! error, no device) is pinned by `device_readings_service.rs` over the
//! `sb-testkit` FakeTrainer.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_sim::{SimSensorKind, SimTrainer};
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ports::ClockPort;
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::ManualClock;

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sb-device-readings-{tag}-{}", std::process::id()));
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

fn sim_world(tag: &str, trainer: SimTrainer) -> (DataDir, Shell, Arc<ManualClock>) {
    let dir = DataDir::new(tag);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(sb_adapter_sim::SimProbe::new()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    (dir, shell, clock)
}

fn value<'a>(dto: &'a sb_ipc::DeviceReadingsDto, value_type: &str) -> &'a sb_ipc::ValueReadingDto {
    dto.values
        .iter()
        .find(|value| value.value_type == value_type)
        .expect("the five value types are always present")
}

fn row<'a>(dto: &'a sb_ipc::DeviceReadingsDto, device: &str) -> &'a sb_ipc::DeviceReadingRowDto {
    dto.devices
        .iter()
        .find(|row| row.device_id == device)
        .unwrap_or_else(|| panic!("the device `{device}` has a row"))
}

/// Issue #238: a fresh sim shell has no device — no rows, the five value types
/// absent and no ERG key — and the read is stable.
#[test]
fn a_fresh_sim_shell_answers_no_devices_and_five_absent_value_types() {
    let (_dir, shell, _clock) = sim_world("fresh", SimTrainer::new());
    let dto = shell.device_readings().expect("the device readings answer");
    assert!(dto.devices.is_empty());
    assert_eq!(
        dto.values
            .iter()
            .map(|value| value.value_type)
            .collect::<Vec<_>>(),
        ["power", "cadence", "heartRate", "speed", "target"]
    );
    for value in &dto.values {
        assert_eq!(value.value, None);
        assert_eq!(value.device_id, None);
        assert_eq!(value.age_ms, None);
        assert!(!value.stale);
        assert_eq!(value.mode, None);
    }
    assert_eq!(dto.erg_regulates_on, None);
    assert_eq!(
        shell.device_readings().expect("the device readings answer"),
        dto
    );
    shell.shutdown();
}

/// Issue #238: the sim trainer and its three sensors fill every device row and
/// the five value types — the power priority resolves the Sim Power sensor,
/// cadence the trainer, heart rate the strap, speed the speed/cadence sensor
/// and the target the written ERG watts on the trainer. Two seconds later,
/// without a pump, the same numbers read stale.
#[test]
fn the_sim_devices_fill_every_row_and_the_five_value_types_and_turn_stale() {
    let trainer = SimTrainer::new()
        .with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 152 })
        .with_sensor("sim-power", SimSensorKind::Power { watts: 240 })
        .with_sensor(
            "sim-csc",
            SimSensorKind::SpeedCadence {
                cadence_rpm: 88,
                speed_kmh: 34,
            },
        );
    let (_dir, shell, clock) = sim_world("devices", trainer);

    shell.scan_devices(50).expect("the scan answers");
    for id in ["sim-trainer", "sim-hr", "sim-power", "sim-csc"] {
        shell.pair_device(id).expect("the device pairs");
    }
    shell
        .set_source_priority("power", &["sim-power".to_owned(), "sim-trainer".to_owned()])
        .expect("the power priority stores");

    // The values come from the ride pump (E2): start a ride and pump one round
    // of the simulator's 1 Hz samples.
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    let written = running
        .written_target_w
        .expect("ERG writes the first block's target");
    assert_eq!(shell.pump(16).expect("the simulator delivers samples"), 16);

    let dto = shell.device_readings().expect("the device readings answer");
    assert_eq!(
        dto.devices
            .iter()
            .map(|row| (row.device_id.as_str(), row.state))
            .collect::<Vec<_>>(),
        [
            ("sim-trainer", "ready"),
            ("sim-hr", "ready"),
            ("sim-power", "ready"),
            ("sim-csc", "ready"),
        ],
        "one row per registry entry in registration order"
    );
    let trainer_row = row(&dto, "sim-trainer");
    assert_eq!(
        trainer_row
            .readings
            .iter()
            .map(|reading| (reading.metric, reading.value, reading.age_ms, reading.stale))
            .collect::<Vec<_>>(),
        [
            ("power", Some(written), Some(0), false),
            ("cadence", Some(90), Some(0), false),
        ],
        "the trainer's power is the target it holds and its cadence the sim's 90 rpm"
    );
    assert_eq!(
        row(&dto, "sim-hr")
            .readings
            .iter()
            .map(|reading| (reading.metric, reading.value))
            .collect::<Vec<_>>(),
        [("heartRate", Some(152))]
    );
    assert_eq!(
        row(&dto, "sim-power")
            .readings
            .iter()
            .map(|reading| (reading.metric, reading.value))
            .collect::<Vec<_>>(),
        [("power", Some(240))]
    );
    assert_eq!(
        row(&dto, "sim-csc")
            .readings
            .iter()
            .map(|reading| (reading.metric, reading.value))
            .collect::<Vec<_>>(),
        [("cadence", Some(88)), ("speed", Some(34))],
        "the speed/cadence sensor carries both metrics it advertises"
    );

    // The five value types, each with its resolving device.
    assert_eq!(
        dto.values
            .iter()
            .map(|value| value.value_type)
            .collect::<Vec<_>>(),
        ["power", "cadence", "heartRate", "speed", "target"]
    );
    let power = value(&dto, "power");
    assert_eq!(power.value, Some(240));
    assert_eq!(power.device_id.as_deref(), Some("sim-power"));
    assert_eq!(power.device_name.as_deref(), Some("Sim Power"));
    assert_eq!(power.age_ms, Some(0));
    assert!(!power.stale);
    assert_eq!(power.mode, None);
    let cadence = value(&dto, "cadence");
    assert_eq!(cadence.value, Some(90));
    assert_eq!(cadence.device_id.as_deref(), Some("sim-trainer"));
    assert_eq!(cadence.device_name.as_deref(), Some("Sim Trainer"));
    let heart = value(&dto, "heartRate");
    assert_eq!(heart.value, Some(152));
    assert_eq!(heart.device_id.as_deref(), Some("sim-hr"));
    assert_eq!(heart.device_name.as_deref(), Some("Sim Heart Rate"));
    let speed = value(&dto, "speed");
    assert_eq!(speed.value, Some(34));
    assert_eq!(speed.device_id.as_deref(), Some("sim-csc"));
    assert_eq!(speed.device_name.as_deref(), Some("Sim Speed & Cadence"));
    let target = value(&dto, "target");
    assert_eq!(target.value, Some(written));
    assert_eq!(target.device_id.as_deref(), Some("sim-trainer"));
    assert_eq!(target.device_name.as_deref(), Some("Sim Trainer"));
    assert_eq!(target.mode, Some("erg"));
    assert_eq!(target.age_ms, None);
    assert!(!target.stale, "a written target never goes stale");
    assert_eq!(
        dto.erg_regulates_on.as_deref(),
        Some("sim-trainer:power"),
        "both power numbers stand beside each other: 240 W resolved, the trainer regulates on its own"
    );

    // Two seconds later, no pump: the ride owns the port, so the read does
    // not drain and the values age into `stale` while keeping their numbers.
    clock.advance_ms(2_000);
    let stale = shell.device_readings().expect("the device readings answer");
    for value_type in ["power", "cadence", "heartRate", "speed"] {
        let reading = value(&stale, value_type);
        assert_eq!(reading.age_ms, Some(2_000), "{value_type} aged");
        assert!(reading.stale, "{value_type} is stale at 2 s");
    }
    assert_eq!(value(&stale, "power").value, Some(240));
    assert_eq!(value(&stale, "cadence").value, Some(90));
    assert_eq!(value(&stale, "heartRate").value, Some(152));
    assert_eq!(value(&stale, "speed").value, Some(34));
    assert!(
        row(&stale, "sim-hr")
            .readings
            .iter()
            .all(|reading| reading.stale),
        "the per-device rows age with the value types"
    );
    let target = value(&stale, "target");
    assert_eq!(target.value, Some(written), "the target is not a sample");
    assert_eq!(target.mode, Some("erg"));
    assert!(!target.stale);
    assert_eq!(stale.erg_regulates_on.as_deref(), Some("sim-trainer:power"));
    shell.shutdown();
}
