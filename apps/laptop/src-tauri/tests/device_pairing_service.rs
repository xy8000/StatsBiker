//! BE-48 — device pairing at the shell boundary in the default build (no
//! trainer adapter feature): the same `Shell::scan_devices` / `Shell::pair_device`
//! service paths the `sim` device tests drive are exercised here over the
//! `sb-testkit` trainer double, so the coverage job (default features) measures
//! them too.

use std::path::PathBuf;
use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, Instant};

use sb_adapter_store::SqliteStore;
use sb_app::{HostCapabilities, LocalNetworkAccess, WorkoutLibrary};
use sb_domain::{DeviceId, DeviceState, GearLevel, Watt};
use sb_ports::{
    Ack, BodyLocation, Capabilities, ClockPort, DiscoveredTrainer, PortError, SampleTick,
    ScanCancel, ScanHandle, SensorFacts, TrainerPort,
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

    fn set_gear(&mut self, percent: GearLevel) -> Result<Ack, PortError> {
        self.inner.set_gear(percent)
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

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        self.inner.disconnect_device(device)
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.inner.linked_devices()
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

/// A `FakeTrainer` behind an `Arc` so the test can drop one sensor link after
/// the shell owns the runtime (HR-Tracker #236, B1).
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

/// HR-Tracker #236: the strap path at the shell boundary in the default build
/// — pairing answers the sensor facts, a scan reports `paired`/`ready`, and a
/// dropped strap link reads `lost` / not ready on the very next `home_state`,
/// `pre_ride_check` and `devices_state` read; pairing the id again reconnects.
#[test]
fn a_strap_link_loss_reaches_home_pre_ride_and_devices_reads_and_reconnects() {
    let facts = SensorFacts {
        battery_percent: Some(85),
        body_location: Some(BodyLocation::Chest),
    };
    let trainer = FakeTrainer::new(controllable())
        .with_sensor("fake-hr", "HRM-Pro Plus:123456", heart_rate_strap())
        .with_sensor_facts("fake-hr", facts);
    let shared = Arc::new(Mutex::new(trainer));
    let dir = DataDir::new("strap-link");
    let runtime = Runtime {
        clock: Arc::new(ManualClock::new(EPOCH_MS)) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(SharedTrainer(Arc::clone(&shared))),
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

    let scan = shell.scan_devices(50).expect("the first scan");
    assert!(
        scan.devices
            .iter()
            .any(|device| device.id == "fake-hr" && !device.paired && !device.ready),
        "the strap is discovered unpaired before pairing"
    );
    let dto = shell.pair_device("fake-hr").expect("the strap pairs");
    let row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "fake-hr")
        .expect("the strap row");
    assert_eq!(row.kind, "heartRate");
    assert_eq!(row.line.role, "heartRate");
    assert_eq!(row.line.state, "ready");
    assert!(!row.line.control, "no FTMS control for a strap");
    assert_eq!(
        row.sensor,
        Some(sb_ipc::SensorFactsDto {
            battery_percent: Some(85),
            body_location: Some("chest"),
        })
    );

    let scan = shell.scan_devices(50).expect("scan");
    let strap = scan
        .devices
        .iter()
        .find(|device| device.id == "fake-hr")
        .expect("the strap is listed");
    assert!(
        strap.paired && strap.ready,
        "connected strap is paired+ready"
    );

    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");

    // The strap is taken off: the port drops its link.
    shared.lock().unwrap().lose_link(&DeviceId::new("fake-hr"));

    // Every device read syncs the links first: the strap reads lost, not ready.
    let home = shell.home_state().expect("home reads");
    let line = home
        .devices
        .iter()
        .find(|line| line.id == "fake-hr")
        .expect("the strap line is still listed");
    assert_eq!(line.state, "lost");
    assert!(!line.ready);
    let pre_ride = shell.pre_ride_check().expect("pre-ride reads");
    let line = pre_ride
        .devices
        .iter()
        .find(|line| line.id == "fake-hr")
        .expect("the strap line is listed");
    assert_eq!(line.state, "lost");
    assert!(!line.ready);
    let dto = shell.devices_state().expect("the devices state answers");
    let row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "fake-hr")
        .expect("the strap row");
    assert_eq!(row.line.state, "lost");
    assert!(!row.line.ready);
    assert_eq!(
        row.sensor,
        Some(sb_ipc::SensorFactsDto {
            battery_percent: Some(85),
            body_location: Some("chest"),
        })
    );
    assert_eq!(
        dto.resolved
            .iter()
            .find(|row| row.metric == "heartRate")
            .expect("heart-rate row")
            .device_id,
        None,
        "a lost strap resolves no heart rate"
    );

    // Pairing the remembered id reconnects it; the scan reads paired+ready.
    let dto = shell.pair_device("fake-hr").expect("the strap reconnects");
    let row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "fake-hr")
        .expect("the strap row");
    assert_eq!(row.line.state, "ready");
    assert_eq!(row.line.name, "HRM-Pro Plus:123456");
    let scan = shell.scan_devices(50).expect("scan again");
    let strap = scan
        .devices
        .iter()
        .find(|device| device.id == "fake-hr")
        .expect("the strap is listed");
    assert!(strap.paired && strap.ready);
    shell.shutdown();
}

/// A trainer double with an out-of-band scan handle (ISSUE-247): its `wait`
/// holds the window open until it is cancelled — the way the BLE adapter's
/// `discover()` waits its window out in slices — and records how it ended.
struct OutOfBandScan {
    inner: FakeTrainer,
    started: Arc<Barrier>,
    outcomes: Arc<Mutex<Vec<&'static str>>>,
}

impl OutOfBandScan {
    fn new(inner: FakeTrainer) -> Self {
        Self {
            inner,
            started: Arc::new(Barrier::new(2)),
            outcomes: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

struct OutOfBandHandle {
    found: Vec<DiscoveredTrainer>,
    started: Arc<Barrier>,
    outcomes: Arc<Mutex<Vec<&'static str>>>,
}

impl ScanHandle for OutOfBandHandle {
    fn wait(
        &self,
        timeout: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.started.wait();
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
        Ok(self.found.clone())
    }
}

impl TrainerPort for OutOfBandScan {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.inner.scan(timeout)
    }

    fn scan_cancellable(
        &mut self,
        timeout: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.inner.scan_cancellable(timeout, cancel)
    }

    fn scan_handle(&self) -> Option<Arc<dyn ScanHandle>> {
        Some(Arc::new(OutOfBandHandle {
            found: self.inner.discoverable.clone(),
            started: Arc::clone(&self.started),
            outcomes: Arc::clone(&self.outcomes),
        }))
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

    fn set_gear(&mut self, percent: GearLevel) -> Result<Ack, PortError> {
        self.inner.set_gear(percent)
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

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        self.inner.disconnect_device(device)
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.inner.linked_devices()
    }
}

/// ISSUE-247 — a scan window waits outside the shell lock: `devices_state`,
/// `home_state`, `device_readings` and `session_state` answer at once while
/// the window is open, a second scan is refused, and `stop_scan` ends the
/// window promptly with the devices seen so far.
#[test]
fn every_command_answers_while_a_scan_window_is_open_and_stop_scan_ends_it() {
    let double = OutOfBandScan::new(FakeTrainer::new(controllable()).with_sensor(
        "fake-hr",
        "Fake HR",
        heart_rate_strap(),
    ));
    let started = Arc::clone(&double.started);
    let outcomes = Arc::clone(&double.outcomes);
    let (_dir, shell, _clock) = world("open-window", double);

    let scanning = {
        let shell = shell.clone();
        std::thread::spawn(move || shell.scan_devices(60_000))
    };
    // The scan window is open: the handle waits in its slices.
    started.wait();

    let asked = Instant::now();
    let devices = shell.devices_state().expect("the devices state answers");
    let home = shell.home_state().expect("home reads");
    let _readings = shell.device_readings().expect("the device readings answer");
    let _session = shell.session_state();
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "the reads answered in {:?} while the scan window was open",
        asked.elapsed()
    );
    assert!(devices.capabilities.ble);
    assert!(home.devices.len() <= 2);

    // Only one window at a time: a second scan answers a retryable error.
    let refused = shell
        .scan_devices(50)
        .expect_err("a second scan is refused while one is open");
    assert!(refused.retryable);

    let asked = Instant::now();
    shell.stop_scan();
    assert!(asked.elapsed() < Duration::from_millis(500));
    let scan = scanning
        .join()
        .expect("the scan thread finishes")
        .expect("a stopped scan answers its list");
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "the stopped scan ended after {:?}",
        asked.elapsed()
    );
    assert_eq!(scan.devices.len(), 2);
    assert_eq!(*outcomes.lock().expect("outcomes"), vec!["cancel"]);
    shell.shutdown();
}

/// Runs `run` while a scan window is open and asserts the command cancelled
/// the window and ended it promptly (ISSUE-247): the BLE worker is FIFO, so
/// the trainer-near commands release it before taking the shell lock.
fn assert_command_ends_the_open_scan(tag: &str, run: impl FnOnce(&Shell)) {
    let double = OutOfBandScan::new(FakeTrainer::new(controllable()));
    let started = Arc::clone(&double.started);
    let outcomes = Arc::clone(&double.outcomes);
    let (_dir, shell, _clock) = world(tag, double);
    shell.pair_device("fake-kickr").expect("the trainer pairs");
    let scanning = {
        let shell = shell.clone();
        std::thread::spawn(move || shell.scan_devices(60_000))
    };
    started.wait();
    let asked = Instant::now();
    run(&shell);
    let scan = scanning
        .join()
        .expect("the scan thread finishes")
        .expect("the cancelled scan answers its list");
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "{tag}: the command ended the scan window after {:?}",
        asked.elapsed()
    );
    assert_eq!(*outcomes.lock().expect("outcomes"), vec!["cancel"], "{tag}");
    assert_eq!(scan.devices.len(), 1, "{tag}");
    shell.shutdown();
}

#[test]
fn device_and_start_commands_end_an_open_scan_window_first() {
    assert_command_ends_the_open_scan("pair-cancel", |shell| {
        shell.pair_device("fake-kickr").expect("pairs");
    });
    assert_command_ends_the_open_scan("connect-cancel", |shell| {
        shell.connect_device("fake-kickr").expect("connects");
    });
    assert_command_ends_the_open_scan("forget-cancel", |shell| {
        shell.forget_device("fake-kickr").expect("forgets");
    });
    assert_command_ends_the_open_scan("go-cancel", |shell| {
        shell
            .choose_workout("starter-sweet-spot-3x20")
            .expect("a workout is chosen");
        shell.go(None).expect("starts");
    });
    assert_command_ends_the_open_scan("free-cancel", |shell| {
        shell.start_free_ride().expect("starts");
    });
}

/// A trainer double whose `connect` blocks on two barriers (ISSUE-272): the
/// pairing thread enters `connect` (`started`) and stays there until the test
/// releases it (`release`), so the shell lock is held for the whole connect
/// exactly as the BLE radio does while the link handshake waits.
struct BlockingConnect {
    inner: FakeTrainer,
    started: Arc<Barrier>,
    release: Arc<Barrier>,
}

impl BlockingConnect {
    fn new(inner: FakeTrainer) -> Self {
        Self {
            inner,
            started: Arc::new(Barrier::new(2)),
            release: Arc::new(Barrier::new(2)),
        }
    }
}

impl TrainerPort for BlockingConnect {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.inner.scan(timeout)
    }

    fn scan_cancellable(
        &mut self,
        timeout: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.inner.scan_cancellable(timeout, cancel)
    }

    fn scan_handle(&self) -> Option<Arc<dyn ScanHandle>> {
        self.inner.scan_handle()
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        self.started.wait();
        self.release.wait();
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

    fn set_gear(&mut self, percent: GearLevel) -> Result<Ack, PortError> {
        self.inner.set_gear(percent)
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

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        self.inner.disconnect_device(device)
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.inner.linked_devices()
    }
}

/// #280 A2/A4 — no single shell lock anymore: `pair_device` runs its
/// `connect` on its own thread (and the command surface on the blocking
/// pool), `session_state` reads the published snapshot lock-free, and
/// `devices_state` — which used to take the shell mutex — now posts to the
/// session lane and answers at once while the connect is blocked.
#[test]
fn pair_device_runs_while_session_state_and_devices_state_answer_during_a_blocked_connect() {
    let double = BlockingConnect::new(FakeTrainer::new(controllable()));
    let started = Arc::clone(&double.started);
    let release = Arc::clone(&double.release);
    let (_dir, shell, _clock) = world("pairing-async", double);

    let pairing = {
        let shell = shell.clone();
        std::thread::spawn(move || shell.pair_device("fake-kickr"))
    };
    // The connect is entered and blocked on the device lane.
    started.wait();

    let asked = Instant::now();
    let session = shell.session_state();
    let elapsed = asked.elapsed();
    assert!(
        elapsed < Duration::from_millis(200),
        "session_state answered in {elapsed:?} while the connect was blocked"
    );
    assert!(session.elapsed_ms >= 0);
    assert!(
        !pairing.is_finished(),
        "pair_device must still be waiting on the blocked connect"
    );

    // #280 A2: `devices_state` no longer waits on a shell mutex held by the
    // connect — the session lane is free and answers promptly.
    let reader = {
        let shell = shell.clone();
        std::thread::spawn(move || {
            let asked = Instant::now();
            let dto = shell.devices_state().expect("the devices state answers");
            (dto.devices.len(), asked.elapsed())
        })
    };
    let reader_deadline = Instant::now() + Duration::from_millis(200);
    while !reader.is_finished() && Instant::now() < reader_deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        reader.is_finished(),
        "devices_state answers while the connect is still blocked"
    );
    assert!(
        !pairing.is_finished(),
        "pair_device still waits while the connect is held"
    );
    let (rows_while_blocked, waited) = reader.join().expect("the reader thread finishes");
    assert_eq!(rows_while_blocked, 0, "nothing is paired yet");
    assert!(
        waited < Duration::from_millis(200),
        "devices_state answered in {waited:?} while the connect was held"
    );

    release.wait();
    let dto = pairing
        .join()
        .expect("the pairing thread finishes")
        .expect("the trainer pairs once the connect answers");
    assert_eq!(dto.devices.len(), 1);
    assert_eq!(dto.devices[0].line.id, "fake-kickr");
    assert_eq!(
        shell
            .devices_state()
            .expect("the devices state answers")
            .devices
            .len(),
        1
    );

    shell.shutdown();
}

/// #334: the control trainer's port state reaches both device reads at stand,
/// where no ride tick runs — a control link drop shown by the port alone
/// reads `lost` on `devices_state()` and `device_readings()` while the still
/// linked strap stays `ready`.
#[test]
fn control_port_drop_reaches_device_reads_without_a_ride_tick() {
    let trainer = FakeTrainer::new(controllable()).with_sensor(
        "fake-hr",
        "HRM-Pro Plus:123456",
        heart_rate_strap(),
    );
    let shared = Arc::new(Mutex::new(trainer));
    let (_dir, shell, _clock) = world("control-drop", SharedTrainer(Arc::clone(&shared)));

    shell.scan_devices(50).expect("scan");
    shell.pair_device("fake-kickr").expect("the trainer pairs");
    shell.pair_device("fake-hr").expect("the strap pairs");

    let before = shell.devices_state().expect("the devices state answers");
    let trainer_row = before
        .devices
        .iter()
        .find(|row| row.line.id == "fake-kickr")
        .expect("the trainer row");
    assert_eq!(trainer_row.line.state, "ready");
    let strap_row = before
        .devices
        .iter()
        .find(|row| row.line.id == "fake-hr")
        .expect("the strap row");
    assert_eq!(strap_row.line.state, "ready");

    // The control link drops at stand: only the port's state changes; the
    // strap link stays up and no ride tick runs.
    shared.lock().unwrap().state = Some(DeviceState::Lost);

    let after = shell.devices_state().expect("the devices state answers");
    let trainer_row = after
        .devices
        .iter()
        .find(|row| row.line.id == "fake-kickr")
        .expect("the trainer row");
    assert_eq!(trainer_row.line.state, "lost");
    assert!(!trainer_row.line.ready);
    let strap_row = after
        .devices
        .iter()
        .find(|row| row.line.id == "fake-hr")
        .expect("the strap row");
    assert_eq!(
        strap_row.line.state, "ready",
        "the still linked strap is untouched"
    );

    let readings = shell.device_readings().expect("the device readings answer");
    let trainer_reading = readings
        .devices
        .iter()
        .find(|row| row.device_id == "fake-kickr")
        .expect("the trainer readings row");
    assert_eq!(trainer_reading.state, "lost");
    let strap_reading = readings
        .devices
        .iter()
        .find(|row| row.device_id == "fake-hr")
        .expect("the strap readings row");
    assert_eq!(strap_reading.state, "ready");
    shell.shutdown();
}
