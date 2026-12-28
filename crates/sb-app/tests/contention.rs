//! #286 — Bluetooth contention classification in the session host:
//! an adapter-classified busy refusal is named at once, three consecutive
//! failures of a device that worked before read "not answering", and a
//! successful connect clears the note. The words are an honest suspicion,
//! never a claim; the UI maps them to the catalogue sentence.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use sb_app::{AppError, BleContention, SessionHost, SessionPorts, SessionSettings, WorkoutLibrary};
use sb_domain::{
    ConnectionLimit, DeviceFailure, DeviceId, DeviceRole, DeviceState, GearLevel, Millis, Watt,
};
use sb_ports::{
    Ack, Capabilities, ClockPort, DiscoveredTrainer, PortError, RememberedDevice, SampleTick,
    ScanCancel, ScanHandle, TrainerPort,
};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

#[derive(Clone)]
struct FaultyTrainer {
    inner: Arc<Mutex<FakeTrainer>>,
    next_error: Arc<Mutex<Option<PortError>>>,
}

impl FaultyTrainer {
    fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(FakeTrainer::new(Capabilities {
                control: true,
                power: true,
                ..Capabilities::default()
            }))),
            next_error: Arc::new(Mutex::new(None)),
        }
    }

    /// A faulty port over a prepared fake (a trainer plus the sensors a test
    /// needs beside it).
    fn over(inner: FakeTrainer) -> Self {
        Self {
            inner: Arc::new(Mutex::new(inner)),
            next_error: Arc::new(Mutex::new(None)),
        }
    }
}

impl TrainerPort for FaultyTrainer {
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

fn contention_of(host: &SessionHost, id: &DeviceId) -> Option<BleContention> {
    host.devices()
        .entries()
        .iter()
        .find(|entry| &entry.id == id)
        .and_then(|entry| entry.contention)
}

#[test]
fn a_busy_refusal_is_named_at_once_and_three_failures_read_not_answering() {
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    let mut trainer = FaultyTrainer::new();
    let errors = Arc::clone(&trainer.next_error);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_797_444_000_000);
    let remembered = RememberedDevice::new(
        DeviceId::new("fake-kickr"),
        "Fake Kickr",
        DeviceRole::Control,
    );
    let id = remembered.id.clone();

    // 1) An adapter-classified busy refusal names the condition immediately.
    *errors.lock().expect("error lock") = Some(PortError::Busy("adapter busy"));
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let error = host
            .reconnect_remembered(&mut ports, &remembered)
            .expect_err("the busy connect fails");
        assert!(
            error.is_retryable(),
            "a busy refusal is transient: {error:?}"
        );
    }
    assert_eq!(contention_of(&host, &id), Some(BleContention::Busy));
    assert_eq!(BleContention::Busy.word(), "busy");

    // 2) One or two plain failures do not claim contention yet.
    *errors.lock().expect("error lock") = Some(PortError::NotFound(id.to_string()));
    for expected in [BleContention::Busy, BleContention::Busy] {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let _ = host.reconnect_remembered(&mut ports, &remembered);
        assert_eq!(
            contention_of(&host, &id),
            Some(expected),
            "the earlier busy evidence is kept until a connect succeeds"
        );
    }

    // 3) The third consecutive failure of a device that worked before reads
    //    "not answering" — still a "may", never a proven claim.
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let _ = host.reconnect_remembered(&mut ports, &remembered);
    }
    assert_eq!(contention_of(&host, &id), Some(BleContention::NoAnswer));
    assert_eq!(BleContention::NoAnswer.word(), "noAnswer");

    // 4) A successful connect clears the note and the failure count.
    *errors.lock().expect("error lock") = None;
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let entry = host
            .reconnect_remembered(&mut ports, &remembered)
            .expect("the trainer connects again");
        assert_eq!(entry.state, DeviceState::Ready);
    }
    assert_eq!(contention_of(&host, &id), None);

    // 5) After the reset a single failure does not bring the note back.
    *errors.lock().expect("error lock") = Some(PortError::NotFound(id.to_string()));
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let _ = host.reconnect_remembered(&mut ports, &remembered);
    }
    assert_eq!(contention_of(&host, &id), None);
}

/// The device line's connection limit (DEV-14, F4): `None` unless the adapter
/// refused the device for being out of connection slots.
fn limit_of(host: &SessionHost, id: &DeviceId) -> Option<ConnectionLimit> {
    host.devices()
        .entries()
        .iter()
        .find(|entry| &entry.id == id)
        .and_then(|entry| entry.connection_limit)
}

/// The registry entry of `id` (its state, contention note and limit sentence).
fn entry_of(host: &SessionHost, id: &DeviceId) -> sb_app::DeviceEntry {
    host.devices()
        .entries()
        .iter()
        .find(|entry| &entry.id == id)
        .cloned()
        .unwrap_or_else(|| panic!("{} is registered", id.as_str()))
}

/// Adapter refusal of a connect because the controller cannot hold another
/// link: the HCI *Connection Limit Exceeded* (0x09) text as the diagnostic
/// detail, classified into the named `outOfSlots` reason.
fn out_of_slots() -> PortError {
    PortError::Device {
        reason: DeviceFailure::OutOfSlots,
        detail: Some(
            "ble: D-Bus error: org.bluez.Error.Failed: Connection limit exceeded".to_owned(),
        ),
    }
}

/// DEV-14 (F4): a connection-limit refusal is never written as a contention
/// note — not on the first refusal and not after four of them (no "not
/// answering", no "another program"): the device line carries the adapter's
/// limit with the links observed, the two live links stay `ready`, and the
/// at-rest reconnect ladder is not armed for a limit refusal (no reconnect-able
/// retry).
#[test]
fn a_limit_refusal_is_not_written_as_contention() {
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    let mut trainer = FaultyTrainer::over(
        FakeTrainer::new(Capabilities {
            control: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        })
        .with_sensor(
            "fake-hr",
            "Fake HR",
            Capabilities {
                heart_rate: true,
                ..Capabilities::default()
            },
        )
        .with_sensor(
            "fake-mps",
            "Fake MPS",
            Capabilities {
                power: true,
                ..Capabilities::default()
            },
        ),
    );
    let errors = Arc::clone(&trainer.next_error);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_797_444_000_000);
    let kickr = DeviceId::new("fake-kickr");
    let strap = DeviceId::new("fake-hr");
    let meter = DeviceId::new("fake-mps");

    // Two links are up: the trainer and the heart-rate strap.
    host.pair_device(&mut trainer, &mut log, &clock, &kickr)
        .expect("the trainer pairs");
    host.pair_device(&mut trainer, &mut log, &clock, &strap)
        .expect("the strap pairs");
    assert_eq!(
        host.devices()
            .entries()
            .iter()
            .filter(|entry| entry.state == DeviceState::Ready)
            .count(),
        2
    );

    // A remembered device is registered in the registry before its connect
    // (DEV-11), so its line can carry the sentence every time.
    let remembered = RememberedDevice::new(meter.clone(), "Fake MPS", DeviceRole::Power);
    host.begin_reconnect_remembered(&remembered, clock.epoch_millis() as i64);

    // The adapter is full: every connect of the third device is refused —
    // four attempts, and still no contention note and no "not answering".
    *errors.lock().expect("error lock") = Some(out_of_slots());
    for attempt in 1..=4 {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let error = host
            .reconnect_remembered(&mut ports, &remembered)
            .expect_err("the full adapter refuses the third device");
        let AppError::Port(error) = error else {
            panic!("a port refusal was expected, got {error:?}");
        };
        assert_eq!(
            error.failure_reason(),
            Some(DeviceFailure::OutOfSlots),
            "{error:?}"
        );
        assert_eq!(
            contention_of(&host, &meter),
            None,
            "attempt {attempt}: a limit refusal is no contention with another program"
        );
        let limit = limit_of(&host, &meter).expect("the device line carries the limit");
        assert_eq!(limit, ConnectionLimit::new(2, None), "attempt {attempt}");
        let sentence = limit.sentence();
        assert!(sentence.contains("2 devices are connected"), "{sentence}");
        assert!(
            sentence.contains("this Bluetooth adapter cannot hold another connection"),
            "{sentence}"
        );
        assert!(
            host.due_remembered_retries(Millis::from_millis(
                clock.monotonic_millis() as i64 + 60_000
            ))
            .is_empty(),
            "attempt {attempt}: no reconnect-able retry of a limit refusal"
        );
        assert!(!host.remembered_work_pending(), "attempt {attempt}");
        assert_eq!(
            entry_of(&host, &meter).state,
            DeviceState::Lost,
            "attempt {attempt}: a limit refusal leaves the device lost, not reconnecting"
        );
    }

    // The first two links are untouched and still ready.
    // DEV-11 (report F5): the at-rest reconciliation never re-arms a device the
    // adapter refused for its connection limit — a retry cannot clear it.
    {
        let at = clock.epoch_millis() as i64;
        let now = Millis::from_millis(clock.monotonic_millis() as i64);
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.reconcile_at_rest(&mut ports, now, at);
        assert_eq!(
            entry_of(&host, &meter).state,
            DeviceState::Lost,
            "a limit refusal stays lost at rest"
        );
        assert!(
            host.due_remembered_retries(Millis::from_millis(
                clock.monotonic_millis() as i64 + 60_000
            ))
            .is_empty(),
            "the at-rest reconciliation does not arm a limit refusal"
        );
        assert!(!host.remembered_work_pending());
    }
    for live in [&kickr, &strap] {
        let entry = entry_of(&host, live);
        assert_eq!(entry.state, DeviceState::Ready, "{}", live.as_str());
        assert_eq!(entry.connection_limit, None, "{}", live.as_str());
        assert_eq!(entry.contention, None, "{}", live.as_str());
    }

    // The pairing path of a known device records the same sentence and no
    // contention note either.
    let error = host
        .pair_device(&mut trainer, &mut log, &clock, &meter)
        .expect_err("the full adapter refuses the pair as well");
    let AppError::Port(error) = error else {
        panic!("a port refusal was expected, got {error:?}");
    };
    assert_eq!(
        error.failure_reason(),
        Some(DeviceFailure::OutOfSlots),
        "{error:?}"
    );
    assert_eq!(contention_of(&host, &meter), None);
    assert_eq!(limit_of(&host, &meter), Some(ConnectionLimit::new(2, None)));

    // A successful connect clears the sentence and the line is ready again.
    *errors.lock().expect("error lock") = None;
    let connected = host
        .pair_device(&mut trainer, &mut log, &clock, &meter)
        .expect("the adapter took the link again");
    assert_eq!(connected.state, DeviceState::Ready);
    assert_eq!(limit_of(&host, &meter), None);
}
