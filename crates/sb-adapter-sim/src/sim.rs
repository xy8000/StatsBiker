//! The simulator itself: a deterministic `TrainerPort` with scripted faults.
//!
//! No thread, no clock, no file, no socket. Every value it produces is either
//! configuration or a function of how many calls it has seen, so the same
//! sequence of port calls always produces the same samples and the same
//! errors on every machine.

use std::collections::VecDeque;
use std::time::Duration;

use sb_domain::{DeviceId, DeviceState, Metric, Millis, SourceId, Watt};
use sb_ports::{Ack, Capabilities, DiscoveredTrainer, PortError, SampleTick, TrainerPort};

/// The id the simulator advertises unless configured otherwise.
pub const DEFAULT_DEVICE_ID: &str = "sim-trainer";

/// The display name the simulator advertises.
pub const DEFAULT_NAME: &str = "Sim Trainer";

/// Deterministic cadence in the default profile (rpm).
pub const DEFAULT_CADENCE_RPM: u8 = 90;

/// Deterministic heart rate in the default profile (bpm).
pub const DEFAULT_HEART_RATE_BPM: u8 = 140;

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
    next_at_ms: i64,
    faults: VecDeque<Fault>,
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
                power: true,
                cadence: true,
            },
            cadence_rpm: DEFAULT_CADENCE_RPM,
            heart_rate_bpm: DEFAULT_HEART_RATE_BPM,
            state: DeviceState::Idle,
            target: None,
            writes: Vec::new(),
            next_at_ms: 0,
            faults: VecDeque::new(),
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

    /// Queue faults; they are consumed in order by the calls described on
    /// [`Fault`].
    pub fn with_faults<I: IntoIterator<Item = Fault>>(mut self, faults: I) -> Self {
        self.faults = faults.into_iter().collect();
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

    /// How many scripted faults are still queued.
    pub fn queued_faults(&self) -> usize {
        self.faults.len()
    }

    fn require_ready(&self) -> Result<(), PortError> {
        if self.state == DeviceState::Ready {
            Ok(())
        } else {
            Err(PortError::Disconnected("sim: not connected".into()))
        }
    }

    fn pop_poll_fault(&mut self) -> Option<Fault> {
        if matches!(self.faults.front(), Some(Fault::Connect)) {
            return None;
        }
        self.faults.pop_front()
    }
}

impl Default for SimTrainer {
    fn default() -> Self {
        Self::new()
    }
}

impl TrainerPort for SimTrainer {
    fn scan(&mut self, _timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        // Deterministic: no sleeping for the scan window, one advertised trainer.
        self.state = DeviceState::Idle;
        Ok(vec![DiscoveredTrainer {
            id: self.id.clone(),
            name: self.name.clone(),
            controllable: self.capabilities.control,
        }])
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        if matches!(self.faults.front(), Some(Fault::Connect)) {
            self.faults.pop_front();
            self.state = DeviceState::Lost;
            return Err(PortError::Disconnected("sim: connect failed".into()));
        }
        if *id != self.id {
            self.state = DeviceState::Lost;
            return Err(PortError::NotFound(id.to_string()));
        }
        self.state = DeviceState::Ready;
        self.target = None;
        self.next_at_ms = 0;
        Ok(self.capabilities)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.require_ready()?;
        if !self.capabilities.control {
            return Err(PortError::Unsupported("no FTMS control point"));
        }
        Ok(())
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        self.require_ready()?;
        if !self.capabilities.control {
            return Err(PortError::Rejected {
                code: 1,
                permanent: true,
            });
        }
        self.target = Some(target);
        self.writes.push(target);
        Ok(Ack {
            at: Millis::from_millis(self.next_at_ms),
        })
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.require_ready()?;
        self.target = None;
        Ok(())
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
        let tick = SampleTick {
            source: SourceId::new(self.id.clone(), Metric::Power),
            at: Millis::from_millis(self.next_at_ms),
            power: self.target,
            cadence_rpm: Some(self.cadence_rpm),
            heart_rate_bpm: Some(self.heart_rate_bpm),
        };
        self.next_at_ms = self.next_at_ms.saturating_add(SAMPLE_INTERVAL_MS);
        Ok(Some(tick))
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.state = DeviceState::Closed;
        self.target = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut sim = SimTrainer::new().with_capabilities(Capabilities {
            control: false,
            simulation: false,
            power: true,
            cadence: true,
        });
        let found = sim.scan(Duration::ZERO).unwrap();
        assert!(!found[0].controllable);
        sim.connect(&found[0].id).unwrap();

        assert_eq!(
            sim.request_control(),
            Err(PortError::Unsupported("no FTMS control point"))
        );
        assert_eq!(
            sim.set_target(watt(200)),
            Err(PortError::Rejected {
                code: 1,
                permanent: true
            })
        );
        assert!(sim.writes().is_empty());
        let tick = sim.poll_sample(Duration::ZERO).unwrap().unwrap();
        assert_eq!(tick.power, None);
        assert_eq!(tick.cadence_rpm, Some(DEFAULT_CADENCE_RPM));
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
}
