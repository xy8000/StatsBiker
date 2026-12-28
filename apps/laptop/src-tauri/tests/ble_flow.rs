//! BE-52 — the BLE flow end to end over the simulator (order 14, Phase D):
//! remembered devices before the first tap, the three taps to a trainer-
//! controlled ride, the 3 + 1 path when a sensor is missing, the scan with
//! kinds, pairing the power sensor, power source priority, a read-only
//! trainer recording without a setpoint write, forgetting a device across a
//! restart, and the connection-log preview/export after a ride with a
//! reconnect — all at the service layer, with a manual clock, a temporary
//! data directory and no webview.
//!
//! Every assertion reads a stored record or a DTO; no wall clock and no
//! network. Only the `sim` build wires a trainer to ride against (Q9 = a).

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sb_adapter_export::connection_log::parse_text;
use sb_adapter_sim::{Fault, SimProbe, SimSensorKind, SimTrainer};
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ConnectionLogEntry, ConnectionLogEvent, DeviceId, DeviceRole, DeviceState, GearLevel, Metric,
    ReconnectOutcome, RideId, SourceId, Watt,
};
use sb_ports::{
    Ack, Capabilities, ClockPort, DiscoveredTrainer, PortError, RememberedDevice,
    RememberedDevicesPort, RideLogPort, SampleTick, TrainerPort,
};
use sb_shell_laptop::{Runtime, Shell, local_stamp};
use sb_testkit::{FakeProbe, FakeTrainer, ManualClock};

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sb-ble-flow-{tag}-{}", std::process::id()));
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

/// The simulator behind shared handles plus counters: the test can script a
/// fault or read the accepted writes while the shell owns the runtime, and can
/// prove that no scan ran before the first tap.
struct SharedSim {
    sim: Arc<Mutex<SimTrainer>>,
    scans: Arc<AtomicUsize>,
    connects: Arc<AtomicUsize>,
    control_requests: Arc<AtomicUsize>,
}

impl SharedSim {
    fn new(
        sim: Arc<Mutex<SimTrainer>>,
    ) -> (Self, Arc<AtomicUsize>, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        let scans = Arc::new(AtomicUsize::new(0));
        let connects = Arc::new(AtomicUsize::new(0));
        let control_requests = Arc::new(AtomicUsize::new(0));
        (
            Self {
                sim,
                scans: Arc::clone(&scans),
                connects: Arc::clone(&connects),
                control_requests: Arc::clone(&control_requests),
            },
            scans,
            connects,
            control_requests,
        )
    }
}

impl TrainerPort for SharedSim {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.scans.fetch_add(1, Ordering::Relaxed);
        self.sim.lock().unwrap().scan(timeout)
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        self.connects.fetch_add(1, Ordering::Relaxed);
        self.sim.lock().unwrap().connect(id)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.control_requests.fetch_add(1, Ordering::Relaxed);
        self.sim.lock().unwrap().request_control()
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        self.sim.lock().unwrap().set_target(target)
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.sim.lock().unwrap().release()
    }

    fn set_gear(&mut self, percent: GearLevel) -> Result<Ack, PortError> {
        self.sim.lock().unwrap().set_gear(percent)
    }

    fn state(&self) -> DeviceState {
        self.sim.lock().unwrap().state()
    }

    fn poll_sample(&mut self, wait: Duration) -> Result<Option<SampleTick>, PortError> {
        self.sim.lock().unwrap().poll_sample(wait)
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.sim.lock().unwrap().disconnect()
    }

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        self.sim.lock().unwrap().disconnect_device(device)
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.sim.lock().unwrap().linked_devices()
    }
}

/// The `sb-testkit` trainer behind an `Arc` so the test can keep reading its
/// accepted writes while the shell owns the runtime.
struct SharedFake(Arc<Mutex<FakeTrainer>>);

impl TrainerPort for SharedFake {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.0.lock().unwrap().scan(timeout)
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        self.0.lock().unwrap().connect(id)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.0.lock().unwrap().request_control()
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        self.0.lock().unwrap().set_target(target)
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.0.lock().unwrap().release()
    }

    fn set_gear(&mut self, percent: GearLevel) -> Result<Ack, PortError> {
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

fn runtime_sim(
    dir: &DataDir,
    clock: &Arc<ManualClock>,
    trainer: Box<dyn TrainerPort + Send>,
) -> Runtime {
    Runtime {
        clock: Arc::clone(clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer,
        probe: Box::new(SimProbe::new()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

fn wait_start_reconnect(shell: &Shell) {
    shell.start_remembered_devices();
    assert!(
        shell.wait_io_idle(Duration::from_secs(5)),
        "the background start reconnect completed"
    );
}

fn sim_shell(dir: &DataDir, clock: &Arc<ManualClock>, trainer: SimTrainer) -> Shell {
    let runtime = runtime_sim(dir, clock, Box::new(trainer));
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    wait_start_reconnect(&shell);
    shell
}

fn remember(dir: &DataDir, entries: &[(&str, &str, DeviceRole)]) {
    let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens for seeding");
    for (id, name, role) in entries {
        store
            .remember_device(&RememberedDevice::new(DeviceId::new(*id), *name, *role))
            .expect("the remembered device stores");
    }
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

/// The comparable shape of one connection-log row: timestamp, kind word and
/// the sorted `(key, value)` fields.
type Signature = (i64, &'static str, Vec<(String, String)>);

fn signature(entry: &ConnectionLogEntry) -> Signature {
    let mut fields: Vec<(String, String)> = entry
        .fields()
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
    fields.sort();
    (entry.at.as_millis(), entry.kind(), fields)
}

fn json_signatures(json: &str) -> Vec<Signature> {
    let value: serde_json::Value = serde_json::from_str(json).expect("valid JSON");
    value["entries"]
        .as_array()
        .expect("an entries array")
        .iter()
        .map(|entry| {
            let mut fields: Vec<(String, String)> = entry["fields"]
                .as_object()
                .expect("a fields object")
                .iter()
                .map(|(key, value)| (key.clone(), value.as_str().unwrap().to_owned()))
                .collect();
            fields.sort();
            let kind: &'static str = match entry["kind"].as_str().unwrap() {
                "device" => "device",
                "setpoint" => "setpoint",
                "fault" => "fault",
                "notice" => "notice",
                "reconnect" => "reconnect",
                other => panic!("unknown kind {other}"),
            };
            (entry["atMs"].as_i64().unwrap(), kind, fields)
        })
        .collect()
}

/// BE-52 / DEV-11 / PLT-15: a store remembering a trainer, a heart-rate strap
/// and a power meter comes back `ready` in `home_state` and `pre_ride_check`
/// on a cold start with no scan and no pairing call; the three taps
/// (`choose` → `go` → `tick`) reach the trainer-controlled ride with the first
/// target acknowledged.
#[test]
fn remembered_devices_are_ready_before_the_first_tap_and_three_taps_reach_the_ride() {
    let dir = DataDir::new("remembered");
    remember(
        &dir,
        &[
            ("sim-trainer", "Sim Trainer", DeviceRole::Control),
            ("sim-hr", "Sim Heart Rate", DeviceRole::HeartRate),
            ("sim-power", "Sim Power", DeviceRole::Power),
        ],
    );
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let sim = Arc::new(Mutex::new(
        SimTrainer::new()
            .with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 152 })
            .with_sensor("sim-power", SimSensorKind::Power { watts: 240 }),
    ));
    let (port, scans, connects, control_requests) = SharedSim::new(Arc::clone(&sim));
    let runtime = runtime_sim(&dir, &clock, Box::new(port));
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell starts");
    wait_start_reconnect(&shell);

    // The remembered devices reconnected at start: no scan ran, and the only
    // control request is the trainer's own reconnect.
    assert_eq!(
        scans.load(Ordering::Relaxed),
        0,
        "no scan ran before the first tap"
    );
    assert_eq!(
        connects.load(Ordering::Relaxed),
        3,
        "the three remembered devices were connected at start"
    );
    assert_eq!(
        control_requests.load(Ordering::Relaxed),
        1,
        "only the trainer asked for control"
    );

    let home = shell.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 3, "all three remembered devices");
    for (id, role) in [
        ("sim-trainer", "control"),
        ("sim-hr", "heartRate"),
        ("sim-power", "power"),
    ] {
        let line = home
            .devices
            .iter()
            .find(|line| line.id == id)
            .unwrap_or_else(|| panic!("{id} is listed on home"));
        assert_eq!(line.role, role);
        assert_eq!(line.state, "ready");
        assert!(line.ready);
    }

    // Tap 1/2: choose the highlighted starter and read the pre-ride check.
    let chosen = shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    assert_eq!(chosen.devices.len(), 3);
    assert!(chosen.devices.iter().all(|line| line.ready));
    assert!(
        chosen.missing_metrics.is_empty(),
        "the remembered strap and meter cover the workout's metrics"
    );
    let check = shell.pre_ride_check().expect("the pre-ride check reads");
    assert_eq!(check.devices.len(), 3);
    assert_eq!(check.missing_metrics, Vec::<String>::new());

    // Tap 3: GO writes the first target (110 W warm-up start) and the
    // simulator acknowledges it; a tick records the first sample.
    let running = shell.go(None).expect("GO reaches the reconnected trainer");
    assert_eq!(running.state, "running");
    assert_eq!(running.target_w, Some(110));
    assert_eq!(
        running.written_target_w,
        Some(110),
        "the first target was acknowledged"
    );
    assert!(running.enforcing);
    assert_eq!(running.block_index, Some(0));
    assert_eq!(running.devices.len(), 3);

    clock.advance_ms(1_000);
    let ticked = shell.tick().expect("the tick records one sample");
    assert_eq!(ticked.state, "running");
    assert_eq!(ticked.samples, 1);
    assert_eq!(ticked.written_target_w, Some(110));
    assert_eq!(
        scans.load(Ordering::Relaxed),
        0,
        "the whole flow ran with no scan"
    );
    let summary = shell.finish_ride().expect("the ride finalises");
    assert!(summary.finalised);
    shell.shutdown();
}

/// BE-52 / DEV-02 / PLT-15: with only the trainer remembered, the pre-ride
/// check names `heartRate` as missing and `GO` still starts; pairing the sim
/// heart-rate strap returns a `ready` row (the 3 + 1 path at the service
/// layer).
#[test]
fn trainer_only_store_names_heart_rate_missing_and_pairing_the_strap_returns_a_ready_row() {
    let dir = DataDir::new("three-plus-one");
    remember(&dir, &[("sim-trainer", "Sim Trainer", DeviceRole::Control)]);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = sim_shell(
        &dir,
        &clock,
        SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 152 }),
    );

    let home = shell.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 1);
    assert_eq!(home.devices[0].id, "sim-trainer");
    assert_eq!(home.devices[0].state, "ready");

    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let check = shell.pre_ride_check().expect("the pre-ride check reads");
    assert_eq!(
        check.missing_metrics,
        vec!["heartRate"],
        "the only missing metric is named"
    );

    // GO starts anyway: one missing metric costs one more step, not the ride.
    let running = shell.go(None).expect("GO starts with a missing metric");
    assert_eq!(running.state, "running");
    assert_eq!(running.written_target_w, Some(110));
    assert!(running.enforcing);
    let ride_id = running.ride_id.clone().expect("GO opens the ride");

    // The +1 tap: pair the strap from the scan and it comes back ready.
    let dto = shell
        .pair_device("sim-hr")
        .expect("the sim heart-rate strap pairs");
    assert_eq!(dto.devices.len(), 2);
    let strap = dto
        .devices
        .iter()
        .find(|row| row.line.id == "sim-hr")
        .expect("the strap row is listed");
    assert_eq!(strap.line.role, "heartRate");
    assert_eq!(strap.line.state, "ready");
    assert!(strap.line.ready);
    assert_eq!(strap.kind, "heartRate");
    assert!(!strap.line.control);
    assert_eq!(
        resolved_row(&dto, "heartRate").device_id.as_deref(),
        Some("sim-hr"),
        "the strap is the resolved heart-rate source"
    );
    let trainer_row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "sim-trainer")
        .expect("the trainer row is still listed");
    assert_eq!(trainer_row.line.role, "control");
    assert_eq!(trainer_row.line.state, "ready");
    assert!(trainer_row.line.control);

    let after = shell.session_state();
    assert_eq!(after.state, "running", "pairing mid-ride ends nothing");
    assert_eq!(after.ride_id.as_deref(), Some(ride_id.as_str()));
    assert_eq!(
        after.devices.len(),
        2,
        "the published snapshot sees the new device"
    );
    let summary = shell.finish_ride().expect("the ride finalises");
    assert!(summary.finalised);
    shell.shutdown();
}

/// BE-52 / DEV-01 / DEV-02: `scan_devices` lists the trainer and every sensor
/// with its discovery kind and pairs nothing.
#[test]
fn scan_devices_lists_the_trainer_and_sensors_with_kinds() {
    let dir = DataDir::new("scan");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = sim_shell(
        &dir,
        &clock,
        SimTrainer::new()
            .with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 152 })
            .with_sensor("sim-power", SimSensorKind::Power { watts: 240 })
            .with_sensor(
                "sim-csc",
                SimSensorKind::SpeedCadence {
                    cadence_rpm: 88,
                    speed_kmh: 34,
                },
            ),
    );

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
    assert!(
        shell.home_state().expect("home reads").devices.is_empty(),
        "a manual scan registers nothing"
    );
    shell.shutdown();
}

/// BE-52 / DEV-04: pair the power sensor, set power priority
/// `[powerSensor, trainer]` → `devices_state` resolves power to the sensor
/// while the control row stays the trainer.
#[test]
fn power_priority_resolves_power_to_the_sensor_while_control_stays_the_trainer() {
    let dir = DataDir::new("priority");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = sim_shell(
        &dir,
        &clock,
        SimTrainer::new().with_sensor("sim-power", SimSensorKind::Power { watts: 240 }),
    );

    shell.scan_devices(50).expect("the scan lists both devices");
    shell.pair_device("sim-trainer").expect("the trainer pairs");
    shell
        .pair_device("sim-power")
        .expect("the power sensor pairs");
    shell
        .set_source_priority("power", &["sim-power".to_owned(), "sim-trainer".to_owned()])
        .expect("the power priority stores");

    let dto = shell.devices_state().expect("the devices state answers");
    assert_eq!(
        priority_ids(&dto, "power"),
        vec!["sim-power".to_owned(), "sim-trainer".to_owned()]
    );
    let power = resolved_row(&dto, "power");
    assert_eq!(
        power.device_id.as_deref(),
        Some("sim-power"),
        "power resolves to the sensor named first"
    );
    assert_eq!(power.device_name.as_deref(), Some("Sim Power"));

    let trainer_row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "sim-trainer")
        .expect("the trainer row is listed");
    assert_eq!(trainer_row.line.role, "control");
    assert_eq!(trainer_row.line.state, "ready");
    assert!(trainer_row.line.control, "control stays the trainer");
    let sensor_row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "sim-power")
        .expect("the power sensor row is listed");
    assert_eq!(sensor_row.line.role, "power");
    assert_eq!(sensor_row.line.state, "ready");
    assert!(!sensor_row.line.control);
    assert_eq!(sensor_row.kind, "cyclingPower");
    shell.shutdown();
}

/// BE-52 / DEV-01: a read-only trainer (testkit double, no Control Point)
/// records the ride with zero setpoint writes.
#[test]
fn a_read_only_trainer_records_the_ride_with_zero_setpoint_writes() {
    let dir = DataDir::new("read-only");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let fake = Arc::new(Mutex::new(FakeTrainer::read_only().with_samples(3)));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(SharedFake(Arc::clone(&fake))),
        probe: Box::new(FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    wait_start_reconnect(&shell);

    let dto = shell
        .pair_device("fake-kickr")
        .expect("the read-only trainer pairs");
    let line = &dto.devices[0].line;
    assert!(!line.control);
    assert_eq!(
        line.read_only_reason.as_deref(),
        Some("FTMS Control Point missing")
    );
    assert!(line.power && line.cadence, "recording stays allowed");

    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO starts the record-only ride");
    assert_eq!(running.state, "running");
    assert_eq!(
        running.written_target_w, None,
        "no setpoint was written to the read-only trainer"
    );
    assert!(!running.enforcing);
    let ride_id =
        RideId::new(running.ride_id.clone().expect("GO opens the ride")).expect("a valid ride id");

    assert_eq!(
        shell.pump(3).expect("the readings record"),
        3,
        "every sample of the read-only trainer is stored"
    );
    let summary = shell.finish_ride().expect("the ride finalises");
    assert!(summary.finalised);
    assert!(
        fake.lock().unwrap().writes.is_empty(),
        "zero setpoint writes reached the read-only trainer"
    );

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens for the read");
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads")
        .expect("the ride is stored");
    assert_eq!(record.samples.len(), 3);
    assert_eq!(record.samples[0].power, Some(Watt::new(200).unwrap()));
    shell.shutdown();
}

/// BE-52 / DEV-11: `forget_device(hr)` drops the strap from the store and the
/// devices read; a restart does not reconnect it.
#[test]
fn forgetting_the_heart_rate_strap_survives_a_restart() {
    let dir = DataDir::new("forget");
    {
        let clock = Arc::new(ManualClock::new(EPOCH_MS));
        let shell = sim_shell(
            &dir,
            &clock,
            SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 152 }),
        );
        shell.pair_device("sim-trainer").expect("the trainer pairs");
        shell
            .pair_device("sim-hr")
            .expect("the heart-rate strap pairs");
        shell
            .set_source_priority("heartRate", &["sim-hr".to_owned()])
            .expect("the heart-rate priority stores");
        assert_eq!(shell.home_state().expect("home reads").devices.len(), 2);

        let dto = shell
            .forget_device("sim-hr")
            .expect("the strap is forgotten");
        let ids: Vec<&str> = dto.devices.iter().map(|row| row.line.id.as_str()).collect();
        assert_eq!(ids, vec!["sim-trainer"], "only the trainer stays listed");
        assert!(
            priority_ids(&dto, "heartRate").is_empty(),
            "the forgotten strap left the priority"
        );
        shell.shutdown();
    }

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reads");
    let remembered = store
        .load_remembered_devices()
        .expect("remembered devices load");
    assert_eq!(remembered.len(), 1);
    assert_eq!(remembered[0].id.as_str(), "sim-trainer");

    // Restart over the same store: the forgotten strap is not reconnected.
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let reopened = sim_shell(
        &dir,
        &clock,
        SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 152 }),
    );
    let home = reopened.home_state().expect("home reads");
    let ids: Vec<&str> = home.devices.iter().map(|line| line.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["sim-trainer"],
        "the forgotten strap does not reconnect after a restart"
    );
    assert_eq!(home.devices[0].state, "ready");
    let scan = reopened.scan_devices(50).expect("the scan succeeds");
    let strap = scan
        .devices
        .iter()
        .find(|device| device.id == "sim-hr")
        .expect("the sim strap is still discovered");
    assert!(!strap.paired, "the forgotten strap reads as unpaired");
    reopened.shutdown();
}

/// BE-52 / DEV-10: after a ride with a reconnect, the previews name the ride
/// and entry count, `export_connection_log_to` writes both formats to chosen
/// temp paths, and the decoded entries of the two files are equal (and equal
/// to the stored log).
#[test]
fn a_ride_with_reconnect_exports_both_log_formats_with_equal_entries() {
    let dir = DataDir::new("log-data");
    let export_dir = DataDir::new("log-export");
    fs::create_dir_all(&export_dir.0).expect("the export temp dir is created");

    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let sim = Arc::new(Mutex::new(SimTrainer::new()));
    let (port, _scans, _connects, _control_requests) = SharedSim::new(Arc::clone(&sim));
    let runtime = runtime_sim(&dir, &clock, Box::new(port));
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    wait_start_reconnect(&shell);

    shell
        .pair_device("sim-trainer")
        .expect("the simulator pairs");
    let started = shell.start_free_ride().expect("the free ride starts");
    let ride_id = started.ride_id.clone().expect("the free ride opens a ride");
    assert_eq!(started.control_mode, "sim");
    let erg = shell.set_control_mode("erg").expect("ERG is entered");
    assert_eq!(erg.written_target_w, Some(200));

    // The link drops; the first reconnect attempt fails, the second succeeds.
    {
        let mut sim = sim.lock().unwrap();
        sim.script_fault(Fault::Drop);
        sim.script_fault(Fault::Connect);
    }
    clock.advance_ms(1_000);
    let dropped = shell.tick().expect("the drop tick publishes");
    assert_eq!(dropped.state, "running");
    assert_eq!(dropped.devices[0].state, "reconnecting");

    clock.advance_ms(1_000);
    let failed = shell.tick().expect("the first reconnect attempt publishes");
    assert_eq!(failed.devices[0].state, "reconnecting");
    assert_eq!(
        shell
            .reconnect_attempts()
            .expect("the reconnect attempts answer")
            .len(),
        1
    );

    clock.advance_ms(2_000);
    let back = shell
        .tick()
        .expect("the second reconnect attempt publishes");
    assert_eq!(back.devices[0].state, "ready");
    assert_eq!(back.ride_id.as_deref(), Some(ride_id.as_str()));
    assert_eq!(
        shell
            .reconnect_attempts()
            .expect("the reconnect attempts answer")
            .len(),
        2
    );

    let summary = shell.finish_ride().expect("the ride finalises");
    assert!(summary.finalised);

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens for the read");
    let record = store
        .read_record(&RideId::new(ride_id.as_str()).unwrap())
        .expect("the ride record reads")
        .expect("the ride is stored");
    let entries = record.connection_log.clone();
    assert!(!entries.is_empty(), "the ride logged connection rows");
    assert!(
        entries.iter().any(|entry| matches!(
            entry.event,
            ConnectionLogEvent::DeviceState {
                to: DeviceState::Lost,
                ..
            }
        )),
        "the disconnect row is logged"
    );
    assert!(
        entries.iter().any(|entry| matches!(
            entry.event,
            ConnectionLogEvent::Reconnect(sb_domain::ReconnectAttempt {
                outcome: ReconnectOutcome::Failed { .. },
                ..
            })
        )),
        "the failed reconnect attempt is logged"
    );
    assert!(entries.iter().any(|entry| matches!(
        entry.event,
        ConnectionLogEvent::Reconnect(sb_domain::ReconnectAttempt {
            outcome: ReconnectOutcome::Connected,
            ..
        })
    )));

    // Preview: ride id, entry count, format-specific suggested file name.
    let stamp = local_stamp(record.header.started_at_epoch_ms).expect("the ride start has a stamp");
    let json_preview = shell
        .connection_log_preview("json")
        .expect("the logged ride has a JSON preview");
    assert_eq!(json_preview.format, "json");
    assert_eq!(json_preview.ride_id.as_deref(), Some(ride_id.as_str()));
    assert_eq!(json_preview.entry_count as usize, entries.len());
    assert_eq!(
        json_preview.suggested_file_name.as_deref(),
        Some(format!("{stamp}_connection-log.json").as_str())
    );
    let text_preview = shell
        .connection_log_preview("text")
        .expect("the logged ride has a text preview");
    assert_eq!(text_preview.format, "text");
    assert_eq!(text_preview.ride_id, json_preview.ride_id);
    assert_eq!(text_preview.entry_count, json_preview.entry_count);
    assert_eq!(
        text_preview.suggested_file_name.as_deref(),
        Some(format!("{stamp}_connection-log.txt").as_str())
    );

    // Both formats written to chosen temp paths.
    let json_path = export_dir.0.join("ride-connection-log.json");
    let json = shell
        .export_connection_log_to(&ride_id, "json", json_path.to_str().unwrap())
        .expect("the JSON export writes");
    assert_eq!(json.format, "json");
    assert_eq!(json.file_name, "ride-connection-log.json");
    assert_eq!(json.place, json_path.to_str().unwrap());
    assert_eq!(json.entry_count, json_preview.entry_count);
    let json_bytes = fs::read(&json_path).expect("the JSON file exists in the temp dir");
    assert!(!json_bytes.is_empty(), "the JSON export is > 0 bytes");
    assert_eq!(json.byte_count, json_bytes.len() as u64);
    let json_text = String::from_utf8(json_bytes).expect("the JSON export is UTF-8");

    let text_path = export_dir.0.join("ride-connection-log.txt");
    let text = shell
        .export_connection_log_to(&ride_id, "text", text_path.to_str().unwrap())
        .expect("the text export writes");
    assert_eq!(text.format, "text");
    assert_eq!(text.file_name, "ride-connection-log.txt");
    assert_eq!(text.place, text_path.to_str().unwrap());
    assert_eq!(text.entry_count, json_preview.entry_count);
    let text_bytes = fs::read(&text_path).expect("the text file exists in the temp dir");
    assert!(!text_bytes.is_empty(), "the text export is > 0 bytes");
    assert_eq!(text.byte_count, text_bytes.len() as u64);
    let text_text = String::from_utf8(text_bytes).expect("the text export is UTF-8");

    // The string renderings agree byte for byte with the files written.
    assert_eq!(
        shell
            .export_connection_log(&ride_id, "json")
            .expect("the JSON string export reads"),
        json_text
    );
    assert_eq!(
        shell
            .export_connection_log(&ride_id, "text")
            .expect("the text string export reads"),
        text_text
    );

    // Decoded entries are equal in both formats and the stored record.
    let parsed = parse_text(&text_text).expect("the text export parses");
    assert_eq!(parsed.ride.as_deref(), Some(ride_id.as_str()));
    assert_eq!(parsed.entries, entries);
    let mut text_signatures: Vec<Signature> = parsed.entries.iter().map(signature).collect();
    text_signatures.sort();
    let mut json_signatures = json_signatures(&json_text);
    json_signatures.sort();
    assert_eq!(
        text_signatures, json_signatures,
        "both exported files carry equal decoded entries"
    );
    let mut stored_signatures: Vec<Signature> = entries.iter().map(signature).collect();
    stored_signatures.sort();
    assert_eq!(
        text_signatures, stored_signatures,
        "every stored log row is exported once in both formats"
    );

    // Exactly the two chosen files landed in the temp directory, no temp file.
    let mut names: Vec<String> = fs::read_dir(&export_dir.0)
        .expect("the export temp dir is readable")
        .map(|entry| {
            entry
                .expect("a readable entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            "ride-connection-log.json".to_owned(),
            "ride-connection-log.txt".to_owned()
        ]
    );
    shell.shutdown();
}

/// The Garmin-like strap profile of HR-Tracker #236: the simulator advertises
/// the strap as `heartRate` with its `HRM-…` name, `pair_device` connects it
/// without an FTMS control request, the sensor facts reach the DTO, the
/// heart-rate priority resolves to it and the ride records its samples under
/// `SourceId(strap, Metric::HeartRate)`.
#[test]
fn the_garmin_strap_is_scanned_paired_and_streams_heart_rate_into_the_ride() {
    let dir = DataDir::new("garmin-strap");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let sim = Arc::new(Mutex::new(SimTrainer::new().with_garmin_strap(
        "sim-garmin-hrm",
        "HRM-Pro Plus:123456",
        152,
    )));
    let (port, _scans, _connects, control_requests) = SharedSim::new(Arc::clone(&sim));
    let runtime = runtime_sim(&dir, &clock, Box::new(port));
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    wait_start_reconnect(&shell);

    let scan = shell.scan_devices(50).expect("the scan succeeds");
    let strap = scan
        .devices
        .iter()
        .find(|device| device.id == "sim-garmin-hrm")
        .expect("the strap is advertised");
    assert_eq!(strap.name, "HRM-Pro Plus:123456");
    assert_eq!(strap.kind, "heartRate");
    assert!(!strap.controllable);
    assert!(!strap.paired && !strap.ready);

    let dto = shell
        .pair_device("sim-garmin-hrm")
        .expect("the strap pairs");
    assert_eq!(
        control_requests.load(Ordering::Relaxed),
        0,
        "a strap pairs without any FTMS control request"
    );
    let row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "sim-garmin-hrm")
        .expect("the strap row");
    assert_eq!(row.kind, "heartRate");
    assert_eq!(row.line.role, "heartRate");
    assert_eq!(row.line.state, "ready");
    assert!(row.line.ready);
    assert!(!row.line.control);
    assert_eq!(
        row.sensor,
        Some(sb_ipc::SensorFactsDto {
            battery_percent: Some(85),
            body_location: Some("chest"),
        })
    );

    shell
        .set_source_priority("heartRate", &["sim-garmin-hrm".to_owned()])
        .expect("the heart-rate priority stores");
    let dto = shell.devices_state().expect("the devices state answers");
    let resolved = resolved_row(&dto, "heartRate");
    assert_eq!(resolved.device_id.as_deref(), Some("sim-garmin-hrm"));
    assert_eq!(resolved.device_name.as_deref(), Some("HRM-Pro Plus:123456"));

    // The trainer pairs beside it (the shared radio saw one control request
    // now) and the ride records the strap's 152 bpm samples.
    let dto = shell.pair_device("sim-trainer").expect("the trainer pairs");
    let trainer_row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "sim-trainer")
        .expect("the trainer row");
    assert!(
        trainer_row.sensor.is_none(),
        "a trainer row carries no sensor facts block"
    );
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO reaches the trainer");
    let ride_id = running.ride_id.clone().expect("GO opens the ride");
    assert_eq!(shell.pump(6).expect("the readings record"), 6);
    let summary = shell.finish_ride().expect("the ride finalises");
    assert!(summary.finalised);

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens for the read");
    let record = store
        .read_record(&RideId::new(ride_id.as_str()).unwrap())
        .expect("the ride record reads")
        .expect("the ride is stored");
    assert!(
        record.samples.iter().any(|sample| {
            sample.source == SourceId::new(DeviceId::new("sim-garmin-hrm"), Metric::HeartRate)
                && sample.heart_rate_bpm == Some(152)
        }),
        "the strap's heart-rate samples are recorded as Metric::HeartRate: {:?}",
        record.samples
    );
    shell.shutdown();
}

/// HR-Tracker #236 (B2): a remembered Garmin strap that is asleep at app start
/// reconnects into `NotFound` and reads `lost` / not ready; it is not offered
/// by a scan; once it wakes the scan lists it `paired: true, ready: false` and
/// `pair_device` on the remembered id connects it — name kept, facts present,
/// HR priority resolved and samples flowing.
#[test]
fn a_remembered_sleeping_garmin_strap_reads_lost_and_scan_connect_reconnects_it() {
    let dir = DataDir::new("garmin-sleep");
    remember(
        &dir,
        &[(
            "sim-garmin-hrm",
            "HRM-Pro Plus:123456",
            DeviceRole::HeartRate,
        )],
    );
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let sim = Arc::new(Mutex::new(
        SimTrainer::new()
            .with_garmin_strap("sim-garmin-hrm", "HRM-Pro Plus:123456", 152)
            .with_sensor_asleep("sim-garmin-hrm"),
    ));
    let (port, _scans, connects, _control_requests) = SharedSim::new(Arc::clone(&sim));
    let runtime = runtime_sim(&dir, &clock, Box::new(port));
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    wait_start_reconnect(&shell);

    assert_eq!(
        connects.load(Ordering::Relaxed),
        1,
        "the remembered strap was attempted once at start"
    );
    let home = shell.home_state().expect("home reads");
    let line = home
        .devices
        .iter()
        .find(|line| line.id == "sim-garmin-hrm")
        .expect("the remembered strap is listed as lost");
    assert_eq!(
        line.state, "reconnecting",
        "the failed start connect is retried on the DEV-07 ladder (DEV-11)"
    );
    assert!(!line.ready);
    assert_eq!(line.role, "heartRate");

    let scan = shell.scan_devices(50).expect("scan");
    assert!(
        scan.devices
            .iter()
            .all(|device| device.id != "sim-garmin-hrm"),
        "a sleeping strap is not offered by the scan"
    );

    // The athlete puts the strap on: it wakes and advertises again.
    sim.lock().unwrap().wake_sensor("sim-garmin-hrm");
    let scan = shell.scan_devices(50).expect("scan after wake");
    let strap = scan
        .devices
        .iter()
        .find(|device| device.id == "sim-garmin-hrm")
        .expect("the woken strap advertises");
    assert!(strap.paired, "remembered across the restart");
    assert!(!strap.ready, "paired but not connected");
    assert_eq!(strap.name, "HRM-Pro Plus:123456");

    let dto = shell
        .pair_device("sim-garmin-hrm")
        .expect("the remembered strap reconnects");
    let row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "sim-garmin-hrm")
        .expect("the strap row");
    assert_eq!(row.line.state, "ready");
    assert!(row.line.ready);
    assert_eq!(row.line.name, "HRM-Pro Plus:123456");
    assert_eq!(
        row.sensor,
        Some(sb_ipc::SensorFactsDto {
            battery_percent: Some(85),
            body_location: Some("chest"),
        })
    );

    shell
        .set_source_priority("heartRate", &["sim-garmin-hrm".to_owned()])
        .expect("the heart-rate priority stores");
    assert_eq!(
        resolved_row(
            &shell.devices_state().expect("the devices state answers"),
            "heartRate"
        )
        .device_id
        .as_deref(),
        Some("sim-garmin-hrm")
    );

    // A scan while the strap is connected reports paired+ready; the trainer
    // then pairs beside it and a ride records the strap's heart rate.
    let scan = shell.scan_devices(50).expect("scan while connected");
    let strap = scan
        .devices
        .iter()
        .find(|device| device.id == "sim-garmin-hrm")
        .expect("the strap is listed");
    assert!(strap.paired && strap.ready);
    shell.pair_device("sim-trainer").expect("the trainer pairs");
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO reaches the trainer");
    let ride_id = running.ride_id.clone().expect("GO opens the ride");
    assert_eq!(shell.pump(6).expect("the readings record"), 6);
    shell.finish_ride().expect("the ride finalises").finalised;

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens for the read");
    let record = store
        .read_record(&RideId::new(ride_id.as_str()).unwrap())
        .expect("the ride record reads")
        .expect("the ride is stored");
    assert!(record.samples.iter().any(|sample| {
        sample.source == SourceId::new(DeviceId::new("sim-garmin-hrm"), Metric::HeartRate)
            && sample.heart_rate_bpm == Some(152)
    }));
    shell.shutdown();
}

/// HR-Tracker #236 (B3): a strap that does not report the Battery service or
/// Body Sensor Location answers a sensor block with both fields null.
#[test]
fn a_strap_without_standard_gatt_facts_reports_null_facts_in_the_devices_read() {
    let dir = DataDir::new("garmin-no-facts");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = sim_shell(
        &dir,
        &clock,
        SimTrainer::new()
            .with_garmin_strap("sim-garmin-hrm", "HRM 200", 148)
            .with_sensor_facts("sim-garmin-hrm", None, None),
    );

    let dto = shell
        .pair_device("sim-garmin-hrm")
        .expect("the strap pairs");
    let row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "sim-garmin-hrm")
        .expect("the strap row");
    assert_eq!(
        row.sensor,
        Some(sb_ipc::SensorFactsDto {
            battery_percent: None,
            body_location: None,
        })
    );
    shell.shutdown();
}

/// HR-Tracker #236 (B1): a strap that is taken off drops its link in the
/// simulator; the next ride tick and the next `devices_state` read both mark
/// it `lost` / not ready, resolve no heart rate, and pairing it again
/// reconnects.
#[test]
fn a_strap_link_loss_reads_lost_on_the_next_ride_tick_and_devices_read() {
    let dir = DataDir::new("garmin-loss");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let sim = Arc::new(Mutex::new(SimTrainer::new().with_garmin_strap(
        "sim-garmin-hrm",
        "HRM-Pro Plus:123456",
        152,
    )));
    let (port, _scans, _connects, _control_requests) = SharedSim::new(Arc::clone(&sim));
    let runtime = runtime_sim(&dir, &clock, Box::new(port));
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    wait_start_reconnect(&shell);

    shell.pair_device("sim-trainer").expect("the trainer pairs");
    shell
        .pair_device("sim-garmin-hrm")
        .expect("the strap pairs");
    shell
        .set_source_priority("heartRate", &["sim-garmin-hrm".to_owned()])
        .expect("the heart-rate priority stores");
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    shell.go(None).expect("GO starts the ride");
    assert_eq!(shell.pump(4).expect("the readings record"), 4);

    // The athlete takes the strap off mid-ride: the simulation drops the
    // strap's link while the trainer stays connected.
    sim.lock().unwrap().lose_sensor("sim-garmin-hrm");
    clock.advance_ms(1_000);
    let ticked = shell.tick().expect("the ride tick publishes");
    assert_eq!(ticked.state, "running", "the ride keeps running");
    let line = ticked
        .devices
        .iter()
        .find(|line| line.id == "sim-garmin-hrm")
        .expect("the strap line is still listed");
    assert_eq!(
        line.state, "reconnecting",
        "the loss arms the strap's own ladder (#325): lost, then reconnecting"
    );
    assert!(!line.ready);

    // The read path marks a lost link too, without waiting for a tick.
    shell
        .pair_device("sim-garmin-hrm")
        .expect("the strap reconnects from the pair surface");
    sim.lock().unwrap().lose_sensor("sim-garmin-hrm");
    let dto = shell.devices_state().expect("the devices state answers");
    let row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "sim-garmin-hrm")
        .expect("the strap row");
    assert_eq!(row.line.state, "lost");
    assert!(!row.line.ready);
    assert_eq!(
        resolved_row(&dto, "heartRate").device_id,
        None,
        "a lost strap resolves no heart rate"
    );

    let summary = shell.finish_ride().expect("the ride finalises");
    assert!(summary.finalised);
    shell.shutdown();
}

/// #467 / operator Nachtrag 1: after a successful reconnect the backoff is
/// reset — a second disturbance in a row starts its ladder at attempt 1 with
/// the 1 s delay again, not at the 15 s cap.
#[test]
fn a_second_disturbance_after_a_successful_reconnect_starts_at_one_second() {
    let dir = DataDir::new("reconnect-reset");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let sim = Arc::new(Mutex::new(SimTrainer::new()));
    let (port, _scans, _connects, _control_requests) = SharedSim::new(Arc::clone(&sim));
    let runtime = runtime_sim(&dir, &clock, Box::new(port));
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    wait_start_reconnect(&shell);

    shell
        .pair_device("sim-trainer")
        .expect("the simulator pairs");
    shell.start_free_ride().expect("the free ride starts");
    let erg = shell.set_control_mode("erg").expect("ERG is entered");
    assert_eq!(erg.written_target_w, Some(200));

    // First disturbance: drop, attempt 1 fails, attempt 2 succeeds.
    {
        let mut sim = sim.lock().unwrap();
        sim.script_fault(Fault::Drop);
        sim.script_fault(Fault::Connect);
    }
    clock.advance_ms(1_000);
    let dropped = shell.tick().expect("the drop tick publishes");
    assert_eq!(dropped.devices[0].state, "reconnecting");
    clock.advance_ms(1_000);
    let failed = shell.tick().expect("the first attempt fails");
    assert_eq!(failed.devices[0].state, "reconnecting");
    clock.advance_ms(2_000);
    let back = shell.tick().expect("the second attempt succeeds");
    assert_eq!(back.devices[0].state, "ready");
    let attempts = shell
        .reconnect_attempts()
        .expect("the reconnect attempts answer");
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0].delay_ms, 1_000);
    assert_eq!(attempts[1].delay_ms, 2_000);
    assert_eq!(attempts[1].outcome, ReconnectOutcome::Connected);

    // Second disturbance right after: a fresh ladder, attempt 1 due after 1 s.
    sim.lock().unwrap().script_fault(Fault::Drop);
    clock.advance_ms(1_000);
    let dropped = shell.tick().expect("the second drop tick publishes");
    assert_eq!(dropped.devices[0].state, "reconnecting");
    clock.advance_ms(1_000);
    let back = shell.tick().expect("the fresh ladder reconnects at once");
    assert_eq!(back.devices[0].state, "ready");
    let attempts = shell
        .reconnect_attempts()
        .expect("the reconnect attempts answer");
    assert_eq!(attempts.len(), 3);
    let second_ladder = attempts.last().unwrap();
    assert_eq!(second_ladder.attempt, 1, "the reset ladder starts at 1");
    assert_eq!(
        second_ladder.delay_ms, 1_000,
        "starts at 1 s, not the 15 s cap"
    );
    assert_eq!(second_ladder.outcome, ReconnectOutcome::Connected);
    shell.shutdown();
}

/// #467 / operator Nachtrag 2: a block boundary while the trainer is lost at
/// the 15 s backoff triggers the reconnect at once, and the new interval's
/// ERG target is written once the trainer is back.
#[test]
fn a_block_boundary_hurries_the_15s_backoff_and_applies_the_new_interval_target() {
    let dir = DataDir::new("boundary-reconnect");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let sim = Arc::new(Mutex::new(SimTrainer::new()));
    let (port, _scans, _connects, _control_requests) = SharedSim::new(Arc::clone(&sim));
    let runtime = runtime_sim(&dir, &clock, Box::new(port));
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    wait_start_reconnect(&shell);

    shell
        .pair_device("sim-trainer")
        .expect("the simulator pairs");
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    shell.go(None).expect("GO starts the ride");

    // Drop the trainer at 1 s; the ladder arms (attempt 1 due 1 s later).
    sim.lock().unwrap().script_fault(Fault::Drop);
    clock.advance_ms(1_000);
    let dropped = shell.tick().expect("the drop tick publishes");
    assert_eq!(dropped.devices[0].state, "reconnecting");

    // Six failed attempts walk the ladder through 1, 2, 4, 8, 15 s. The
    // sixth lands at 290 s (after a jump) and schedules the next attempt for
    // 305 s — the ladder is sitting at the 15 s cap.
    {
        let mut sim = sim.lock().unwrap();
        for _ in 0..6 {
            sim.script_fault(Fault::Connect);
        }
    }
    for at_ms in [2_000_u64, 4_000, 8_000, 16_000, 31_000, 290_000] {
        let elapsed = clock.monotonic_millis();
        clock.advance_ms(at_ms - elapsed);
        let ticked = shell.tick().expect("the attempt tick publishes");
        assert_eq!(ticked.devices[0].state, "reconnecting");
    }
    assert_eq!(
        shell
            .reconnect_attempts()
            .expect("the reconnect attempts answer")
            .len(),
        6
    );
    assert!(
        shell
            .reconnect_attempts()
            .expect("the reconnect attempts answer")
            .iter()
            .all(|attempt| attempt.outcome == ReconnectOutcome::Failed { permanent: false })
    );
    assert_eq!(
        shell
            .reconnect_attempts()
            .expect("the reconnect attempts answer")
            .last()
            .unwrap()
            .delay_ms,
        15_000
    );

    // The block boundary at 300 s fires while the next attempt is only due at
    // 305 s: the attempt runs in this tick (not 5 s later) and the reconnect
    // re-applies the new interval's target (125 % FTP = 250 W).
    clock.advance_ms(10_000);
    let back = shell.tick().expect("the boundary tick publishes");
    assert_eq!(back.devices[0].state, "ready");
    let attempts = shell
        .reconnect_attempts()
        .expect("the reconnect attempts answer");
    assert_eq!(attempts.len(), 7, "the boundary hurried the attempt");
    let last = attempts.last().unwrap();
    assert_eq!(last.at.as_millis(), 300_000);
    assert_eq!(last.outcome, ReconnectOutcome::Connected);
    assert!(last.control_reacquired);
    assert_eq!(
        last.target_reapplied,
        Some(Watt::new(250).unwrap()),
        "the new interval's target is applied after the reconnect"
    );
    let sim = sim.lock().unwrap();
    assert_eq!(sim.target(), Some(Watt::new(250).unwrap()));
    drop(sim);
    shell.shutdown();
}
