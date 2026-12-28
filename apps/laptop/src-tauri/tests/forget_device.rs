//! BE-49 — forgetting a paired device at the shell boundary (DEV-11, DEV-04,
//! DEV-05; plan §3 order 7): the forgotten device leaves `devices_state`, every
//! metric's priority list and the store, a reopen does not reconnect it, an
//! unknown id is a no-op on the store and a non-retryable `ErrorDto`, and a
//! connected device is disconnected first while a running ride keeps its id
//! and keeps recording.
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a); without the
//! feature this target compiles to zero tests.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sb_adapter_sim::{SimSensorKind, SimTrainer};
use sb_adapter_store::SqliteStore;
use sb_app::{HostCapabilities, LocalNetworkAccess, WorkoutLibrary};
use sb_domain::{DeviceId, DeviceState};
use sb_ports::{
    Capabilities, ClockPort, DiscoveredTrainer, PortError, RememberedDevicesPort, SampleTick,
    SettingsPort, TrainerPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeProbe, FakeTrainer, ManualClock};

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sb-forget-device-{tag}-{}", std::process::id()));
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

fn sim_shell(dir: &DataDir, clock: Arc<ManualClock>, trainer: SimTrainer) -> Shell {
    let runtime = runtime_with(dir, clock, Box::new(trainer));
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    shell.start_remembered_devices();
    assert!(
        shell.wait_io_idle(Duration::from_secs(5)),
        "the start reconnect completed"
    );
    shell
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

/// The `sb-testkit` trainer behind an `Arc` so the test can keep reading its
/// state while the shell owns the runtime.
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

fn priority_ids(dto: &sb_ipc::DevicesDto, metric: &str) -> Vec<String> {
    dto.priorities
        .iter()
        .find(|row| row.metric == metric)
        .expect("the metric priority row exists")
        .device_ids
        .clone()
}

/// BE-49: forgetting a paired device removes it from `devices_state`, from all
/// four priority lists and from the store; a reopen does not reconnect it and
/// the scan no longer reads it as paired.
#[test]
fn forgetting_a_paired_device_removes_it_everywhere_and_a_reopen_does_not_reconnect_it() {
    let dir = DataDir::new("forget-all");
    {
        let clock = Arc::new(ManualClock::new(EPOCH_MS));
        let trainer =
            SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 150 });
        let shell = sim_shell(&dir, clock, trainer);
        shell.pair_device("sim-trainer").expect("the trainer pairs");
        shell.pair_device("sim-hr").expect("the sensor pairs");
        // Every one of the four lists names the trainer, with the sensor first.
        for (metric, order) in [
            ("power", vec!["sim-hr", "sim-trainer"]),
            ("cadence", vec!["sim-hr", "sim-trainer"]),
            ("heartRate", vec!["sim-hr", "sim-trainer"]),
            ("speed", vec!["sim-hr", "sim-trainer"]),
        ] {
            shell
                .set_source_priority(
                    metric,
                    &order.into_iter().map(str::to_owned).collect::<Vec<_>>(),
                )
                .expect("the priority stores");
        }

        let dto = shell
            .forget_device("sim-trainer")
            .expect("the paired trainer is forgotten");
        // Gone from `devices_state`; the sensor stays listed.
        let ids: Vec<&str> = dto.devices.iter().map(|row| row.line.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["sim-hr"],
            "the trainer is gone from the devices read"
        );
        // Gone from all four priority lists; the other id keeps its place.
        for metric in ["power", "cadence", "heartRate", "speed"] {
            assert_eq!(
                priority_ids(&dto, metric),
                vec!["sim-hr".to_string()],
                "{metric} no longer names the forgotten trainer"
            );
        }
        // Gone from the store; the sensor stays.
        let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reads");
        let remembered = store
            .load_remembered_devices()
            .expect("remembered devices load");
        assert_eq!(remembered.len(), 1);
        assert_eq!(remembered[0].id.as_str(), "sim-hr");
        let stored = store.load_source_priority().expect("priority reads");
        for metric in sb_domain::Metric::ALL {
            assert!(
                !stored
                    .order(metric)
                    .iter()
                    .any(|id| id.as_str() == "sim-trainer"),
                "the stored {metric:?} list no longer names the trainer"
            );
        }
        shell.shutdown();
    }

    // Reopen over the same data dir: the forgotten trainer is not reconnected.
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let trainer = SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 150 });
    let reopened = sim_shell(&dir, clock, trainer);
    let home = reopened.home_state().expect("home reads");
    let ids: Vec<&str> = home.devices.iter().map(|line| line.id.as_str()).collect();
    assert_eq!(ids, vec!["sim-hr"], "only the remembered sensor came back");
    let scan = reopened.scan_devices(50).expect("the scan succeeds");
    let trainer_row = scan
        .devices
        .iter()
        .find(|device| device.id == "sim-trainer")
        .expect("the sim trainer is discovered");
    assert!(
        !trainer_row.paired,
        "the forgotten trainer is not paired any more"
    );
    let sensor_row = scan
        .devices
        .iter()
        .find(|device| device.id == "sim-hr")
        .expect("the sensor is discovered");
    assert!(
        sensor_row.paired,
        "the remembered sensor still reads as paired"
    );
    reopened.shutdown();
}

/// BE-49: forgetting an unknown id is a no-op on the store and answers a
/// non-retryable `ErrorDto`; nothing changes.
#[test]
fn forgetting_an_unknown_id_is_a_noop_on_the_store_and_a_non_retryable_error() {
    let dir = DataDir::new("unknown");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = sim_shell(&dir, clock, SimTrainer::new());
    let before = shell.pair_device("sim-trainer").expect("the trainer pairs");

    let error = shell
        .forget_device("no-such-device")
        .expect_err("an unknown id cannot be forgotten");
    assert!(!error.retryable, "an unknown id is not retryable");
    assert!(!error.message.is_empty());

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reads");
    let remembered = store
        .load_remembered_devices()
        .expect("remembered devices load");
    assert_eq!(remembered.len(), 1, "the store is a no-op");
    assert_eq!(remembered[0].id.as_str(), "sim-trainer");
    let home = shell.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 1, "the registry is untouched");
    assert_eq!(before.devices.len(), 1);
    shell.shutdown();
}

/// BE-49: a connected device is disconnected through the port first and a
/// running ride keeps its id and keeps recording samples.
#[test]
fn forgetting_a_connected_device_disconnects_first_and_the_running_ride_keeps_recording() {
    let dir = DataDir::new("mid-ride");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let fake = Arc::new(Mutex::new(FakeTrainer::new(controllable()).with_samples(4)));
    let runtime = runtime_with(
        &dir,
        Arc::clone(&clock),
        Box::new(SharedTrainer(Arc::clone(&fake))),
    );
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    shell
        .pair_device("fake-kickr")
        .expect("the fake trainer pairs");
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = running.ride_id.clone().expect("a ride id");
    assert_eq!(running.state, "running");
    assert_eq!(shell.pump(1).expect("the first sample records"), 1);

    let dto = shell
        .forget_device("fake-kickr")
        .expect("the connected trainer is forgotten");
    assert!(dto.devices.is_empty(), "the trainer left the devices read");
    assert_eq!(
        fake.lock().unwrap().state,
        Some(DeviceState::Closed),
        "the connected device was disconnected through the port first"
    );

    let after = shell.session_state();
    assert_eq!(after.state, "running", "the ride is not ended");
    assert_eq!(after.ride_id.as_deref(), Some(ride_id.as_str()));
    let samples_before = after.samples;
    assert_eq!(
        shell.pump(1).expect("the ride keeps recording"),
        1,
        "the ride records on with the same id"
    );
    let later = shell.session_state();
    assert_eq!(later.ride_id.as_deref(), Some(ride_id.as_str()));
    assert_eq!(later.samples, samples_before + 1);
    let _ = shell.finish_ride();
    shell.shutdown();
}

/// BE-49: a remembered device the shell could not reconnect is `lost`; it has
/// no link to drop, so forgetting it mid-ride leaves the sim trainer riding
/// and the ride recording on.
#[test]
fn forgetting_a_lost_remembered_device_mid_ride_leaves_the_ride_recording() {
    let dir = DataDir::new("lost-mid-ride");
    {
        let clock = Arc::new(ManualClock::new(EPOCH_MS));
        let trainer =
            SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 150 });
        let shell = sim_shell(&dir, clock, trainer);
        shell.pair_device("sim-trainer").expect("the trainer pairs");
        shell.pair_device("sim-hr").expect("the sensor pairs");
        shell
            .set_source_priority("heartRate", &["sim-hr".to_string()])
            .expect("the priority stores");
        shell.shutdown();
    }

    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = sim_shell(&dir, Arc::clone(&clock), SimTrainer::new());
    let home = shell.home_state().expect("home reads");
    let strap = home
        .devices
        .iter()
        .find(|line| line.id == "sim-hr")
        .expect("the missing remembered strap is listed");
    assert!(!strap.ready, "the missing strap is not connected");
    // The failed reconnect of the missing strap leaves the simulator link
    // down; pair the trainer again so the ride has its link back before GO.
    shell
        .pair_device("sim-trainer")
        .expect("the trainer is ready again");
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO starts the ride on the trainer");
    let ride_id = running.ride_id.clone().expect("a ride id");
    assert_eq!(shell.pump(1).expect("a trainer sample records"), 1);

    let dto = shell
        .forget_device("sim-hr")
        .expect("the lost remembered strap is forgotten");
    let ids: Vec<&str> = dto.devices.iter().map(|row| row.line.id.as_str()).collect();
    assert_eq!(ids, vec!["sim-trainer"], "only the trainer stays listed");
    assert!(
        priority_ids(&dto, "heartRate").is_empty(),
        "the forgotten strap left the heart-rate priority"
    );
    let after = shell.session_state();
    assert_eq!(after.state, "running");
    assert_eq!(after.ride_id.as_deref(), Some(ride_id.as_str()));
    let samples_before = after.samples;
    assert_eq!(shell.pump(1).expect("the trainer keeps recording"), 1);
    assert_eq!(shell.session_state().samples, samples_before + 1);
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reads");
    let remembered = store
        .load_remembered_devices()
        .expect("remembered devices load");
    assert_eq!(remembered.len(), 1);
    assert_eq!(remembered[0].id.as_str(), "sim-trainer");
    let _ = shell.finish_ride();
    shell.shutdown();
}
