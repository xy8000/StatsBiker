//! The async half of the BLE adapter.
//!
//! One worker thread owns one `tokio` current-thread runtime. Every port
//! method sends a [`Call`] over a channel and blocks on its own reply channel,
//! returning a plain `Result<_, PortError>`. That is the whole async/sync
//! boundary of the product (ADR-0005), and it is 150 lines here instead of a
//! runtime in every crate.
//!
//! The worker talks to the adapter-private [`Radio`] seam only (BE-45,
//! D-BLE-2): `BtleplugRadio` in production, a `FakeRadio` over the fake
//! transport in tests. Everything the adapter itself decides — discovery
//! mapping, role and capability classification, control writes, notification
//! decoding, link state and `PortError` mapping — lives here, above the seam.
//!
//! The worker holds one link per connected peripheral, so a trainer and the
//! DEV-02 sensors (heart rate, cycling power, speed and cadence) stay
//! connected independently of one another: connecting a sensor never replaces
//! the trainer link, control commands go to the trainer link only, and
//! `poll_sample` multiplexes every link's notifications under
//! `SourceId(device, metric)`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use sb_domain::{DeviceId, DeviceState, Metric, Millis, SourceId, Watt};
use sb_ports::{
    Ack, Capabilities, DeviceKind, DiscoveredTrainer, PortError, RememberedConnect,
    RememberedIdentity, SampleTick, ScanCancel, ScanHandle, TrainerPort,
};
use tokio::time::{Instant, timeout};

use crate::ftms;
use crate::radio::{BtleplugRadio, Radio, RadioEvent, RadioPeripheral};
use crate::sensor::{self, CscTracker};

/// What a connected peripheral is, decided from its characteristics at
/// connect.
enum LinkKind {
    Trainer {
        /// `None` when FTMS advertises without Control Point (DEV-01): the
        /// trainer is read-only, records, and accepts no control write.
        control: Option<String>,
        data: String,
    },
    HeartRate {
        measurement: String,
    },
    CyclingPower {
        measurement: String,
    },
    Csc {
        measurement: String,
    },
}

impl LinkKind {
    /// Bind the characteristics a role needs; `role` already decided that
    /// they exist (DEV-01, DEV-02).
    fn for_role(
        role: crate::PeripheralRole,
        mut find: impl FnMut(&str) -> Option<String>,
    ) -> Result<Self, PortError> {
        Ok(match role {
            crate::PeripheralRole::Trainer => Self::Trainer {
                control: find(ftms::CONTROL_POINT),
                data: find(ftms::INDOOR_BIKE_DATA)
                    .ok_or(PortError::Unsupported("no FTMS indoor bike data"))?,
            },
            crate::PeripheralRole::HeartRate => Self::HeartRate {
                measurement: find(sensor::HEART_RATE_MEASUREMENT)
                    .ok_or(PortError::Unsupported("no heart rate measurement"))?,
            },
            crate::PeripheralRole::CyclingPower => Self::CyclingPower {
                measurement: find(sensor::CYCLING_POWER_MEASUREMENT)
                    .ok_or(PortError::Unsupported("no cycling power measurement"))?,
            },
            crate::PeripheralRole::SpeedCadence => Self::Csc {
                measurement: find(sensor::CSC_MEASUREMENT)
                    .ok_or(PortError::Unsupported("no csc measurement"))?,
            },
        })
    }

    /// The characteristic whose notifications carry the reading.
    fn measurement_characteristic(&self) -> &str {
        match self {
            LinkKind::Trainer { data, .. } => data,
            LinkKind::HeartRate { measurement }
            | LinkKind::CyclingPower { measurement }
            | LinkKind::Csc { measurement } => measurement,
        }
    }

    /// The FTMS Control Point, which only a controllable trainer has.
    fn control_characteristic(&self) -> Option<&str> {
        match self {
            LinkKind::Trainer { control, .. } => control.as_deref(),
            _ => None,
        }
    }
}

/// A connected peripheral and the characteristics the product uses.
struct Link {
    id: DeviceId,
    kind: LinkKind,
    /// The CSC delta state; unused by every other link kind.
    csc: CscTracker,
    /// The trainer's Supported Resistance Level Range (`0x2AD6`), when the
    /// device exposed it at connect; `None` falls back to the spec range
    /// `0..=255` for the UINT8 Target Resistance Level payload.
    resistance_range: Option<crate::ResistanceRange>,
}

/// Everything the worker thread owns between calls. A trainer and any number
/// of sensors can be linked at once (DEV-02).
struct Worker {
    radio: Box<dyn Radio>,
    links: Vec<Link>,
    /// The newest unread reading per source (ISSUE-250).
    ///
    /// A reading is a level value (watts, bpm, rpm), not an event: a newer
    /// notification of the same [`SourceId`] replaces one not polled yet, so
    /// the queue holds at most one tick per source and never grows while a
    /// device notifies faster than the consumer polls. A CSC frame's second
    /// reading carries a different metric, hence a different `SourceId`, and
    /// keeps its own entry. The order is the order in which the sources first
    /// arrived, so the source that has waited longest is answered first and
    /// no source starves when several notify at different rates.
    latest: Vec<SampleTick>,
    /// The ids that connected as a read-only sensor at least once: connecting
    /// one of them never drives the port's one control link, even when no
    /// trainer link is held at that moment (DEV-04, #325).
    sensor_ids: Vec<DeviceId>,
}

impl Worker {
    fn new(radio: Box<dyn Radio>) -> Self {
        Self {
            radio,
            links: Vec::new(),
            latest: Vec::new(),
            sensor_ids: Vec::new(),
        }
    }

    /// Queue one decoded reading: the newest reading of a source wins
    /// (ISSUE-250).
    fn offer(&mut self, tick: SampleTick) {
        match self
            .latest
            .iter_mut()
            .find(|queued| queued.source == tick.source)
        {
            Some(queued) => *queued = tick,
            None => self.latest.push(tick),
        }
    }

    /// The next queued reading: the source that has waited longest.
    fn take(&mut self) -> Option<SampleTick> {
        if self.latest.is_empty() {
            None
        } else {
            Some(self.latest.remove(0))
        }
    }

    /// Apply one radio event. A notification of a linked device is decoded
    /// and offered; the **control** (trainer) link going away releases its
    /// link, moves the port to `Lost` and is the error of this poll (DEV-07).
    /// A sensor's link going away releases that link only: the port state
    /// stays as it is and no control-loss error is raised — the sensor
    /// disappears from `linked_devices()` and the app's own stale rule and
    /// sensor reconnect ladder take it from there (NTC-01). Anything else (an
    /// indication the product does not read, a notification of a replaced
    /// link) is ignored.
    async fn ingest(
        &mut self,
        event: RadioEvent,
        state: &Arc<Mutex<DeviceState>>,
    ) -> Option<PortError> {
        match event {
            RadioEvent::Disconnected { device } => {
                let id = DeviceId::new(device.clone());
                let removed = self
                    .links
                    .iter()
                    .position(|link| link.id == id)
                    .map(|index| self.links.remove(index));
                let _ = self.radio.disconnect(&device).await;
                let was_control = removed
                    .as_ref()
                    .is_some_and(|link| matches!(link.kind, LinkKind::Trainer { .. }));
                if was_control {
                    set_state(state, DeviceState::Lost);
                    return Some(PortError::Disconnected(format!(
                        "{device} notification stream ended"
                    )));
                }
                None
            }
            RadioEvent::Notification {
                device,
                characteristic,
                value,
            } => {
                let id = DeviceId::new(device);
                let Some(index) = self.links.iter().position(|link| link.id == id) else {
                    return None; // a link that was replaced or disconnected
                };
                let mut ticks = Vec::new();
                decode_link_notification(
                    &mut self.links[index],
                    &characteristic,
                    &value,
                    &mut ticks,
                );
                for tick in ticks {
                    self.offer(tick);
                }
                None
            }
        }
    }

    /// The trainer link is the one control link of DEV-04: a second trainer
    /// connected beside it (two trainers at once) is a measurement source only
    /// and never receives a setpoint, because `RequestControl`, `SetTarget`
    /// and `Release` all address this first `Trainer` link.
    fn trainer_link(&self) -> Option<&Link> {
        self.links
            .iter()
            .find(|link| matches!(link.kind, LinkKind::Trainer { .. }))
    }
}

enum Command {
    Scan(Duration, ScanCancel),
    Connect(DeviceId),
    /// A remembered device (DEV-11, report F1, F5): the worker looks for it
    /// advertising — by its stored address or, when the address changed, by
    /// its remembered name and kind — before it hands it to `radio.connect`.
    RememberedConnect(RememberedIdentity),
    RequestControl,
    SetTarget(Watt),
    SetGear(sb_domain::GearLevel),
    Release,
    Poll(Duration),
    Disconnect,
    DisconnectDevice(DeviceId),
    Linked,
    Shutdown,
}

enum Reply {
    Trainers(Vec<DiscoveredTrainer>),
    Caps(Capabilities),
    /// A remembered connect: the platform id the device answered under (its
    /// stored id, or its new address, report F5) and its capabilities.
    Remembered(DeviceId, Capabilities),
    Ack,
    Unit,
    Sample(Option<SampleTick>),
    Devices(Vec<DeviceId>),
    Err(PortError),
}

struct Call {
    command: Command,
    reply: Sender<Reply>,
}

/// The long default: long enough for a scan plus a connect; a wedged radio
/// must not wedge the UI thread. Control writes have their own deadlines below
/// (review #280, C5).
const CALL_TIMEOUT: Duration = Duration::from_secs(30);
/// SetTarget, SetResistance and Release: the upper bound for a dead link, not
/// the expected latency — a timeout is a transient error into the ERG ladder.
const CONTROL_WRITE_TIMEOUT: Duration = Duration::from_millis(1_000);
/// RequestControl (the control-point handshake) has its own, slightly longer
/// deadline.
const REQUEST_CONTROL_TIMEOUT: Duration = Duration::from_millis(2_000);

/// The per-command-call deadline (review #280, C5): control writes answer a
/// dead link within 1 s, RequestControl within 2 s; scan, connect and poll
/// keep the long deadline.
fn deadline_for(command: &Command) -> Duration {
    match command {
        Command::SetTarget(_) | Command::SetGear(_) | Command::Release => CONTROL_WRITE_TIMEOUT,
        Command::RequestControl => REQUEST_CONTROL_TIMEOUT,
        Command::Scan(_, _)
        | Command::Connect(_)
        | Command::RememberedConnect(_)
        | Command::Poll(_)
        | Command::Disconnect
        | Command::DisconnectDevice(_)
        | Command::Linked
        | Command::Shutdown => CALL_TIMEOUT,
    }
}

/// How long `Drop for BleTrainer` waits for the worker to acknowledge the
/// shutdown before it detaches the thread (#281, #282): closing the window
/// must never hang on an in-flight BLE call bounded only by `CALL_TIMEOUT`.
const SHUTDOWN_GRACE: Duration = Duration::from_millis(500);

/// The `TrainerPort` implementation for direct BLE on all five targets (§13.1).
pub struct BleTrainer {
    tx: Option<Sender<Call>>,
    state: Arc<Mutex<DeviceState>>,
    worker: Option<JoinHandle<()>>,
    /// Set by `Drop`; the worker checks it in the remembered-device lookup
    /// loop so an in-flight connect ends early instead of scanning out its 3 s.
    shutdown: Arc<AtomicBool>,
}

impl BleTrainer {
    pub fn new() -> Self {
        Self::from_radio(Box::new(BtleplugRadio::new()))
    }

    /// The radio seam constructor (BE-45): the port-contract suite runs the
    /// adapter's own logic over a `FakeRadio`. Test-visible only; the shell
    /// calls [`BleTrainer::new`] and never names a radio implementation.
    #[cfg(feature = "fake-radio")]
    pub fn with_radio(radio: Box<dyn Radio>) -> Self {
        Self::from_radio(radio)
    }

    fn from_radio(radio: Box<dyn Radio>) -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(DeviceState::Idle));
        let shutdown = Arc::new(AtomicBool::new(false));
        let worker = {
            let state = Arc::clone(&state);
            let shutdown = Arc::clone(&shutdown);
            thread::Builder::new()
                .name("sb-ble".into())
                .spawn(move || worker_loop(rx, state, radio, shutdown))
                .expect("spawn the BLE worker")
        };
        Self {
            tx: Some(tx),
            state,
            worker: Some(worker),
            shutdown,
        }
    }

    fn call(&self, command: Command) -> Reply {
        let Some(tx) = &self.tx else {
            return Reply::Err(PortError::Unavailable("BLE worker is shut down"));
        };
        send(tx, command)
    }

    /// One scan call through the worker; the cancel handle ends the wait early
    /// (ISSUE-235).
    fn scan_with(
        &mut self,
        wait: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredTrainer>, PortError> {
        scan_reply(self.call(Command::Scan(wait, cancel)))
    }
}

/// Queue one call on the BLE worker and wait for its reply, bounded by the
/// command's own deadline (review #280, C5).
fn send(tx: &Sender<Call>, command: Command) -> Reply {
    let deadline = deadline_for(&command);
    let (reply_tx, reply_rx) = mpsc::channel();
    if tx
        .send(Call {
            command,
            reply: reply_tx,
        })
        .is_err()
    {
        return Reply::Err(PortError::Unavailable("BLE worker is gone"));
    }
    match reply_rx.recv_timeout(deadline) {
        Ok(reply) => reply,
        Err(_) => Reply::Err(PortError::Timeout(deadline.as_millis() as u64)),
    }
}

/// The scan reply of the worker: the devices seen, or the adapter's error.
fn scan_reply(reply: Reply) -> Result<Vec<DiscoveredTrainer>, PortError> {
    match reply {
        Reply::Trainers(found) => Ok(found),
        Reply::Err(e) => Err(e),
        _ => Err(unexpected()),
    }
}

/// The out-of-band scan handle of [`BleTrainer`] (ISSUE-247): it clones the
/// worker's sender, so the shell can wait the window out with no lock held.
struct BleScanHandle {
    tx: Sender<Call>,
}

impl ScanHandle for BleScanHandle {
    fn wait(
        &self,
        timeout: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredTrainer>, PortError> {
        scan_reply(send(&self.tx, Command::Scan(timeout, cancel)))
    }
}

impl Default for BleTrainer {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for BleTrainer {
    fn drop(&mut self) {
        // #281/#282: signal shutdown, wait a short bounded grace for the
        // worker's acknowledgement, then detach the thread. A blocked radio
        // call (up to CALL_TIMEOUT) must not keep the process alive.
        self.shutdown.store(true, Ordering::SeqCst);
        let mut acknowledged = false;
        if let Some(tx) = self.tx.take() {
            let (reply_tx, reply_rx) = mpsc::channel();
            if tx
                .send(Call {
                    command: Command::Shutdown,
                    reply: reply_tx,
                })
                .is_ok()
            {
                acknowledged = reply_rx.recv_timeout(SHUTDOWN_GRACE).is_ok();
            }
            drop(tx);
        }
        if let Some(worker) = self.worker.take() {
            if acknowledged || worker.is_finished() {
                let _ = worker.join();
            } else {
                eprintln!(
                    "StatsBiker: sb-ble did not stop within {SHUTDOWN_GRACE:?}; detaching it"
                );
                drop(worker);
            }
        }
    }
}

fn worker_loop(
    rx: Receiver<Call>,
    state: Arc<Mutex<DeviceState>>,
    radio: Box<dyn Radio>,
    shutdown: Arc<AtomicBool>,
) {
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(_) => return,
    };
    let mut worker = Worker::new(radio);

    while let Ok(Call { command, reply }) = rx.recv() {
        let shutting_down = matches!(command, Command::Shutdown);
        if shutdown.load(Ordering::SeqCst) && !shutting_down {
            // The trainer is being dropped: answer every queued call at once
            // instead of starting new device work (#281).
            let _ = reply.send(Reply::Err(PortError::Unavailable("shutting down")));
            continue;
        }
        let outcome = rt.block_on(handle(command, &mut worker, &state, &shutdown));
        let _ = reply.send(outcome);
        if shutting_down {
            break;
        }
    }
}

async fn handle(
    command: Command,
    worker: &mut Worker,
    state: &Arc<Mutex<DeviceState>>,
    shutdown: &AtomicBool,
) -> Reply {
    match command {
        Command::Scan(wait, cancel) => handle_scan(worker, state, wait, cancel).await,
        Command::Connect(id) => handle_connect(worker, state, &id, None, shutdown).await,
        Command::RememberedConnect(remembered) => {
            handle_connect(
                worker,
                state,
                &remembered.id.clone(),
                Some(&remembered),
                shutdown,
            )
            .await
        }
        Command::RequestControl => handle_request_control(worker, state).await,
        Command::SetTarget(watts) => handle_set_target(worker, state, watts).await,
        Command::Release => handle_release(worker).await,
        Command::SetGear(gear) => handle_set_gear(worker, state, gear).await,
        Command::Poll(wait) => handle_poll(worker, wait, state).await,
        Command::Linked => handle_linked(worker),
        Command::Disconnect | Command::Shutdown => handle_disconnect_all(worker, state).await,
        Command::DisconnectDevice(device) => handle_disconnect_device(worker, state, device).await,
    }
}

async fn handle_scan(
    worker: &mut Worker,
    state: &Arc<Mutex<DeviceState>>,
    wait: Duration,
    cancel: ScanCancel,
) -> Reply {
    match discover(worker.radio.as_ref(), wait, &cancel).await {
        Ok(found) => {
            set_state(state, DeviceState::Idle);
            Reply::Trainers(found)
        }
        Err(e) => {
            set_state(state, DeviceState::Lost);
            Reply::Err(e)
        }
    }
}

async fn handle_request_control(worker: &mut Worker, state: &Arc<Mutex<DeviceState>>) -> Reply {
    let Some(link) = worker.trainer_link() else {
        return Reply::Err(no_trainer());
    };
    // DEV-01: a trainer without Control Point is read-only; `write`
    // refuses with the labelled reason before any wire write.
    match write(link, worker.radio.as_ref(), ftms::OP_REQUEST_CONTROL, &[]).await {
        Ok(()) => Reply::Unit,
        Err(e) => {
            set_state(state, DeviceState::Degraded);
            Reply::Err(e)
        }
    }
}

async fn handle_set_target(
    worker: &mut Worker,
    state: &Arc<Mutex<DeviceState>>,
    watts: Watt,
) -> Reply {
    let Some(link) = worker.trainer_link() else {
        return Reply::Err(no_trainer());
    };
    let payload = crate::encode_target_power(watts.value());
    match write_payload(link, worker.radio.as_ref(), &payload).await {
        Ok(()) => Reply::Ack,
        Err(e) => {
            set_state(state, DeviceState::Degraded);
            Reply::Err(e)
        }
    }
}

async fn handle_release(worker: &mut Worker) -> Reply {
    let Some(link) = worker.trainer_link() else {
        // No trainer link (never paired, sensor-only or a lost link):
        // there is nothing holding a setpoint to release, so the call
        // succeeds without a wire write — the ERG → SIM switch works
        // with the trainer away (WKT-18, DEV-08).
        return Reply::Unit;
    };
    match write(link, worker.radio.as_ref(), ftms::OP_STOP, &[0x01]).await {
        Ok(()) => Reply::Unit,
        Err(e) => Reply::Err(e),
    }
}

async fn handle_set_gear(
    worker: &mut Worker,
    state: &Arc<Mutex<DeviceState>>,
    gear: sb_domain::GearLevel,
) -> Reply {
    let Some(link) = worker.trainer_link() else {
        return Reply::Err(no_trainer());
    };
    let payload = crate::encode_target_resistance_level(gear, link.resistance_range);
    match write_payload(link, worker.radio.as_ref(), &payload).await {
        Ok(()) => Reply::Ack,
        Err(e) => {
            set_state(state, DeviceState::Degraded);
            Reply::Err(e)
        }
    }
}

async fn handle_poll(
    worker: &mut Worker,
    wait: Duration,
    state: &Arc<Mutex<DeviceState>>,
) -> Reply {
    match poll(worker, wait, state).await {
        Ok(sample) => Reply::Sample(sample),
        Err(e) => Reply::Err(e),
    }
}

fn handle_linked(worker: &Worker) -> Reply {
    Reply::Devices(
        worker
            .links
            .iter()
            .map(|link| link.id.clone())
            .collect::<Vec<_>>(),
    )
}

async fn handle_disconnect_all(worker: &mut Worker, state: &Arc<Mutex<DeviceState>>) -> Reply {
    for link in worker.links.drain(..) {
        let _ = worker.radio.disconnect(link.id.as_str()).await;
    }
    worker.latest.clear();
    set_state(state, DeviceState::Closed);
    Reply::Unit
}

async fn handle_disconnect_device(
    worker: &mut Worker,
    state: &Arc<Mutex<DeviceState>>,
    device: DeviceId,
) -> Reply {
    // DEV-11, DEV-04: a per-device disconnect drops that one link and
    // leaves the others streaming. A queued reading of the gone device
    // is discarded with its link; the port moves to `Closed` only when
    // the last link is gone, because a ready sensor keeps the port
    // ready (DEV-02).
    if let Some(index) = worker.links.iter().position(|link| link.id == device) {
        let link = worker.links.remove(index);
        let _ = worker.radio.disconnect(link.id.as_str()).await;
    }
    worker.latest.retain(|tick| tick.source.device != device);
    if worker.links.is_empty() {
        worker.latest.clear();
        set_state(state, DeviceState::Closed);
    }
    Reply::Unit
}

fn no_trainer() -> PortError {
    PortError::Disconnected("no trainer connected".into())
}

/// One connect of `id` on the worker (DEV-11, DEV-04, report F1): manual and
/// remembered connects share this one owner. A failed connect of one device
/// never clears the other links and never resets the radio; the radio is
/// rebuilt only when the transport really died (the cached adapter itself
/// answers errors too), and then the other links are re-armed from the
/// worker's own registry of links.
async fn handle_connect(
    worker: &mut Worker,
    state: &Arc<Mutex<DeviceState>>,
    id: &DeviceId,
    remembered: Option<&RememberedIdentity>,
    shutdown: &AtomicBool,
) -> Reply {
    // Only the trainer's connect drives the port's global state: a sensor
    // connected beside a live trainer link — and a failed sensor connect —
    // leaves the port state exactly as it is (NTC-01, #325: a strap drop must
    // never read as a lost trainer).
    let control_link = connects_control(worker, id);
    if control_link {
        set_state(state, DeviceState::Connecting);
    }
    // A reconnect of the same device replaces its link: close the old one
    // BEFORE the fresh connect. Closing it afterwards would tear down the
    // just-connected link and its notification pump (#467).
    if let Some(index) = worker.links.iter().position(|link| &link.id == id) {
        let old = worker.links.remove(index);
        let _ = worker.radio.disconnect(old.id.as_str()).await;
    }
    let mut outcome = connect(worker.radio.as_ref(), id, shutdown, remembered).await;
    if let Err(error) = &outcome
        && is_radio_transport_error(error)
        && transport_is_dead(worker.radio.as_ref()).await
    {
        // The transport really died (e.g. `bluetoothd` restarted or the
        // adapter was power-cycled): the cached adapter and peripheral proxies
        // answer errors themselves. Rebuild the radio stack once, re-arm the
        // other linked devices from the worker's registry, and retry.
        let _ = worker.radio.reset().await;
        rearm_other_links(worker, id, shutdown).await;
        outcome = connect(worker.radio.as_ref(), id, shutdown, remembered).await;
    }
    match outcome {
        Ok((new_link, caps)) => {
            // A sensor connects beside the trainer (DEV-02); only a second
            // connect of the same device replaces its link.
            let answered_id = new_link.id.clone();
            if let Some(index) = worker.links.iter().position(|link| link.id == new_link.id) {
                let old = worker.links.remove(index);
                let _ = worker.radio.disconnect(old.id.as_str()).await;
            }
            if !matches!(new_link.kind, LinkKind::Trainer { .. })
                && !worker.sensor_ids.contains(&new_link.id)
            {
                worker.sensor_ids.push(new_link.id.clone());
            }
            worker.links.push(new_link);
            if control_link {
                set_state(state, DeviceState::Ready);
            }
            if remembered.is_some() {
                // DEV-11, report F5: the remembered connect names the id the
                // device actually answered under, so the caller updates its
                // stored identity.
                Reply::Remembered(answered_id, caps)
            } else {
                Reply::Caps(caps)
            }
        }
        Err(e) => {
            if control_link {
                set_state(state, DeviceState::Lost);
            }
            Reply::Err(e)
        }
    }
}

/// Whether the radio transport itself is gone: the cached adapter answers an
/// error to a plain peripheral listing (a `bluetoothd` restart / adapter
/// power cycle) instead of listing the devices it knows. A connect that fails
/// for one device while the adapter still answers is not a transport death
/// (device report F1).
async fn transport_is_dead(radio: &dyn Radio) -> bool {
    radio.peripherals().await.is_err()
}

/// Re-arm every link the worker held except `skip` after a radio reset: a
/// reset drops all connections, so the other devices are connected and
/// subscribed again from the worker's own registry instead of waiting for
/// their own reconnect ladders.
async fn rearm_other_links(worker: &mut Worker, skip: &DeviceId, shutdown: &AtomicBool) {
    let old = std::mem::take(&mut worker.links);
    let mut rearmed = Vec::new();
    for link in old {
        if &link.id == skip {
            continue;
        }
        if let Ok((fresh, _capabilities)) =
            connect(worker.radio.as_ref(), &link.id, shutdown, None).await
        {
            rearmed.push(fresh);
        }
    }
    worker.links = rearmed;
}

/// A transport-level failure that invalidates every cached BlueZ proxy:
/// `bt_error` maps a bluez/d-bus error to `Disconnected("ble: …")`, the call
/// wrapper maps a wedged radio to `Timeout`; both are rebuilt by
/// `Radio::reset` before the next connect attempt.
fn is_radio_transport_error(error: &PortError) -> bool {
    matches!(error, PortError::Disconnected(_) | PortError::Timeout(_))
}

/// Whether connecting `id` drives the port's one control link (DEV-04): a
/// device that connected as a sensor at least once never does, and while a
/// trainer link is held only that trainer is the control device. With no
/// trainer link and no known sensor, the connect is the control candidate.
fn connects_control(worker: &Worker, id: &DeviceId) -> bool {
    if worker.sensor_ids.contains(id) {
        return false;
    }
    match worker.trainer_link() {
        Some(link) => &link.id == id,
        None => true,
    }
}

/// The labelled DEV-01 refusal of a control write on a read-only trainer.
fn read_only_error() -> PortError {
    PortError::Unsupported(sb_ports::MissingCharacteristic::ControlPoint.reason())
}

/// How long the scan wait sleeps between two cancel checks (ISSUE-235):
/// `Stop scan` answers within one slice instead of waiting out the window.
const SCAN_CANCEL_SLICE: Duration = Duration::from_millis(100);

/// One scan window: start the adapter scan, wait `wait` (in [`SCAN_CANCEL_SLICE`]
/// slices, ending early when `cancel` fires), then list only the peripherals
/// that actually advertised during the window (ISSUE-235) and always stop the
/// adapter scan again.
async fn discover(
    radio: &dyn Radio,
    wait: Duration,
    cancel: &ScanCancel,
) -> Result<Vec<DiscoveredTrainer>, PortError> {
    if radio.adapters().await? == 0 {
        return Err(PortError::Unavailable("no Bluetooth adapter"));
    }
    radio.start_scan().await?;
    let deadline = Instant::now() + wait;
    while !cancel.is_cancelled() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        tokio::time::sleep(remaining.min(SCAN_CANCEL_SLICE)).await;
    }
    // Only what advertised in this window is offered; the adapter's cache
    // (`peripherals()`) still keeps off devices and is what connect looks in
    // (DEV-11). A cancelled scan answers what it saw so far, not an error.
    let listed = radio.advertising_peripherals().await;
    // Always end the adapter scan — a normal end, a cancel and the error path
    // alike (ISSUE-235: the adapter used to keep scanning after every scan).
    let _ = radio.stop_scan().await;
    let mut found = Vec::new();
    for peripheral in listed? {
        // Only a trainer, a heart rate strap, a power meter or a speed and
        // cadence sensor is a device this product knows; any other service is
        // refused and left out of the list (DEV-01, DEV-02).
        let Some(role) = crate::role_from_services(&peripheral.services) else {
            continue;
        };
        let speaks_ftms = role == crate::PeripheralRole::Trainer;
        // Only a trainer can be controlled. A real scan advertises services
        // only and Control Point is settled at connect (DEV-01); when the
        // radio already reports the characteristic set (the fake scripts it),
        // an FTMS peripheral without Control Point is read-only already here.
        let controllable = speaks_ftms
            && (peripheral.characteristics.is_empty()
                || peripheral
                    .characteristics
                    .iter()
                    .any(|characteristic| characteristic == ftms::CONTROL_POINT));
        found.push(DiscoveredTrainer {
            id: DeviceId::new(peripheral.id.clone()),
            name: peripheral.name.unwrap_or(peripheral.id),
            kind: role.kind(),
            // Sensors are read-only peripherals whatever they advertise
            // (DEV-02).
            controllable,
            rssi: crate::clamp_rssi(peripheral.rssi),
        });
    }
    Ok(found)
}

async fn find_peripheral(radio: &dyn Radio, id: &DeviceId) -> Result<bool, PortError> {
    Ok(radio
        .peripherals()
        .await?
        .iter()
        .any(|peripheral| peripheral.id == id.as_str()))
}

/// How long `connect` looks for a remembered device that was not discovered
/// in this process yet (DEV-11, BE-17): one short scan before `NotFound`.
const REMEMBERED_CONNECT_LOOKUP: Duration = Duration::from_secs(3);

async fn connect(
    radio: &dyn Radio,
    id: &DeviceId,
    shutdown: &AtomicBool,
    remembered: Option<&RememberedIdentity>,
) -> Result<(Link, Capabilities), PortError> {
    if radio.adapters().await? == 0 {
        return Err(PortError::Unavailable("no Bluetooth adapter"));
    }
    let resolved;
    let target: &DeviceId = if let Some(identity) = remembered {
        // A remembered device (DEV-11, report F1, F5) is only connected when
        // it advertises right now: the adapter's cache keeps switched-off
        // devices, and handing one of those to `radio.connect` would sit in
        // the radio's call timeout while the device lane waits behind it. A
        // device that advertises under a changed platform address is found by
        // its remembered name and kind.
        match wait_advertising(radio, identity, shutdown).await? {
            Some(found) => {
                resolved = found;
                &resolved
            }
            None => return Err(PortError::NotFound(identity.id.to_string())),
        }
    } else {
        let mut present = find_peripheral(radio, id).await?;
        if !present {
            // A remembered device reconnects at app start before any scan flow
            // ran (DEV-11). The adapter's discovery cache is empty until a scan
            // ran in this process, so one short scan makes the remembered id
            // visible — the app still sees a connect, not a scan state.
            radio.start_scan().await?;
            let deadline = Instant::now() + REMEMBERED_CONNECT_LOOKUP;
            while !present && Instant::now() < deadline {
                if shutdown.load(Ordering::SeqCst) {
                    let _ = radio.stop_scan().await;
                    return Err(PortError::Unavailable("shutting down"));
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
                present = find_peripheral(radio, id).await?;
            }
            let _ = radio.stop_scan().await;
        }
        if !present {
            return Err(PortError::NotFound(id.to_string()));
        }
        id
    };
    radio.connect(target.as_str()).await?;
    // A peripheral that turns out not to be one of the DEV-01/DEV-02 roles
    // is released again rather than left connected and unusable.
    match link_for(radio, target).await {
        Ok(link) => Ok(link),
        Err(error) => {
            let _ = radio.disconnect(target.as_str()).await;
            Err(error)
        }
    }
}

/// One short scan window for a remembered device (DEV-11): only a peripheral
/// that actually advertises during the window is answered as present, never
/// one that is merely left in the adapter's cache. The answer is the platform
/// id it advertises under — the stored one, or the new address it answers
/// with now (DEV-13, report F5).
async fn wait_advertising(
    radio: &dyn Radio,
    identity: &RememberedIdentity,
    shutdown: &AtomicBool,
) -> Result<Option<DeviceId>, PortError> {
    radio.start_scan().await?;
    let deadline = Instant::now() + REMEMBERED_CONNECT_LOOKUP;
    let mut found = advertising(radio, identity).await?;
    while found.is_none() && Instant::now() < deadline {
        if shutdown.load(Ordering::SeqCst) {
            let _ = radio.stop_scan().await;
            return Err(PortError::Unavailable("shutting down"));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        found = advertising(radio, identity).await?;
    }
    let _ = radio.stop_scan().await;
    Ok(found)
}

/// The id `identity` advertises under in the current scan window (DEV-11,
/// DEV-13, report F5): the stored platform address when it is advertising,
/// otherwise a peripheral advertising the remembered name **and** the
/// remembered kind — a BLE transport address can change between sessions,
/// the name and the kind stay. A name that is only the stored platform address
/// (no GAP name was advertised) is no identity and matches no other address,
/// and a peripheral of another kind is never matched.
async fn advertising(
    radio: &dyn Radio,
    identity: &RememberedIdentity,
) -> Result<Option<DeviceId>, PortError> {
    let listed = radio.advertising_peripherals().await?;
    if listed
        .iter()
        .any(|peripheral| peripheral.id == identity.id.as_str())
    {
        return Ok(Some(identity.id.clone()));
    }
    let name = identity.name.as_str();
    if name.is_empty() || name == identity.id.as_str() {
        return Ok(None);
    }
    let by_name = listed.iter().find(|peripheral| {
        peripheral.name.as_deref() == Some(name)
            && remembered_kind_matches(peripheral, identity.kind)
    });
    Ok(by_name.map(|peripheral| DeviceId::new(peripheral.id.clone())))
}

/// Whether an advertised peripheral is of the remembered kind: its services
/// name that kind, or the advertisement names no known service at all and so
/// cannot contradict it.
fn remembered_kind_matches(peripheral: &RadioPeripheral, kind: DeviceKind) -> bool {
    match crate::role_from_services(&peripheral.services) {
        Some(role) => role.kind() == kind,
        None => true,
    }
}

/// Discover the services of a connected peripheral, decide its role and bind
/// the characteristics the product reads and writes.
async fn link_for(radio: &dyn Radio, id: &DeviceId) -> Result<(Link, Capabilities), PortError> {
    let uuids: Vec<String> = radio.discover_characteristics(id.as_str()).await?;
    // DEV-01 / DEV-02: what this peripheral is decides whether it may be
    // written to at all; a sensor is read-only whatever it advertises.
    let role = crate::role_from_characteristics(&uuids)?;
    let kind = LinkKind::for_role(role, |uuid| {
        uuids
            .iter()
            .find(|characteristic| characteristic.as_str() == uuid)
            .cloned()
    })?;
    // DEV-01, BE-14: read the Feature characteristic before subscribing and
    // before any control write so the capabilities (and the read-only label)
    // are known when the ride starts. A trainer without Control Point is
    // labelled read-only here, never refused.
    let mut resistance_range = None;
    let capabilities = match role {
        crate::PeripheralRole::Trainer => {
            let feature = read_ftms_feature(radio, id, &uuids).await;
            resistance_range = read_resistance_range(radio, id, &uuids).await;
            crate::capabilities_from_characteristics(&uuids, feature)
        }
        _ => {
            // HR-Tracker #236: standard-GATT sensor facts (Battery Level,
            // Body Sensor Location) are read optionally at connect. A failed
            // or timed-out read leaves the fact unreported and never aborts
            // the connect.
            let mut capabilities = role.capabilities();
            capabilities.sensor = read_sensor_facts(radio, id, &uuids).await;
            capabilities
        }
    };

    with_rediscover(radio, id, || {
        radio.subscribe(id.as_str(), kind.measurement_characteristic())
    })
    .await?;
    if let Some(control) = kind.control_characteristic() {
        with_rediscover(radio, id, || radio.subscribe(id.as_str(), control)).await?;
    }

    Ok((
        Link {
            id: id.clone(),
            kind,
            csc: CscTracker::new(),
            resistance_range,
        },
        capabilities,
    ))
}

/// Read and decode the FTMS Feature characteristic (`0x2ACC`) of a connected
/// trainer (DEV-01, BE-14). Missing, unreadable, timed-out and truncated all
/// yield `None`, which the capability mapping reports as a missing Feature
/// rather than assuming capabilities (PLT-12).
async fn read_ftms_feature(
    radio: &dyn Radio,
    id: &DeviceId,
    characteristics: &[String],
) -> Option<ftms::Features> {
    characteristics
        .iter()
        .find(|characteristic| characteristic.as_str() == ftms::FEATURE)?;
    match timeout(
        Duration::from_secs(2),
        with_rediscover(radio, id, || radio.read(id.as_str(), ftms::FEATURE)),
    )
    .await
    {
        Ok(Ok(bytes)) => ftms::parse_feature(&bytes),
        _ => None,
    }
}

/// Read the optional Supported Resistance Level Range (`0x2AD6`) of a
/// trainer: only when the characteristic was discovered, with the same 2 s
/// timeout as the Feature read. Missing, unreadable or malformed yields
/// `None`, which the encoder maps to the spec range `0..=255`.
async fn read_resistance_range(
    radio: &dyn Radio,
    id: &DeviceId,
    characteristics: &[String],
) -> Option<crate::ResistanceRange> {
    characteristics
        .iter()
        .find(|characteristic| characteristic.as_str() == ftms::SUPPORTED_RESISTANCE_RANGE)?;
    match timeout(
        Duration::from_secs(2),
        with_rediscover(radio, id, || {
            radio.read(id.as_str(), ftms::SUPPORTED_RESISTANCE_RANGE)
        }),
    )
    .await
    {
        Ok(Ok(bytes)) => crate::parse_resistance_range(&bytes),
        _ => None,
    }
}

/// Read the optional standard-GATT sensor facts of a connected sensor
/// (HR-Tracker #236): Battery Level (`0x2A19`) and Body Sensor Location
/// (`0x2A38`). Each is read only when the characteristic was discovered, with
/// the same 2 s timeout as the FTMS Feature read; a missing characteristic,
/// a failed or timed-out read and an out-of-range payload all yield `None`
/// and never abort the connect.
async fn read_sensor_facts(
    radio: &dyn Radio,
    id: &DeviceId,
    characteristics: &[String],
) -> sb_ports::SensorFacts {
    let battery_percent = read_sensor_value(radio, id, characteristics, sensor::BATTERY_LEVEL)
        .await
        .and_then(|bytes| sensor::parse_battery_level(&bytes));
    let body_location = read_sensor_value(radio, id, characteristics, sensor::BODY_SENSOR_LOCATION)
        .await
        .and_then(|bytes| sensor::parse_body_sensor_location(&bytes));
    sb_ports::SensorFacts {
        battery_percent,
        body_location,
    }
}

async fn read_sensor_value(
    radio: &dyn Radio,
    id: &DeviceId,
    characteristics: &[String],
    characteristic: &str,
) -> Option<Vec<u8>> {
    characteristics
        .iter()
        .find(|found| found.as_str() == characteristic)?;
    match timeout(
        Duration::from_secs(2),
        with_rediscover(radio, id, || radio.read(id.as_str(), characteristic)),
    )
    .await
    {
        Ok(Ok(bytes)) => Some(bytes),
        _ => None,
    }
}

/// Wait at most `wait` for the next reading from any linked device. `Ok(None)`
/// means nothing arrived on the wire, which the use case turns into a gap
/// decision (DEV-06) — never an error.
///
/// Every event the radio has already queued is taken first, and a newer
/// reading of a source replaces an older unread one ([`Worker::offer`]): the
/// poll answers the newest reading per source and leaves no backlog behind,
/// however fast the device notifies (ISSUE-250).
async fn poll(
    worker: &mut Worker,
    wait: Duration,
    state: &Arc<Mutex<DeviceState>>,
) -> Result<Option<SampleTick>, PortError> {
    if let Some(error) = drain_queued(worker, state).await {
        return Err(error);
    }
    if let Some(tick) = worker.take() {
        return Ok(Some(tick));
    }
    if worker.links.is_empty() {
        return Err(PortError::Disconnected("not connected".into()));
    }
    let deadline = Instant::now() + wait;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let event = match timeout(remaining, worker.radio.next_event()).await {
            Ok(Ok(event)) => event,
            Ok(Err(error)) => {
                set_state(state, DeviceState::Lost);
                return Err(error);
            }
            // The wait expired with nothing on the wire: that is a fact, not
            // an error (DEV-06 decides what a gap means).
            Err(_) => return Ok(None),
        };
        if let Some(error) = worker.ingest(event, state).await {
            return Err(error);
        }
        // Whatever else arrived in the same instant: the newest reading per
        // source wins before the poll answers.
        if let Some(error) = drain_queued(worker, state).await {
            return Err(error);
        }
        if let Some(tick) = worker.take() {
            return Ok(Some(tick));
        }
    }
}

/// Take every event the radio has queued since the last poll and feed it to
/// the worker. `Some(error)` is a link that dropped inside the batch (DEV-07);
/// the batch ends there, as it does for a link loss awaited on its own.
async fn drain_queued(worker: &mut Worker, state: &Arc<Mutex<DeviceState>>) -> Option<PortError> {
    let events = match worker.radio.queued_events().await {
        Ok(events) => events,
        Err(error) => return Some(error),
    };
    for event in events {
        if let Some(error) = worker.ingest(event, state).await {
            return Some(error);
        }
    }
    None
}

/// Decode one notification of `link` into the ticks it carries. The source is
/// the device the notification came from and the metric the payload is a
/// reading of (DEV-02, BE-13).
fn decode_link_notification(
    link: &mut Link,
    characteristic: &str,
    value: &[u8],
    out: &mut Vec<SampleTick>,
) {
    match &link.kind {
        LinkKind::Trainer { data, .. } => {
            if characteristic != data {
                return;
            }
            let Some((cadence, power)) = crate::parse_indoor_bike_data(value) else {
                return;
            };
            out.push(SampleTick {
                source: SourceId::new(link.id.clone(), Metric::Power),
                // FTMS has no clock (§7.2); the use case stamps ride-relative time.
                at: Millis::ZERO,
                power: power.map(Watt::saturating),
                cadence_rpm: cadence,
                heart_rate_bpm: None,
                speed_kmh: None,
            });
        }
        LinkKind::HeartRate { measurement } => {
            if characteristic != measurement {
                return;
            }
            let Some(bpm) = sensor::parse_heart_rate_measurement(value) else {
                return;
            };
            out.push(SampleTick {
                source: SourceId::new(link.id.clone(), Metric::HeartRate),
                at: Millis::ZERO,
                power: None,
                cadence_rpm: None,
                heart_rate_bpm: Some(bpm),
                speed_kmh: None,
            });
        }
        LinkKind::CyclingPower { measurement } => {
            if characteristic != measurement {
                return;
            }
            let Some(watts) = sensor::parse_cycling_power_measurement(value) else {
                return;
            };
            out.push(SampleTick {
                source: SourceId::new(link.id.clone(), Metric::Power),
                at: Millis::ZERO,
                power: Some(Watt::saturating(watts)),
                cadence_rpm: None,
                heart_rate_bpm: None,
                speed_kmh: None,
            });
        }
        LinkKind::Csc { measurement } => {
            if characteristic != measurement {
                return;
            }
            let Some(parsed) = sensor::parse_csc_measurement(value) else {
                return;
            };
            let reading = link.csc.update(&parsed);
            if let Some(rpm) = reading.cadence_rpm {
                out.push(SampleTick {
                    source: SourceId::new(link.id.clone(), Metric::Cadence),
                    at: Millis::ZERO,
                    power: None,
                    cadence_rpm: Some(rpm),
                    heart_rate_bpm: None,
                    speed_kmh: None,
                });
            }
            if let Some(kmh) = reading.speed_kmh {
                out.push(SampleTick {
                    source: SourceId::new(link.id.clone(), Metric::Speed),
                    at: Millis::ZERO,
                    power: None,
                    cadence_rpm: None,
                    heart_rate_bpm: None,
                    speed_kmh: Some(kmh),
                });
            }
        }
    }
}

async fn write(link: &Link, radio: &dyn Radio, op: u8, params: &[u8]) -> Result<(), PortError> {
    let mut payload = Vec::with_capacity(1 + params.len());
    payload.push(op);
    payload.extend_from_slice(params);
    write_payload(link, radio, &payload).await
}

/// Write one control-point payload to the link's trainer (DEV-01: a trainer
/// without Control Point refuses with its labelled reason, never a wire
/// write).
async fn write_payload(link: &Link, radio: &dyn Radio, payload: &[u8]) -> Result<(), PortError> {
    let control = link
        .kind
        .control_characteristic()
        .ok_or_else(|| match link.kind {
            LinkKind::Trainer { .. } => read_only_error(),
            _ => no_trainer(),
        })?;
    with_rediscover(radio, &link.id, || {
        radio.write(link.id.as_str(), control, payload)
    })
    .await
}

/// Run a radio access that resolves a characteristic of an already linked
/// device. A radio whose characteristic cache is stale answers
/// `Unsupported("characteristic not found")` (ISSUE-256: `btleplug` keeps the
/// discovered services on the `Peripheral` object, so a swapped object has an
/// empty cache); `link_for` already discovered the characteristic on this
/// link, so rediscover the device once and retry the access once. A second
/// miss is the real answer and is returned unchanged — a genuinely absent
/// characteristic still fails.
async fn with_rediscover<T, F, Fut>(
    radio: &dyn Radio,
    id: &DeviceId,
    call: F,
) -> Result<T, PortError>
where
    F: Fn() -> Fut,
    Fut: std::future::Future<Output = Result<T, PortError>>,
{
    match call().await {
        Err(error) if missing_characteristic(&error) => {
            if radio.discover_characteristics(id.as_str()).await.is_err() {
                return Err(error);
            }
            call().await
        }
        other => other,
    }
}

/// The radio's "that characteristic is not in my cache" answer (ISSUE-256).
fn missing_characteristic(error: &PortError) -> bool {
    matches!(error, PortError::Unsupported(reason) if *reason == "characteristic not found")
}

fn set_state(state: &Arc<Mutex<DeviceState>>, next: DeviceState) {
    if let Ok(mut guard) = state.lock() {
        *guard = next;
    }
}

fn unexpected() -> PortError {
    PortError::Disconnected("unexpected reply from the BLE worker".into())
}

impl TrainerPort for BleTrainer {
    fn scan(&mut self, wait: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.scan_with(wait, ScanCancel::new())
    }

    fn scan_cancellable(
        &mut self,
        wait: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.scan_with(wait, cancel)
    }

    fn scan_handle(&self) -> Option<Arc<dyn ScanHandle>> {
        self.tx
            .as_ref()
            .map(|tx| Arc::new(BleScanHandle { tx: tx.clone() }) as Arc<dyn ScanHandle>)
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        match self.call(Command::Connect(id.clone())) {
            Reply::Caps(caps) => Ok(caps),
            Reply::Err(e) => Err(e),
            _ => Err(unexpected()),
        }
    }

    /// DEV-11 (report F1, F5): a remembered connect looks for the device
    /// advertising before the radio is asked to open the link — by its stored
    /// address or, when the address changed, by its remembered name and kind.
    fn connect_remembered(
        &mut self,
        remembered: &RememberedIdentity,
    ) -> Result<RememberedConnect, PortError> {
        match self.call(Command::RememberedConnect(remembered.clone())) {
            Reply::Remembered(id, capabilities) => Ok(RememberedConnect { id, capabilities }),
            Reply::Err(e) => Err(e),
            _ => Err(unexpected()),
        }
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        match self.call(Command::RequestControl) {
            Reply::Unit => Ok(()),
            Reply::Err(e) => Err(e),
            _ => Err(unexpected()),
        }
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        match self.call(Command::SetTarget(target)) {
            Reply::Ack => Ok(Ack { at: Millis::ZERO }),
            Reply::Err(e) => Err(e),
            _ => Err(unexpected()),
        }
    }

    fn release(&mut self) -> Result<(), PortError> {
        match self.call(Command::Release) {
            Reply::Unit => Ok(()),
            Reply::Err(e) => Err(e),
            _ => Err(unexpected()),
        }
    }

    fn set_gear(&mut self, gear: sb_domain::GearLevel) -> Result<Ack, PortError> {
        match self.call(Command::SetGear(gear)) {
            Reply::Ack => Ok(Ack { at: Millis::ZERO }),
            Reply::Err(e) => Err(e),
            _ => Err(unexpected()),
        }
    }

    fn state(&self) -> DeviceState {
        *self.state.lock().expect("state lock")
    }

    fn poll_sample(&mut self, wait: Duration) -> Result<Option<SampleTick>, PortError> {
        match self.call(Command::Poll(wait)) {
            Reply::Sample(sample) => Ok(sample),
            Reply::Err(e) => Err(e),
            _ => Err(unexpected()),
        }
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        match self.call(Command::Disconnect) {
            Reply::Unit => Ok(()),
            Reply::Err(e) => Err(e),
            _ => Err(unexpected()),
        }
    }

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        match self.call(Command::DisconnectDevice(device.clone())) {
            Reply::Unit => Ok(()),
            Reply::Err(e) => Err(e),
            _ => Err(unexpected()),
        }
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        match self.call(Command::Linked) {
            Reply::Devices(devices) => devices,
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod deadline_tests {
    use super::*;
    use sb_domain::{GearLevel, Watt};

    /// Review #280, C5: control writes get the 1 s dead-link deadline,
    /// RequestControl 2 s, scan/connect/poll the long default.
    #[test]
    fn control_writes_have_their_own_deadlines() {
        let target = Command::SetTarget(Watt::new(200).unwrap());
        let resistance = Command::SetGear(GearLevel::default());
        assert_eq!(deadline_for(&target), Duration::from_millis(1_000));
        assert_eq!(deadline_for(&resistance), Duration::from_millis(1_000));
        assert_eq!(
            deadline_for(&Command::Release),
            Duration::from_millis(1_000)
        );
        assert_eq!(
            deadline_for(&Command::RequestControl),
            Duration::from_millis(2_000)
        );
        assert_eq!(
            deadline_for(&Command::Connect(DeviceId::new("x"))),
            CALL_TIMEOUT
        );
        assert_eq!(deadline_for(&Command::Poll(Duration::ZERO)), CALL_TIMEOUT);
    }

    #[test]
    fn a_silent_worker_times_out_with_the_command_deadline() {
        let (tx, rx) = mpsc::channel::<Call>();
        // The worker reads the call and never replies: a dead link.
        let worker = std::thread::spawn(move || {
            let _call = rx.recv().expect("the call arrives");
            std::thread::sleep(Duration::from_millis(1_500));
        });
        let started = std::time::Instant::now();
        let reply = send(&tx, Command::Release);
        let elapsed = started.elapsed();
        assert!(matches!(reply, Reply::Err(PortError::Timeout(1_000))));
        assert!(
            elapsed >= Duration::from_millis(950) && elapsed < Duration::from_millis(1_400),
            "the Release deadline is 1 s, took {elapsed:?}"
        );
        worker.join().unwrap();
    }
}
