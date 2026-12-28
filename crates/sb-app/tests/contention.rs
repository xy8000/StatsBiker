//! #286 — Bluetooth contention classification in the session host:
//! an adapter-classified busy refusal is named at once, three consecutive
//! failures of a device that worked before read "not answering", and a
//! successful connect clears the note. The words are an honest suspicion,
//! never a claim; the UI maps them to the catalogue sentence.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use sb_app::{BleContention, SessionHost, SessionPorts, SessionSettings, WorkoutLibrary};
use sb_domain::{DeviceId, DeviceRole, DeviceState, GearLevel, Watt};
use sb_ports::{
    Ack, Capabilities, DiscoveredTrainer, PortError, RememberedDevice, SampleTick, ScanCancel,
    ScanHandle, TrainerPort,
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
