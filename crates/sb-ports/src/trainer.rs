//! The single device port (PLT-18, ADR-0003).
//!
//! Everything the product can do to or hear from a peripheral goes through
//! these methods. Direct BLE, the laptop bridge, ANT+ (v0.3) and the fault
//! simulator are four implementations of one contract; swapping one for another
//! changes no line above this file.
//!
//! Note what is *absent*: no characteristic UUIDs, no GATT, no `async fn`, no
//! callbacks, no `btleplug` type. A trainer that writes a target is a function
//! that returns `Ack` or an error, and a trainer that streams is a function
//! you call for the next value. That is why the same contract suite (NFR-56)
//! runs against every adapter, including an in-memory one.

use std::time::Duration;

use sb_domain::{DeviceId, DeviceState, Millis, SourceId, Watt};

use crate::error::PortError;

/// One device as discovery found it, before connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredTrainer {
    pub id: DeviceId,
    /// The name the platform advertises; display only (DEV-01).
    pub name: String,
    /// `false` means the peripheral is read-only: it advertises FTMS without
    /// Control Point (DEV-01) or it is a sensor (heart rate, cycling power,
    /// speed and cadence — DEV-02). The adapter labels it rather than failing
    /// the ride.
    pub controllable: bool,
}

/// What a connected device can do. Decided once, at connect, and reported to
/// the UI as capability rather than discovered by failing a write (PLT-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub control: bool,
    pub simulation: bool,
    pub power: bool,
    pub cadence: bool,
}

/// A write that the device acknowledged, with the moment it acknowledged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ack {
    pub at: Millis,
}

/// One reading as the port delivers it, before the ride assigns a sequence
/// number and a ride-relative time. Deliberately not `sb_domain::Sample`: the
/// sequence is a property of the log, not of the device.
///
/// A sensor connected independently of the trainer (DEV-02, BE-13) delivers
/// its reading under `SourceId(device, metric)`: the metric names what the
/// tick is a reading of and the matching value field is the one that is set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleTick {
    pub source: SourceId,
    pub at: Millis,
    pub power: Option<Watt>,
    pub cadence_rpm: Option<u8>,
    pub heart_rate_bpm: Option<u8>,
    /// Whole km/h from a speed-capable sensor (`SourceId(device,
    /// Metric::Speed)`); `None` on a trainer tick.
    pub speed_kmh: Option<u16>,
}

/// The one port every radio sits behind.
pub trait TrainerPort {
    /// Scan for `timeout`, returning what advertised. Must not block longer
    /// than the timeout plus one platform callback.
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError>;

    /// Connect and move to `DeviceState::Ready`. The adapter records every
    /// attempt itself (DEV-07); the caller only sees the outcome.
    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError>;

    /// FTMS Request Control, or the platform equivalent. Called on connect and
    /// after every reconnect (DEV-07).
    fn request_control(&mut self) -> Result<(), PortError>;

    /// Write an ERG target. One command in flight; the adapter enforces the 2 s
    /// response timeout and maps the device's refusal code into `PortError`.
    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError>;

    /// Release the setpoint (Sim, pause-free exit). DEV-08.
    fn release(&mut self) -> Result<(), PortError>;

    /// The current state of the DEV-05 machine, readable at any time.
    fn state(&self) -> DeviceState;

    /// Drain one reading, waiting at most `wait`. `Ok(None)` means "nothing
    /// arrived", which is a fact the use case turns into a gap decision
    /// (DEV-06) — never an error.
    fn poll_sample(&mut self, wait: Duration) -> Result<Option<SampleTick>, PortError>;

    /// Disconnect without ending the ride; a ride survives with no device.
    fn disconnect(&mut self) -> Result<(), PortError>;
}

/// Marker for adapters that are transport-only and hold no domain state; the
/// contract suite asserts this set of methods is the entire surface.
pub const PORT_METHODS: usize = 8;
