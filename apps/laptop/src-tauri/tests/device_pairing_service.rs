//! BE-48 — device pairing at the shell boundary in the default build (no
//! trainer adapter feature): the same `Shell::scan_devices` / `Shell::pair_device`
//! service paths the `sim` device tests drive are exercised here over the
//! `sb-testkit` trainer double, so the coverage job (default features) measures
//! them too.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sb_adapter_store::SqliteStore;
use sb_app::{HostCapabilities, WorkoutLibrary};
use sb_domain::{DeviceId, DeviceState, ResistancePercent, Watt};
use sb_ports::{
    Ack, Capabilities, ClockPort, DiscoveredTrainer, PortError, SampleTick, ScanCancel, TrainerPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeProbe, FakeTrainer, ManualClock};

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-device-pairing-service-{tag}-{}",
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

fn world(
    tag: &str,
    trainer: impl TrainerPort + Send + 'static,
) -> (DataDir, Shell, Arc<ManualClock>) {
    let dir = DataDir::new(tag);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(FakeProbe::new(HostCapabilities {
            ble: true,
            ant: false,
        })),
        library: WorkoutLibrary::starter(),
    };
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

#[test]
fn scan_lists_the_double_and_pair_device_answers_the_devices_dto() {
    let trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake HR", heart_rate_strap());
    let (_dir, shell, _clock) = world("default", trainer);

    let scan = shell.scan_devices(50).expect("the scan succeeds");
    let ids: Vec<(&str, &str, bool)> = scan
        .devices
        .iter()
        .map(|device| (device.id.as_str(), device.kind, device.controllable))
        .collect();
    assert_eq!(
        ids,
        vec![
            ("fake-kickr", "trainer", true),
            ("fake-hr", "heartRate", false),
        ]
    );
    assert!(scan.devices.iter().all(|device| !device.paired));

    let dto = shell.pair_device("fake-kickr").expect("the trainer pairs");
    assert!(dto.capabilities.ble);
    assert!(!dto.capabilities.ant);
    assert_eq!(dto.capabilities.platform, std::env::consts::OS);
    assert_eq!(dto.devices.len(), 1);
    let row = &dto.devices[0];
    assert_eq!(row.line.id, "fake-kickr");
    assert_eq!(row.line.name, "Fake Kickr");
    assert_eq!(row.line.role, "control");
    assert_eq!(row.line.state, "ready");
    assert!(row.line.control && row.line.power && row.line.cadence);
    assert!(row.line.missing_characteristics.is_empty());
    assert_eq!(row.line.read_only_reason, None);
    assert!(row.line.ready);
    assert_eq!(row.kind, "trainer");
    assert_eq!(row.signal, "good");
    let metrics: Vec<&str> = dto.priorities.iter().map(|row| row.metric).collect();
    assert_eq!(metrics, vec!["power", "cadence", "heartRate", "speed"]);
    assert_eq!(
        dto.resolved
            .iter()
            .find(|row| row.metric == "power")
            .expect("power row")
            .device_id
            .as_deref(),
        Some("fake-kickr")
    );

    // A sensor pairs beside the trainer and leaves it ready.
    let dto = shell.pair_device("fake-hr").expect("the sensor pairs");
    assert_eq!(dto.devices.len(), 2);
    let trainer_row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "fake-kickr")
        .expect("trainer row");
    assert_eq!(trainer_row.line.state, "ready");
    let sensor_row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "fake-hr")
        .expect("sensor row");
    assert_eq!(sensor_row.line.role, "heartRate");
    assert_eq!(sensor_row.line.state, "ready");
    assert!(!sensor_row.line.control);
    assert_eq!(sensor_row.kind, "heartRate");
    shell.shutdown();
}

#[test]
fn a_read_only_double_pairs_without_control_and_is_remembered() {
    let (_dir, shell, _clock) = world("read-only", FakeTrainer::read_only());

    let scan = shell.scan_devices(50).expect("scan");
    assert_eq!(scan.devices.len(), 1);
    assert!(!scan.devices[0].controllable);

    let dto = shell
        .pair_device("fake-kickr")
        .expect("the read-only trainer pairs");
    let line = &dto.devices[0].line;
    assert_eq!(line.role, "control");
    assert_eq!(line.state, "ready");
    assert!(!line.control);
    assert_eq!(
        line.missing_characteristics,
        vec!["controlPoint".to_string()]
    );
    assert_eq!(
        line.read_only_reason.as_deref(),
        Some("FTMS Control Point missing")
    );
    assert!(line.ready);
    shell.shutdown();
}

#[test]
fn an_unknown_id_is_a_non_retryable_error_and_an_empty_scan_is_an_empty_list() {
    let (_dir, shell, _clock) = world(
        "unknown",
        FakeTrainer::new(controllable()).with_missing("ghost"),
    );
    let error = shell
        .pair_device("ghost")
        .expect_err("an unknown id cannot pair");
    assert!(!error.retryable);
    assert!(shell.home_state().expect("home reads").devices.is_empty());
    shell.shutdown();

    let mut empty = FakeTrainer::new(controllable());
    empty.discoverable.clear();
    let (_dir, shell, _clock) = world("empty", empty);
    let scan = shell
        .scan_devices(50)
        .expect("an empty scan is not an error");
    assert!(scan.devices.is_empty());
    shell.shutdown();
}

/// A trainer double whose scan waits in slices and honours the cancel handle
/// (the way the BLE adapter does, ISSUE-235). Every scan records how it ended.
struct CancellableDouble {
    inner: FakeTrainer,
    outcomes: Arc<Mutex<Vec<&'static str>>>,
}

impl CancellableDouble {
    fn new(inner: FakeTrainer) -> Self {
        Self {
            inner,
            outcomes: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl TrainerPort for CancellableDouble {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.inner.scan(timeout)
    }

    fn scan_cancellable(
        &mut self,
        timeout: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredTrainer>, PortError> {
        let deadline = Instant::now() + timeout;
        let outcome = loop {
            if cancel.is_cancelled() {
                break "cancel";
            }
            if Instant::now() >= deadline {
                break "timeout";
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        self.outcomes.lock().expect("outcomes").push(outcome);
        self.inner.scan(Duration::ZERO)
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        self.inner.connect(id)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.inner.request_control()
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        self.inner.set_target(target)
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.inner.release()
    }

    fn set_resistance(&mut self, percent: ResistancePercent) -> Result<Ack, PortError> {
        self.inner.set_resistance(percent)
    }

    fn state(&self) -> DeviceState {
        self.inner.state()
    }

    fn poll_sample(&mut self, wait: Duration) -> Result<Option<SampleTick>, PortError> {
        self.inner.poll_sample(wait)
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.inner.disconnect()
    }
}

/// ISSUE-235 — `stop_scan` reaches the waiting scan without the shell lock:
/// the scan answers early with the devices seen so far, and the next scan runs
/// its full window again (the cancel handle is reset per scan).
#[test]
fn stop_scan_ends_the_running_scan_early_and_the_next_scan_runs_again() {
    let double = CancellableDouble::new(FakeTrainer::new(controllable()));
    let outcomes = Arc::clone(&double.outcomes);
    let (_dir, shell, _clock) = world("stop-scan", double);

    let scanning = {
        let shell = shell.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let scan = shell.scan_devices(5_000).expect("a stopped scan answers");
            (scan, started.elapsed())
        })
    };
    std::thread::sleep(Duration::from_millis(150));
    let asked = Instant::now();
    shell.stop_scan();
    assert!(
        asked.elapsed() < Duration::from_millis(500),
        "stop_scan returns at once, not behind the scan's shell lock"
    );
    let (scan, waited) = scanning.join().expect("the scan thread finishes");
    assert!(
        waited < Duration::from_secs(2),
        "the stopped scan ended early, took {waited:?}"
    );
    assert_eq!(scan.devices.len(), 1);
    assert_eq!(scan.devices[0].id, "fake-kickr");

    // The handle was reset: the next scan waits its own window out.
    let again = shell.scan_devices(60).expect("the next scan runs");
    assert_eq!(again.devices.len(), 1);
    assert_eq!(
        *outcomes.lock().expect("outcomes"),
        vec!["cancel", "timeout"]
    );
    shell.shutdown();
}
