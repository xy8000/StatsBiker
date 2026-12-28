//! BE-50 — the devices read at the shell boundary (DEV-04, DEV-01, DEV-05;
//! plan §3 order 8): `DevicesState` reads the probe answer per call, one row
//! per registry entry with role, state, capability flags,
//! `missingCharacteristics`, `readOnlyReason`, kind and signal word, the four
//! stored priority rows in the fixed order and the four resolved-source rows.
//!
//! The priority wiring is proved here through the real shell: after the sim
//! has a trainer and a power sensor, `set_source_priority("power",
//! [powerSensor, trainer])` makes `devices_state` resolve the power sensor as
//! the power source while the control row stays the trainer. Only the `sim`
//! build has a trainer to pair against (Q9 = a); without the feature this
//! target compiles to zero tests.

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
            std::env::temp_dir().join(format!("sb-devices-state-{tag}-{}", std::process::id()));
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

fn priority_ids(dto: &sb_ipc::DevicesDto, metric: &str) -> Vec<String> {
    dto.priorities
        .iter()
        .find(|row| row.metric == metric)
        .expect("the priority row is always present")
        .device_ids
        .clone()
}

fn resolved_row<'a>(dto: &'a sb_ipc::DevicesDto, metric: &str) -> &'a sb_ipc::ResolvedSourceDto {
    dto.resolved
        .iter()
        .find(|row| row.metric == metric)
        .expect("the resolved row is always present")
}

/// BE-50: a fresh shell answers the probe's `capabilities`, no devices, four
/// empty priority rows and four resolved rows with `deviceId: null`.
#[test]
fn a_fresh_sim_shell_answers_the_probe_no_devices_and_four_empty_metric_rows() {
    let dir = DataDir::new("fresh");
    let shell = Shell::open(&dir.0).expect("the sim shell opens");

    let dto = shell.devices_state().expect("the devices state answers");
    assert!(dto.capabilities.ble, "the sim probe answers ble: true");
    assert!(!dto.capabilities.ant);
    assert_eq!(dto.capabilities.platform, std::env::consts::OS);
    assert!(dto.devices.is_empty());

    let metrics: Vec<&str> = dto.priorities.iter().map(|row| row.metric).collect();
    assert_eq!(metrics, vec!["power", "cadence", "heartRate", "speed"]);
    assert!(dto.priorities.iter().all(|row| row.device_ids.is_empty()));

    let resolved: Vec<(&str, Option<&str>, Option<&str>)> = dto
        .resolved
        .iter()
        .map(|row| {
            (
                row.metric,
                row.device_id.as_deref(),
                row.device_name.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        resolved,
        vec![
            ("power", None, None),
            ("cadence", None, None),
            ("heartRate", None, None),
            ("speed", None, None),
        ]
    );

    // The read is stable: a second call answers the same document.
    assert_eq!(
        shell.devices_state().expect("the devices state answers"),
        dto
    );
    shell.shutdown();
}

/// BE-50: with the sim trainer and its sensors every row carries role, state,
/// the capability flags, `missingCharacteristics`, `readOnlyReason`, kind and
/// the signal word (never a dBm number).
#[test]
fn the_sim_trainer_and_sensors_carry_role_state_capabilities_kind_and_signal() {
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
    let (_dir, shell, _clock) = sim_world("rows", trainer);
    shell.scan_devices(50).expect("scan");
    for id in ["sim-trainer", "sim-hr", "sim-power", "sim-csc"] {
        shell.pair_device(id).expect("the device pairs");
    }

    let dto = shell.devices_state().expect("the devices state answers");
    assert!(dto.capabilities.ble);
    let rows: Vec<(&str, &str, &str, &str, &str, &str)> = dto
        .devices
        .iter()
        .map(|row| {
            (
                row.line.id.as_str(),
                row.line.name.as_str(),
                row.line.role,
                row.line.state,
                row.kind,
                row.signal,
            )
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            (
                "sim-trainer",
                "Sim Trainer",
                "control",
                "ready",
                "trainer",
                "good"
            ),
            (
                "sim-hr",
                "Sim Heart Rate",
                "heartRate",
                "ready",
                "heartRate",
                "fair"
            ),
            (
                "sim-power",
                "Sim Power",
                "power",
                "ready",
                "cyclingPower",
                "fair"
            ),
            (
                "sim-csc",
                "Sim Speed & Cadence",
                "cadence",
                "ready",
                "speedCadence",
                "fair"
            ),
        ]
    );

    // Every row carries the capability flags, an empty missing list and no
    // read-only reason on this complete set.
    for row in &dto.devices {
        assert!(row.line.ready);
        assert!(row.line.missing_characteristics.is_empty());
        assert_eq!(row.line.read_only_reason, None);
    }
    let trainer_row = &dto.devices[0].line;
    assert!(trainer_row.control);
    assert!(trainer_row.simulation);
    assert!(trainer_row.resistance);
    assert!(trainer_row.power);
    assert!(trainer_row.cadence);
    assert!(!trainer_row.heart_rate);
    assert!(!trainer_row.speed);
    let power_row = &dto.devices[2].line;
    assert!(!power_row.control);
    assert!(power_row.power);
    assert!(!power_row.cadence);
    let csc_row = &dto.devices[3].line;
    assert!(csc_row.cadence);
    assert!(csc_row.speed);
    shell.shutdown();
}

/// BE-50: the wiring proof — after the sim has a trainer and a power sensor,
/// `set_source_priority("power", [powerSensor, trainer])` makes `resolved`
/// name the power sensor as the power source while the control row stays the
/// trainer.
#[test]
fn a_stored_power_priority_resolves_the_power_sensor_while_control_stays_the_trainer() {
    let trainer = SimTrainer::new().with_sensor("sim-power", SimSensorKind::Power { watts: 240 });
    let (_dir, shell, _clock) = sim_world("priority", trainer);
    shell.scan_devices(50).expect("scan");
    shell.pair_device("sim-trainer").expect("trainer pairs");
    shell.pair_device("sim-power").expect("power sensor pairs");

    // Before the priority is stored the trainer supplies power (registration
    // order, first ready source).
    let before = shell.devices_state().expect("the devices state answers");
    assert_eq!(
        resolved_row(&before, "power").device_id.as_deref(),
        Some("sim-trainer")
    );

    shell
        .set_source_priority("power", &["sim-power".to_owned(), "sim-trainer".to_owned()])
        .expect("the priority stores");

    let dto = shell.devices_state().expect("the devices state answers");
    assert_eq!(
        priority_ids(&dto, "power"),
        vec!["sim-power".to_owned(), "sim-trainer".to_owned()]
    );
    let power = resolved_row(&dto, "power");
    assert_eq!(power.device_id.as_deref(), Some("sim-power"));
    assert_eq!(power.device_name.as_deref(), Some("Sim Power"));
    // The trainer still holds the control role and is the cadence source.
    let trainer_row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "sim-trainer")
        .expect("trainer row");
    assert_eq!(trainer_row.line.role, "control");
    assert_eq!(trainer_row.line.state, "ready");
    assert_eq!(
        resolved_row(&dto, "cadence").device_id.as_deref(),
        Some("sim-trainer")
    );
    shell.shutdown();
}

/// BE-50: a priority naming an absent device stays listed and resolves to the
/// next ready source; the unknown id is never resolved itself.
#[test]
fn a_priority_naming_an_absent_device_stays_listed_and_resolves_to_the_next_ready_source() {
    let trainer = SimTrainer::new().with_sensor("sim-power", SimSensorKind::Power { watts: 240 });
    let (_dir, shell, _clock) = sim_world("absent", trainer);
    shell.scan_devices(50).expect("scan");
    shell.pair_device("sim-trainer").expect("trainer pairs");
    shell.pair_device("sim-power").expect("power sensor pairs");

    shell
        .set_source_priority(
            "power",
            &[
                "ghost-meter".to_owned(),
                "sim-power".to_owned(),
                "sim-trainer".to_owned(),
            ],
        )
        .expect("an unknown id is stored, not refused");

    let dto = shell.devices_state().expect("the devices state answers");
    assert_eq!(
        priority_ids(&dto, "power"),
        vec![
            "ghost-meter".to_owned(),
            "sim-power".to_owned(),
            "sim-trainer".to_owned()
        ],
        "the absent device stays listed"
    );
    let power = resolved_row(&dto, "power");
    assert_eq!(power.device_id.as_deref(), Some("sim-power"));
    assert_eq!(power.device_name.as_deref(), Some("Sim Power"));

    // With the ready sensor absent from the list the trainer is next.
    shell
        .set_source_priority(
            "power",
            &["ghost-meter".to_owned(), "sim-trainer".to_owned()],
        )
        .expect("priority stores");
    let fallback = shell.devices_state().expect("the devices state answers");
    assert_eq!(
        resolved_row(&fallback, "power").device_id.as_deref(),
        Some("sim-trainer"),
        "the next ready source supplies the metric"
    );
    shell.shutdown();
}
