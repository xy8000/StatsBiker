//! The async half of the BLE adapter.
//!
//! One worker thread owns one `tokio` current-thread runtime and the live
//! `btleplug` objects. Every port method sends a [`Call`] over a channel and
//! blocks on its own reply channel, returning a plain `Result<_, PortError>`.
//! That is the whole async/sync boundary of the product (ADR-0005), and it is
//! 150 lines here instead of a runtime in every crate.
//!
//! The worker holds one link per connected peripheral, so a trainer and the
//! DEV-02 sensors (heart rate, cycling power, speed and cadence) stay
//! connected independently of one another: connecting a sensor never replaces
//! the trainer link, control commands go to the trainer link only, and
//! `poll_sample` multiplexes every link's notifications under
//! `SourceId(device, metric)`.

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use btleplug::api::{
    Central, Characteristic, Manager as _, Peripheral as _, ScanFilter, ValueNotification,
    WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral};
use sb_domain::{DeviceId, DeviceState, Metric, Millis, SourceId, Watt};
use sb_ports::{Ack, Capabilities, DiscoveredTrainer, PortError, SampleTick, TrainerPort};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::time::{Instant, timeout};
use tokio_stream::StreamExt;

use crate::ftms;
use crate::sensor::{self, CscTracker};

/// What a connected peripheral is, decided from its characteristics at
/// connect.
enum LinkKind {
    Trainer {
        /// `None` when FTMS advertises without Control Point (DEV-01): the
        /// trainer is read-only, records, and accepts no control write.
        control: Option<Characteristic>,
        data: Characteristic,
    },
    HeartRate {
        measurement: Characteristic,
    },
    CyclingPower {
        measurement: Characteristic,
    },
    Csc {
        measurement: Characteristic,
    },
}

impl LinkKind {
    /// Bind the characteristics a role needs; `role` already decided that
    /// they exist (DEV-01, DEV-02).
    fn for_role(
        role: crate::PeripheralRole,
        mut find: impl FnMut(&str) -> Option<Characteristic>,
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
    fn measurement_characteristic(&self) -> &Characteristic {
        match self {
            LinkKind::Trainer { data, .. } => data,
            LinkKind::HeartRate { measurement }
            | LinkKind::CyclingPower { measurement }
            | LinkKind::Csc { measurement } => measurement,
        }
    }

    /// The FTMS Control Point, which only a controllable trainer has.
    fn control_characteristic(&self) -> Option<&Characteristic> {
        match self {
            LinkKind::Trainer { control, .. } => control.as_ref(),
            _ => None,
        }
    }
}

/// A connected peripheral and the characteristics the product uses.
struct Link {
    id: DeviceId,
    peripheral: Peripheral,
    kind: LinkKind,
    /// The CSC delta state; unused by every other link kind.
    csc: CscTracker,
    /// The task pumping this link's notifications into the worker's event
    /// queue; aborted when the link goes away.
    pump: tokio::task::JoinHandle<()>,
}

/// One event the per-link pump tasks hand to the worker, so `poll_sample`
/// waits on every connected device at once instead of one after another.
enum LinkEvent {
    Notification {
        device: DeviceId,
        note: ValueNotification,
    },
    /// The link's notification stream ended (the peripheral went away).
    Ended { device: DeviceId },
}

/// Everything the worker thread owns between calls. A trainer and any number
/// of sensors can be linked at once (DEV-02).
struct Worker {
    adapter: Option<Adapter>,
    links: Vec<Link>,
    events_tx: UnboundedSender<LinkEvent>,
    events_rx: UnboundedReceiver<LinkEvent>,
    /// Ticks decoded from one notification that produced more than one
    /// reading (a CSC frame carries cadence and speed); drained before the
    /// next notification is awaited.
    pending: VecDeque<SampleTick>,
}

impl Worker {
    fn new() -> Self {
        let (events_tx, events_rx) = unbounded_channel();
        Self {
            adapter: None,
            links: Vec::new(),
            events_tx,
            events_rx,
            pending: VecDeque::new(),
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
    Scan(Duration),
    Connect(DeviceId),
    RequestControl,
    SetTarget(Watt),
    SetResistance(sb_domain::ResistancePercent),
    Release,
    Poll(Duration),
    Disconnect,
    Shutdown,
}

enum Reply {
    Trainers(Vec<DiscoveredTrainer>),
    Caps(Capabilities),
    Ack,
    Unit,
    Sample(Option<SampleTick>),
    Err(PortError),
}

struct Call {
    command: Command,
    reply: Sender<Reply>,
}

/// How long a caller waits for the worker before giving up. Long enough for a
/// scan plus a connect; a wedged radio must not wedge the UI thread.
const CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// The `TrainerPort` implementation for direct BLE on all five targets (§13.1).
pub struct BleTrainer {
    tx: Option<Sender<Call>>,
    state: Arc<Mutex<DeviceState>>,
    worker: Option<JoinHandle<()>>,
}

impl BleTrainer {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(DeviceState::Idle));
        let worker = {
            let state = Arc::clone(&state);
            thread::Builder::new()
                .name("sb-ble".into())
                .spawn(move || worker_loop(rx, state))
                .expect("spawn the BLE worker")
        };
        Self {
            tx: Some(tx),
            state,
            worker: Some(worker),
        }
    }

    fn call(&self, command: Command) -> Reply {
        let Some(tx) = &self.tx else {
            return Reply::Err(PortError::Unavailable("BLE worker is shut down"));
        };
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
        match reply_rx.recv_timeout(CALL_TIMEOUT) {
            Ok(reply) => reply,
            Err(_) => Reply::Err(PortError::Timeout(CALL_TIMEOUT.as_millis() as u64)),
        }
    }
}

impl Default for BleTrainer {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for BleTrainer {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            let (reply_tx, _reply_rx) = mpsc::channel();
            let _ = tx.send(Call {
                command: Command::Shutdown,
                reply: reply_tx,
            });
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn worker_loop(rx: Receiver<Call>, state: Arc<Mutex<DeviceState>>) {
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(_) => return,
    };
    let mut worker = Worker::new();

    while let Ok(Call { command, reply }) = rx.recv() {
        let shutting_down = matches!(command, Command::Shutdown);
        let outcome = rt.block_on(handle(command, &mut worker, &state));
        let _ = reply.send(outcome);
        if shutting_down {
            break;
        }
    }
}

async fn handle(command: Command, worker: &mut Worker, state: &Arc<Mutex<DeviceState>>) -> Reply {
    match command {
        Command::Scan(wait) => match discover(&mut worker.adapter, wait).await {
            Ok(found) => {
                set_state(state, DeviceState::Idle);
                Reply::Trainers(found)
            }
            Err(e) => {
                set_state(state, DeviceState::Lost);
                Reply::Err(e)
            }
        },
        Command::Connect(id) => {
            set_state(state, DeviceState::Connecting);
            match connect(&mut worker.adapter, &worker.events_tx, &id).await {
                Ok((new_link, caps)) => {
                    // A sensor connects beside the trainer (DEV-02); only a
                    // second connect of the same device replaces its link.
                    if let Some(index) = worker.links.iter().position(|link| link.id == new_link.id)
                    {
                        let old = worker.links.remove(index);
                        old.pump.abort();
                        let _ = old.peripheral.disconnect().await;
                    }
                    worker.links.push(new_link);
                    set_state(state, DeviceState::Ready);
                    Reply::Caps(caps)
                }
                Err(e) => {
                    set_state(state, DeviceState::Lost);
                    Reply::Err(e)
                }
            }
        }
        Command::RequestControl => match worker.trainer_link() {
            Some(link) => {
                // DEV-01: a trainer without Control Point is read-only; refuse
                // with the labelled reason before any write.
                let Some(control) = link.kind.control_characteristic() else {
                    return Reply::Err(read_only_error());
                };
                let payload = [ftms::OP_REQUEST_CONTROL];
                match link
                    .peripheral
                    .write(control, &payload, WriteType::WithResponse)
                    .await
                {
                    Ok(()) => Reply::Unit,
                    Err(e) => {
                        set_state(state, DeviceState::Degraded);
                        Reply::Err(bt_error(e))
                    }
                }
            }
            None => Reply::Err(no_trainer()),
        },
        Command::SetTarget(watts) => match worker.trainer_link() {
            Some(link) => {
                let Some(control) = link.kind.control_characteristic() else {
                    return Reply::Err(read_only_error());
                };
                let payload = crate::encode_target_power(watts.value());
                match link
                    .peripheral
                    .write(control, &payload, WriteType::WithResponse)
                    .await
                {
                    Ok(()) => Reply::Ack,
                    Err(e) => {
                        set_state(state, DeviceState::Degraded);
                        Reply::Err(bt_error(e))
                    }
                }
            }
            None => Reply::Err(no_trainer()),
        },
        Command::Release => match worker.trainer_link() {
            Some(link) => match write(link, ftms::OP_STOP, &[0x01]).await {
                Ok(()) => Reply::Unit,
                Err(e) => Reply::Err(e),
            },
            None => Reply::Err(no_trainer()),
        },
        Command::SetResistance(percent) => match worker.trainer_link() {
            Some(link) => {
                let Some(control) = link.kind.control_characteristic() else {
                    return Reply::Err(read_only_error());
                };
                let payload = crate::encode_target_resistance(percent);
                match link
                    .peripheral
                    .write(control, &payload, WriteType::WithResponse)
                    .await
                {
                    Ok(()) => Reply::Ack,
                    Err(e) => {
                        set_state(state, DeviceState::Degraded);
                        Reply::Err(bt_error(e))
                    }
                }
            }
            None => Reply::Err(no_trainer()),
        },
        Command::Poll(wait) => match poll(worker, wait).await {
            Ok(sample) => Reply::Sample(sample),
            Err(e) => Reply::Err(e),
        },
        Command::Disconnect | Command::Shutdown => {
            for link in worker.links.drain(..) {
                link.pump.abort();
                let _ = link.peripheral.disconnect().await;
            }
            worker.pending.clear();
            while worker.events_rx.try_recv().is_ok() {}
            set_state(state, DeviceState::Closed);
            Reply::Unit
        }
    }
}

fn no_trainer() -> PortError {
    PortError::Disconnected("no trainer connected".into())
}

/// The labelled DEV-01 refusal of a control write on a read-only trainer.
fn read_only_error() -> PortError {
    PortError::Unsupported(sb_ports::MissingCharacteristic::ControlPoint.reason())
}

async fn discover(
    adapter: &mut Option<Adapter>,
    wait: Duration,
) -> Result<Vec<DiscoveredTrainer>, PortError> {
    let central = central(adapter).await?;
    central
        .start_scan(ScanFilter::default())
        .await
        .map_err(bt_error)?;
    tokio::time::sleep(wait).await;
    let mut found = Vec::new();
    for peripheral in central.peripherals().await.map_err(bt_error)? {
        let Some(props) = peripheral.properties().await.map_err(bt_error)? else {
            continue;
        };
        let services: Vec<String> = props.services.iter().map(|s| s.to_string()).collect();
        let speaks_ftms = services.iter().any(|s| s == ftms::SERVICE);
        let speaks_sensor = services.iter().any(|s| {
            s == sensor::HEART_RATE_SERVICE
                || s == sensor::CYCLING_POWER_SERVICE
                || s == sensor::CSC_SERVICE
        });
        if !speaks_ftms && !speaks_sensor {
            continue;
        }
        found.push(DiscoveredTrainer {
            id: DeviceId::new(peripheral.address().to_string()),
            name: props
                .local_name
                .unwrap_or_else(|| peripheral.address().to_string()),
            // Only a trainer can be controlled. Control Point presence is
            // settled at connect (DEV-01); sensors are read-only peripherals
            // whatever they advertise (DEV-02).
            controllable: speaks_ftms,
        });
    }
    Ok(found)
}

async fn find_peripheral(
    central: &Adapter,
    id: &DeviceId,
) -> Result<Option<Peripheral>, PortError> {
    for peripheral in central.peripherals().await.map_err(bt_error)? {
        if peripheral.address().to_string() == id.as_str() {
            return Ok(Some(peripheral));
        }
    }
    Ok(None)
}

/// How long `connect` looks for a remembered device that was not discovered
/// in this process yet (DEV-11, BE-17): one short scan before `NotFound`.
const REMEMBERED_CONNECT_LOOKUP: Duration = Duration::from_secs(3);

async fn connect(
    adapter: &mut Option<Adapter>,
    events: &UnboundedSender<LinkEvent>,
    id: &DeviceId,
) -> Result<(Link, Capabilities), PortError> {
    let central = central(adapter).await?;
    let mut target = find_peripheral(&central, id).await?;
    if target.is_none() {
        // A remembered device reconnects at app start before any scan flow
        // ran (DEV-11). The adapter's discovery cache is empty until a scan
        // ran in this process, so one short scan makes the remembered id
        // visible — the app still sees a connect, not a scan state.
        central
            .start_scan(ScanFilter::default())
            .await
            .map_err(bt_error)?;
        let deadline = Instant::now() + REMEMBERED_CONNECT_LOOKUP;
        while target.is_none() && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(100)).await;
            target = find_peripheral(&central, id).await?;
        }
        let _ = central.stop_scan().await;
    }
    let peripheral = target.ok_or_else(|| PortError::NotFound(id.to_string()))?;
    peripheral.connect().await.map_err(bt_error)?;
    // A peripheral that turns out not to be one of the DEV-01/DEV-02 roles
    // is released again rather than left connected and unusable.
    match link_for(&peripheral, events, id).await {
        Ok(link) => Ok(link),
        Err(error) => {
            let _ = peripheral.disconnect().await;
            Err(error)
        }
    }
}

/// Discover the services of a connected peripheral, decide its role and start
/// the task pumping its notifications into the worker's event queue.
async fn link_for(
    peripheral: &Peripheral,
    events: &UnboundedSender<LinkEvent>,
    id: &DeviceId,
) -> Result<(Link, Capabilities), PortError> {
    peripheral.discover_services().await.map_err(bt_error)?;

    let characteristics: Vec<Characteristic> = peripheral.characteristics().into_iter().collect();
    let uuids: Vec<String> = characteristics
        .iter()
        .map(|characteristic| characteristic.uuid.to_string())
        .collect();
    // DEV-01 / DEV-02: what this peripheral is decides whether it may be
    // written to at all; a sensor is read-only whatever it advertises.
    let role = crate::role_from_characteristics(&uuids)?;
    let kind = LinkKind::for_role(role, |uuid| {
        characteristics
            .iter()
            .find(|characteristic| characteristic.uuid.to_string() == uuid)
            .cloned()
    })?;
    // DEV-01, BE-14: read the Feature characteristic before subscribing and
    // before any control write so the capabilities (and the read-only label)
    // are known when the ride starts. A trainer without Control Point is
    // labelled read-only here, never refused.
    let capabilities = match role {
        crate::PeripheralRole::Trainer => {
            let feature = read_ftms_feature(peripheral, &characteristics).await;
            crate::capabilities_from_characteristics(&uuids, feature)
        }
        _ => role.capabilities(),
    };

    peripheral
        .subscribe(kind.measurement_characteristic())
        .await
        .map_err(bt_error)?;
    if let Some(control) = kind.control_characteristic() {
        peripheral.subscribe(control).await.map_err(bt_error)?;
    }
    let notifications = peripheral.notifications().await.map_err(bt_error)?;

    // Each link gets its own pump task: `poll_sample` then waits on every
    // device at once, so a quiet trainer cannot starve a strap (DEV-02).
    let device = id.clone();
    let sender = events.clone();
    let pump = tokio::spawn(async move {
        let mut stream = notifications;
        while let Some(note) = stream.next().await {
            if sender
                .send(LinkEvent::Notification {
                    device: device.clone(),
                    note,
                })
                .is_err()
            {
                return;
            }
        }
        let _ = sender.send(LinkEvent::Ended { device });
    });

    Ok((
        Link {
            id: id.clone(),
            peripheral: peripheral.clone(),
            kind,
            csc: CscTracker::new(),
            pump,
        },
        capabilities,
    ))
}

/// Read and decode the FTMS Feature characteristic (`0x2ACC`) of a connected
/// trainer (DEV-01, BE-14). Missing, unreadable, timed-out and truncated all
/// yield `None`, which the capability mapping reports as a missing Feature
/// rather than assuming capabilities (PLT-12).
async fn read_ftms_feature(
    peripheral: &Peripheral,
    characteristics: &[Characteristic],
) -> Option<ftms::Features> {
    let feature = characteristics
        .iter()
        .find(|characteristic| characteristic.uuid.to_string() == ftms::FEATURE)?;
    match timeout(Duration::from_secs(2), peripheral.read(feature)).await {
        Ok(Ok(bytes)) => ftms::parse_feature(&bytes),
        _ => None,
    }
}

/// Wait at most `wait` for the next reading from any linked device. `Ok(None)`
/// means nothing arrived on the wire, which the use case turns into a gap
/// decision (DEV-06) — never an error.
async fn poll(worker: &mut Worker, wait: Duration) -> Result<Option<SampleTick>, PortError> {
    if let Some(tick) = worker.pending.pop_front() {
        return Ok(Some(tick));
    }
    if worker.links.is_empty() {
        return Err(PortError::Disconnected("not connected".into()));
    }
    let deadline = Instant::now() + wait;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let event = match timeout(remaining, worker.events_rx.recv()).await {
            Ok(Some(event)) => event,
            Ok(None) => {
                return Err(PortError::Disconnected("notification stream ended".into()));
            }
            // The wait expired with nothing on the wire: that is a fact, not
            // an error (DEV-06 decides what a gap means).
            Err(_) => return Ok(None),
        };
        match event {
            LinkEvent::Ended { device } => {
                return Err(PortError::Disconnected(format!(
                    "{device} notification stream ended"
                )));
            }
            LinkEvent::Notification { device, note } => {
                let Some(index) = worker.links.iter().position(|link| link.id == device) else {
                    continue; // a link that was replaced or disconnected
                };
                let mut ticks = Vec::new();
                decode_link_notification(&mut worker.links[index], &note, &mut ticks);
                if ticks.is_empty() {
                    // An indication the product does not read (for example a
                    // control-point acknowledgement).
                    continue;
                }
                worker.pending.extend(ticks);
                if let Some(tick) = worker.pending.pop_front() {
                    return Ok(Some(tick));
                }
            }
        }
    }
}

/// Decode one notification of `link` into the ticks it carries. The source is
/// the device the notification came from and the metric the payload is a
/// reading of (DEV-02, BE-13).
fn decode_link_notification(link: &mut Link, note: &ValueNotification, out: &mut Vec<SampleTick>) {
    match &link.kind {
        LinkKind::Trainer { data, .. } => {
            if note.uuid != data.uuid {
                return;
            }
            let Some((cadence, power)) = crate::parse_indoor_bike_data(&note.value) else {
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
            if note.uuid != measurement.uuid {
                return;
            }
            let Some(bpm) = sensor::parse_heart_rate_measurement(&note.value) else {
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
            if note.uuid != measurement.uuid {
                return;
            }
            let Some(watts) = sensor::parse_cycling_power_measurement(&note.value) else {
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
            if note.uuid != measurement.uuid {
                return;
            }
            let Some(parsed) = sensor::parse_csc_measurement(&note.value) else {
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

async fn write(link: &Link, op: u8, params: &[u8]) -> Result<(), PortError> {
    let control = link
        .kind
        .control_characteristic()
        .ok_or_else(|| match link.kind {
            LinkKind::Trainer { .. } => read_only_error(),
            _ => no_trainer(),
        })?;
    let mut payload = Vec::with_capacity(1 + params.len());
    payload.push(op);
    payload.extend_from_slice(params);
    link.peripheral
        .write(control, &payload, WriteType::WithResponse)
        .await
        .map_err(bt_error)
}

async fn central(adapter: &mut Option<Adapter>) -> Result<Adapter, PortError> {
    if let Some(a) = adapter {
        return Ok(a.clone());
    }
    let manager = Manager::new().await.map_err(bt_error)?;
    let adapters = manager.adapters().await.map_err(bt_error)?;
    let first = adapters
        .into_iter()
        .next()
        .ok_or(PortError::Unavailable("no Bluetooth adapter"))?;
    *adapter = Some(first.clone());
    Ok(first)
}

fn set_state(state: &Arc<Mutex<DeviceState>>, next: DeviceState) {
    if let Ok(mut guard) = state.lock() {
        *guard = next;
    }
}

fn bt_error(e: btleplug::Error) -> PortError {
    PortError::Disconnected(format!("ble: {e}"))
}

fn unexpected() -> PortError {
    PortError::Disconnected("unexpected reply from the BLE worker".into())
}

impl TrainerPort for BleTrainer {
    fn scan(&mut self, wait: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        match self.call(Command::Scan(wait)) {
            Reply::Trainers(found) => Ok(found),
            Reply::Err(e) => Err(e),
            _ => Err(unexpected()),
        }
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        match self.call(Command::Connect(id.clone())) {
            Reply::Caps(caps) => Ok(caps),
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

    fn set_resistance(&mut self, percent: sb_domain::ResistancePercent) -> Result<Ack, PortError> {
        match self.call(Command::SetResistance(percent)) {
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
}
