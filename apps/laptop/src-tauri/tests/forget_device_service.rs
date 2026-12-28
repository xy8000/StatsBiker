//! BE-49 — forgetting a paired device at the shell boundary in the default
//! build (no trainer adapter feature): the same `Shell::forget_device` service
//! path the `sim` device tests drive is exercised here over the `sb-testkit`
//! trainer double, so the coverage job (default features) measures it too.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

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
        let dir = std::env::temp_dir().join(format!(
            "sb-forget-device-service-{tag}-{}",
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

fn world(tag: &str, trainer: Arc<Mutex<FakeTrainer>>) -> (DataDir, Shell, Arc<ManualClock>) {
    let dir = DataDir::new(tag);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(SharedTrainer(trainer)),
        probe: Box::new(FakeProbe::new(HostCapabilities {
            ble: true,
            ant: false,
            background_recording: false,
            notifications: true,
            local_network: LocalNetworkAccess::NotAsked,
        })),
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
        .expect("the metric priority row exists")
        .device_ids
        .clone()
}

#[test]
fn forget_device_removes_the_device_from_the_read_priorities_and_store() {
    let trainer = Arc::new(Mutex::new(FakeTrainer::new(controllable()).with_sensor(
        "fake-hr",
        "Fake HR",
        heart_rate_strap(),
    )));
    let (dir, shell, _clock) = world("all", Arc::clone(&trainer));
    shell.pair_device("fake-kickr").expect("the trainer pairs");
    shell.pair_device("fake-hr").expect("the sensor pairs");
    for metric in ["power", "cadence", "heartRate", "speed"] {
        shell
            .set_source_priority(metric, &["fake-hr".to_string(), "fake-kickr".to_string()])
            .expect("the priority stores");
    }

    let dto = shell
        .forget_device("fake-kickr")
        .expect("the paired trainer is forgotten");
    let ids: Vec<&str> = dto.devices.iter().map(|row| row.line.id.as_str()).collect();
    assert_eq!(ids, vec!["fake-hr"]);
    for metric in ["power", "cadence", "heartRate", "speed"] {
        assert_eq!(priority_ids(&dto, metric), vec!["fake-hr".to_string()]);
    }
    // DEV-11, DEV-04: only the trainer's link was dropped — the strap keeps
    // its link and the port stays ready for it.
    {
        let mut port = trainer.lock().unwrap();
        assert_eq!(
            port.state,
            Some(DeviceState::Ready),
            "the strap keeps the port ready after the trainer was forgotten"
        );
        assert_eq!(
            port.linked_devices(),
            vec![DeviceId::new("fake-hr")],
            "only the trainer's link was dropped"
        );
    }
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reads");
    let remembered = store
        .load_remembered_devices()
        .expect("remembered devices load");
    assert_eq!(remembered.len(), 1);
    assert_eq!(remembered[0].id.as_str(), "fake-hr");
    let stored = store.load_source_priority().expect("priority reads");
    for metric in sb_domain::Metric::ALL {
        assert!(
            !stored
                .order(metric)
                .iter()
                .any(|id| id.as_str() == "fake-kickr"),
            "the stored list no longer names the forgotten trainer"
        );
    }

    // An unknown id is a non-retryable error and leaves the store untouched.
    let error = shell
        .forget_device("ghost")
        .expect_err("an unknown id cannot be forgotten");
    assert!(!error.retryable);
    assert!(!error.message.is_empty());
    assert_eq!(
        store
            .load_remembered_devices()
            .expect("remembered devices load")
            .len(),
        1
    );
    shell.shutdown();
}

#[test]
fn forgetting_the_connected_trainer_mid_ride_keeps_the_ride_id_and_recording() {
    let trainer = Arc::new(Mutex::new(FakeTrainer::new(controllable()).with_samples(4)));
    let (dir, shell, _clock) = world("ride", Arc::clone(&trainer));
    shell.pair_device("fake-kickr").expect("the trainer pairs");
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = running.ride_id.clone().expect("a ride id");
    assert_eq!(shell.pump(1).expect("the first sample records"), 1);

    let dto = shell
        .forget_device("fake-kickr")
        .expect("the connected trainer is forgotten");
    assert!(dto.devices.is_empty());
    assert_eq!(trainer.lock().unwrap().state, Some(DeviceState::Closed));
    let after = shell.session_state();
    assert_eq!(after.state, "running");
    assert_eq!(after.ride_id.as_deref(), Some(ride_id.as_str()));
    let samples_before = after.samples;
    assert_eq!(shell.pump(1).expect("the ride keeps recording"), 1);
    let later = shell.session_state();
    assert_eq!(later.ride_id.as_deref(), Some(ride_id.as_str()));
    assert_eq!(later.samples, samples_before + 1);
    let _ = shell.finish_ride();
    shell.shutdown();

    // Nothing was remembered after the forget: the row is gone from the store.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reads");
    assert!(
        store
            .load_remembered_devices()
            .expect("remembered devices load")
            .is_empty()
    );
}
