//! The radio seam (BE-45, D-BLE-2).
//!
//! `ble.rs`'s own logic — the worker thread and its runtime, one link per
//! peripheral, capability classification, control writes, notification
//! decoding, `SourceId(device, metric)` multiplexing and the `PortError`
//! mapping — talks to this trait only. [`BtleplugRadio`] is the production
//! implementation behind the `ble` feature; [`FakeRadio`] is the in-memory
//! scripted transport the port-contract suite runs against, compiled only
//! with the test-only `fake-radio` feature and never wired by the shell.
//!
//! The module is private to the crate: only [`crate::BleTrainer::with_radio`]
//! exposes the seam to tests, and no crate above the adapter ever names it
//! (PLT-18, NFR-56, R6).

use std::future::Future;
use std::pin::Pin;

use sb_ports::PortError;

/// A future a [`Radio`] call returns: the adapter owns the runtime; an
/// implementation may complete immediately (`FakeRadio`) or over `btleplug`.
pub type RadioFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, PortError>> + 'a>>;

/// One peripheral the scan has seen, with the advertisement properties the
/// adapter maps onto [`sb_ports::DiscoveredTrainer`] (PLT-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioPeripheral {
    /// The platform address/id; becomes the `DeviceId`.
    pub id: String,
    /// GAP local name when the advertisement carries one.
    pub name: Option<String>,
    /// Advertised service UUIDs (canonical, lower case).
    pub services: Vec<String>,
    /// Characteristic UUIDs a radio already knows at scan time. `btleplug`'s
    /// `PeripheralProperties` carries advertised services only (empty here),
    /// so a real scan settles Control Point at connect; the fake scripts the
    /// set, which is how the DEV-01 read-only trainer fixture is classified
    /// at scan.
    pub characteristics: Vec<String>,
    /// Most recent RSSI reading in dBm, when the platform reports one.
    pub rssi: Option<i16>,
}

/// What the radio reports back to the worker: a notification on a subscribed
/// characteristic, or a link that went away (connected-state event).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RadioEvent {
    Notification {
        device: String,
        characteristic: String,
        value: Vec<u8>,
    },
    Disconnected {
        device: String,
    },
}

/// The adapter-private radio abstraction. It covers exactly what the adapter
/// asks of the platform stack: adapters/probe, scanning and listed
/// peripherals with properties, connect/disconnect, characteristic discovery,
/// read, subscribe, write with response and connected-state events.
pub trait Radio: Send + Sync {
    /// How many Bluetooth adapters the platform reports (the runtime probe
    /// and the "no adapter" refusal both read this).
    fn adapters(&self) -> RadioFuture<'_, usize>;
    /// Start / stop a scan on the first adapter.
    fn start_scan(&self) -> RadioFuture<'_, ()>;
    fn stop_scan(&self) -> RadioFuture<'_, ()>;
    /// Every peripheral known to the adapter, with the advertisement
    /// properties of the ones that carry them. The adapter's cache, not
    /// "advertising right now": a peripheral that was switched off may still
    /// be listed (ISSUE-235).
    fn peripherals(&self) -> RadioFuture<'_, Vec<RadioPeripheral>>;
    /// Only the peripherals that delivered a real advertisement event during
    /// the scan this adapter started (`RssiUpdate`, manufacturer or service
    /// data): what a manual scan may offer. A peripheral that is only in the
    /// adapter's cache stays out (ISSUE-235).
    fn advertising_peripherals(&self) -> RadioFuture<'_, Vec<RadioPeripheral>>;
    /// Open the link to a peripheral.
    fn connect<'a>(&'a self, device: &'a str) -> RadioFuture<'a, ()>;
    /// Close the link to a peripheral.
    fn disconnect<'a>(&'a self, device: &'a str) -> RadioFuture<'a, ()>;
    /// Discover and return the characteristic UUIDs of a connected peripheral.
    fn discover_characteristics<'a>(&'a self, device: &'a str) -> RadioFuture<'a, Vec<String>>;
    /// Read a characteristic value once.
    fn read<'a>(&'a self, device: &'a str, characteristic: &'a str) -> RadioFuture<'a, Vec<u8>>;
    /// Subscribe to a characteristic's notifications.
    fn subscribe<'a>(&'a self, device: &'a str, characteristic: &'a str) -> RadioFuture<'a, ()>;
    /// Write a characteristic with response.
    fn write<'a>(
        &'a self,
        device: &'a str,
        characteristic: &'a str,
        value: &'a [u8],
    ) -> RadioFuture<'a, ()>;
    /// The next notification or link-loss event from any link.
    fn next_event(&self) -> RadioFuture<'_, RadioEvent>;
    /// Every event that is already waiting, without blocking; an empty list
    /// when nothing is queued. The worker takes whatever accumulated since
    /// the last poll with it and keeps only the newest reading per source
    /// (ISSUE-250), so a consumer that polls slower than the device notifies
    /// never reads through a growing backlog.
    fn queued_events(&self) -> RadioFuture<'_, Vec<RadioEvent>>;
    /// Drop every cached adapter/peripheral/characteristic object and every
    /// notification pump and rebuild them on the next call (a `bluetoothd`
    /// restart or adapter power cycle invalidates all BlueZ proxies).
    fn reset(&self) -> RadioFuture<'_, ()>;
}

/// Map a `btleplug` error at the edge into one word of the shared failure
/// vocabulary (DEV-01, PLT-19, F3): the typed refusals directly, every other
/// error through the text classifier. `btleplug`'s own text never becomes the
/// message an athlete reads — it is kept as the diagnostic detail only
/// (PLT-25), and the reason word is what the notice and the DTO answer with.
#[cfg(feature = "ble")]
fn bt_error(error: btleplug::Error) -> PortError {
    use sb_domain::DeviceFailure;
    let detail = error.to_string();
    let reason = match &error {
        btleplug::Error::PermissionDenied => DeviceFailure::PermissionDenied,
        btleplug::Error::DeviceNotFound => DeviceFailure::NotFound,
        btleplug::Error::NoAdapterAvailable => DeviceFailure::NoAdapter,
        btleplug::Error::NotSupported(_) | btleplug::Error::NoSuchCharacteristic => {
            DeviceFailure::Unsupported
        }
        btleplug::Error::TimedOut(_) => DeviceFailure::Timeout,
        _ => crate::classify_failure(&detail),
    };
    PortError::Device {
        reason,
        detail: Some(detail),
    }
}

#[cfg(feature = "ble")]
pub(crate) mod btleplug_radio {
    use std::collections::{HashMap, HashSet};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    use btleplug::api::{
        Central, CentralEvent, Characteristic, Manager as _, Peripheral as _, ScanFilter, WriteType,
    };
    use btleplug::platform::{Adapter, Manager, Peripheral};
    use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
    use tokio_stream::StreamExt;

    use super::{Radio, RadioEvent, RadioFuture, RadioPeripheral, bt_error};
    use sb_ports::PortError;

    /// The production radio: `btleplug` behind the adapter-private [`Radio`]
    /// trait. One `Manager`/adapter is opened lazily and shared; every
    /// subscribed peripheral gets one pump task that forwards its notification
    /// stream into the worker's event channel, and the stream's end becomes a
    /// [`RadioEvent::Disconnected`] (the connected-state event).
    pub struct BtleplugRadio {
        adapter: tokio::sync::Mutex<Option<Adapter>>,
        peripherals: Mutex<HashMap<String, Peripheral>>,
        events_tx: UnboundedSender<RadioEvent>,
        events_rx: tokio::sync::Mutex<UnboundedReceiver<RadioEvent>>,
        pumps: Arc<Mutex<HashMap<String, Pump>>>,
        next_pump_generation: AtomicU64,
        /// Peripheral ids (`PeripheralId` strings) that delivered a real
        /// advertisement event since `start_scan` cleared the set (ISSUE-235).
        /// `btleplug` synthesises `DeviceDiscovered`/`ServicesAdvertisement`
        /// for every cached device when the stream is opened, so only the
        /// events a real `PropertiesChanged` produces count as "advertising".
        advertising: Arc<Mutex<HashSet<String>>>,
        /// The task draining the adapter's event stream during a scan.
        scan_collector: Mutex<Option<tokio::task::JoinHandle<()>>>,
    }

    /// One notification pump per peripheral, stamped with the subscription
    /// generation it belongs to: a replaced pump (reconnect) must never remove
    /// the newer pump's map entry when its stream ends.
    struct Pump {
        generation: u64,
        handle: tokio::task::JoinHandle<()>,
    }

    impl BtleplugRadio {
        pub fn new() -> Self {
            let (events_tx, events_rx) = unbounded_channel();
            Self {
                adapter: tokio::sync::Mutex::new(None),
                peripherals: Mutex::new(HashMap::new()),
                events_tx,
                events_rx: tokio::sync::Mutex::new(events_rx),
                pumps: Arc::new(Mutex::new(HashMap::new())),
                next_pump_generation: AtomicU64::new(1),
                advertising: Arc::new(Mutex::new(HashSet::new())),
                scan_collector: Mutex::new(None),
            }
        }

        fn abort_pumps(&self, device: Option<&str>) {
            let mut pumps = self.pumps.lock().expect("pumps");
            match device {
                Some(device) => {
                    if let Some(pump) = pumps.remove(device) {
                        pump.handle.abort();
                    }
                }
                None => {
                    for (_, pump) in pumps.drain() {
                        pump.handle.abort();
                    }
                }
            }
        }

        async fn central(&self) -> Result<Adapter, PortError> {
            let mut guard = self.adapter.lock().await;
            if let Some(adapter) = guard.as_ref() {
                return Ok(adapter.clone());
            }
            let manager = Manager::new().await.map_err(bt_error)?;
            let adapters = manager.adapters().await.map_err(bt_error)?;
            let first = adapters
                .into_iter()
                .next()
                .ok_or(PortError::Unavailable("no Bluetooth adapter"))?;
            *guard = Some(first.clone());
            Ok(first)
        }

        async fn refresh(&self, only_advertising: bool) -> Result<Vec<RadioPeripheral>, PortError> {
            let adapter = self.central().await?;
            // Read the fresh set before listing the adapter's devices so a
            // window's updates are not lost between the two D-Bus calls.
            let fresh: Option<HashSet<String>> = if only_advertising {
                Some(self.advertising.lock().expect("advertising set").clone())
            } else {
                None
            };
            let found = adapter.peripherals().await.map_err(bt_error)?;
            let mut listed = Vec::new();
            let mut known = Vec::new();
            for peripheral in found {
                let address = peripheral.address().to_string();
                known.push((address.clone(), peripheral.clone()));
                // Freshness is checked on the peripheral's own event id
                // (`PeripheralId`, the BlueZ device id), not its address.
                if let Some(fresh) = fresh.as_ref() {
                    if !fresh.contains(&peripheral.id().to_string()) {
                        continue;
                    }
                }
                let Some(props) = peripheral.properties().await.map_err(bt_error)? else {
                    continue;
                };
                listed.push(RadioPeripheral {
                    id: address,
                    name: props.local_name,
                    services: props.services.iter().map(|uuid| uuid.to_string()).collect(),
                    characteristics: Vec::new(),
                    rssi: props.rssi,
                });
            }
            // `btleplug` keeps the discovered characteristics on the
            // `Peripheral` object itself (`bluez::Peripheral` starts with an
            // empty services map; only `discover_services` fills it) and
            // `adapter.peripherals()` builds fresh objects on every call.
            // `HashMap::extend` would replace the stored object of an already
            // known peripheral with an empty-cache one and wipe the
            // characteristics of a connected link (ISSUE-256), so only ids
            // not yet in the map are inserted.
            let mut peripherals = self.peripherals.lock().expect("peripheral map");
            for (address, peripheral) in known {
                peripherals.entry(address).or_insert(peripheral);
            }
            Ok(listed)
        }

        fn handle(
            &self,
            device: &str,
            characteristic: &str,
        ) -> Result<(Peripheral, Characteristic), PortError> {
            let peripheral = self
                .peripherals
                .lock()
                .expect("peripheral map")
                .get(device)
                .cloned()
                .ok_or_else(|| PortError::NotFound(device.to_string()))?;
            peripheral
                .characteristics()
                .into_iter()
                .find(|found| found.uuid.to_string() == characteristic)
                .map(|found| (peripheral, found))
                .ok_or(PortError::Unsupported("characteristic not found"))
        }
    }

    impl Radio for BtleplugRadio {
        fn adapters(&self) -> RadioFuture<'_, usize> {
            Box::pin(async move {
                let manager = Manager::new().await.map_err(bt_error)?;
                let adapters = manager.adapters().await.map_err(bt_error)?;
                Ok(adapters.len())
            })
        }

        fn start_scan(&self) -> RadioFuture<'_, ()> {
            Box::pin(async move {
                let adapter = self.central().await?;
                // A new window starts with no fresh advertisement: the cache
                // (`peripherals()`) still knows every device, the scan result
                // of this window only the ones that advertise now.
                self.advertising.lock().expect("advertising set").clear();
                // The event stream must exist before the scan starts, or the
                // first advertisements of the window are lost; and it is
                // opened from the adapter (not from a peripheral) so the
                // synthetic initial `DeviceDiscovered` burst is drained here
                // and never counted as an advertisement.
                let mut events = adapter.events().await.map_err(bt_error)?;
                let fresh = Arc::clone(&self.advertising);
                let collector = tokio::spawn(async move {
                    while let Some(event) = events.next().await {
                        let id = match event {
                            CentralEvent::RssiUpdate { id, .. }
                            | CentralEvent::ManufacturerDataAdvertisement { id, .. }
                            | CentralEvent::ServiceDataAdvertisement { id, .. } => id,
                            _ => continue,
                        };
                        fresh
                            .lock()
                            .expect("advertising set")
                            .insert(id.to_string());
                    }
                });
                if let Err(error) = adapter.start_scan(ScanFilter::default()).await {
                    collector.abort();
                    return Err(bt_error(error));
                }
                if let Some(previous) = self
                    .scan_collector
                    .lock()
                    .expect("scan collector")
                    .replace(collector)
                {
                    previous.abort();
                }
                Ok(())
            })
        }

        fn stop_scan(&self) -> RadioFuture<'_, ()> {
            Box::pin(async move {
                if let Some(collector) = self.scan_collector.lock().expect("scan collector").take()
                {
                    collector.abort();
                }
                let adapter = self.central().await?;
                adapter.stop_scan().await.map_err(bt_error)
            })
        }

        fn peripherals(&self) -> RadioFuture<'_, Vec<RadioPeripheral>> {
            Box::pin(self.refresh(false))
        }

        fn advertising_peripherals(&self) -> RadioFuture<'_, Vec<RadioPeripheral>> {
            Box::pin(self.refresh(true))
        }

        fn connect<'a>(&'a self, device: &'a str) -> RadioFuture<'a, ()> {
            Box::pin(async move {
                if !self
                    .peripherals
                    .lock()
                    .expect("peripheral map")
                    .contains_key(device)
                {
                    self.refresh(false).await?;
                }
                let peripheral = self
                    .peripherals
                    .lock()
                    .expect("peripheral map")
                    .get(device)
                    .cloned()
                    .ok_or_else(|| PortError::NotFound(device.to_string()))?;
                // A link that is already up (BlueZ `AlreadyConnected` after a
                // silent drop) is connected: calling connect again would hang
                // in service discovery for 30 s. Treat it as success.
                if peripheral.is_connected().await.unwrap_or(false) {
                    return Ok(());
                }
                match peripheral.connect().await {
                    Ok(()) => Ok(()),
                    Err(error) => {
                        if peripheral.is_connected().await.unwrap_or(false) {
                            return Ok(());
                        }
                        // Drop the cached proxy: the next attempt refreshes
                        // the peripheral set from a fresh adapter object.
                        self.peripherals
                            .lock()
                            .expect("peripheral map")
                            .remove(device);
                        Err(bt_error(error))
                    }
                }
            })
        }

        fn disconnect<'a>(&'a self, device: &'a str) -> RadioFuture<'a, ()> {
            Box::pin(async move {
                self.abort_pumps(Some(device));
                let peripheral = self
                    .peripherals
                    .lock()
                    .expect("peripheral map")
                    .get(device)
                    .cloned();
                match peripheral {
                    Some(peripheral) => peripheral.disconnect().await.map_err(bt_error),
                    None => Ok(()),
                }
            })
        }

        fn reset(&self) -> RadioFuture<'_, ()> {
            Box::pin(async move {
                self.abort_pumps(None);
                if let Some(collector) = self.scan_collector.lock().expect("scan collector").take()
                {
                    collector.abort();
                }
                self.peripherals.lock().expect("peripheral map").clear();
                self.advertising.lock().expect("advertising set").clear();
                *self.adapter.lock().await = None;
                Ok(())
            })
        }

        fn discover_characteristics<'a>(&'a self, device: &'a str) -> RadioFuture<'a, Vec<String>> {
            Box::pin(async move {
                let peripheral = self
                    .peripherals
                    .lock()
                    .expect("peripheral map")
                    .get(device)
                    .cloned()
                    .ok_or_else(|| PortError::NotFound(device.to_string()))?;
                peripheral.discover_services().await.map_err(bt_error)?;
                Ok(peripheral
                    .characteristics()
                    .into_iter()
                    .map(|characteristic| characteristic.uuid.to_string())
                    .collect())
            })
        }

        fn read<'a>(
            &'a self,
            device: &'a str,
            characteristic: &'a str,
        ) -> RadioFuture<'a, Vec<u8>> {
            Box::pin(async move {
                let (peripheral, characteristic) = self.handle(device, characteristic)?;
                peripheral.read(&characteristic).await.map_err(bt_error)
            })
        }

        fn subscribe<'a>(
            &'a self,
            device: &'a str,
            characteristic: &'a str,
        ) -> RadioFuture<'a, ()> {
            Box::pin(async move {
                let (peripheral, characteristic) = self.handle(device, characteristic)?;
                peripheral
                    .subscribe(&characteristic)
                    .await
                    .map_err(bt_error)?;
                // One pump per peripheral: `btleplug`'s notification stream is
                // per peripheral and carries every subscribed characteristic.
                // A reconnect replaces the link: never keep an old pump in
                // front of the fresh subscription, or the device reports
                // "connected" and delivers no samples for the rest of the ride.
                self.abort_pumps(Some(device));
                let notifications = peripheral.notifications().await.map_err(bt_error)?;
                let sender = self.events_tx.clone();
                let id = device.to_string();
                let generation = self.next_pump_generation.fetch_add(1, Ordering::SeqCst);
                let pumps = Arc::clone(&self.pumps);
                let handle = tokio::spawn(async move {
                    let mut stream = notifications;
                    while let Some(note) = stream.next().await {
                        if sender
                            .send(RadioEvent::Notification {
                                device: id.clone(),
                                characteristic: note.uuid.to_string(),
                                value: note.value,
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                    // The stream ended: remove this pump's own entry before the
                    // worker reacts to the `Disconnected` event (a replacement
                    // pump of a newer generation is left alone).
                    let mut map = pumps.lock().expect("pumps");
                    if map
                        .get(&id)
                        .is_some_and(|pump| pump.generation == generation)
                    {
                        map.remove(&id);
                    }
                    drop(map);
                    let _ = sender.send(RadioEvent::Disconnected { device: id });
                });
                self.pumps
                    .lock()
                    .expect("pumps")
                    .insert(device.to_string(), Pump { generation, handle });
                Ok(())
            })
        }

        fn write<'a>(
            &'a self,
            device: &'a str,
            characteristic: &'a str,
            value: &'a [u8],
        ) -> RadioFuture<'a, ()> {
            Box::pin(async move {
                let (peripheral, characteristic) = self.handle(device, characteristic)?;
                peripheral
                    .write(&characteristic, value, WriteType::WithResponse)
                    .await
                    .map_err(bt_error)
            })
        }

        fn next_event(&self) -> RadioFuture<'_, RadioEvent> {
            Box::pin(async move {
                let mut rx = self.events_rx.lock().await;
                rx.recv()
                    .await
                    .ok_or_else(|| PortError::Disconnected("ble event stream closed".into()))
            })
        }

        fn queued_events(&self) -> RadioFuture<'_, Vec<RadioEvent>> {
            Box::pin(async move {
                let mut rx = self.events_rx.lock().await;
                let mut events = Vec::new();
                loop {
                    match rx.try_recv() {
                        Ok(event) => events.push(event),
                        Err(tokio::sync::mpsc::error::TryRecvError::Empty) => break,
                        Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                            return Err(PortError::Disconnected("ble event stream closed".into()));
                        }
                    }
                }
                Ok(events)
            })
        }
    }
}

#[cfg(feature = "ble")]
pub(crate) use btleplug_radio::BtleplugRadio;

#[cfg(feature = "fake-radio")]
pub use fake::{
    FakeBehavior, FakeCharacteristicScript, FakePeripheralScript, FakeRadio, FakeRadioHandle,
    FakeWrite,
};

#[cfg(feature = "fake-radio")]
mod fake {
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::sync::{Arc, Mutex};

    use super::{Radio, RadioEvent, RadioFuture, RadioPeripheral};
    use crate::ftms;
    use crate::sensor;
    use sb_ports::PortError;

    /// One characteristic of a scripted peripheral: its UUID and the value a
    /// read returns (the FTMS Feature bytes, for example).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FakeCharacteristicScript {
        pub uuid: String,
        pub value: Vec<u8>,
    }

    /// What a scripted peripheral is and which notifications it produces.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum FakeBehavior {
        /// An FTMS trainer. `control_point` decides DEV-01: without it the
        /// trainer is read-only and refuses every control write.
        Trainer {
            feature: Vec<u8>,
            control_point: bool,
        },
        HeartRate {
            bpm: u8,
        },
        CyclingPower {
            watts: u16,
        },
        SpeedCadence {
            cadence_rpm: u8,
            speed_kmh: u16,
        },
    }

    /// One scripted advertisement: name, services, RSSI, characteristic set
    /// and notification behaviour.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FakePeripheralScript {
        pub id: String,
        pub name: String,
        pub services: Vec<String>,
        pub characteristics: Vec<FakeCharacteristicScript>,
        pub rssi: Option<i16>,
        pub behavior: FakeBehavior,
    }

    /// A write the fake recorded, in call order (BE-45 acceptance: recorded
    /// writes).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FakeWrite {
        pub device: String,
        pub characteristic: String,
        pub value: Vec<u8>,
    }

    #[derive(Debug, Clone)]
    struct FakeLink {
        connected: bool,
        subscribed: HashSet<String>,
        target_watts: u16,
        connect_count: usize,
        emitted: usize,
        wheel_revs: u32,
        wheel_time: u16,
        crank_revs: u16,
        crank_time: u16,
    }

    impl FakeLink {
        fn new() -> Self {
            Self {
                connected: false,
                subscribed: HashSet::new(),
                target_watts: 0,
                connect_count: 0,
                emitted: 0,
                wheel_revs: 0,
                wheel_time: 0,
                crank_revs: 0,
                crank_time: 0,
            }
        }
    }

    struct FakeState {
        devices: Vec<FakePeripheralScript>,
        /// Ids that are advertising right now (ISSUE-235): a device stays in
        /// `devices` (the adapter's cache, `peripherals()`) after it stops
        /// advertising, but a scan only lists what is in this set.
        advertising: HashSet<String>,
        /// How many times the adapter scan was stopped (tests assert the
        /// adapter always ends the window, ISSUE-235).
        scan_stops: usize,
        links: HashMap<String, FakeLink>,
        writes: Vec<FakeWrite>,
        events: VecDeque<RadioEvent>,
        adapters: usize,
        /// The error the next radio write returns instead of succeeding
        /// (`fail_next_write`): a write the device did not take.
        write_error: Option<PortError>,
        /// The error the next radio read returns instead of the scripted value
        /// (`fail_next_read`): an optional sensor-fact read that failed
        /// (HR-Tracker #236).
        read_error: Option<PortError>,
        /// Peripherals that are asleep: they do not advertise, disappear from
        /// the scan list and refuse `connect` with `NotFound`, the way a Garmin
        /// strap behaves until it is worn or its button pressed (HR-Tracker
        /// #236).
        asleep: HashSet<String>,
        /// Peripherals whose characteristic cache went stale
        /// (`forget_characteristics`, ISSUE-256): `read`, `subscribe` and
        /// `write` answer `Unsupported("characteristic not found")` until
        /// `discover_characteristics` runs again, like `btleplug` after the
        /// `Peripheral` object was replaced by a fresh one.
        stale: HashSet<String>,
        /// Peripherals that go stale right after the next
        /// `discover_characteristics` answer
        /// (`forget_characteristics_after_next_discover`): a refresh swapping
        /// the peripheral object between the adapter's discover and its next
        /// read (ISSUE-256).
        stale_after_discover: HashSet<String>,
        /// Peripherals whose notification stream went silent without the link
        /// dropping (no `Disconnected` event): the device stops sending while
        /// the port still reports the link up.
        silent: HashSet<String>,
        /// A `bluetoothd` restart / adapter power cycle invalidated every
        /// cached D-Bus proxy: adapter, peripheral and characteristic calls
        /// answer `Disconnected` until `Radio::reset` rebuilds the stack.
        stale_radio: bool,
        /// How many times the worker reset the radio after a transport error.
        resets: usize,
        /// Scripted per-device connect failures (`fail_connect`): a device
        /// whose connect fails with this error while the adapter itself is
        /// healthy — a BlueZ cached, absent device timing out on its connect.
        connect_errors: HashMap<String, PortError>,
        /// The number of simultaneous links this scripted controller can hold
        /// (`limit_connection_slots`, DEV-14, F4): once that many links are
        /// up, `connect` refuses another with the stack's own limit refusal.
        connection_slots: Option<usize>,
    }

    impl FakeState {
        fn device(&self, id: &str) -> Option<&FakePeripheralScript> {
            self.devices.iter().find(|device| device.id == id)
        }
    }

    /// An in-memory radio: scripted advertisements, scripted characteristic
    /// sets (including FTMS without Control Point), Feature value bytes,
    /// recorded writes, injectable notifications and a simulated link loss.
    pub struct FakeRadio {
        state: Arc<Mutex<FakeState>>,
    }

    /// The test's handle to a running [`FakeRadio`]: inject notifications,
    /// simulate a link loss, read the recorded writes and the connect count.
    #[derive(Clone)]
    pub struct FakeRadioHandle {
        state: Arc<Mutex<FakeState>>,
    }

    impl FakeRadioHandle {
        /// Simulate the link to `device` dropping: the adapter's next poll
        /// sees the connected-state event and moves its state to lost.
        pub fn lose_link(&self, device: &str) {
            let mut state = self.state.lock().expect("fake radio");
            if state.device(device).is_none() {
                return;
            }
            if let Some(link) = state.links.get_mut(device) {
                link.connected = false;
                link.subscribed.clear();
            }
            state.events.retain(|event| match event {
                RadioEvent::Notification { device: d, .. } => d != device,
                RadioEvent::Disconnected { device: d } => d != device,
            });
            state.events.push_back(RadioEvent::Disconnected {
                device: device.to_string(),
            });
        }

        /// Inject one notification on a characteristic (recorded before any
        /// scripted notification is produced).
        pub fn notify(&self, device: &str, characteristic: &str, value: Vec<u8>) {
            self.state
                .lock()
                .expect("fake radio")
                .events
                .push_back(RadioEvent::Notification {
                    device: device.to_string(),
                    characteristic: characteristic.to_string(),
                    value,
                });
        }

        /// Every write the radio was asked to perform, in call order.
        pub fn writes(&self) -> Vec<FakeWrite> {
            self.state.lock().expect("fake radio").writes.clone()
        }

        /// Script the next write (with response) to fail with `error` without
        /// being recorded — a connected trainer that did not take the write.
        pub fn fail_next_write(&self, error: PortError) {
            self.state.lock().expect("fake radio").write_error = Some(error);
        }

        /// How many times `connect` succeeded for `device`.
        pub fn connects(&self, device: &str) -> usize {
            self.state
                .lock()
                .expect("fake radio")
                .links
                .get(device)
                .map(|link| link.connect_count)
                .unwrap_or(0)
        }

        /// Whether the fake radio holds a connected link to `device`. A
        /// per-device disconnect drops only that link; a disconnect-all drops
        /// every one of them (DEV-11).
        pub fn connected(&self, device: &str) -> bool {
            self.state
                .lock()
                .expect("fake radio")
                .links
                .get(device)
                .is_some_and(|link| link.connected)
        }

        /// Simulate a peripheral that stopped advertising while it stays in
        /// the adapter's known-peripheral cache (switched off): it is still
        /// listed by `peripherals()` and still connectable, but a scan does
        /// not see it (ISSUE-235).
        pub fn stop_advertising(&self, device: &str) {
            self.state
                .lock()
                .expect("fake radio")
                .advertising
                .remove(device);
        }

        /// The peripheral now advertises under a new platform address (the
        /// random/rotating BLE address of device report F5): the adapter cache
        /// drops the old address and the same advertisement (name, services,
        /// characteristics, behaviour) appears under `new`.
        pub fn rekey(&self, old: &str, new: &str) {
            let mut state = self.state.lock().expect("fake radio");
            if let Some(device) = state.devices.iter_mut().find(|device| device.id == old) {
                device.id = new.to_string();
            }
            if state.advertising.remove(old) {
                state.advertising.insert(new.to_string());
            }
            if state.asleep.remove(old) {
                state.asleep.insert(new.to_string());
            }
            if let Some(link) = state.links.remove(old) {
                state.links.insert(new.to_string(), link);
            }
        }

        /// Put a peripheral to sleep (HR-Tracker #236): it stops advertising
        /// and refuses `connect` with `NotFound`, like a Garmin strap that is
        /// not being worn.
        pub fn sleep(&self, device: &str) {
            let mut state = self.state.lock().expect("fake radio");
            state.advertising.remove(device);
            state.asleep.insert(device.to_string());
        }

        /// Wake a sleeping peripheral: it advertises again and accepts
        /// `connect`.
        pub fn wake(&self, device: &str) {
            let mut state = self.state.lock().expect("fake radio");
            state.asleep.remove(device);
            if state.device(device).is_some() {
                state.advertising.insert(device.to_string());
            }
        }

        /// Emulate `btleplug`'s per-object characteristic cache being wiped
        /// (ISSUE-256): `read`, `subscribe` and `write` answer
        /// `Unsupported("characteristic not found")` for `device` until
        /// `discover_characteristics(device)` runs again, which re-arms the
        /// device's known characteristics like `discover_services`.
        pub fn forget_characteristics(&self, device: &str) {
            let mut state = self.state.lock().expect("fake radio");
            if state.device(device).is_some() {
                state.stale.insert(device.to_string());
            }
        }

        /// Emulate the wipe landing right after the adapter's own discover
        /// (another refresh swapping the peripheral object mid-connect): the
        /// next `discover_characteristics(device)` still answers the UUIDs and
        /// the known set is forgotten right after it, once.
        pub fn forget_characteristics_after_next_discover(&self, device: &str) {
            let mut state = self.state.lock().expect("fake radio");
            if state.device(device).is_some() {
                state.stale_after_discover.insert(device.to_string());
            }
        }

        /// Script the next characteristic read (with response) to fail with
        /// `error` — an optional sensor-fact read that failed must not abort
        /// the connect (HR-Tracker #236).
        pub fn fail_next_read(&self, error: PortError) {
            self.state.lock().expect("fake radio").read_error = Some(error);
        }

        /// Script `device`'s radio `connect` to fail with `error` while the
        /// adapter itself stays healthy: a device the adapter has cached but
        /// that is switched off (the radio connect would sit in its 30 s
        /// timeout) — never a transport death (device report F1).
        pub fn fail_connect(&self, device: &str, error: PortError) {
            self.state
                .lock()
                .expect("fake radio")
                .connect_errors
                .insert(device.to_string(), error);
        }

        /// This scripted controller holds at most `max` simultaneous links
        /// (DEV-14, device report F4): a connect beyond that is refused the
        /// way a real controller refuses it — the HCI *Connection Limit
        /// Exceeded* (0x09) wording through the adapter's own text classifier.
        pub fn limit_connection_slots(&self, max: usize) {
            self.state.lock().expect("fake radio").connection_slots = Some(max);
        }

        /// The device stops notifying while its link stays up: no
        /// `Disconnected` event, no samples (a silent drop, the log's flap
        /// case).
        pub fn silence(&self, device: &str) {
            let mut state = self.state.lock().expect("fake radio");
            if state.device(device).is_some() {
                state.silent.insert(device.to_string());
            }
        }

        /// The device answers again: scripted notifications resume.
        pub fn resume(&self, device: &str) {
            self.state.lock().expect("fake radio").silent.remove(device);
        }

        /// Emulate a `bluetoothd` restart / adapter power cycle: every cached
        /// proxy (adapter, peripherals, subscriptions) is dead, the links are
        /// gone and every call answers a D-Bus `Disconnected` error until the
        /// radio is reset and rebuilt.
        pub fn restart_bluetooth(&self) {
            let mut state = self.state.lock().expect("fake radio");
            state.stale_radio = true;
            state.events.clear();
            for link in state.links.values_mut() {
                link.connected = false;
                link.subscribed.clear();
            }
        }

        /// How many times the worker reset the radio after a transport error.
        pub fn resets(&self) -> usize {
            self.state.lock().expect("fake radio").resets
        }

        /// How many times the adapter scan was stopped (ISSUE-235: a scan
        /// window always ends with `stop_scan`, also on cancel).
        pub fn scan_stops(&self) -> usize {
            self.state.lock().expect("fake radio").scan_stops
        }

        /// How many injected events are still waiting unread in the fake's
        /// queue. The queue stands in for the radio's notification channel,
        /// so a test can assert that a fast device builds no backlog
        /// (ISSUE-250).
        pub fn queued_events(&self) -> usize {
            self.state.lock().expect("fake radio").events.len()
        }
    }

    fn feature_bytes(machine: u32, target: u32) -> Vec<u8> {
        let mut bytes = machine.to_le_bytes().to_vec();
        bytes.extend_from_slice(&target.to_le_bytes());
        bytes
    }

    fn characteristic(uuid: &str, value: Vec<u8>) -> FakeCharacteristicScript {
        FakeCharacteristicScript {
            uuid: uuid.to_string(),
            value,
        }
    }

    /// The controllable FTMS trainer of the fixtures: Feature bits for
    /// cadence, resistance level, heart rate and power measurement plus
    /// resistance target, power target and simulation.
    fn trainer_script(control_point: bool) -> FakePeripheralScript {
        let mut characteristics = vec![
            characteristic(ftms::FEATURE, feature_bytes(0x0000_4482, 0x0000_200C)),
            characteristic(ftms::INDOOR_BIKE_DATA, Vec::new()),
        ];
        if control_point {
            characteristics.push(characteristic(ftms::CONTROL_POINT, Vec::new()));
        }
        FakePeripheralScript {
            id: if control_point {
                "ble-fake-kickr".into()
            } else {
                "ble-fake-read-only".into()
            },
            name: if control_point {
                "Fake Kickr".into()
            } else {
                "Fake Kickr (read-only)".into()
            },
            services: vec![ftms::SERVICE.to_string()],
            characteristics,
            rssi: Some(-58),
            behavior: FakeBehavior::Trainer {
                feature: feature_bytes(0x0000_4482, 0x0000_200C),
                control_point,
            },
        }
    }

    impl FakeRadio {
        /// A scripted radio over the given peripheral scripts.
        pub fn scripted(devices: Vec<FakePeripheralScript>) -> Self {
            let advertising = devices.iter().map(|device| device.id.clone()).collect();
            Self {
                state: Arc::new(Mutex::new(FakeState {
                    devices,
                    advertising,
                    scan_stops: 0,
                    links: HashMap::new(),
                    writes: Vec::new(),
                    events: VecDeque::new(),
                    adapters: 1,
                    write_error: None,
                    read_error: None,
                    asleep: HashSet::new(),
                    stale: HashSet::new(),
                    stale_after_discover: HashSet::new(),
                    silent: HashSet::new(),
                    stale_radio: false,
                    resets: 0,
                    connect_errors: HashMap::new(),
                    connection_slots: None,
                })),
            }
        }

        /// A scripted radio with no Bluetooth adapter at all (the
        /// `Unavailable("no Bluetooth adapter")` path).
        pub fn without_adapter() -> Self {
            let radio = Self::scripted(Vec::new());
            radio.state.lock().expect("fake radio").adapters = 0;
            radio
        }

        /// The trainer fixture of `trainer_port_contract`: one controllable
        /// FTMS trainer with Control Point.
        pub fn trainer() -> Self {
            Self::scripted(vec![trainer_script(true)])
        }

        /// The fixture of `sensor_port_contract`: the trainer plus a heart
        /// rate strap, a cycling power meter and a speed and cadence sensor
        /// (DEV-02).
        pub fn with_sensors() -> Self {
            Self::scripted(vec![
                trainer_script(true),
                FakePeripheralScript {
                    id: "ble-fake-hr".into(),
                    name: "Fake Heart Rate".into(),
                    services: vec![sensor::HEART_RATE_SERVICE.to_string()],
                    characteristics: vec![characteristic(
                        sensor::HEART_RATE_MEASUREMENT,
                        Vec::new(),
                    )],
                    rssi: Some(-61),
                    behavior: FakeBehavior::HeartRate { bpm: 152 },
                },
                FakePeripheralScript {
                    id: "ble-fake-power".into(),
                    name: "Fake Power".into(),
                    services: vec![sensor::CYCLING_POWER_SERVICE.to_string()],
                    characteristics: vec![characteristic(
                        sensor::CYCLING_POWER_MEASUREMENT,
                        Vec::new(),
                    )],
                    rssi: Some(-63),
                    behavior: FakeBehavior::CyclingPower { watts: 240 },
                },
                FakePeripheralScript {
                    id: "ble-fake-csc".into(),
                    name: "Fake Speed & Cadence".into(),
                    services: vec![sensor::CSC_SERVICE.to_string()],
                    characteristics: vec![characteristic(sensor::CSC_MEASUREMENT, Vec::new())],
                    rssi: Some(-66),
                    behavior: FakeBehavior::SpeedCadence {
                        cadence_rpm: 90,
                        speed_kmh: 34,
                    },
                },
            ])
        }

        /// The fixture of `read_only_trainer_contract`: FTMS without Control
        /// Point (DEV-01).
        pub fn read_only_trainer() -> Self {
            Self::scripted(vec![trainer_script(false)])
        }

        /// The Garmin chest-strap profile of HR-Tracker #236: advertised name
        /// like the real `HRM-Pro Plus:123456`, Heart Rate service plus the
        /// Battery service, and the standard-GATT facts a Garmin HRM exposes
        /// — HR Measurement `0x2A37`, Body Sensor Location `0x2A38` = chest
        /// and Battery Level `0x2A19` = 85 %.
        pub fn garmin_strap() -> Self {
            Self::scripted(vec![FakePeripheralScript {
                id: "ble-fake-garmin-hrm".into(),
                name: "HRM-Pro Plus:123456".into(),
                services: vec![
                    sensor::HEART_RATE_SERVICE.to_string(),
                    sensor::BATTERY_SERVICE.to_string(),
                ],
                characteristics: vec![
                    characteristic(sensor::HEART_RATE_MEASUREMENT, Vec::new()),
                    characteristic(sensor::BODY_SENSOR_LOCATION, vec![0x01]),
                    characteristic(sensor::BATTERY_LEVEL, vec![85]),
                ],
                rssi: Some(-61),
                behavior: FakeBehavior::HeartRate { bpm: 152 },
            }])
        }

        /// A handle for the test to inject events and read what was recorded.
        pub fn handle(&self) -> FakeRadioHandle {
            FakeRadioHandle {
                state: Arc::clone(&self.state),
            }
        }

        /// The scripted peripherals as [`RadioPeripheral`]s; with
        /// `only_advertising` the ones currently advertising, otherwise the
        /// adapter's whole known-peripheral cache (ISSUE-235).
        fn listed(&self, only_advertising: bool) -> RadioFuture<'_, Vec<RadioPeripheral>> {
            let state = self.state.lock().expect("fake radio");
            let listed = state
                .devices
                .iter()
                .filter(|device| !only_advertising || state.advertising.contains(&device.id))
                .map(|device| RadioPeripheral {
                    id: device.id.clone(),
                    name: Some(device.name.clone()),
                    services: device.services.clone(),
                    characteristics: device
                        .characteristics
                        .iter()
                        .map(|characteristic| characteristic.uuid.clone())
                        .collect(),
                    rssi: device.rssi,
                })
                .collect();
            ready(Ok(listed))
        }
    }

    impl FakePeripheralScript {
        fn measurement_characteristic(&self) -> Option<&str> {
            match self.behavior {
                FakeBehavior::Trainer { .. } => Some(ftms::INDOOR_BIKE_DATA),
                FakeBehavior::HeartRate { .. } => Some(sensor::HEART_RATE_MEASUREMENT),
                FakeBehavior::CyclingPower { .. } => Some(sensor::CYCLING_POWER_MEASUREMENT),
                FakeBehavior::SpeedCadence { .. } => Some(sensor::CSC_MEASUREMENT),
            }
        }

        fn has_characteristic(&self, uuid: &str) -> bool {
            self.characteristics
                .iter()
                .any(|characteristic| characteristic.uuid == uuid)
        }

        /// One scripted notification payload, advancing the link's counters.
        fn notification(&self, link: &mut FakeLink) -> Vec<u8> {
            match self.behavior {
                FakeBehavior::Trainer { .. } => indoor_bike_data(link.target_watts, 90),
                FakeBehavior::HeartRate { bpm } => vec![0x00, bpm],
                FakeBehavior::CyclingPower { watts } => {
                    let mut value = vec![0x00, 0x00];
                    value.extend_from_slice(&(watts as i16).to_le_bytes());
                    value
                }
                FakeBehavior::SpeedCadence {
                    cadence_rpm,
                    speed_kmh,
                } => {
                    // One crank revolution per frame, event time in 1/1024 s
                    // chosen so the derived value is the scripted one.
                    let crank_step = ((1024u32 * 60) / u32::from(cadence_rpm.max(1))).max(1) as u16;
                    let circumference = u32::from(sensor::DEFAULT_WHEEL_CIRCUMFERENCE_MM);
                    let wheel_step = ((circumference * 1024 * 9)
                        / (2500 * u32::from(speed_kmh.max(1))))
                    .max(1) as u16;
                    link.crank_revs = link.crank_revs.wrapping_add(1);
                    link.crank_time = link.crank_time.wrapping_add(crank_step);
                    link.wheel_revs = link.wheel_revs.wrapping_add(1);
                    link.wheel_time = link.wheel_time.wrapping_add(wheel_step);
                    let mut value = vec![0x03];
                    value.extend_from_slice(&link.wheel_revs.to_le_bytes());
                    value.extend_from_slice(&link.wheel_time.to_le_bytes());
                    value.extend_from_slice(&link.crank_revs.to_le_bytes());
                    value.extend_from_slice(&link.crank_time.to_le_bytes());
                    value
                }
            }
        }
    }

    /// One Indoor Bike Data notification: flags (cadence, power), speed
    /// present because bit 0 is clear, cadence in 0.5 rpm units, power in W.
    fn indoor_bike_data(power_w: u16, cadence_rpm: u8) -> Vec<u8> {
        let flags: u16 = 0x0044;
        let mut value = flags.to_le_bytes().to_vec();
        value.extend_from_slice(&0u16.to_le_bytes());
        value.extend_from_slice(&(u16::from(cadence_rpm) * 2).to_le_bytes());
        value.extend_from_slice(&(power_w as i16).to_le_bytes());
        value
    }

    fn next_scripted_event(state: &mut FakeState) -> Option<RadioEvent> {
        if let Some(event) = state.events.pop_front() {
            return Some(event);
        }
        // Deliver in rounds: every active link's count rises one at a time.
        let mut best: Option<usize> = None;
        for (index, device) in state.devices.iter().enumerate() {
            let Some(link) = state.links.get(&device.id) else {
                continue;
            };
            if !link.connected || state.silent.contains(&device.id) {
                continue;
            }
            let Some(measurement) = device.measurement_characteristic() else {
                continue;
            };
            if !link.subscribed.contains(measurement) {
                continue;
            }
            let better = match best {
                None => true,
                Some(current) => {
                    link.emitted
                        < state
                            .links
                            .get(&state.devices[current].id)
                            .map_or(usize::MAX, |l| l.emitted)
                }
            };
            if better {
                best = Some(index);
            }
        }
        let index = best?;
        let device = &state.devices[index];
        let measurement = device.measurement_characteristic()?.to_string();
        let id = device.id.clone();
        let link = state.links.get_mut(&id)?;
        link.emitted += 1;
        let value = device.notification(link);
        Some(RadioEvent::Notification {
            device: id,
            characteristic: measurement,
            value,
        })
    }

    fn ready<'a, T: Send + 'a>(value: Result<T, PortError>) -> RadioFuture<'a, T> {
        Box::pin(std::future::ready(value))
    }

    fn stale_adapter_error() -> PortError {
        PortError::Disconnected(
            "ble: D-Bus error: org.freedesktop.DBus.Error.ServiceUnknown (bluetoothd restarted)"
                .into(),
        )
    }

    /// The stack refusal a scripted controller answers when it is out of
    /// connection slots (DEV-14, F4): the HCI *Connection Limit Exceeded*
    /// (0x09) wording through the same classifier the production radio
    /// applies, with the raw text kept as the diagnostic detail only.
    fn connection_limit_refusal() -> PortError {
        let detail =
            "ble: D-Bus error: org.bluez.Error.Failed: Connection limit exceeded".to_owned();
        PortError::Device {
            reason: crate::classify_failure(&detail),
            detail: Some(detail),
        }
    }

    impl Radio for FakeRadio {
        fn adapters(&self) -> RadioFuture<'_, usize> {
            ready(Ok(self.state.lock().expect("fake radio").adapters))
        }

        fn start_scan(&self) -> RadioFuture<'_, ()> {
            if self.state.lock().expect("fake radio").stale_radio {
                return ready(Err(stale_adapter_error()));
            }
            ready(Ok(()))
        }

        fn stop_scan(&self) -> RadioFuture<'_, ()> {
            let mut state = self.state.lock().expect("fake radio");
            state.scan_stops += 1;
            ready(Ok(()))
        }

        fn peripherals(&self) -> RadioFuture<'_, Vec<RadioPeripheral>> {
            if self.state.lock().expect("fake radio").stale_radio {
                return ready(Err(stale_adapter_error()));
            }
            self.listed(false)
        }

        fn advertising_peripherals(&self) -> RadioFuture<'_, Vec<RadioPeripheral>> {
            if self.state.lock().expect("fake radio").stale_radio {
                return ready(Err(stale_adapter_error()));
            }
            self.listed(true)
        }

        fn connect<'a>(&'a self, device: &'a str) -> RadioFuture<'a, ()> {
            let mut state = self.state.lock().expect("fake radio");
            if state.stale_radio {
                return ready(Err(stale_adapter_error()));
            }
            if let Some(error) = state.connect_errors.remove(device) {
                return ready(Err(error));
            }
            if state.device(device).is_none() || state.asleep.contains(device) {
                return ready(Err(PortError::NotFound(device.to_string())));
            }
            // DEV-14 (F4): a controller that holds at most `max` links refuses
            // another one with its own stack refusal — the links already up
            // stay exactly as they are.
            if let Some(max) = state.connection_slots {
                let up = state
                    .links
                    .iter()
                    .filter(|(id, link)| link.connected && id.as_str() != device)
                    .count();
                if up >= max {
                    return ready(Err(connection_limit_refusal()));
                }
            }
            let previous = state
                .links
                .get(device)
                .map(|link| link.connect_count)
                .unwrap_or(0);
            let mut link = FakeLink::new();
            link.connected = true;
            link.connect_count = previous + 1;
            state.links.insert(device.to_string(), link);
            ready(Ok(()))
        }

        fn disconnect<'a>(&'a self, device: &'a str) -> RadioFuture<'a, ()> {
            let mut state = self.state.lock().expect("fake radio");
            if let Some(link) = state.links.get_mut(device) {
                link.connected = false;
                link.subscribed.clear();
            }
            ready(Ok(()))
        }

        fn discover_characteristics<'a>(&'a self, device: &'a str) -> RadioFuture<'a, Vec<String>> {
            let mut state = self.state.lock().expect("fake radio");
            if state.stale_radio {
                return ready(Err(stale_adapter_error()));
            }
            let uuids: Vec<String> = {
                let Some(script) = state.device(device) else {
                    return ready(Err(PortError::NotFound(device.to_string())));
                };
                let connected = state
                    .links
                    .get(device)
                    .map(|link| link.connected)
                    .unwrap_or(false);
                if !connected {
                    return ready(Err(PortError::Disconnected(format!(
                        "{device} not connected"
                    ))));
                }
                script
                    .characteristics
                    .iter()
                    .map(|characteristic| characteristic.uuid.clone())
                    .collect()
            };
            // A successful discover refills the known set, exactly as
            // `discover_services` fills the `Peripheral`'s cache (ISSUE-256).
            state.stale.remove(device);
            if state.stale_after_discover.remove(device) {
                state.stale.insert(device.to_string());
            }
            ready(Ok(uuids))
        }

        fn read<'a>(
            &'a self,
            device: &'a str,
            characteristic: &'a str,
        ) -> RadioFuture<'a, Vec<u8>> {
            let mut state = self.state.lock().expect("fake radio");
            if state.stale_radio {
                return ready(Err(stale_adapter_error()));
            }
            if let Some(error) = state.read_error.take() {
                return ready(Err(error));
            }
            let Some(script) = state.device(device) else {
                return ready(Err(PortError::NotFound(device.to_string())));
            };
            if state.stale.contains(device) {
                return ready(Err(PortError::Unsupported("characteristic not found")));
            }
            match script
                .characteristics
                .iter()
                .find(|found| found.uuid == characteristic)
            {
                Some(found) => ready(Ok(found.value.clone())),
                None => ready(Err(PortError::Unsupported("characteristic not found"))),
            }
        }

        fn subscribe<'a>(
            &'a self,
            device: &'a str,
            characteristic: &'a str,
        ) -> RadioFuture<'a, ()> {
            let mut state = self.state.lock().expect("fake radio");
            if state.stale_radio {
                return ready(Err(stale_adapter_error()));
            }
            let Some(script) = state.device(device) else {
                return ready(Err(PortError::NotFound(device.to_string())));
            };
            if state.stale.contains(device) || !script.has_characteristic(characteristic) {
                return ready(Err(PortError::Unsupported("characteristic not found")));
            }
            let Some(link) = state.links.get_mut(device) else {
                return ready(Err(PortError::Disconnected(format!(
                    "{device} not connected"
                ))));
            };
            if !link.connected {
                return ready(Err(PortError::Disconnected(format!(
                    "{device} not connected"
                ))));
            }
            link.subscribed.insert(characteristic.to_string());
            ready(Ok(()))
        }

        fn write<'a>(
            &'a self,
            device: &'a str,
            characteristic: &'a str,
            value: &'a [u8],
        ) -> RadioFuture<'a, ()> {
            let mut state = self.state.lock().expect("fake radio");
            if state.stale_radio {
                return ready(Err(stale_adapter_error()));
            }
            let Some(script) = state.device(device) else {
                return ready(Err(PortError::NotFound(device.to_string())));
            };
            if state.stale.contains(device) || !script.has_characteristic(characteristic) {
                return ready(Err(PortError::Unsupported("characteristic not found")));
            }
            let connected = state
                .links
                .get(device)
                .map(|link| link.connected)
                .unwrap_or(false);
            if !connected {
                return ready(Err(PortError::Disconnected(format!(
                    "{device} not connected"
                ))));
            }
            if let Some(error) = state.write_error.take() {
                return ready(Err(error));
            }
            state.writes.push(FakeWrite {
                device: device.to_string(),
                characteristic: characteristic.to_string(),
                value: value.to_vec(),
            });
            if characteristic == ftms::CONTROL_POINT {
                if let Some(link) = state.links.get_mut(device) {
                    if value.first() == Some(&ftms::OP_SET_TARGET_POWER) && value.len() >= 3 {
                        let watts = i16::from_le_bytes([value[1], value[2]]).max(0) as u16;
                        link.target_watts = watts;
                    }
                }
            }
            ready(Ok(()))
        }

        fn next_event(&self) -> RadioFuture<'_, RadioEvent> {
            let next = next_scripted_event(&mut self.state.lock().expect("fake radio"));
            match next {
                Some(event) => ready(Ok(event)),
                None => Box::pin(std::future::pending()),
            }
        }

        fn queued_events(&self) -> RadioFuture<'_, Vec<RadioEvent>> {
            let mut state = self.state.lock().expect("fake radio");
            ready(Ok(state.events.drain(..).collect()))
        }

        fn reset(&self) -> RadioFuture<'_, ()> {
            let mut state = self.state.lock().expect("fake radio");
            state.resets += 1;
            state.stale_radio = false;
            state.stale.clear();
            state.stale_after_discover.clear();
            for link in state.links.values_mut() {
                link.connected = false;
                link.subscribed.clear();
            }
            ready(Ok(()))
        }
    }
}

/// The edge mapping `bt_error` (DEV-01, PLT-19, F3): technical evidence over
/// `btleplug::Error` values — the fachliche rule itself is proved in
/// `sb-domain` (`device_failure`) and `sb-ports` (`error_failure_reason`).
#[cfg(all(test, feature = "ble"))]
mod tests {
    use super::bt_error;
    use sb_domain::DeviceFailure;
    use sb_ports::PortError;
    use std::time::Duration;

    /// DEV-01: every typed `btleplug` refusal answers its vocabulary word.
    #[test]
    fn dev01_bt_error_maps_every_typed_refusal_to_the_shared_vocabulary() {
        let cases: [(btleplug::Error, DeviceFailure); 6] = [
            (
                btleplug::Error::PermissionDenied,
                DeviceFailure::PermissionDenied,
            ),
            (btleplug::Error::DeviceNotFound, DeviceFailure::NotFound),
            (
                btleplug::Error::NoAdapterAvailable,
                DeviceFailure::NoAdapter,
            ),
            (
                btleplug::Error::NotSupported("ftms".into()),
                DeviceFailure::Unsupported,
            ),
            (
                btleplug::Error::NoSuchCharacteristic,
                DeviceFailure::Unsupported,
            ),
            (
                btleplug::Error::TimedOut(Duration::from_secs(30)),
                DeviceFailure::Timeout,
            ),
        ];
        for (error, reason) in cases {
            let port = bt_error(error);
            assert_eq!(port.failure_reason(), Some(reason));
            assert!(
                port.diagnostic_detail().is_some(),
                "the stack text stays as a diagnostic detail"
            );
        }
    }

    /// DEV-01: the stack's own text of an unnamed error is classified; a
    /// message that proves nothing answers `unknown`.
    #[test]
    fn dev01_bt_error_classifies_the_stack_text_of_an_unnamed_error() {
        let named =
            |text: &str| bt_error(btleplug::Error::RuntimeError(text.to_owned())).failure_reason();
        assert_eq!(
            named("org.bluez.Error.InProgress"),
            Some(DeviceFailure::BusyOtherProgram)
        );
        assert_eq!(
            named("org.bluez.Error.NotPermitted"),
            Some(DeviceFailure::PermissionDenied)
        );
        assert_eq!(
            named("No free connection slot"),
            Some(DeviceFailure::OutOfSlots)
        );
        assert_eq!(
            bt_error(btleplug::Error::NotConnected).failure_reason(),
            Some(DeviceFailure::Unknown)
        );
    }

    /// PLT-19 / F3: a BlueZ D-Bus error never surfaces its raw text — the
    /// reason word, the copy key and the message are the vocabulary's, and
    /// the raw text is only the diagnostic detail the DTO never quotes.
    #[test]
    fn a_bluez_dbus_error_never_surfaces_its_raw_text_in_the_dto_reason() {
        let raw = "D-Bus error: org.bluez.Error.Failed: No such object";
        let error = bt_error(btleplug::Error::Other(raw.into()));
        let reason = error.failure_reason().expect("a named reason");
        assert_eq!(reason, DeviceFailure::NotFound);
        assert_eq!(reason.word(), "notFound");
        assert_eq!(reason.copy_key(), "screens.pair.reason.notFound");
        assert_eq!(error.to_string(), reason.sentence());
        assert!(!error.to_string().contains("D-Bus"));
        assert!(!error.to_string().contains("org.bluez"));
        assert!(!reason.copy_key().contains("D-Bus"));
        assert_eq!(error.diagnostic_detail(), Some(raw));
        // The DTO shape sb-ipc builds from exactly this pair (word + sentence
        // + retry rule) carries no raw text in any field it words.
        assert!(!reason.sentence().contains("No such object"));
        assert!(matches!(error, PortError::Device { .. }));
    }
}
