//! BE-48 — device pairing at the shell boundary (DEV-01, DEV-02, DEV-05,
//! DEV-11; plan §3 order 6): the manual scan lists the trainer and every
//! sensor with its kind, `pair_device` connects the one the operator picked,
//! requests control only for a trainer with a Control Point, answers the
//! `DevicesDto` and remembers the device.
//!
//! Only the `sim` build has a trainer to pair against (Q9 = a); without the
//! feature this target compiles to zero tests.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sb_adapter_sim::{SimSensorKind, SimTrainer};
use sb_adapter_store::SqliteStore;
use sb_app::{HostCapabilities, LocalNetworkAccess, WorkoutLibrary};
use sb_domain::{DeviceId, DeviceState};
use sb_ipc::DevicesDto;
use sb_ports::{
    Capabilities, ClockPort, DiscoveredTrainer, PortError, RememberedDevicesPort, SampleTick,
    TrainerPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeProbe, FakeTrainer, ManualClock};

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sb-device-pairing-{tag}-{}", std::process::id()));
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

fn probe() -> FakeProbe {
    FakeProbe::new(HostCapabilities {
        ble: true,
        ant: false,
        background_recording: false,
        notifications: true,
        local_network: LocalNetworkAccess::NotAsked,
    })
}

fn runtime_with(
    dir: &DataDir,
    clock: Arc<ManualClock>,
    trainer: Box<dyn TrainerPort + Send>,
) -> Runtime {
    let clock_port: Arc<dyn ClockPort + Send + Sync> = clock;
    Runtime {
        clock: clock_port,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer,
        probe: Box::new(probe()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

fn sim_world(tag: &str, trainer: SimTrainer) -> (DataDir, Shell, Arc<ManualClock>) {
    let dir = DataDir::new(tag);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = runtime_with(&dir, Arc::clone(&clock), Box::new(trainer));
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    (dir, shell, clock)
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

fn heart_rate_strap() -> Capabilities {
    Capabilities {
        heart_rate: true,
        ..Capabilities::default()
    }
}

/// The `sb-testkit` trainer behind an `Arc` so the test can keep reading its
/// call counters while the shell owns the runtime.
struct SharedTrainer(Arc<Mutex<FakeTrainer>>);

impl TrainerPort for SharedTrainer {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.0.lock().unwrap().scan(timeout)
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        self.0.lock().unwrap().connect(id)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.0.lock().unwrap().request_control()
    }

    fn set_target(&mut self, target: sb_domain::Watt) -> Result<sb_ports::Ack, PortError> {
        self.0.lock().unwrap().set_target(target)
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.0.lock().unwrap().release()
    }

    fn set_gear(&mut self, percent: sb_domain::GearLevel) -> Result<sb_ports::Ack, PortError> {
        self.0.lock().unwrap().set_gear(percent)
    }

    fn state(&self) -> DeviceState {
        self.0.lock().unwrap().state()
    }

    fn poll_sample(&mut self, wait: Duration) -> Result<Option<SampleTick>, PortError> {
        self.0.lock().unwrap().poll_sample(wait)
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.0.lock().unwrap().disconnect()
    }

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        self.0.lock().unwrap().disconnect_device(device)
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.0.lock().unwrap().linked_devices()
    }
}

/// BE-48: the scan lists the trainer and every sensor with its kind and pairs
/// nothing (D-BLE-4).
#[test]
fn scan_lists_the_trainer_and_every_sensor_with_its_kind() {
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
    let (_dir, shell, _clock) = sim_world("scan", trainer);

    let scan = shell.scan_devices(50).expect("the scan succeeds");
    let rows: Vec<(&str, &str, bool, bool)> = scan
        .devices
        .iter()
        .map(|device| {
            (
                device.id.as_str(),
                device.kind,
                device.controllable,
                device.paired,
            )
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            ("sim-trainer", "trainer", true, false),
            ("sim-hr", "heartRate", false, false),
            ("sim-power", "cyclingPower", false, false),
            ("sim-csc", "speedCadence", false, false),
        ]
    );
    assert_eq!(scan.devices[0].name, "Sim Trainer");
    assert_eq!(scan.devices[1].name, "Sim Heart Rate");

    // The scan connects nothing and picks nothing automatically.
    assert!(
        shell.home_state().expect("home reads").devices.is_empty(),
        "a manual scan registers no device"
    );
    shell.shutdown();
}

/// BE-48: pairing the named trainer connects it, requests control and answers
/// the `DevicesDto` with state, role, capabilities, missing characteristics,
/// priorities, resolved sources and the probe answer.
#[test]
fn pair_device_trainer_connects_requests_control_and_answers_the_devices_dto() {
    let (_dir, shell, _clock) = sim_world("pair-trainer", SimTrainer::new());

    shell.scan_devices(50).expect("scan first");
    let dto: DevicesDto = shell.pair_device("sim-trainer").expect("the trainer pairs");

    assert!(dto.capabilities.ble);
    assert!(!dto.capabilities.ant);
    assert_eq!(dto.capabilities.platform, std::env::consts::OS);
    assert_eq!(dto.devices.len(), 1);
    let row = &dto.devices[0];
    assert_eq!(row.line.id, "sim-trainer");
    assert_eq!(row.line.name, "Sim Trainer");
    assert_eq!(row.line.role, "control");
    assert_eq!(row.line.state, "ready");
    assert!(row.line.control);
    assert!(row.line.simulation);
    assert!(row.line.resistance);
    assert!(row.line.power);
    assert!(row.line.cadence);
    assert!(!row.line.heart_rate);
    assert!(!row.line.speed);
    assert!(row.line.missing_characteristics.is_empty());
    assert_eq!(row.line.read_only_reason, None);
    assert!(row.line.ready);
    assert_eq!(row.kind, "trainer");
    assert_eq!(row.signal, "good");

    let priorities: Vec<&str> = dto.priorities.iter().map(|row| row.metric).collect();
    assert_eq!(priorities, vec!["power", "cadence", "heartRate", "speed"]);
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
            ("power", Some("sim-trainer"), Some("Sim Trainer")),
            ("cadence", Some("sim-trainer"), Some("Sim Trainer")),
            ("heartRate", None, None),
            ("speed", None, None),
        ]
    );

    let home = shell.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 1);
    assert_eq!(home.devices[0].state, "ready");
    assert_eq!(home.devices[0].role, "control");
    shell.shutdown();
}

/// BE-48: a sensor pairs directly, never writes control and leaves the paired
/// trainer ready (DEV-02).
#[test]
fn pair_device_sensor_connects_without_a_control_write_and_leaves_the_trainer_ready() {
    let trainer = SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 152 });
    let (_dir, shell, _clock) = sim_world("pair-sensor", trainer);

    shell.scan_devices(50).expect("scan");
    shell
        .pair_device("sim-trainer")
        .expect("the trainer pairs first");
    let dto = shell.pair_device("sim-hr").expect("the sensor pairs");

    assert_eq!(dto.devices.len(), 2);
    let trainer_row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "sim-trainer")
        .expect("the trainer row is still listed");
    assert_eq!(trainer_row.line.state, "ready", "the trainer stays ready");
    assert_eq!(trainer_row.line.role, "control");
    assert!(trainer_row.line.control);

    let sensor_row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "sim-hr")
        .expect("the sensor row is listed");
    assert_eq!(sensor_row.line.name, "Sim Heart Rate");
    assert_eq!(sensor_row.line.role, "heartRate");
    assert_eq!(sensor_row.line.state, "ready");
    assert!(!sensor_row.line.control, "a sensor is read-only");
    assert!(sensor_row.line.heart_rate);
    assert!(sensor_row.line.ready);
    assert!(sensor_row.line.missing_characteristics.is_empty());
    assert_eq!(sensor_row.line.read_only_reason, None);
    assert_eq!(sensor_row.kind, "heartRate");
    assert_eq!(sensor_row.signal, "fair");

    // The sensor is the resolved heart-rate source now.
    let heart_rate = dto
        .resolved
        .iter()
        .find(|row| row.metric == "heartRate")
        .expect("heartRate row");
    assert_eq!(heart_rate.device_id.as_deref(), Some("sim-hr"));
    shell.shutdown();
}

/// BE-48: a sensor pairs even before any trainer link exists and sends no
/// `request_control` — the counter stays at one (the trainer's) after a
/// trainer, then a sensor, are paired (DEV-02).
#[test]
fn pairing_a_sensor_sends_no_control_request_and_the_named_trainer_one() {
    let dir = DataDir::new("control-count");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let fake = Arc::new(Mutex::new(FakeTrainer::new(controllable()).with_sensor(
        "fake-hr",
        "Fake HR",
        heart_rate_strap(),
    )));
    let runtime = runtime_with(
        &dir,
        Arc::clone(&clock),
        Box::new(SharedTrainer(Arc::clone(&fake))),
    );
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    // A sensor pairs on its own, with no trainer link and no control request.
    let sensor = shell
        .pair_device("fake-hr")
        .expect("the sensor pairs alone");
    assert_eq!(sensor.devices.len(), 1);
    assert_eq!(sensor.devices[0].line.role, "heartRate");
    assert_eq!(sensor.devices[0].line.state, "ready");
    assert_eq!(
        fake.lock().unwrap().control_requests,
        0,
        "a sensor is never asked for FTMS control"
    );

    // The trainer takes exactly one control request; the sensor after it none.
    let paired = shell.pair_device("fake-kickr").expect("the trainer pairs");
    assert_eq!(fake.lock().unwrap().control_requests, 1);
    assert_eq!(
        paired
            .devices
            .iter()
            .find(|row| row.line.id == "fake-kickr")
            .expect("trainer row")
            .line
            .role,
        "control"
    );
    let again = shell.pair_device("fake-hr").expect("the sensor re-pairs");
    assert_eq!(
        fake.lock().unwrap().control_requests,
        1,
        "pairing the sensor again writes no control request"
    );
    assert_eq!(
        again
            .devices
            .iter()
            .find(|row| row.line.id == "fake-kickr")
            .expect("trainer row")
            .line
            .state,
        "ready",
        "the paired trainer stays ready"
    );
    shell.shutdown();
}

/// BE-48 / DEV-01: a read-only trainer (testkit double through
/// `from_runtime`) answers `control: false`, names `controlPoint`, carries the
/// labelled reason, writes no control request — and a ride still records.
#[test]
fn a_read_only_trainer_answers_control_false_and_the_ride_keeps_recording() {
    let dir = DataDir::new("read-only");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let fake = Arc::new(Mutex::new(FakeTrainer::read_only().with_samples(3)));
    let runtime = runtime_with(
        &dir,
        Arc::clone(&clock),
        Box::new(SharedTrainer(Arc::clone(&fake))),
    );
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    shell.scan_devices(50).expect("scan");
    let dto = shell
        .pair_device("fake-kickr")
        .expect("the read-only trainer pairs");
    assert_eq!(dto.devices.len(), 1);
    let line = &dto.devices[0].line;
    assert_eq!(line.id, "fake-kickr");
    assert_eq!(line.name, "Fake Kickr");
    assert_eq!(line.role, "control");
    assert_eq!(line.state, "ready");
    assert!(!line.control, "DEV-01: control = false");
    assert!(line.power && line.cadence, "recording stays allowed");
    assert_eq!(
        line.missing_characteristics,
        vec!["controlPoint".to_string()]
    );
    assert_eq!(
        line.read_only_reason.as_deref(),
        Some("FTMS Control Point missing")
    );
    assert!(line.ready);
    assert_eq!(dto.devices[0].kind, "trainer");
    assert_eq!(dto.devices[0].signal, "good");
    assert_eq!(
        fake.lock().unwrap().control_requests,
        0,
        "no Control Point: no request control"
    );

    // A ride still records: no setpoint write, samples flow.
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO starts the record-only ride");
    assert_eq!(running.state, "running");
    assert_eq!(running.written_target_w, None, "no setpoint was written");
    assert!(!running.enforcing);
    assert_eq!(shell.pump(1).expect("the first sample records"), 1);
    let live = shell.session_state();
    assert_eq!(live.samples, 1);
    assert_eq!(live.written_target_w, None);
    assert!(
        fake.lock().unwrap().writes.is_empty(),
        "no setpoint write reached the read-only trainer"
    );

    // The read-only device is remembered with its role.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reads");
    let remembered = store
        .load_remembered_devices()
        .expect("remembered devices load");
    assert_eq!(remembered.len(), 1);
    assert_eq!(remembered[0].id.as_str(), "fake-kickr");
    shell.shutdown();
}

/// BE-48: pairing an unknown id is a non-retryable `ErrorDto` and registers
/// nothing.
#[test]
fn pairing_an_unknown_id_is_a_non_retryable_error() {
    let (_dir, shell, _clock) = sim_world("unknown", SimTrainer::new());

    let error = shell
        .pair_device("no-such-device")
        .expect_err("an unknown id cannot pair");
    assert!(!error.retryable, "an unknown id is not retryable");
    assert!(!error.message.is_empty());
    assert!(
        shell.home_state().expect("home reads").devices.is_empty(),
        "nothing was registered"
    );
    shell.shutdown();
}

/// BE-48: a scan that finds nothing is an empty list, not an error.
#[test]
fn a_scan_that_finds_nothing_is_an_empty_list_not_an_error() {
    let dir = DataDir::new("empty-scan");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let mut fake = FakeTrainer::new(controllable());
    fake.discoverable.clear();
    let runtime = runtime_with(
        &dir,
        Arc::clone(&clock),
        Box::new(SharedTrainer(Arc::new(Mutex::new(fake)))),
    );
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    let scan = shell
        .scan_devices(50)
        .expect("an empty scan is not an error");
    assert!(scan.devices.is_empty());
    shell.shutdown();
}

/// BE-48 / DEV-11: the paired device survives a reopen through
/// `remembered_devices` — it is ready before the first tap and the next scan
/// reports it paired.
#[test]
fn the_paired_device_survives_a_reopen() {
    let dir = DataDir::new("reopen");
    {
        let clock = Arc::new(ManualClock::new(EPOCH_MS));
        let runtime = runtime_with(&dir, clock, Box::new(SimTrainer::new()));
        let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
        shell.scan_devices(50).expect("scan");
        shell.pair_device("sim-trainer").expect("the trainer pairs");
        shell.shutdown();
    }

    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = runtime_with(&dir, clock, Box::new(SimTrainer::new()));
    let reopened = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell reopens");
    reopened.start_remembered_devices();
    assert!(
        reopened.wait_io_idle(Duration::from_secs(5)),
        "the start reconnect completed"
    );
    let home = reopened.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 1, "the remembered trainer is listed");
    assert_eq!(home.devices[0].id, "sim-trainer");
    assert_eq!(home.devices[0].role, "control");
    assert_eq!(home.devices[0].state, "ready", "ready before the first tap");
    assert!(home.devices[0].ready);

    let scan = reopened.scan_devices(50).expect("scan after reopen");
    let trainer_row = scan
        .devices
        .iter()
        .find(|device| device.id == "sim-trainer")
        .expect("the trainer is discovered");
    assert!(trainer_row.paired, "the remembered device reads as paired");

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reads");
    let remembered = store
        .load_remembered_devices()
        .expect("remembered devices load");
    assert_eq!(remembered.len(), 1);
    assert_eq!(remembered[0].id.as_str(), "sim-trainer");
    reopened.shutdown();
}
