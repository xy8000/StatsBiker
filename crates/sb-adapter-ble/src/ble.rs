//! The async half of the BLE adapter.
//!
//! One worker thread owns one `tokio` current-thread runtime and the live
//! `btleplug` objects. Every port method sends a [`Call`] over a channel and
//! blocks on its own reply channel, returning a plain `Result<_, PortError>`.
//! That is the whole async/sync boundary of the product (ADR-0005), and it is
//! 150 lines here instead of a runtime in every crate.

use std::pin::Pin;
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
use tokio::time::timeout;
use tokio_stream::{Stream, StreamExt};

use crate::ftms;

/// A connected peripheral and the characteristics the product uses.
struct Link {
    peripheral: Peripheral,
    control: Characteristic,
    data: Characteristic,
    notifications: Pin<Box<dyn Stream<Item = ValueNotification> + Send>>,
}

enum Command {
    Scan(Duration),
    Connect(DeviceId),
    RequestControl,
    SetTarget(Watt),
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
    let mut adapter: Option<Adapter> = None;
    let mut link: Option<Link> = None;

    while let Ok(Call { command, reply }) = rx.recv() {
        let shutting_down = matches!(command, Command::Shutdown);
        let outcome = rt.block_on(handle(command, &mut adapter, &mut link, &state));
        let _ = reply.send(outcome);
        if shutting_down {
            break;
        }
    }
}

async fn handle(
    command: Command,
    adapter: &mut Option<Adapter>,
    link: &mut Option<Link>,
    state: &Arc<Mutex<DeviceState>>,
) -> Reply {
    match command {
        Command::Scan(wait) => match discover(adapter, wait).await {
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
            match connect(adapter, &id).await {
                Ok((new_link, caps)) => {
                    *link = Some(new_link);
                    set_state(state, DeviceState::Ready);
                    Reply::Caps(caps)
                }
                Err(e) => {
                    set_state(state, DeviceState::Lost);
                    Reply::Err(e)
                }
            }
        }
        Command::RequestControl => match link.as_ref() {
            Some(l) => match write(l, ftms::OP_REQUEST_CONTROL, &[]).await {
                Ok(()) => Reply::Unit,
                Err(e) => {
                    set_state(state, DeviceState::Degraded);
                    Reply::Err(e)
                }
            },
            None => Reply::Err(PortError::Disconnected("not connected".into())),
        },
        Command::SetTarget(watts) => match link.as_ref() {
            Some(l) => {
                let payload = crate::encode_target_power(watts.value());
                match l
                    .peripheral
                    .write(&l.control, &payload, WriteType::WithResponse)
                    .await
                {
                    Ok(()) => Reply::Ack,
                    Err(e) => {
                        set_state(state, DeviceState::Degraded);
                        Reply::Err(bt_error(e))
                    }
                }
            }
            None => Reply::Err(PortError::Disconnected("not connected".into())),
        },
        Command::Release => match link.as_ref() {
            Some(l) => match write(l, ftms::OP_STOP, &[0x01]).await {
                Ok(()) => Reply::Unit,
                Err(e) => Reply::Err(e),
            },
            None => Reply::Err(PortError::Disconnected("not connected".into())),
        },
        Command::Poll(wait) => match link.as_mut() {
            Some(l) => match timeout(wait, l.notifications.next()).await {
                Ok(Some(note)) => {
                    let data_uuid = l.data.uuid.to_string();
                    Reply::Sample(decode_notification(&data_uuid, &note))
                }
                Ok(None) => Reply::Err(PortError::Disconnected("notification stream ended".into())),
                // The wait expired with nothing on the wire: that is a fact, not
                // an error (DEV-06 decides what a gap means).
                Err(_) => Reply::Sample(None),
            },
            None => Reply::Err(PortError::Disconnected("not connected".into())),
        },
        Command::Disconnect | Command::Shutdown => {
            if let Some(l) = link.take() {
                let _ = l.peripheral.disconnect().await;
            }
            set_state(state, DeviceState::Closed);
            Reply::Unit
        }
    }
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
        let speaks_ftms = props
            .services
            .iter()
            .any(|s| s.to_string() == ftms::SERVICE);
        if !speaks_ftms {
            continue; // straps and meters are DEV-02 and arrive with the sensor port
        }
        found.push(DiscoveredTrainer {
            id: DeviceId::new(peripheral.address().to_string()),
            name: props
                .local_name
                .unwrap_or_else(|| peripheral.address().to_string()),
            // Control Point presence is only known after service discovery, so
            // discovery says "maybe" and connect settles it (DEV-01).
            controllable: true,
        });
    }
    Ok(found)
}

async fn connect(
    adapter: &mut Option<Adapter>,
    id: &DeviceId,
) -> Result<(Link, Capabilities), PortError> {
    let central = central(adapter).await?;
    let mut target = None;
    for peripheral in central.peripherals().await.map_err(bt_error)? {
        if peripheral.address().to_string() == id.as_str() {
            target = Some(peripheral);
            break;
        }
    }
    let peripheral = target.ok_or_else(|| PortError::NotFound(id.to_string()))?;
    peripheral.connect().await.map_err(bt_error)?;
    peripheral.discover_services().await.map_err(bt_error)?;

    let mut control_char = None;
    let mut data_char = None;
    for characteristic in peripheral.characteristics() {
        match characteristic.uuid.to_string().as_str() {
            ftms::CONTROL_POINT => control_char = Some(characteristic),
            ftms::INDOOR_BIKE_DATA => data_char = Some(characteristic),
            _ => {}
        }
    }
    // DEV-01: a trainer without a control point is read-only, not an error.
    let control_char = control_char.ok_or(PortError::Unsupported("no FTMS control point"))?;
    let data_char = data_char.ok_or(PortError::Unsupported("no indoor bike data"))?;

    peripheral.subscribe(&data_char).await.map_err(bt_error)?;
    peripheral
        .subscribe(&control_char)
        .await
        .map_err(bt_error)?;
    let notifications = peripheral.notifications().await.map_err(bt_error)?;

    Ok((
        Link {
            peripheral,
            control: control_char,
            data: data_char,
            notifications,
        },
        Capabilities {
            control: true,
            simulation: true,
            power: true,
            cadence: true,
        },
    ))
}

async fn write(link: &Link, op: u8, params: &[u8]) -> Result<(), PortError> {
    let mut payload = Vec::with_capacity(1 + params.len());
    payload.push(op);
    payload.extend_from_slice(params);
    link.peripheral
        .write(&link.control, &payload, WriteType::WithResponse)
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

/// Only Indoor Bike Data carries a reading; a control-point indication is an
/// acknowledgement, not a sample.
fn decode_notification(data_uuid: &str, note: &ValueNotification) -> Option<SampleTick> {
    if note.uuid.to_string() != data_uuid {
        return None;
    }
    let (cadence, power) = crate::parse_indoor_bike_data(&note.value)?;
    Some(SampleTick {
        source: SourceId::new(DeviceId::new("ble"), Metric::Power),
        // FTMS has no clock (§7.2); the use case stamps ride-relative time.
        at: Millis::ZERO,
        power: power.map(Watt::saturating),
        cadence_rpm: cadence,
        heart_rate_bpm: None,
    })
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
