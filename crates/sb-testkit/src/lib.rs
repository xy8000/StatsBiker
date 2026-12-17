//! Test doubles, one per port. They are the reason the port contract is worth
//! having: a use case that cannot be driven with these is a use case that
//! reached around its port.
//!
//! `sb-testkit` is a dev-dependency of the inner crates and of the adapters'
//! contract tests. It must never appear in a product binary, which is why the
//! dependency checker treats dev-edges separately (`scripts/arch_rules.py`).

#![forbid(unsafe_code)]

pub mod settings;

use std::collections::VecDeque;

use sb_domain::{DeviceId, DeviceState, Millis, SourceId, Watt};
use sb_domain::{RideId, Sample};
use sb_ports::{
    Ack, Capabilities, ClockPort, Committed, DiscoveredTrainer, Finalised, PortError, RideLogPort,
    SampleTick, TrainerPort,
};

pub use settings::{InMemorySettings, settings_port_contract};

/// A programmable trainer: scripted discovery, scripted acknowledgements, a
/// queue of readings, and a record of every write.
#[derive(Debug, Default)]
pub struct FakeTrainer {
    pub discoverable: Vec<DiscoveredTrainer>,
    pub capabilities: Capabilities,
    pub writes: Vec<Watt>,
    pub releases: usize,
    pub samples: VecDeque<SampleTick>,
    pub fail_next: Option<PortError>,
    pub connected: Option<DeviceId>,
    pub state: Option<DeviceState>,
}

impl FakeTrainer {
    pub fn new(capabilities: Capabilities) -> Self {
        Self {
            capabilities,
            discoverable: vec![DiscoveredTrainer {
                id: DeviceId::new("fake-kickr"),
                name: "Fake Kickr".into(),
                controllable: capabilities.control,
            }],
            state: Some(DeviceState::Idle),
            ..Default::default()
        }
    }

    /// A controllable trainer that emits `n` 1 Hz power/cadence readings.
    pub fn with_samples(mut self, n: u16) -> Self {
        for i in 0..n {
            self.samples.push_back(SampleTick {
                source: SourceId::new(DeviceId::new("fake-kickr"), sb_domain::Metric::Power),
                at: Millis::from_millis(i as i64 * 1_000),
                power: Some(Watt::new(200).unwrap()),
                cadence_rpm: Some(90),
                heart_rate_bpm: None,
            });
        }
        self
    }

    pub fn last_write(&self) -> Option<Watt> {
        self.writes.last().copied()
    }
}

impl TrainerPort for FakeTrainer {
    fn scan(&mut self, _timeout: std::time::Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        Ok(self.discoverable.clone())
    }

    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
        self.connected = Some(id.clone());
        self.state = Some(DeviceState::Ready);
        Ok(self.capabilities)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        if !self.capabilities.control {
            return Err(PortError::Unsupported("no control point"));
        }
        Ok(())
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        if let Some(e) = self.fail_next.take() {
            self.state = Some(DeviceState::Degraded);
            return Err(e);
        }
        if !self.capabilities.control {
            return Err(PortError::Rejected {
                code: 1,
                permanent: true,
            });
        }
        self.writes.push(target);
        Ok(Ack { at: Millis::ZERO })
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.releases += 1;
        Ok(())
    }

    fn state(&self) -> DeviceState {
        self.state.unwrap_or(DeviceState::Closed)
    }

    fn poll_sample(&mut self, _wait: std::time::Duration) -> Result<Option<SampleTick>, PortError> {
        Ok(self.samples.pop_front())
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.state = Some(DeviceState::Closed);
        Ok(())
    }
}

/// A log that keeps every batch, so a test can assert *how many transactions*
/// a use case made — the property that makes NFR-02 checkable.
#[derive(Debug, Default)]
pub struct InMemoryLog {
    pub batches: Vec<Vec<Sample>>,
    pub rides: Vec<RideId>,
    pub finalised: Vec<RideId>,
}

impl RideLogPort for InMemoryLog {
    fn append(&mut self, ride: &RideId, batch: &[Sample]) -> Result<Committed, PortError> {
        if self.rides.last() != Some(ride) {
            self.rides.push(ride.clone());
        }
        self.batches.push(batch.to_vec());
        Ok(Committed::new(
            ride.clone(),
            batch.last().map_or(0, |s| s.seq),
        ))
    }

    fn last_committed(&self, _ride: &RideId) -> Result<Option<u64>, PortError> {
        Ok(self.batches.last().and_then(|b| b.last()).map(|s| s.seq))
    }

    fn read(&self, _ride: &RideId) -> Result<Vec<Sample>, PortError> {
        Ok(self.batches.iter().flatten().cloned().collect())
    }

    fn finalise(&mut self, ride: &RideId) -> Result<Finalised, PortError> {
        self.finalised.push(ride.clone());
        Ok(Finalised {
            ride: ride.clone(),
            last_seq: self
                .batches
                .last()
                .and_then(|b| b.last())
                .map_or(0, |s| s.seq),
            content_hash: "in-memory".into(),
        })
    }
}

/// A clock the test advances by hand.
#[derive(Debug, Default)]
pub struct ManualClock {
    pub mono: std::cell::Cell<u64>,
    pub epoch: u64,
}

impl ManualClock {
    pub fn new(epoch_ms: u64) -> Self {
        Self {
            mono: std::cell::Cell::new(0),
            epoch: epoch_ms,
        }
    }

    pub fn advance_ms(&self, ms: u64) {
        self.mono.set(self.mono.get() + ms);
    }
}

impl ClockPort for ManualClock {
    fn epoch_millis(&self) -> u64 {
        self.epoch
    }

    fn monotonic_millis(&self) -> u64 {
        self.mono.get()
    }
}
