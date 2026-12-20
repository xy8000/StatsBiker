//! The simulator itself: a deterministic `TrainerPort` with scripted faults.
//!
//! No thread, no clock, no file, no socket. Every value it produces is either
//! configuration or a function of how many calls it has seen, so the same
//! sequence of port calls always produces the same samples and the same
//! errors on every machine.

use std::collections::VecDeque;
use std::time::Duration;

use sb_domain::{DeviceId, DeviceState, Metric, Millis, ResistancePercent, SourceId, Watt};
use sb_ports::{
    Ack, Capabilities, DiscoveredTrainer, MissingCharacteristic, MissingCharacteristics, PortError,
    READ_ONLY_TRAINER_REASON, SampleTick, TrainerPort,
};

/// The id the simulator advertises unless configured otherwise.
pub const DEFAULT_DEVICE_ID: &str = "sim-trainer";

/// The display name the simulator advertises.
pub const DEFAULT_NAME: &str = "Sim Trainer";

/// Deterministic cadence in the default profile (rpm).
pub const DEFAULT_CADENCE_RPM: u8 = 90;

/// Deterministic heart rate in the default profile (bpm).
pub const DEFAULT_HEART_RATE_BPM: u8 = 140;

/// Deterministic RSSI values in dBm the simulator advertises (BE-46): fixed
/// constants, not measurements, so a scan is reproducible on every machine.
pub const TRAINER_RSSI_DBM: i8 = -58;
pub const HEART_RATE_RSSI_DBM: i8 = -62;
pub const CYCLING_POWER_RSSI_DBM: i8 = -66;
pub const SPEED_CADENCE_RSSI_DBM: i8 = -70;

/// Simulated time between two samples (ms): 1 Hz, like the real FTMS stream.
pub const SAMPLE_INTERVAL_MS: i64 = 1_000;

/// One of the fault modes NFR-26 requires the simulator to cover.
///
/// Faults are queued in order and consumed by the port call that can carry
/// them: [`Fault::Connect`] by the next `connect`, the others by the next
/// `poll_sample` (in queue order, so a script can plant a delay after two
/// good samples). A leading [`Fault::Connect`] never blocks `poll_sample`, and
/// a leading poll fault never blocks `connect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// `connect` fails as if the peripheral never answered.
    Connect,
    /// The next sample is late by `ms`; `poll_sample` returns `Ok(None)` and
    /// the following sample carries the delayed timestamp.
    Delay { ms: u64 },
    /// The next notification is corrupt and dropped at the parser, so
    /// `poll_sample` returns `Ok(None)` for that slot (as the BLE adapter does
    /// for a truncated Indoor Bike Data frame).
    Malformed,
    /// The link drops: the next `poll_sample` returns `Disconnected` and the
    /// state machine moves to `Lost`.
    Drop,
    /// The platform revokes Bluetooth permission: the next `poll_sample`
    /// returns `Unavailable` and the state machine moves to `Lost`.
    PermissionLoss,
}

/// What a simulated sensor reports (DEV-02, BE-13).
///
/// The simulator advertises it beside the trainer, discovers it read-only and
/// delivers its reading through `poll_sample` under
/// `SourceId(sensor, metric)` — so the sensor path runs in CI with no radio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimSensorKind {
    /// Heart rate strap: `SourceId(sensor, HeartRate)`.
    HeartRate { bpm: u8 },
    /// Cycling power meter: `SourceId(sensor, Power)`.
    Power { watts: u16 },
    /// Cycling speed and cadence sensor: alternating
    /// `SourceId(sensor, Cadence)` and `SourceId(sensor, Speed)` ticks.
    SpeedCadence { cadence_rpm: u8, speed_kmh: u16 },
}

impl SimSensorKind {
    fn name(self) -> &'static str {
        match self {
            Self::HeartRate { .. } => "Sim Heart Rate",
            Self::Power { .. } => "Sim Power",
            Self::SpeedCadence { .. } => "Sim Speed & Cadence",
        }
    }

    /// The discovery vocabulary kind of this sensor (BE-46, A-BLE-3).
    fn device_kind(self) -> sb_ports::DeviceKind {
        match self {
            Self::HeartRate { .. } => sb_ports::DeviceKind::HeartRate,
            Self::Power { .. } => sb_ports::DeviceKind::CyclingPower,
            Self::SpeedCadence { .. } => sb_ports::DeviceKind::SpeedCadence,
        }
    }

    /// The deterministic RSSI this sensor advertises (BE-46).
    fn rssi_dbm(self) -> i8 {
        match self {
            Self::HeartRate { .. } => HEART_RATE_RSSI_DBM,
            Self::Power { .. } => CYCLING_POWER_RSSI_DBM,
            Self::SpeedCadence { .. } => SPEED_CADENCE_RSSI_DBM,
        }
    }

    /// A sensor is read-only: `control` is false on every kind.
    fn capabilities(self) -> Capabilities {
        match self {
            Self::HeartRate { .. } => Capabilities {
                heart_rate: true,
                ..Capabilities::default()
            },
            Self::Power { .. } => Capabilities {
                power: true,
                ..Capabilities::default()
            },
            Self::SpeedCadence { .. } => Capabilities {
                cadence: true,
                speed: true,
                ..Capabilities::default()
            },
        }
    }
}

#[derive(Debug, Clone)]
struct SimSensor {
    id: DeviceId,
    kind: SimSensorKind,
    connected: bool,
    /// Speed/cadence sensors emit two ticks; this picks the next one.
    cadence_next: bool,
}

impl SimSensor {
    fn tick(&mut self, at: Millis) -> SampleTick {
        match self.kind {
            SimSensorKind::HeartRate { bpm } => SampleTick {
                source: SourceId::new(self.id.clone(), Metric::HeartRate),
                at,
                power: None,
                cadence_rpm: None,
                heart_rate_bpm: Some(bpm),
                speed_kmh: None,
            },
            SimSensorKind::Power { watts } => SampleTick {
                source: SourceId::new(self.id.clone(), Metric::Power),
                at,
                power: Some(Watt::saturating(watts)),
                cadence_rpm: None,
                heart_rate_bpm: None,
                speed_kmh: None,
            },
            SimSensorKind::SpeedCadence {
                cadence_rpm,
                speed_kmh,
            } => {
                if self.cadence_next {
                    self.cadence_next = false;
                    SampleTick {
                        source: SourceId::new(self.id.clone(), Metric::Cadence),
                        at,
                        power: None,
                        cadence_rpm: Some(cadence_rpm),
                        heart_rate_bpm: None,
                        speed_kmh: None,
                    }
                } else {
                    self.cadence_next = true;
                    SampleTick {
                        source: SourceId::new(self.id.clone(), Metric::Speed),
                        at,
                        power: None,
                        cadence_rpm: None,
                        heart_rate_bpm: None,
                        speed_kmh: Some(speed_kmh),
                    }
                }
            }
        }
    }
}

/// A deterministic trainer behind [`TrainerPort`].
///
/// Construction is the only place configuration happens; a running simulator
/// then reacts only to port calls, which keeps tests reproducible.
#[derive(Debug, Clone)]
pub struct SimTrainer {
    id: DeviceId,
    name: String,
    capabilities: Capabilities,
    cadence_rpm: u8,
    heart_rate_bpm: u8,
    state: DeviceState,
    target: Option<Watt>,
    writes: Vec<Watt>,
    /// Every manual resistance command the trainer accepted, in write order
    /// (WKT-26, BE-22): the free ride's `RESISTANCE n %` writes.
    resistance_writes: Vec<ResistancePercent>,
    next_at_ms: i64,
    faults: VecDeque<Fault>,
    sensors: Vec<SimSensor>,
    trainer_connected: bool,
    next_source: usize,
}

impl SimTrainer {
    /// A controllable, connected-ready simulator with the default profile:
    /// 90 rpm, 140 bpm, 1 W sample cadence, no scripted fault.
    pub fn new() -> Self {
        Self {
            id: DeviceId::new(DEFAULT_DEVICE_ID),
            name: DEFAULT_NAME.into(),
            capabilities: Capabilities {
                control: true,
                simulation: true,
                resistance: true,
                power: true,
                cadence: true,
                ..Capabilities::default()
            },
            cadence_rpm: DEFAULT_CADENCE_RPM,
            heart_rate_bpm: DEFAULT_HEART_RATE_BPM,
            state: DeviceState::Idle,
            target: None,
            writes: Vec::new(),
            resistance_writes: Vec::new(),
            next_at_ms: 0,
            faults: VecDeque::new(),
            sensors: Vec::new(),
            trainer_connected: false,
            next_source: 0,
        }
    }

    /// Advertise a different device id (the shell reads it from configuration).
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = DeviceId::new(id);
        self
    }

    /// Advertise a different display name.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Fix the heart-rate and cadence values the samples carry.
    pub fn with_profile(mut self, cadence_rpm: u8, heart_rate_bpm: u8) -> Self {
        self.cadence_rpm = cadence_rpm;
        self.heart_rate_bpm = heart_rate_bpm;
        self
    }

    /// Start with different capabilities (e.g. a read-only trainer with no
    /// control point, DEV-01).
    pub fn with_capabilities(mut self, capabilities: Capabilities) -> Self {
        self.capabilities = capabilities;
        self
    }

    /// The read-only trainer variant of DEV-01 / BE-14: it advertises FTMS
    /// without Control Point, so `control` is false with
    /// `missing.contains(MissingCharacteristics::CONTROL_POINT)`, the labelled
    /// reason is [`Capabilities::read_only_reason`], ERG and resistance
    /// targets are refused and recordings still flow.
    pub fn read_only() -> Self {
        Self::new().with_capabilities(Capabilities {
            control: false,
            simulation: false,
            resistance: false,
            power: true,
            cadence: true,
            missing: MissingCharacteristics::CONTROL_POINT,
            ..Capabilities::default()
        })
    }

    /// Queue faults; they are consumed in order by the calls described on
    /// [`Fault`].
    pub fn with_faults<I: IntoIterator<Item = Fault>>(mut self, faults: I) -> Self {
        self.faults = faults.into_iter().collect();
        self
    }

    /// Advertise one sensor beside the trainer (DEV-02, BE-13). It is
    /// discovered read-only and connects independently of the trainer.
    pub fn with_sensor(mut self, id: impl Into<String>, kind: SimSensorKind) -> Self {
        self.sensors.push(SimSensor {
            id: DeviceId::new(id),
            kind,
            connected: false,
            cadence_next: true,
        });
        self
    }

    /// Queue one more fault while the simulator is running: a test can let the
    /// link stay healthy for a while and then script a drop (BE-10).
    pub fn script_fault(&mut self, fault: Fault) {
        self.faults.push_back(fault);
    }

    /// The target currently accepted by the trainer, if any.
    pub fn target(&self) -> Option<Watt> {
        self.target
    }

    /// Every target the trainer accepted, in order — what NFR-39/NFR-48's
    /// single-writer assertions later log against.
    pub fn writes(&self) -> &[Watt] {
        &self.writes
    }

    /// Every accepted manual resistance command, in write order (WKT-26,
    /// BE-22): empty until a free ride sets its resistance.
    pub fn resistance_writes(&self) -> &[ResistancePercent] {
        &self.resistance_writes
    }

    /// How many scripted faults are still queued.
    pub fn queued_faults(&self) -> usize {
        self.faults.len()
    }

    fn require_ready(&self) -> Result<(), PortError> {
        if self.state == DeviceState::Ready && self.any_connected() {
            Ok(())
        } else {
            Err(PortError::Disconnected("sim: not connected".into()))
        }
    }

    /// Reads need any ready link; writes need the trainer link only.
    fn require_trainer(&self) -> Result<(), PortError> {
        self.require_ready()?;
        if self.trainer_connected {
            Ok(())
        } else {
            Err(PortError::Disconnected("sim: no trainer connected".into()))
        }
    }

    fn any_connected(&self) -> bool {
        self.trainer_connected || self.sensors.iter().any(|sensor| sensor.connected)
    }

    /// Whether a trainer link is actually there: a ready port with the
    /// trainer connected. A dropped link (`Fault::Drop`, `PermissionLoss`)
    /// leaves the port `Lost`, so the link counts as absent.
    fn trainer_link_ready(&self) -> bool {
        self.state == DeviceState::Ready && self.trainer_connected
    }

    /// The labelled DEV-01 refusal of a control write on a read-only trainer.
    fn read_only_error(&self) -> PortError {
        PortError::Unsupported(
            self.capabilities
                .read_only_reason()
                .unwrap_or(READ_ONLY_TRAINER_REASON),
        )
    }

    fn pop_poll_fault(&mut self) -> Option<Fault> {
        if matches!(self.faults.front(), Some(Fault::Connect)) {
            return None;
        }
        self.faults.pop_front()
    }

    /// The next reading in the deterministic round-robin over the connected
    /// devices: the trainer first, then the sensors in the order they were
    /// configured. With no sensor connected this is always the trainer tick.
    fn next_tick(&mut self, at: Millis) -> Option<SampleTick> {
        let active = usize::from(self.trainer_connected)
            + self
                .sensors
                .iter()
                .filter(|sensor| sensor.connected)
                .count();
        if active == 0 {
            return None;
        }
        let slot = self.next_source % active;
        self.next_source = (slot + 1) % active;

        let mut index = 0usize;
        if self.trainer_connected {
            if index == slot {
                return Some(SampleTick {
                    source: SourceId::new(self.id.clone(), Metric::Power),
                    at,
                    power: self.target,
                    cadence_rpm: Some(self.cadence_rpm),
                    heart_rate_bpm: Some(self.heart_rate_bpm),
                    speed_kmh: None,
                });
            }
            index += 1;
        }
        for sensor in self.sensors.iter_mut().filter(|sensor| sensor.connected) {
            if index == slot {
                return Some(sensor.tick(at));
            }
            index += 1;
        }
        None
    }
}

impl Default for SimTrainer {
    fn default() -> Self {
        Self::new()
    }
}

impl TrainerPort for SimTrainer {
    fn scan(&mut self, _timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        // Deterministic: no sleeping for the scan window, one advertised trainer
        // followed by the configured sensors. The kind and the RSSI are fixed
        // constants, not a measurement (BE-46).
        self.state = DeviceState::Idle;
        let mut found = vec![DiscoveredTrainer {
            id: self.id.clone(),
            name: self.name.clone(),
            kind: sb_ports::DeviceKind::Trainer,
            controllable: self.capabilities.control,
            rssi: Some(TRAINER_RSSI_DBM),
        }];
        for sensor in &self.sensors {
            found.push(DiscoveredTrainer {
                id: sensor.id.clone(),
                name: sensor.kind.name().into(),
                kind: sensor.kind.device_kind(),
                controllable: false,
                rssi: Some(sensor.kind.rssi_dbm()),
            });
        }
        Ok(found)
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        if matches!(self.faults.front(), Some(Fault::Connect)) {
            self.faults.pop_front();
            self.state = DeviceState::Lost;
            return Err(PortError::Disconnected("sim: connect failed".into()));
        }
        if *id == self.id {
            self.state = DeviceState::Ready;
            self.trainer_connected = true;
            self.target = None;
            self.next_at_ms = 0;
            return Ok(self.capabilities);
        }
        if let Some(sensor) = self.sensors.iter_mut().find(|sensor| sensor.id == *id) {
            // A sensor connects independently of the trainer: the trainer link,
            // its target and its sample clock stay as they are.
            sensor.connected = true;
            sensor.cadence_next = true;
            self.state = DeviceState::Ready;
            return Ok(sensor.kind.capabilities());
        }
        self.state = DeviceState::Lost;
        Err(PortError::NotFound(id.to_string()))
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.require_trainer()?;
        if !self.capabilities.control {
            return Err(self.read_only_error());
        }
        Ok(())
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        self.require_trainer()?;
        if !self.capabilities.control {
            return Err(self.read_only_error());
        }
        self.target = Some(target);
        self.writes.push(target);
        Ok(Ack {
            at: Millis::from_millis(self.next_at_ms),
        })
    }

    fn release(&mut self) -> Result<(), PortError> {
        // Release is idempotent where there is nothing to release (WKT-18,
        // DEV-08): with no trainer link — never connected, a sensor-only
        // session, disconnected or a lost link — the call succeeds without a
        // write, so the ERG → SIM switch works while the trainer is away.
        // A linked trainer still answers: a read-only one refuses with its
        // labelled reason (DEV-01).
        if !self.trainer_link_ready() {
            return Ok(());
        }
        if !self.capabilities.control {
            return Err(self.read_only_error());
        }
        self.target = None;
        Ok(())
    }

    fn set_resistance(&mut self, percent: ResistancePercent) -> Result<Ack, PortError> {
        self.require_trainer()?;
        if !self.capabilities.control {
            return Err(self.read_only_error());
        }
        if !self.capabilities.resistance {
            return Err(PortError::Unsupported(
                MissingCharacteristic::TargetResistance.reason(),
            ));
        }
        self.resistance_writes.push(percent);
        Ok(Ack {
            at: Millis::from_millis(self.next_at_ms),
        })
    }

    fn state(&self) -> DeviceState {
        self.state
    }

    fn poll_sample(&mut self, _wait: Duration) -> Result<Option<SampleTick>, PortError> {
        self.require_ready()?;
        if let Some(fault) = self.pop_poll_fault() {
            match fault {
                Fault::Connect => {}
                Fault::Delay { ms } => {
                    self.next_at_ms = self
                        .next_at_ms
                        .saturating_add(i64::try_from(ms).unwrap_or(i64::MAX));
                    return Ok(None);
                }
                Fault::Malformed => {
                    // The corrupt frame occupied a 1 Hz slot and was dropped.
                    self.next_at_ms = self.next_at_ms.saturating_add(SAMPLE_INTERVAL_MS);
                    return Ok(None);
                }
                Fault::Drop => {
                    self.state = DeviceState::Lost;
                    return Err(PortError::Disconnected("sim: link dropped".into()));
                }
                Fault::PermissionLoss => {
                    self.state = DeviceState::Lost;
                    return Err(PortError::Unavailable("sim: permission lost"));
                }
            }
        }
        let at = Millis::from_millis(self.next_at_ms);
        let tick = self
            .next_tick(at)
            .ok_or_else(|| PortError::Disconnected("sim: not connected".into()))?;
        self.next_at_ms = self.next_at_ms.saturating_add(SAMPLE_INTERVAL_MS);
        Ok(Some(tick))
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.state = DeviceState::Closed;
        self.target = None;
        self.trainer_connected = false;
        self.next_source = 0;
        for sensor in &mut self.sensors {
            sensor.connected = false;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::MissingCharacteristic;

    fn watt(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    fn connected(sim: &mut SimTrainer) {
        let found = sim.scan(Duration::ZERO).unwrap();
        let caps = sim.connect(&found[0].id).unwrap();
        assert!(caps.control);
        sim.request_control().unwrap();
    }

    #[test]
    fn accepts_a_target_and_produces_deterministic_samples() {
        let mut sim = SimTrainer::new();
        connected(&mut sim);

        let ack = sim.set_target(watt(200)).unwrap();
        assert_eq!(ack, Ack { at: Millis::ZERO });
        assert_eq!(sim.target(), Some(watt(200)));
        assert_eq!(sim.writes(), &[watt(200)]);

        let first = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(first.at, Millis::ZERO);
        assert_eq!(first.power, Some(watt(200)));
        assert_eq!(first.cadence_rpm, Some(DEFAULT_CADENCE_RPM));
        assert_eq!(first.heart_rate_bpm, Some(DEFAULT_HEART_RATE_BPM));
        assert_eq!(
            first.source,
            SourceId::new(DeviceId::new(DEFAULT_DEVICE_ID), Metric::Power)
        );

        let second = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(second.at, Millis::from_millis(SAMPLE_INTERVAL_MS));
        assert_eq!(second.power, Some(watt(200)));

        // Same call sequence, same values: no clock, no randomness.
        let mut twin = SimTrainer::new();
        connected(&mut twin);
        twin.set_target(watt(200)).unwrap();
        let b = twin.poll_sample(Duration::ZERO).unwrap().unwrap();
        let b2 = twin.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(b, first);
        assert_eq!(b2, second);
    }

    #[test]
    fn samples_follow_a_new_target_from_the_next_tick() {
        let mut sim = SimTrainer::new();
        connected(&mut sim);

        sim.set_target(watt(200)).unwrap();
        let before = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(before.power, Some(watt(200)));

        // Ack carries the simulated clock, so a test can order writes.
        let ack = sim.set_target(watt(150)).unwrap();
        assert_eq!(
            ack,
            Ack {
                at: Millis::from_millis(SAMPLE_INTERVAL_MS)
            }
        );

        let after = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(after.at, Millis::from_millis(SAMPLE_INTERVAL_MS));
        assert_eq!(after.power, Some(watt(150)));
        assert_eq!(sim.writes(), &[watt(200), watt(150)]);
    }

    #[test]
    fn a_configured_profile_is_what_the_samples_carry() {
        let mut sim = SimTrainer::new()
            .with_id("sim-2")
            .with_name("Rig sim")
            .with_profile(82, 131);
        let found = sim.scan(Duration::ZERO).unwrap();
        assert_eq!(found[0].id, DeviceId::new("sim-2"));
        assert_eq!(found[0].name, "Rig sim");
        sim.connect(&found[0].id).unwrap();
        sim.set_target(watt(210)).unwrap();

        let tick = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(tick.source.device, DeviceId::new("sim-2"));
        assert_eq!(tick.power, Some(watt(210)));
        assert_eq!(tick.cadence_rpm, Some(82));
        assert_eq!(tick.heart_rate_bpm, Some(131));
    }

    #[test]
    fn power_is_absent_until_a_target_is_accepted_and_after_release() {
        let mut sim = SimTrainer::new();
        connected(&mut sim);

        let idle = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(idle.power, None);
        assert_eq!(idle.cadence_rpm, Some(DEFAULT_CADENCE_RPM));
        assert_eq!(idle.heart_rate_bpm, Some(DEFAULT_HEART_RATE_BPM));

        sim.set_target(watt(180)).unwrap();
        sim.release().unwrap();
        let released = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(released.power, None);
        assert_eq!(sim.target(), None);
    }

    #[test]
    fn a_read_only_trainer_is_discovered_as_read_only_and_refuses_targets() {
        let mut sim = SimTrainer::read_only();
        let found = sim.scan(Duration::ZERO).unwrap();
        assert!(!found[0].controllable);
        let caps = sim.connect(&found[0].id).unwrap();
        assert!(!caps.control, "DEV-01: read-only label is control = false");
        assert!(
            caps.missing.contains(MissingCharacteristics::CONTROL_POINT),
            "the missing Control Point is named"
        );
        assert_eq!(
            caps.read_only_reason(),
            Some(MissingCharacteristic::ControlPoint.reason())
        );

        assert_eq!(
            sim.request_control(),
            Err(PortError::Unsupported(
                MissingCharacteristic::ControlPoint.reason()
            ))
        );
        assert_eq!(
            sim.set_target(watt(200)),
            Err(PortError::Unsupported(
                MissingCharacteristic::ControlPoint.reason()
            )),
            "a control write is refused with the labelled reason, not a device code"
        );
        assert_eq!(
            sim.release(),
            Err(PortError::Unsupported(
                MissingCharacteristic::ControlPoint.reason()
            ))
        );
        assert!(sim.writes().is_empty(), "no write reached the trainer");
        let tick = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(tick.power, None);
        assert_eq!(tick.cadence_rpm, Some(DEFAULT_CADENCE_RPM));
        assert!(
            tick.cadence_rpm.is_some() || tick.power.is_some(),
            "recording stays allowed on a read-only trainer (DEV-01)"
        );
    }

    #[test]
    fn connects_only_to_the_advertised_device() {
        let mut sim = SimTrainer::new();
        let err = sim.connect(&DeviceId::new("someone-else")).unwrap_err();
        assert_eq!(err, PortError::NotFound("someone-else".into()));
        assert_eq!(sim.state(), DeviceState::Lost);
    }

    #[test]
    fn writes_and_samples_require_a_ready_device() {
        let mut sim = SimTrainer::new();
        assert!(matches!(
            sim.set_target(watt(200)),
            Err(PortError::Disconnected(_))
        ));
        assert!(matches!(
            sim.poll_sample(Duration::ZERO),
            Err(PortError::Disconnected(_))
        ));
        connected(&mut sim);
        sim.disconnect().unwrap();
        assert_eq!(sim.state(), DeviceState::Closed);
        assert!(matches!(
            sim.set_target(watt(200)),
            Err(PortError::Disconnected(_))
        ));
    }

    #[test]
    fn a_scripted_connect_fault_fails_once_and_then_recovers() {
        let mut sim = SimTrainer::new().with_faults([Fault::Connect]);
        let id = DeviceId::new(DEFAULT_DEVICE_ID);
        assert_eq!(
            sim.connect(&id),
            Err(PortError::Disconnected("sim: connect failed".into()))
        );
        assert_eq!(sim.state(), DeviceState::Lost);
        assert_eq!(sim.queued_faults(), 0);

        sim.connect(&id).unwrap();
        assert_eq!(sim.state(), DeviceState::Ready);
    }

    #[test]
    fn a_scripted_delay_returns_none_then_a_late_sample() {
        let mut sim = SimTrainer::new().with_faults([Fault::Delay { ms: 500 }]);
        connected(&mut sim);
        sim.set_target(watt(200)).unwrap();

        assert_eq!(sim.poll_sample(Duration::ZERO).unwrap(), None);
        let late = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(late.at, Millis::from_millis(500));
        assert_eq!(late.power, Some(watt(200)));
        let next = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(next.at, Millis::from_millis(1_500));
    }

    #[test]
    fn a_malformed_frame_is_dropped_and_the_stream_continues() {
        let mut sim = SimTrainer::new().with_faults([Fault::Malformed]);
        connected(&mut sim);
        sim.set_target(watt(200)).unwrap();

        assert_eq!(sim.poll_sample(Duration::ZERO).unwrap(), None);
        let next = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(next.at, Millis::from_millis(SAMPLE_INTERVAL_MS));
        assert_eq!(next.power, Some(watt(200)));
        assert_eq!(sim.state(), DeviceState::Ready);
    }

    #[test]
    fn a_scripted_drop_loses_the_link_and_stays_lost() {
        let mut sim = SimTrainer::new().with_faults([Fault::Drop]);
        connected(&mut sim);
        sim.set_target(watt(200)).unwrap();

        let err = sim.poll_sample(Duration::ZERO).unwrap_err();
        assert!(matches!(err, PortError::Disconnected(_)));
        assert_eq!(sim.state(), DeviceState::Lost);
        assert!(matches!(
            sim.poll_sample(Duration::ZERO),
            Err(PortError::Disconnected(_))
        ));
    }

    #[test]
    fn a_scripted_permission_loss_is_permanent_and_loses_the_link() {
        let mut sim = SimTrainer::new().with_faults([Fault::PermissionLoss]);
        connected(&mut sim);
        sim.set_target(watt(200)).unwrap();

        let err = sim.poll_sample(Duration::ZERO).unwrap_err();
        assert_eq!(err, PortError::Unavailable("sim: permission lost"));
        assert!(err.is_permanent());
        assert_eq!(sim.state(), DeviceState::Lost);
        assert!(matches!(
            sim.poll_sample(Duration::ZERO),
            Err(PortError::Disconnected(_))
        ));
    }

    #[test]
    fn poll_faults_fire_in_the_scripted_order() {
        let mut sim = SimTrainer::new().with_faults([Fault::Delay { ms: 250 }, Fault::Malformed]);
        connected(&mut sim);
        sim.set_target(watt(200)).unwrap();

        assert_eq!(sim.poll_sample(Duration::ZERO).unwrap(), None); // delayed
        assert_eq!(sim.poll_sample(Duration::ZERO).unwrap(), None); // malformed
        let first = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(first.at, Millis::from_millis(250 + SAMPLE_INTERVAL_MS));
        assert_eq!(first.power, Some(watt(200)));
    }

    #[test]
    fn a_connect_fault_and_a_later_poll_fault_fire_in_order() {
        let mut sim = SimTrainer::new().with_faults([Fault::Connect, Fault::Malformed]);
        let id = DeviceId::new(DEFAULT_DEVICE_ID);
        assert_eq!(
            sim.connect(&id),
            Err(PortError::Disconnected("sim: connect failed".into()))
        );
        sim.connect(&id).unwrap();
        sim.set_target(watt(200)).unwrap();

        // The remaining malformed fault is on the poll path.
        assert_eq!(sim.poll_sample(Duration::ZERO).unwrap(), None);
        let tick = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(tick.at, Millis::from_millis(SAMPLE_INTERVAL_MS));
    }

    #[test]
    fn scan_advertises_configured_sensors_behind_the_trainer_and_read_only() {
        let mut sim = SimTrainer::new()
            .with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 152 })
            .with_sensor("sim-power", SimSensorKind::Power { watts: 240 });
        let found = sim.scan(Duration::ZERO).unwrap();
        assert_eq!(found.len(), 3, "the trainer, the strap and the power meter");
        assert_eq!(found[0].id, DeviceId::new(DEFAULT_DEVICE_ID));
        assert!(found[0].controllable);
        assert_eq!(found[1].id, DeviceId::new("sim-hr"));
        assert_eq!(found[1].name, "Sim Heart Rate");
        assert!(!found[1].controllable);
        assert_eq!(found[2].id, DeviceId::new("sim-power"));
        assert_eq!(found[2].name, "Sim Power");
        assert!(!found[2].controllable);
    }

    #[test]
    fn a_sensor_connects_beside_the_trainer_and_takes_no_setpoint() {
        let mut sim =
            SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 152 });
        connected(&mut sim);
        sim.set_target(watt(200)).unwrap();

        let caps = sim.connect(&DeviceId::new("sim-hr")).unwrap();
        assert!(!caps.control, "a sensor is read-only");
        assert!(!caps.simulation);
        assert_eq!(sim.state(), DeviceState::Ready);

        // The trainer link is untouched: target, control and writes stand.
        assert_eq!(sim.target(), Some(watt(200)));
        sim.request_control().unwrap();
        sim.set_target(watt(210)).unwrap();
        assert_eq!(sim.writes(), &[watt(200), watt(210)]);

        // The devices are served round-robin, each under its own
        // SourceId(device, metric).
        let trainer_tick = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(
            trainer_tick.source,
            SourceId::new(DeviceId::new(DEFAULT_DEVICE_ID), Metric::Power)
        );
        assert_eq!(trainer_tick.power, Some(watt(210)));
        assert_eq!(trainer_tick.speed_kmh, None);

        let strap_tick = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(
            strap_tick.source,
            SourceId::new(DeviceId::new("sim-hr"), Metric::HeartRate)
        );
        assert_eq!(strap_tick.heart_rate_bpm, Some(152));
        assert_eq!(strap_tick.power, None);
        assert_eq!(strap_tick.cadence_rpm, None);
        assert_eq!(strap_tick.speed_kmh, None);
    }

    #[test]
    fn a_sensor_only_session_reads_without_a_trainer_and_refuses_targets() {
        let mut sim = SimTrainer::new()
            .with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 152 })
            .with_sensor(
                "sim-csc",
                SimSensorKind::SpeedCadence {
                    cadence_rpm: 88,
                    speed_kmh: 34,
                },
            );
        let found = sim.scan(Duration::ZERO).unwrap();
        assert!(!sim.connect(&found[1].id).unwrap().control);
        assert!(!sim.connect(&found[2].id).unwrap().control);
        assert_eq!(sim.state(), DeviceState::Ready);

        assert!(matches!(
            sim.request_control(),
            Err(PortError::Disconnected(_))
        ));
        assert!(matches!(
            sim.set_target(watt(200)),
            Err(PortError::Disconnected(_))
        ));
        assert!(sim.writes().is_empty(), "a sensor accepts no setpoint");

        // Strap, CSC cadence, strap, CSC speed: the CSC alternates its two
        // metrics through `Metric::Cadence` and `Metric::Speed`.
        let ticks: Vec<SampleTick> = (0..4)
            .map(|_| sim.poll_sample(Duration::ZERO).unwrap().unwrap())
            .collect();
        assert_eq!(
            ticks[0].source,
            SourceId::new(DeviceId::new("sim-hr"), Metric::HeartRate)
        );
        assert_eq!(
            ticks[1].source,
            SourceId::new(DeviceId::new("sim-csc"), Metric::Cadence)
        );
        assert_eq!(ticks[1].cadence_rpm, Some(88));
        assert_eq!(ticks[1].speed_kmh, None);
        assert_eq!(
            ticks[2].source,
            SourceId::new(DeviceId::new("sim-hr"), Metric::HeartRate)
        );
        assert_eq!(
            ticks[3].source,
            SourceId::new(DeviceId::new("sim-csc"), Metric::Speed)
        );
        assert_eq!(ticks[3].speed_kmh, Some(34));
        assert_eq!(ticks[3].cadence_rpm, None);
    }

    #[test]
    fn a_power_meter_reads_as_power_under_its_own_source() {
        let mut sim =
            SimTrainer::new().with_sensor("sim-power", SimSensorKind::Power { watts: 240 });
        let found = sim.scan(Duration::ZERO).unwrap();
        let caps = sim.connect(&found[1].id).unwrap();
        assert!(caps.power);
        assert!(!caps.control);

        let tick = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(
            tick.source,
            SourceId::new(DeviceId::new("sim-power"), Metric::Power)
        );
        assert_eq!(tick.power, Some(watt(240)));
        assert_eq!(tick.cadence_rpm, None);
        assert_eq!(tick.heart_rate_bpm, None);
    }

    #[test]
    fn disconnect_closes_the_trainer_and_the_sensors_together() {
        let mut sim =
            SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 152 });
        connected(&mut sim);
        sim.connect(&DeviceId::new("sim-hr")).unwrap();
        sim.disconnect().unwrap();

        assert_eq!(sim.state(), DeviceState::Closed);
        assert!(matches!(
            sim.poll_sample(Duration::ZERO),
            Err(PortError::Disconnected(_))
        ));

        // After the disconnect only the strap comes back: no trainer, so the
        // trainer commands stay refused and only the strap's ticks arrive.
        sim.connect(&DeviceId::new("sim-hr")).unwrap();
        assert!(matches!(
            sim.set_target(watt(200)),
            Err(PortError::Disconnected(_))
        ));
        let tick = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(
            tick.source,
            SourceId::new(DeviceId::new("sim-hr"), Metric::HeartRate)
        );
    }

    #[test]
    fn release_with_no_trainer_link_is_a_no_op_never_a_disconnected_error() {
        // Never connected: nothing holds a setpoint to release (WKT-18).
        let mut sim = SimTrainer::new();
        sim.release().expect("release with no trainer is a no-op");
        assert_eq!(sim.target(), None);

        // Disconnected: the link is closed, so release still succeeds.
        connected(&mut sim);
        sim.set_target(watt(200)).unwrap();
        sim.disconnect().unwrap();
        sim.release().expect("release after disconnect is a no-op");

        // A dropped link: the port is Lost and the trainer answers nothing,
        // yet releasing what is already gone must not fail the mode switch.
        let mut dropped = SimTrainer::new().with_faults([Fault::Drop]);
        connected(&mut dropped);
        dropped.set_target(watt(200)).unwrap();
        assert!(matches!(
            dropped.poll_sample(Duration::ZERO),
            Err(PortError::Disconnected(_))
        ));
        assert_eq!(dropped.state(), DeviceState::Lost);
        dropped
            .release()
            .expect("release on a lost link is a no-op");

        // A sensor-only session holds no trainer link either.
        let mut sensor_only =
            SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 150 });
        sensor_only.scan(Duration::ZERO).unwrap();
        sensor_only
            .connect(&DeviceId::new("sim-hr"))
            .expect("sensor connects");
        sensor_only
            .release()
            .expect("release with only a sensor connected is a no-op");
        assert!(matches!(
            sensor_only.set_target(watt(200)),
            Err(PortError::Disconnected(_))
        ));

        // A linked controllable trainer still takes the release write.
        let mut linked = SimTrainer::new();
        connected(&mut linked);
        linked.set_target(watt(180)).unwrap();
        linked.release().expect("the linked trainer releases");
        assert_eq!(linked.target(), None);
    }
}
