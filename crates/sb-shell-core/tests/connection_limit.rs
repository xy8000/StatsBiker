//! DEV-14 (device report F4): a connect the adapter refuses because it is out
//! of connection slots answers the named `outOfSlots` reason, and the Devices
//! DTO the screen reads carries the adapter's limit sentence with the links
//! observed — never "another program may be using this device".

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::{HostCapabilities, LocalNetworkAccess, WorkoutLibrary};
use sb_domain::{DeviceId, DeviceRole, DeviceState, GearLevel, Watt};
use sb_ports::{
    Ack, Capabilities, ClockPort, DiscoveredTrainer, PortError, RememberedDevice,
    RememberedDevicesPort, SampleTick, ScanCancel, ScanHandle, TrainerPort,
};
use sb_shell_core::service::Shell;
use sb_shell_core::wire::{DEFAULT_UPLOAD_BASE_URL, Runtime};
use sb_testkit::{FakeProbe, FakeTrainer, InMemorySecrets, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sb-connection-limit-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A trainer port whose next connects can be scripted to fail while the fake
/// underneath stays healthy (the third device the full adapter refuses).
#[derive(Clone)]
struct ScriptedConnect {
    inner: Arc<Mutex<FakeTrainer>>,
    next_error: Arc<Mutex<Option<PortError>>>,
}

impl ScriptedConnect {
    fn over(inner: FakeTrainer) -> Self {
        Self {
            inner: Arc::new(Mutex::new(inner)),
            next_error: Arc::new(Mutex::new(None)),
        }
    }
}

impl TrainerPort for ScriptedConnect {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.inner.lock().expect("trainer lock").scan(timeout)
    }

    fn scan_cancellable(
        &mut self,
        timeout: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.inner
            .lock()
            .expect("trainer lock")
            .scan_cancellable(timeout, cancel)
    }

    fn scan_handle(&self) -> Option<Arc<dyn ScanHandle>> {
        self.inner.lock().expect("trainer lock").scan_handle()
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        if let Some(error) = self.next_error.lock().expect("error lock").clone() {
            return Err(error);
        }
        self.inner.lock().expect("trainer lock").connect(id)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.inner.lock().expect("trainer lock").request_control()
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        self.inner.lock().expect("trainer lock").set_target(target)
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.inner.lock().expect("trainer lock").release()
    }

    fn set_gear(&mut self, percent: GearLevel) -> Result<Ack, PortError> {
        self.inner.lock().expect("trainer lock").set_gear(percent)
    }

    fn state(&self) -> DeviceState {
        self.inner.lock().expect("trainer lock").state()
    }

    fn poll_sample(&mut self, wait: Duration) -> Result<Option<SampleTick>, PortError> {
        self.inner.lock().expect("trainer lock").poll_sample(wait)
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.inner.lock().expect("trainer lock").disconnect()
    }

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        self.inner
            .lock()
            .expect("trainer lock")
            .disconnect_device(device)
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.inner.lock().expect("trainer lock").linked_devices()
    }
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

fn heart_rate() -> Capabilities {
    Capabilities {
        heart_rate: true,
        ..Capabilities::default()
    }
}

fn meter() -> Capabilities {
    Capabilities {
        power: true,
        ..Capabilities::default()
    }
}

/// The shell over a fresh store that already remembers the third device (a
/// power meter the operator paired earlier), so the device line exists before
/// the refused connect.
fn world(tag: &str, trainer: ScriptedConnect) -> (DataDir, Arc<Mutex<Option<PortError>>>, Shell) {
    let dir = DataDir::new(tag);
    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
        store
            .remember_device(&RememberedDevice::new(
                DeviceId::new("fake-mps"),
                "Fake MPS",
                DeviceRole::Power,
            ))
            .expect("the third device is remembered");
    }
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let errors = Arc::clone(&trainer.next_error);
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
        upload_base_url: DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, Duration::from_secs(600)).expect("the shell opens");
    (dir, errors, shell)
}

/// The adapter refusal of a connect because the controller cannot hold
/// another link: the HCI *Connection Limit Exceeded* (0x09) text as the
/// diagnostic detail, classified into the named `outOfSlots` reason.
fn out_of_slots() -> PortError {
    PortError::Device {
        reason: sb_domain::DeviceFailure::OutOfSlots,
        detail: Some(
            "ble: D-Bus error: org.bluez.Error.Failed: Connection limit exceeded".to_owned(),
        ),
    }
}

/// DEV-14 (F4): with two links up, a third connect the adapter refuses for
/// want of a connection slot answers the named `outOfSlots` reason, and the
/// Devices DTO carries the limit sentence on the refused device's line —
/// observed count and the adapter as the limit, never another program — while
/// the two live lines stay ready and carry no limit.
#[test]
fn the_devices_dto_carries_the_connection_limit_reason() {
    let trainer = ScriptedConnect::over(
        FakeTrainer::new(controllable())
            .with_sensor("fake-hr", "Fake HR", heart_rate())
            .with_sensor("fake-mps", "Fake MPS", meter()),
    );
    let (dir, errors, shell) = world("dto", trainer);

    // Two links are up: the trainer and the strap.
    shell.pair_device("fake-kickr").expect("the trainer pairs");
    shell.pair_device("fake-hr").expect("the strap pairs");

    // The adapter is full: the remembered third device is refused.
    *errors.lock().expect("error lock") = Some(out_of_slots());
    let error = match shell.connect_device("fake-mps") {
        Ok(_) => panic!("the full adapter must refuse the third connect"),
        Err(error) => error,
    };
    assert_eq!(error.reason.as_deref(), Some("outOfSlots"));
    assert_eq!(
        error.copy_key.as_deref(),
        Some("screens.pair.reason.outOfSlots")
    );
    assert!(!error.retryable, "a full adapter is not retried: {error:?}");
    assert!(!error.message.contains("another program"), "{error:?}");
    assert!(!error.message.contains("org.bluez"), "{error:?}");

    // The Devices DTO the screen reads carries the sentence on the refused
    // device's line: "2 devices are connected and this Bluetooth adapter
    // cannot hold another connection."
    let dto = shell.devices_state().expect("the devices state answers");
    let line_of = |id: &str| {
        dto.devices
            .iter()
            .find(|row| row.line.id == id)
            .map(|row| row.line.clone())
            .unwrap_or_else(|| panic!("{id} has a device line"))
    };
    let refused = line_of("fake-mps");
    assert_eq!(refused.state, "lost");
    let sentence = refused
        .connection_limit
        .as_deref()
        .expect("the refused line carries the limit sentence");
    assert_eq!(
        sentence,
        "2 devices are connected and this Bluetooth adapter cannot hold \
         another connection. Disconnect a device and try again."
    );
    assert!(
        !sentence.contains("another program"),
        "the limit is the adapter's, never another program: {sentence}"
    );
    assert_eq!(
        refused.contention, None,
        "a limit refusal is no contention note"
    );
    for live in ["fake-kickr", "fake-hr"] {
        let line = line_of(live);
        assert_eq!(line.state, "ready", "{live} stays ready");
        assert_eq!(line.connection_limit, None, "{live} carries no limit");
        assert!(line.ready, "{live} is ready for the ride");
    }

    shell.shutdown();
    drop(dir);
}
