//! Device vocabulary that the domain owns and every adapter speaks.
//!
//! The words are requirements language (DEV-05), not Bluetooth language: an
//! adapter that reported `Connecting` where FTMS would say "GATT connecting"
//! is translating at the edge, which is the whole job of an adapter.

use std::fmt;

use crate::error::DomainError;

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

    /// The DEV-05 wire word (`idle` … `closed`). The vocabulary lives here so
    /// the state machine, the error text and the UI contract cannot drift.
    pub const fn word(self) -> &'static str {
        match self {
            DeviceState::Idle => "idle",
            DeviceState::Scanning => "scanning",
            DeviceState::Connecting => "connecting",
            DeviceState::Ready => "ready",
            DeviceState::Degraded => "degraded",
            DeviceState::Reconnecting => "reconnecting",
            DeviceState::Lost => "lost",
            DeviceState::Closed => "closed",
        }
    }

    /// The one DEV-05 state machine (BE-15): may a device move from `self` to
    /// `next`?
    ///
    /// ```text
    /// idle ──▶ scanning ──▶ connecting ──▶ ready ──▶ degraded
    ///            │             │             │          │
    ///            ▼             ▼             ▼          ▼
    ///          idle/lost     lost      degraded/reconnecting   ready/reconnecting/lost
    ///                                       │
    ///                                       ▼
    ///                        reconnecting ──▶ ready | lost
    ///                        lost ──▶ reconnecting | scanning
    /// every state ──▶ closed (terminal)
    /// ```
    ///
    /// `Lost` is not terminal: a lost link returns through `Reconnecting`
    /// (DEV-07, BE-18), never straight to `Ready`. `Closed` has no outgoing
    /// transition — a new connection starts a new lifecycle.
    pub const fn can_move_to(self, next: DeviceState) -> bool {
        use DeviceState::*;
        match self {
            Closed => false,
            Idle => matches!(next, Scanning | Connecting | Closed),
            Scanning => matches!(next, Idle | Connecting | Lost | Closed),
            Connecting => matches!(next, Scanning | Ready | Lost | Closed),
            Ready => matches!(next, Degraded | Reconnecting | Lost | Closed),
            Degraded => matches!(next, Ready | Reconnecting | Lost | Closed),
            Reconnecting => matches!(next, Ready | Connecting | Lost | Closed),
            Lost => matches!(next, Reconnecting | Scanning | Closed),
        }
    }

    /// Apply the DEV-05 transition. Re-applying the current state is a no-op;
    /// anything the machine does not allow is a
    /// [`DomainError::IllegalDeviceTransition`].
    pub fn move_to(self, next: DeviceState) -> Result<DeviceState, DomainError> {
        if self == next || self.can_move_to(next) {
            Ok(next)
        } else {
            Err(DomainError::IllegalDeviceTransition {
                from: self.word(),
                to: next.word(),
            })
        }
    }

    /// `Closed` is the only terminal state; `Lost` returns through
    /// `Reconnecting` (DEV-07).
    pub fn is_terminal(self) -> bool {
        matches!(self, DeviceState::Closed)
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
