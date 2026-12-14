//! Device vocabulary that the domain owns and every adapter speaks.
//!
//! The words are requirements language (DEV-05), not Bluetooth language: an
//! adapter that reported `Connecting` where FTMS would say "GATT connecting"
//! is translating at the edge, which is the whole job of an adapter.

use std::fmt;

/// Identifies one physical peripheral as the operator assigned it (DEV-13:
/// one entry even when reachable over two transports).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceId(String);

impl DeviceId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The one device state machine of DEV-05. Adapters may not invent states;
/// they map their transport's events onto these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceState {
    Idle,
    Scanning,
    Connecting,
    Ready,
    Degraded,
    Reconnecting,
    Lost,
    Closed,
}

impl DeviceState {
    /// Only `Ready` may be written to (ERG-01). A read-only trainer is `Ready`
    /// for reading and reports `Capabilities::control == false`.
    pub fn accepts_control_writes(self) -> bool {
        matches!(self, DeviceState::Ready)
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, DeviceState::Closed | DeviceState::Lost)
    }
}

/// The metric a source contributes. Resolution is per metric (DEV-04), never
/// per device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Metric {
    Power,
    Cadence,
    HeartRate,
    Speed,
}

/// One resolved-from source: a device plus the metric it supplies.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SourceId {
    pub device: DeviceId,
    pub metric: Metric,
}

impl SourceId {
    pub fn new(device: DeviceId, metric: Metric) -> Self {
        Self { device, metric }
    }

    /// Stable key used in the ride log and in the export's failover event.
    pub fn key(&self) -> String {
        format!("{}:{}", self.device, metric_slug(self.metric))
    }
}

fn metric_slug(metric: Metric) -> &'static str {
    match metric {
        Metric::Power => "power",
        Metric::Cadence => "cadence",
        Metric::HeartRate => "hr",
        Metric::Speed => "speed",
    }
}
