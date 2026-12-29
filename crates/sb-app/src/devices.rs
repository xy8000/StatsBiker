//! The device registry (DEV-05, BE-15): every device the app knows as one
//! entry, carrying its state from the domain's single state machine, its role
//! and the metrics it supplies.
//!
//! One entry per physical peripheral, keyed by [`DeviceId`] (DEV-13). Every
//! move of an entry's [`DeviceState`] goes through
//! [`DeviceRegistry::transition`], which asks the domain machine
//! ([`DeviceState::move_to`]) and refuses a state change the machine does not
//! allow. Each accepted move is appended to [`DeviceRegistry::transitions`]
//! with its epoch timestamp; that log is what the connection log (DEV-10,
//! BE-20) reads, so no second state history is kept.
//!
//! The registry is the one per-device state surface the DTOs read: `HomeDto`,
//! `PreRideDto` and `SessionStateDto` carry one [`crate::DeviceEntry`] line
//! per entry, and the §8.6 missing-metric check is computed from them.
//!
//! A device may be added at any time, including while a ride runs
//! ([`crate::SessionHost::add_device`]): the registry grows by one entry while
//! the ride keeps its id, its clock and its samples. A ride also starts with
//! no device at all (DEV-05) — the registry is simply empty.

use sb_domain::{
    DeviceId, DeviceRole, DeviceState, Metric, RoleRefusal, SourcePriority, resolve_source,
};
use sb_ports::{Capabilities, DeviceKind, DiscoveredTrainer};

use crate::error::AppError;

/// A refused role assignment carrying the named reason word (DEV-04, #554).
fn refused_role(device: &DeviceId, reason: RoleRefusal) -> AppError {
    AppError::RoleRefused {
        device: device.clone(),
        reason,
    }
}

/// The labelled reason control writes are refused on a ride that started with
/// no device connected at all (DEV-05): the clock and the record run, no
/// setpoint is written.
pub const NO_DEVICE_REASON: &str = "no device connected";

/// A Bluetooth contention observation on one device (#286): the adapter saw
/// an OS refusal (busy/permission/authentication) or a device that worked
/// before failed to connect repeatedly. A suspicion, never a proven claim —
/// the UI says another program **may** be using it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BleContention {
    /// The adapter returned an OS busy/permission/authentication refusal.
    Busy,
    /// Repeated connect failures of a device that paired and worked before.
    NoAnswer,
}

impl BleContention {
    /// The wire word the UI maps to its catalogue copy.
    pub fn word(self) -> &'static str {
        match self {
            BleContention::Busy => "busy",
            BleContention::NoAnswer => "noAnswer",
        }
    }
}

/// One device the app knows (DEV-05): its state, the role it holds (DEV-04)
/// and the capabilities — the metrics it supplies — as the device reported
/// them at connect (DEV-01, PLT-12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceEntry {
    pub id: DeviceId,
    /// The name the platform advertises; display only (DEV-01).
    pub name: String,
    /// The DEV-04 role the device holds: `control` for a trainer, the metric
    /// role for a sensor (the operator's own assignment is BE-16).
    pub role: DeviceRole,
    /// The state of the domain's single DEV-05 machine.
    pub state: DeviceState,
    /// What the device can do, read at connect (DEV-01, BE-14).
    pub capabilities: Capabilities,
    /// What kind of peripheral the device is (BE-46, A-BLE-3): carried from
    /// discovery, never derived here.
    pub kind: DeviceKind,
    /// The link signal the platform last reported, in dBm (BE-46): `None`
    /// without a reading until a scan reports one. The entry carries the
    /// reading only; the signal word comes from `sb_domain::signal_word`.
    pub rssi: Option<i8>,
    /// A Bluetooth contention observation for this device (#286), cleared on
    /// the next successful connect.
    pub contention: Option<BleContention>,
    /// The adapter's connection limit as the last refusal named it (DEV-14,
    /// device report F4): `Some` after a connect the adapter refused because
    /// it cannot hold another link, cleared by the next successful connect.
    /// The device line prints `connection_limit.sentence()`.
    pub connection_limit: Option<sb_domain::ConnectionLimit>,
}

impl DeviceEntry {
    /// The metrics this device supplies, in the fixed order power, cadence,
    /// heart rate, speed (DEV-04). A metric the device cannot measure is
    /// absent rather than reported as zero.
    pub fn metrics(&self) -> Vec<Metric> {
        let caps = &self.capabilities;
        let mut metrics = Vec::new();
        if caps.power {
            metrics.push(Metric::Power);
        }
        if caps.cadence {
            metrics.push(Metric::Cadence);
        }
        if caps.heart_rate {
            metrics.push(Metric::HeartRate);
        }
        if caps.speed {
            metrics.push(Metric::Speed);
        }
        metrics
    }

    /// Whether this device can measure `metric` (DEV-04): the capabilities it
    /// reported at connect decide, not its role label — a second trainer with
    /// the `power` role still supplies the cadence it advertised.
    pub fn supplies(&self, metric: Metric) -> bool {
        let caps = &self.capabilities;
        match metric {
            Metric::Power => caps.power,
            Metric::Cadence => caps.cadence,
            Metric::HeartRate => caps.heart_rate,
            Metric::Speed => caps.speed,
        }
    }

    /// Every role this device holds for the ride header's role list (DEV-04,
    /// DATA-14): its assigned role first, then the metric roles of everything
    /// it can measure, in the fixed order control, power, cadence, heart rate,
    /// speed. A trainer therefore holds `control, power, cadence`; a meter
    /// `power`; a strap `heartRate`.
    pub fn roles(&self) -> Vec<DeviceRole> {
        let mut roles = vec![self.role];
        for metric in self.metrics() {
            let role = match metric {
                Metric::Power => DeviceRole::Power,
                Metric::Cadence => DeviceRole::Cadence,
                Metric::HeartRate => DeviceRole::HeartRate,
                Metric::Speed => DeviceRole::Speed,
            };
            if !roles.contains(&role) {
                roles.push(role);
            }
        }
        roles
    }

    /// Connected and usable right now (DEV-11): the one-word answer the home
    /// line and the pre-ride check need.
    pub fn ready(&self) -> bool {
        self.state == DeviceState::Ready
    }

    /// Whether the device holds a live link right now (BE-49): `connecting`,
    /// `ready`, `degraded` or `reconnecting`. A forgotten device in one of
    /// these states is disconnected through the port first; `idle`, `scanning`,
    /// `lost` and `closed` have no link to drop.
    pub fn connected(&self) -> bool {
        matches!(
            self.state,
            DeviceState::Connecting
                | DeviceState::Ready
                | DeviceState::Degraded
                | DeviceState::Reconnecting
        )
    }
}

/// The resolved source of every metric (DEV-04, BE-16): the device each
/// metric is read from right now, resolved from the registry's ready sources
/// and the operator's per-metric priority. A metric without a ready source is
/// `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResolvedSources {
    power: Option<DeviceId>,
    cadence: Option<DeviceId>,
    heart_rate: Option<DeviceId>,
    speed: Option<DeviceId>,
}

impl ResolvedSources {
    /// Resolve all four metrics from the registry and the operator priority:
    /// the highest-priority connected device that supplies the metric, else
    /// the first such source in registration order. A `degraded` link still
    /// counts as a connected source (a refused control write is not a lost
    /// link); `lost`, `idle`, `scanning`, `connecting` and `closed` do not.
    pub fn resolve(registry: &DeviceRegistry, priority: &SourcePriority) -> Self {
        let resolve_metric = |metric: Metric| {
            let ready: Vec<DeviceId> = registry
                .entries()
                .iter()
                .filter(|entry| {
                    matches!(entry.state, DeviceState::Ready | DeviceState::Degraded)
                        && entry.supplies(metric)
                })
                .map(|entry| entry.id.clone())
                .collect();
            resolve_source(metric, priority, &ready)
        };
        Self {
            power: resolve_metric(Metric::Power),
            cadence: resolve_metric(Metric::Cadence),
            heart_rate: resolve_metric(Metric::HeartRate),
            speed: resolve_metric(Metric::Speed),
        }
    }

    pub fn get(&self, metric: Metric) -> Option<&DeviceId> {
        match metric {
            Metric::Power => self.power.as_ref(),
            Metric::Cadence => self.cadence.as_ref(),
            Metric::HeartRate => self.heart_rate.as_ref(),
            Metric::Speed => self.speed.as_ref(),
        }
    }
}

/// One accepted move of a device's DEV-05 state, with the wall-clock time it
/// happened: the input of the ride's connection log (DEV-10, BE-20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceTransition {
    pub device: DeviceId,
    pub from: DeviceState,
    pub to: DeviceState,
    /// Epoch milliseconds, read from the clock port by the use case that made
    /// the move.
    pub at_epoch_ms: i64,
}

/// What a scan last advertised for one device: its name, its kind and its
/// link signal (BE-46). Kept for devices that have no registry entry yet — a
/// sensor's role is its metric, which only the connect answer carries — and
/// refreshed on every rediscovery.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AdvertisedDevice {
    id: DeviceId,
    name: String,
    kind: DeviceKind,
    rssi: Option<i8>,
}

/// The registry itself: entries in the order they were registered, the last
/// advertised discovery data of every device discovery has seen, and the
/// transition log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceRegistry {
    entries: Vec<DeviceEntry>,
    /// Discovery data seen in a scan, kept for devices that have no entry yet.
    advertised: Vec<AdvertisedDevice>,
    transitions: Vec<DeviceTransition>,
}

impl DeviceRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every device, one entry each, in registration order.
    pub fn entries(&self) -> &[DeviceEntry] {
        &self.entries
    }

    pub fn get(&self, id: &DeviceId) -> Option<&DeviceEntry> {
        self.entries.iter().find(|entry| &entry.id == id)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Every state move the registry accepted, oldest first (BE-20 reads it).
    pub fn transitions(&self) -> &[DeviceTransition] {
        &self.transitions
    }

    /// The device that holds the control role (DEV-04): the trainer whose
    /// link the port drives. Two trainers at once is BE-16.
    pub fn control_entry(&self) -> Option<&DeviceEntry> {
        self.entries
            .iter()
            .find(|entry| entry.role == DeviceRole::Control)
    }

    /// The name discovery last advertised for `id`, when it has been seen.
    pub fn advertised_name(&self, id: &DeviceId) -> Option<&str> {
        self.advertised
            .iter()
            .find(|device| &device.id == id)
            .map(|device| device.name.as_str())
    }

    fn advertised_device(&self, id: &DeviceId) -> Option<&AdvertisedDevice> {
        self.advertised.iter().find(|device| &device.id == id)
    }

    /// The discovery kind a device holds when only its capabilities are known
    /// (a connect without a scan): a trainer reports control or a named
    /// missing characteristic, a strap heart rate, a meter power and a speed
    /// and cadence sensor the pair (BE-46).
    pub fn kind_for_capabilities(capabilities: &Capabilities) -> DeviceKind {
        if capabilities.control || !capabilities.missing.is_empty() {
            DeviceKind::Trainer
        } else if capabilities.heart_rate {
            DeviceKind::HeartRate
        } else if capabilities.power {
            DeviceKind::CyclingPower
        } else if capabilities.cadence || capabilities.speed {
            DeviceKind::SpeedCadence
        } else {
            DeviceKind::Trainer
        }
    }

    /// The discovery kind a remembered device holds before it answers: the
    /// role it last held (BE-46). A connect refines it from the capabilities.
    pub fn kind_for_role(role: DeviceRole) -> DeviceKind {
        match role {
            DeviceRole::Control => DeviceKind::Trainer,
            DeviceRole::HeartRate => DeviceKind::HeartRate,
            DeviceRole::Power => DeviceKind::CyclingPower,
            DeviceRole::Cadence | DeviceRole::Speed => DeviceKind::SpeedCadence,
        }
    }

    /// The default DEV-04 role a device's capabilities name: a controllable
    /// device holds `control`; a sensor holds the role of the metric it
    /// reports (heart rate, power, cadence before speed). A second trainer
    /// without the control role is assigned its measurement role instead
    /// ([`Self::measurement_role`]).
    pub fn default_role(capabilities: &Capabilities) -> DeviceRole {
        if capabilities.control {
            DeviceRole::Control
        } else {
            Self::measurement_role(capabilities)
                // A connected device that reported no capability at all was
                // still the device the port answered for; it holds the
                // control line so the pre-ride check names it rather than
                // hiding it.
                .unwrap_or(DeviceRole::Control)
        }
    }

    /// The measurement role a device holds when it does not hold control
    /// (DEV-04, BE-16): power before cadence before heart rate before speed, so
    /// a second trainer that measures power and cadence is the `power` source
    /// and a strap is `heartRate`. `None` when the device advertises no
    /// measurement at all.
    pub fn measurement_role(capabilities: &Capabilities) -> Option<DeviceRole> {
        if capabilities.power {
            Some(DeviceRole::Power)
        } else if capabilities.cadence {
            Some(DeviceRole::Cadence)
        } else if capabilities.heart_rate {
            Some(DeviceRole::HeartRate)
        } else if capabilities.speed {
            Some(DeviceRole::Speed)
        } else {
            None
        }
    }

    /// The role a newly connected device takes: `control` while no device
    /// holds it, otherwise its measurement role (DEV-04: two trainers at once
    /// — one holds control, the other only measures). A read-only trainer (no
    /// Control Point, a named missing characteristic) is still the control
    /// device — it is labelled read-only, not reclassified as a sensor. A
    /// device with no measurement capability falls back to the existing
    /// default.
    fn role_for_connect(&self, capabilities: &Capabilities) -> DeviceRole {
        let is_trainer = capabilities.control || !capabilities.missing.is_empty();
        if is_trainer {
            if self.control_entry().is_none() {
                DeviceRole::Control
            } else {
                Self::measurement_role(capabilities).unwrap_or(DeviceRole::Control)
            }
        } else {
            Self::default_role(capabilities)
        }
    }

    /// Assign a DEV-04 role to a registered device (BE-16, #554).
    ///
    /// * The `control` role is held by at most one device and is the link the
    ///   port drives: a controllable trainer takes it when no other device
    ///   holds it (operator answer 2026-12-29), a second device is refused
    ///   `controlHeld` while it is held, and the control device keeps it while
    ///   it is connected (`controlKept`) — no hand-over between two connected
    ///   trainers.
    /// * A device without the Control Point cannot take `control`
    ///   (`notControllable`), and a metric role needs the capability it names
    ///   (`metricMissing`): a heart-rate strap cannot be made the power
    ///   source.
    ///
    /// A refused assignment is [`AppError::RoleRefused`] carrying the named
    /// reason word of [`RoleRefusal`] and leaves the entry untouched.
    pub fn assign_role(
        &mut self,
        id: &DeviceId,
        role: DeviceRole,
    ) -> Result<&DeviceEntry, AppError> {
        let index = self
            .entries
            .iter()
            .position(|entry| &entry.id == id)
            .ok_or_else(|| AppError::UnknownDevice(id.clone()))?;
        let current_role = self.entries[index].role;
        if role == current_role {
            return Ok(&self.entries[index]);
        }
        if role == DeviceRole::Control {
            if self.control_entry().is_some() {
                return Err(refused_role(id, RoleRefusal::ControlHeld));
            }
            if !self.entries[index].capabilities.control {
                return Err(refused_role(id, RoleRefusal::NotControllable));
            }
            self.entries[index].role = role;
            return Ok(&self.entries[index]);
        }
        if current_role == DeviceRole::Control {
            return Err(refused_role(id, RoleRefusal::ControlKept));
        }
        if let Some(metric) = role.metric()
            && !self.entries[index].supplies(metric)
        {
            return Err(refused_role(id, RoleRefusal::MetricMissing));
        }
        self.entries[index].role = role;
        Ok(&self.entries[index])
    }

    /// One entry in `Idle` for a device that became known. An existing id
    /// keeps its entry as it is; a `Closed` entry is terminal (DEV-05), so a
    /// new connection starts a new lifecycle and replaces it. `kind` and
    /// `rssi` are the discovery vocabulary the scan reported (BE-46).
    pub fn register(
        &mut self,
        id: DeviceId,
        name: impl Into<String>,
        role: DeviceRole,
        kind: DeviceKind,
        rssi: Option<i8>,
    ) -> &DeviceEntry {
        let name = name.into();
        if let Some(index) = self.entries.iter().position(|entry| entry.id == id) {
            if self.entries[index].state == DeviceState::Closed {
                self.entries.remove(index);
            } else {
                return &self.entries[index];
            }
        }
        self.entries.push(DeviceEntry {
            id,
            name,
            role,
            state: DeviceState::Idle,
            capabilities: Capabilities::default(),
            kind,
            rssi,
            contention: None,
            connection_limit: None,
        });
        self.entries.last().expect("just pushed")
    }

    /// Record (or clear) the Bluetooth contention observation of one device
    /// (#286). Unknown ids are ignored: only listed devices carry the note.
    pub fn set_contention(&mut self, id: &DeviceId, contention: Option<BleContention>) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| &entry.id == id) {
            entry.contention = contention;
        }
    }

    /// Record (or clear) the adapter's connection-limit sentence of one device
    /// (DEV-14, device report F4). Unknown ids are ignored: only a listed
    /// device carries the sentence.
    pub fn set_connection_limit(
        &mut self,
        id: &DeviceId,
        limit: Option<sb_domain::ConnectionLimit>,
    ) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| &entry.id == id) {
            entry.connection_limit = limit;
        }
    }

    /// Move `id` to `to` through the domain's single DEV-05 state machine and
    /// record the move in the transition log. Re-applying the current state is
    /// a no-op; an illegal move is refused with
    /// [`sb_domain::DomainError::IllegalDeviceTransition`] and leaves the
    /// entry, the log and `to` untouched.
    pub fn transition(
        &mut self,
        id: &DeviceId,
        to: DeviceState,
        at_epoch_ms: i64,
    ) -> Result<&DeviceEntry, AppError> {
        let index = self
            .entries
            .iter()
            .position(|entry| &entry.id == id)
            .ok_or_else(|| AppError::UnknownDevice(id.clone()))?;
        let from = self.entries[index].state;
        let next = from.move_to(to)?;
        if next != from {
            self.entries[index].state = next;
            self.transitions.push(DeviceTransition {
                device: id.clone(),
                from,
                to: next,
                at_epoch_ms,
            });
        }
        Ok(&self.entries[index])
    }

    /// Sync the linked devices into the registry (HR-Tracker #236, B1): every
    /// registered non-control device in `ready` or `degraded` whose id the
    /// port no longer holds a link to moves to `lost`. A chest strap that is
    /// taken off stops its notification stream without a ride poll noticing
    /// it, so the registry has to ask the port which links are still there.
    /// The control device stays with [`Self::sync_control_state`], which also
    /// follows `degraded`/`reconnecting`; only a state move the DEV-05
    /// machine allows is applied.
    pub fn sync_linked_devices(&mut self, linked: &[DeviceId], at_epoch_ms: i64) {
        let gone: Vec<DeviceId> = self
            .entries
            .iter()
            .filter(|entry| {
                entry.role != DeviceRole::Control
                    && matches!(entry.state, DeviceState::Ready | DeviceState::Degraded)
                    && !linked.contains(&entry.id)
            })
            .map(|entry| entry.id.clone())
            .collect();
        for id in gone {
            let _ = self.transition(&id, DeviceState::Lost, at_epoch_ms);
        }
    }

    /// DEV-11, DEV-13 (device report F5): a remembered device answered under a
    /// new platform address — its entry keeps its name, role, state,
    /// capabilities and signal and takes `new` as its id. An entry already
    /// registered under `new` is replaced (the remembered device is the one
    /// the operator paired); returns `false` when no entry exists under `old`.
    pub fn adopt_address(&mut self, old: &DeviceId, new: &DeviceId) -> bool {
        if old == new {
            return self.get(old).is_some();
        }
        if self.get(old).is_none() {
            return false;
        }
        self.entries.retain(|entry| &entry.id != new);
        let index = self
            .entries
            .iter()
            .position(|entry| &entry.id == old)
            .expect("the entry exists after the membership check");
        self.entries[index].id = new.clone();
        true
    }

    /// Forget one registered device (DEV-11, BE-49): move it to `closed`
    /// through the DEV-05 state machine (every state reaches `closed`; the
    /// accepted move stays in the transition log for the connection log), then
    /// take the entry out of the registry so the devices read no longer lists
    /// it. An unknown id is [`AppError::UnknownDevice`] and changes nothing.
    pub fn forget(&mut self, id: &DeviceId, at_epoch_ms: i64) -> Result<DeviceEntry, AppError> {
        self.transition(id, DeviceState::Closed, at_epoch_ms)?;
        let index = self
            .entries
            .iter()
            .position(|entry| &entry.id == id)
            .expect("the entry exists after transition");
        Ok(self.entries.remove(index))
    }

    /// Keep what a scan advertised for one peripheral (BE-46, BE-48): the name,
    /// kind and link signal are remembered for a later connect and refreshed on
    /// an entry the registry already holds. Creates no entry and moves no
    /// state.
    fn observe_candidate(&mut self, candidate: &DiscoveredTrainer) {
        match self
            .advertised
            .iter_mut()
            .find(|device| device.id == candidate.id)
        {
            Some(device) => {
                device.name = candidate.name.clone();
                device.kind = candidate.kind;
                device.rssi = candidate.rssi;
            }
            None => self.advertised.push(AdvertisedDevice {
                id: candidate.id.clone(),
                name: candidate.name.clone(),
                kind: candidate.kind,
                rssi: candidate.rssi,
            }),
        }
        // A rediscovered device carries the scan's fresh signal and kind
        // (BE-46): the scan list's SIGNAL column must not freeze at the
        // first reading.
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.id == candidate.id)
        {
            entry.kind = candidate.kind;
            entry.rssi = candidate.rssi;
        }
    }

    /// A manual scan observed these devices (BE-48, D-BLE-4): their advertised
    /// name, kind and link signal are remembered for the named pair call and
    /// refreshed on known entries. The scan connects nothing, registers no
    /// device and moves no state — nothing is picked automatically.
    pub fn observe_discovery(&mut self, found: &[DiscoveredTrainer]) {
        for candidate in found {
            self.observe_candidate(candidate);
        }
    }

    /// A scan found these devices (PLT-15). Every device's advertised name is
    /// remembered; a controllable candidate gets one entry in `Scanning` (from
    /// `Idle`, or from `Lost` when it is rediscovered after a lost link). A
    /// read-only sensor has no role until the connect answer names its metric,
    /// so it is registered when it connects.
    pub fn discovered(
        &mut self,
        found: &[DiscoveredTrainer],
        at_epoch_ms: i64,
    ) -> Result<(), AppError> {
        for candidate in found {
            self.observe_candidate(candidate);
            if !candidate.controllable {
                continue;
            }
            match self.get(&candidate.id).map(|entry| entry.state) {
                None => {
                    // A second controllable trainer discovered beside the
                    // existing control device is a measurement source only
                    // (DEV-04); the connect answer sets its measurement role.
                    let role = if self.control_entry().is_some() {
                        DeviceRole::Power
                    } else {
                        DeviceRole::Control
                    };
                    self.register(
                        candidate.id.clone(),
                        candidate.name.clone(),
                        role,
                        candidate.kind,
                        candidate.rssi,
                    );
                    self.transition(&candidate.id, DeviceState::Scanning, at_epoch_ms)?;
                }
                Some(DeviceState::Idle) | Some(DeviceState::Lost) => {
                    self.transition(&candidate.id, DeviceState::Scanning, at_epoch_ms)?;
                }
                // Ready, Connecting or Closed: the state does not change on
                // rediscovery (kind and signal were refreshed above).
                Some(_) => {}
            }
        }
        Ok(())
    }

    /// The scan is over: candidates that were not connected return to `Idle`.
    pub fn finish_scan(&mut self, at_epoch_ms: i64) -> Result<(), AppError> {
        let scanning: Vec<DeviceId> = self
            .entries
            .iter()
            .filter(|entry| entry.state == DeviceState::Scanning)
            .map(|entry| entry.id.clone())
            .collect();
        for id in scanning {
            self.transition(&id, DeviceState::Idle, at_epoch_ms)?;
        }
        Ok(())
    }

    /// The scan itself failed: candidates that were being scanned are `Lost`.
    pub fn scan_failed(&mut self, at_epoch_ms: i64) -> Result<(), AppError> {
        let scanning: Vec<DeviceId> = self
            .entries
            .iter()
            .filter(|entry| entry.state == DeviceState::Scanning)
            .map(|entry| entry.id.clone())
            .collect();
        for id in scanning {
            self.transition(&id, DeviceState::Lost, at_epoch_ms)?;
        }
        Ok(())
    }

    /// A connect answered with `capabilities`: the device is `Ready` with its
    /// role and metrics recorded.
    ///
    /// A device the registry has not seen (a sensor connected mid-ride, whose
    /// role the connect answer names) is registered first, in `Idle`, and then
    /// moves `Idle → Connecting → Ready`. A known device moves from `Idle` or
    /// `Scanning` through `Connecting` to `Ready`; a `Lost` device returns
    /// through `Reconnecting` (DEV-07); a `Closed` one starts a new lifecycle.
    pub fn connected(
        &mut self,
        id: &DeviceId,
        name: &str,
        capabilities: &Capabilities,
        at_epoch_ms: i64,
    ) -> Result<&DeviceEntry, AppError> {
        let advertised = self.advertised_device(id).cloned();
        let state = self.get(id).map(|entry| entry.state);
        let was_scanning = state == Some(DeviceState::Scanning);
        match state {
            None | Some(DeviceState::Closed) => {
                let role = self.role_for_connect(capabilities);
                let (kind, rssi) = match &advertised {
                    Some(device) => (device.kind, device.rssi),
                    None => (Self::kind_for_capabilities(capabilities), None),
                };
                self.register(id.clone(), name, role, kind, rssi);
                self.transition(id, DeviceState::Connecting, at_epoch_ms)?;
            }
            Some(DeviceState::Idle) | Some(DeviceState::Scanning) => {
                self.transition(id, DeviceState::Connecting, at_epoch_ms)?;
            }
            Some(DeviceState::Lost) => {
                self.transition(id, DeviceState::Reconnecting, at_epoch_ms)?;
            }
            Some(_) => {}
        }
        self.transition(id, DeviceState::Ready, at_epoch_ms)?;
        let index = self
            .entries
            .iter()
            .position(|entry| &entry.id == id)
            .expect("the entry exists after register/transition");
        self.entries[index].capabilities = *capabilities;
        // A link the adapter took is no limit refusal any more (DEV-14, F4).
        self.entries[index].connection_limit = None;
        if advertised.is_none() {
            // A connect with no scan before it (a remembered device or a
            // direct add) answers the kind from the capabilities the device
            // just reported (BE-46).
            self.entries[index].kind = Self::kind_for_capabilities(capabilities);
        }
        let is_trainer = capabilities.control || !capabilities.missing.is_empty();
        let another_holds_control = self.control_entry().is_some_and(|entry| &entry.id != id);
        if self.entries[index].role == DeviceRole::Control && (another_holds_control || !is_trainer)
        {
            // A discovered controllable candidate registered before its
            // capabilities were known: the control role belongs to the port's
            // trainer, so this device takes its measurement role (DEV-04).
            self.entries[index].role =
                Self::measurement_role(capabilities).unwrap_or(DeviceRole::Power);
        } else if was_scanning
            && self.entries[index].role != DeviceRole::Control
            && let Some(role) = Self::measurement_role(capabilities)
        {
            self.entries[index].role = role;
        }
        Ok(&self.entries[index])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> DeviceId {
        DeviceId::new(name)
    }

    #[test]
    fn the_registry_walks_the_dev_state_machine_from_idle_to_closed() {
        let mut registry = DeviceRegistry::new();
        registry.register(
            id("kickr"),
            "Wahoo Kickr",
            DeviceRole::Control,
            DeviceKind::Trainer,
            Some(-58),
        );

        // idle -> scanning -> connecting -> ready -> degraded -> reconnecting
        // -> lost -> closed, every step through the registry.
        for (step, to) in [
            DeviceState::Scanning,
            DeviceState::Connecting,
            DeviceState::Ready,
            DeviceState::Degraded,
            DeviceState::Reconnecting,
            DeviceState::Lost,
            DeviceState::Closed,
        ]
        .into_iter()
        .enumerate()
        {
            let entry = registry
                .transition(&id("kickr"), to, 1_000 + step as i64)
                .expect("the DEV-05 machine allows the step");
            assert_eq!(entry.state, to);
        }
        assert_eq!(
            registry.get(&id("kickr")).unwrap().state,
            DeviceState::Closed
        );
        assert!(registry.get(&id("kickr")).unwrap().state.is_terminal());
        assert_eq!(registry.transitions().len(), 7);
        assert_eq!(registry.transitions()[0].from, DeviceState::Idle);
        assert_eq!(registry.transitions()[0].to, DeviceState::Scanning);
        assert_eq!(registry.transitions()[6].to, DeviceState::Closed);
        assert_eq!(registry.transitions()[6].at_epoch_ms, 1_006);
    }

    #[test]
    fn an_illegal_transition_is_refused_and_changes_nothing() {
        let mut registry = DeviceRegistry::new();
        registry.register(
            id("kickr"),
            "Wahoo Kickr",
            DeviceRole::Control,
            DeviceKind::Trainer,
            Some(-58),
        );
        assert_eq!(registry.get(&id("kickr")).unwrap().state, DeviceState::Idle);

        // Idle may not jump straight to Ready; Closed has no way out.
        let refused = registry.transition(&id("kickr"), DeviceState::Ready, 10);
        assert!(matches!(
            refused,
            Err(AppError::Domain(
                sb_domain::DomainError::IllegalDeviceTransition {
                    from: "idle",
                    to: "ready"
                }
            ))
        ));
        assert_eq!(registry.get(&id("kickr")).unwrap().state, DeviceState::Idle);
        assert!(registry.transitions().is_empty());

        registry
            .transition(&id("kickr"), DeviceState::Scanning, 11)
            .unwrap();
        registry
            .transition(&id("kickr"), DeviceState::Connecting, 12)
            .unwrap();
        registry
            .transition(&id("kickr"), DeviceState::Ready, 13)
            .unwrap();
        registry
            .transition(&id("kickr"), DeviceState::Closed, 14)
            .unwrap();
        let refused = registry.transition(&id("kickr"), DeviceState::Ready, 15);
        assert!(refused.is_err());
        assert_eq!(
            registry.get(&id("kickr")).unwrap().state,
            DeviceState::Closed
        );
        assert_eq!(registry.transitions().len(), 4);
    }

    #[test]
    fn an_unknown_device_is_not_a_state_change() {
        let mut registry = DeviceRegistry::new();
        assert_eq!(
            registry.transition(&id("ghost"), DeviceState::Scanning, 1),
            Err(AppError::UnknownDevice(id("ghost")))
        );
        assert!(registry.is_empty());
    }

    #[test]
    fn metrics_are_the_capabilities_a_device_reported() {
        let mut registry = DeviceRegistry::new();
        let entry = registry.register(
            id("strap"),
            "Garmin HR",
            DeviceRole::HeartRate,
            DeviceKind::HeartRate,
            Some(-64),
        );
        assert!(entry.metrics().is_empty(), "no capabilities read yet");
        assert!(!entry.ready());

        let caps = Capabilities {
            control: false,
            heart_rate: true,
            power: false,
            cadence: false,
            speed: false,
            ..Capabilities::default()
        };
        let entry = registry
            .connected(&id("strap"), "Garmin HR", &caps, 5)
            .unwrap();
        assert_eq!(entry.state, DeviceState::Ready);
        assert_eq!(entry.metrics(), vec![Metric::HeartRate]);
        assert!(entry.ready());
        // The chain of the connect: idle -> connecting -> ready.
        let chain: Vec<DeviceState> = registry
            .transitions()
            .iter()
            .map(|transition| transition.to)
            .collect();
        assert_eq!(chain, vec![DeviceState::Connecting, DeviceState::Ready]);
    }

    #[test]
    fn default_roles_follow_the_metric_a_device_reports() {
        let hr = Capabilities {
            heart_rate: true,
            ..Capabilities::default()
        };
        assert_eq!(DeviceRegistry::default_role(&hr), DeviceRole::HeartRate);
        let csc = Capabilities {
            cadence: true,
            speed: true,
            ..Capabilities::default()
        };
        assert_eq!(DeviceRegistry::default_role(&csc), DeviceRole::Cadence);
        let trainer = Capabilities {
            control: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        };
        assert_eq!(DeviceRegistry::default_role(&trainer), DeviceRole::Control);
    }

    #[test]
    fn discovery_puts_kind_and_signal_on_the_entry_and_refreshes_them() {
        let mut registry = DeviceRegistry::new();
        let trainer = DiscoveredTrainer {
            id: id("kickr"),
            name: "Wahoo Kickr".into(),
            kind: DeviceKind::Trainer,
            controllable: true,
            rssi: Some(-59),
        };
        let strap = DiscoveredTrainer {
            id: id("strap"),
            name: "Garmin HR".into(),
            kind: DeviceKind::HeartRate,
            controllable: false,
            rssi: Some(-63),
        };
        registry.discovered(&[trainer, strap], 0).unwrap();
        let entry = registry.get(&id("kickr")).unwrap();
        assert_eq!(entry.kind, DeviceKind::Trainer);
        assert_eq!(entry.rssi, Some(-59));
        // A sensor has no entry yet; its discovery data is kept and lands on
        // the entry when the connect answer names its role (BE-46).
        assert!(registry.get(&id("strap")).is_none());
        assert_eq!(registry.advertised_name(&id("strap")), Some("Garmin HR"));

        // A rediscovery refreshes the signal and kind on the existing entry.
        let closer = DiscoveredTrainer {
            id: id("kickr"),
            name: "Wahoo Kickr".into(),
            kind: DeviceKind::Trainer,
            controllable: true,
            rssi: Some(-120),
        };
        registry.discovered(&[closer], 1).unwrap();
        let entry = registry.get(&id("kickr")).unwrap();
        assert_eq!(entry.kind, DeviceKind::Trainer);
        assert_eq!(entry.rssi, Some(-120));

        let strap_caps = Capabilities {
            heart_rate: true,
            ..Capabilities::default()
        };
        let entry = registry
            .connected(&id("strap"), "Garmin HR", &strap_caps, 2)
            .unwrap();
        assert_eq!(entry.role, DeviceRole::HeartRate);
        assert_eq!(entry.kind, DeviceKind::HeartRate);
        assert_eq!(entry.rssi, Some(-63));
    }

    #[test]
    fn a_connect_without_a_scan_answers_the_kind_from_the_capabilities() {
        let mut registry = DeviceRegistry::new();
        let hr = registry
            .connected(
                &id("strap"),
                "Garmin HR",
                &Capabilities {
                    heart_rate: true,
                    ..Capabilities::default()
                },
                0,
            )
            .unwrap();
        assert_eq!(hr.kind, DeviceKind::HeartRate);
        assert_eq!(hr.rssi, None, "no scan reported a signal yet");

        let power = registry
            .connected(
                &id("meter"),
                "Assioma",
                &Capabilities {
                    power: true,
                    ..Capabilities::default()
                },
                1,
            )
            .unwrap();
        assert_eq!(power.kind, DeviceKind::CyclingPower);

        let csc = registry
            .connected(
                &id("csc"),
                "CSC",
                &Capabilities {
                    cadence: true,
                    speed: true,
                    ..Capabilities::default()
                },
                2,
            )
            .unwrap();
        assert_eq!(csc.kind, DeviceKind::SpeedCadence);

        let read_only_trainer = registry
            .connected(
                &id("kicker"),
                "Kicker",
                &Capabilities {
                    power: true,
                    missing: sb_ports::MissingCharacteristics::CONTROL_POINT,
                    ..Capabilities::default()
                },
                3,
            )
            .unwrap();
        assert_eq!(read_only_trainer.kind, DeviceKind::Trainer);
    }

    #[test]
    fn every_device_role_names_its_discovery_kind() {
        assert_eq!(
            DeviceRegistry::kind_for_role(DeviceRole::Control),
            DeviceKind::Trainer
        );
        assert_eq!(
            DeviceRegistry::kind_for_role(DeviceRole::HeartRate),
            DeviceKind::HeartRate
        );
        assert_eq!(
            DeviceRegistry::kind_for_role(DeviceRole::Power),
            DeviceKind::CyclingPower
        );
        assert_eq!(
            DeviceRegistry::kind_for_role(DeviceRole::Cadence),
            DeviceKind::SpeedCadence
        );
        assert_eq!(
            DeviceRegistry::kind_for_role(DeviceRole::Speed),
            DeviceKind::SpeedCadence
        );
    }

    #[test]
    fn forgetting_a_device_closes_it_through_the_machine_and_removes_the_entry() {
        let mut registry = DeviceRegistry::new();
        registry
            .connected(
                &id("kickr"),
                "Wahoo Kickr",
                &Capabilities {
                    control: true,
                    ..Capabilities::default()
                },
                1,
            )
            .unwrap();
        registry
            .connected(
                &id("strap"),
                "Garmin HR",
                &Capabilities {
                    heart_rate: true,
                    ..Capabilities::default()
                },
                2,
            )
            .unwrap();

        let removed = registry
            .forget(&id("kickr"), 3)
            .expect("the trainer is forgotten");
        assert_eq!(removed.id, id("kickr"));
        assert_eq!(
            removed.state,
            DeviceState::Closed,
            "taken out through closed"
        );
        assert!(
            registry.get(&id("kickr")).is_none(),
            "gone from the devices read"
        );
        assert!(
            registry.get(&id("strap")).is_some(),
            "the other device stays"
        );
        let last = registry.transitions().last().expect("the close was logged");
        assert_eq!(last.device, id("kickr"));
        assert_eq!(last.from, DeviceState::Ready);
        assert_eq!(last.to, DeviceState::Closed);
        assert_eq!(last.at_epoch_ms, 3);

        assert_eq!(
            registry.forget(&id("ghost"), 4),
            Err(AppError::UnknownDevice(id("ghost")))
        );
    }

    #[test]
    fn a_device_holds_a_live_link_only_in_a_connected_state() {
        let mut registry = DeviceRegistry::new();
        let caps = Capabilities {
            control: true,
            ..Capabilities::default()
        };
        let entry = registry
            .connected(&id("kickr"), "Wahoo Kickr", &caps, 1)
            .unwrap();
        assert!(entry.connected(), "ready is connected");
        assert!(
            !DeviceEntry {
                state: DeviceState::Idle,
                ..entry.clone()
            }
            .connected()
        );
        assert!(
            !DeviceEntry {
                state: DeviceState::Lost,
                ..entry.clone()
            }
            .connected()
        );
        assert!(
            !DeviceEntry {
                state: DeviceState::Closed,
                ..entry.clone()
            }
            .connected()
        );
        for state in [
            DeviceState::Connecting,
            DeviceState::Degraded,
            DeviceState::Reconnecting,
        ] {
            assert!(
                DeviceEntry {
                    state,
                    ..entry.clone()
                }
                .connected()
            );
        }
    }

    #[test]
    fn the_linked_sync_marks_gone_sensors_lost_and_leaves_control_and_linked_ones_alone() {
        let mut registry = DeviceRegistry::new();
        let trainer = Capabilities {
            control: true,
            ..Capabilities::default()
        };
        let strap = Capabilities {
            heart_rate: true,
            ..Capabilities::default()
        };
        registry
            .connected(&id("kickr"), "Wahoo Kickr", &trainer, 1)
            .unwrap();
        registry
            .connected(&id("strap"), "HRM-Pro Plus:123456", &strap, 1)
            .unwrap();
        registry
            .connected(&id("meter"), "Assioma Duo", &strap, 1)
            .unwrap();
        registry.register(
            id("idle"),
            "Idle Sensor",
            DeviceRole::HeartRate,
            DeviceKind::HeartRate,
            None,
        );

        // The strap link is gone, the meter is still linked, the trainer is
        // the control device and the idle sensor never claimed a link.
        registry.sync_linked_devices(&[id("kickr"), id("meter")], 2);
        assert_eq!(
            registry.get(&id("strap")).unwrap().state,
            DeviceState::Lost,
            "a ready sensor whose link is gone reads lost"
        );
        assert_eq!(
            registry.get(&id("meter")).unwrap().state,
            DeviceState::Ready
        );
        assert_eq!(
            registry.get(&id("kickr")).unwrap().state,
            DeviceState::Ready,
            "the control device stays with its own sync"
        );
        assert_eq!(registry.get(&id("idle")).unwrap().state, DeviceState::Idle);
        let logged = registry.transitions().last().unwrap();
        assert_eq!(
            (logged.device.clone(), logged.from, logged.to),
            (id("strap"), DeviceState::Ready, DeviceState::Lost)
        );

        // A degraded sensor whose link is gone is marked lost too.
        registry
            .connected(&id("strap"), "HRM-Pro Plus:123456", &strap, 3)
            .unwrap();
        registry
            .transition(&id("strap"), DeviceState::Degraded, 4)
            .unwrap();
        registry.sync_linked_devices(&[id("kickr"), id("meter")], 5);
        assert_eq!(registry.get(&id("strap")).unwrap().state, DeviceState::Lost);
    }
}
