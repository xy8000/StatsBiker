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

impl Metric {
    /// Every metric in the fixed DEV-04 order: power, cadence, heart rate,
    /// speed. Used wherever the four are resolved or stored together.
    pub const ALL: [Metric; 4] = [
        Metric::Power,
        Metric::Cadence,
        Metric::HeartRate,
        Metric::Speed,
    ];

    /// The metric's wire/storage word (`power`, `cadence`, `heartRate`,
    /// `speed`). The ride record stores its own snake-case spelling; this is
    /// the DTO and settings vocabulary.
    pub const fn word(self) -> &'static str {
        match self {
            Metric::Power => "power",
            Metric::Cadence => "cadence",
            Metric::HeartRate => "heartRate",
            Metric::Speed => "speed",
        }
    }

    /// Parse a metric word: the wire camelCase word, the snake-case storage
    /// word or the short `hr` slug of [`SourceId::key`].
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "power" => Some(Metric::Power),
            "cadence" => Some(Metric::Cadence),
            "heartRate" | "heart_rate" | "hr" => Some(Metric::HeartRate),
            "speed" => Some(Metric::Speed),
            _ => None,
        }
    }
}

/// The operator's per-metric source priority (DEV-04, BE-16): for each metric
/// an ordered list of device ids, highest priority first. A device absent from
/// the list is still usable after every listed source, in registration order,
/// so a fresh install needs no configuration and the operator only orders the
/// devices where the default is wrong.
///
/// The value is pure: the store persists it behind `SettingsPort`
/// (`sb-adapter-store` migration 5), the use case resolves from it and the
/// domain validates the ordering.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourcePriority {
    power: Vec<DeviceId>,
    cadence: Vec<DeviceId>,
    heart_rate: Vec<DeviceId>,
    speed: Vec<DeviceId>,
}

impl SourcePriority {
    pub fn new() -> Self {
        Self::default()
    }

    /// The ordered device ids for `metric`, highest priority first.
    pub fn order(&self, metric: Metric) -> &[DeviceId] {
        match metric {
            Metric::Power => &self.power,
            Metric::Cadence => &self.cadence,
            Metric::HeartRate => &self.heart_rate,
            Metric::Speed => &self.speed,
        }
    }

    /// Replace one metric's ordering. The list must hold distinct, non-empty
    /// device ids; a violation is [`DomainError::InvalidSourcePriority`] and
    /// leaves the value untouched.
    pub fn set_order(&mut self, metric: Metric, devices: Vec<DeviceId>) -> Result<(), DomainError> {
        for (index, device) in devices.iter().enumerate() {
            if device.as_str().is_empty() {
                return Err(DomainError::InvalidSourcePriority("a device id is empty"));
            }
            if devices[..index].contains(device) {
                return Err(DomainError::InvalidSourcePriority(
                    "a device appears twice for one metric",
                ));
            }
        }
        match metric {
            Metric::Power => self.power = devices,
            Metric::Cadence => self.cadence = devices,
            Metric::HeartRate => self.heart_rate = devices,
            Metric::Speed => self.speed = devices,
        }
        Ok(())
    }

    /// The 0-based priority of `device` for `metric`, `None` when the device
    /// is not named in that metric's list.
    pub fn rank(&self, metric: Metric, device: &DeviceId) -> Option<usize> {
        self.order(metric).iter().position(|entry| entry == device)
    }

    /// True when no metric names any device.
    pub fn is_empty(&self) -> bool {
        Metric::ALL
            .iter()
            .all(|metric| self.order(*metric).is_empty())
    }
}

/// Pick the device that supplies `metric` (DEV-04, BE-16): the highest-priority
/// device that is a ready source of the metric, else the first ready source by
/// registration order. `ready_sources` holds the device ids of the devices
/// that are ready right now and can measure `metric`, in registration order.
pub fn resolve_source(
    metric: Metric,
    priority: &SourcePriority,
    ready_sources: &[DeviceId],
) -> Option<DeviceId> {
    for device in priority.order(metric) {
        if ready_sources.contains(device) {
            return Some(device.clone());
        }
    }
    ready_sources.first().cloned()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> DeviceId {
        DeviceId::new(name)
    }

    #[test]
    fn a_priority_orders_distinct_devices_and_refuses_duplicates_or_empty_ids() {
        let mut priority = SourcePriority::new();
        assert!(priority.is_empty());
        let kickr = id("kickr");
        let assioma = id("assioma");
        priority
            .set_order(Metric::Power, vec![assioma.clone(), kickr.clone()])
            .unwrap();
        assert_eq!(
            priority.order(Metric::Power),
            &[assioma.clone(), kickr.clone()]
        );
        assert_eq!(priority.rank(Metric::Power, &assioma), Some(0));
        assert_eq!(priority.rank(Metric::Power, &kickr), Some(1));
        assert_eq!(priority.rank(Metric::Power, &id("other")), None);
        assert!(priority.order(Metric::Cadence).is_empty());
        assert!(!priority.is_empty());

        let err = priority
            .set_order(Metric::Power, vec![kickr.clone(), kickr.clone()])
            .expect_err("a device may appear once per metric");
        assert!(matches!(
            err,
            crate::error::DomainError::InvalidSourcePriority(_)
        ));
        assert_eq!(
            priority.order(Metric::Power),
            &[assioma.clone(), kickr],
            "a refused order leaves the stored priority untouched"
        );
        assert!(matches!(
            priority.set_order(Metric::Cadence, vec![id("")]),
            Err(crate::error::DomainError::InvalidSourcePriority(_))
        ));
    }

    #[test]
    fn the_highest_priority_ready_source_wins_and_unlisted_ready_sources_follow() {
        let mut priority = SourcePriority::new();
        let kickr = id("kickr");
        let assioma = id("assioma");
        let other = id("other");
        priority
            .set_order(Metric::Power, vec![assioma.clone(), kickr.clone()])
            .unwrap();
        // Only the Kickr is ready: the listed but not-ready meter is skipped.
        assert_eq!(
            resolve_source(Metric::Power, &priority, std::slice::from_ref(&kickr)),
            Some(kickr.clone())
        );
        // Both ready: the meter leads.
        let both = [kickr.clone(), assioma.clone()];
        assert_eq!(
            resolve_source(Metric::Power, &priority, &both),
            Some(assioma)
        );
        // Neither listed device ready: the first ready source in registration
        // order is used, so a fresh install with no configured priority works.
        assert_eq!(
            resolve_source(Metric::Power, &priority, std::slice::from_ref(&other)),
            Some(other.clone())
        );
        // No ready source at all: nothing is resolved.
        assert_eq!(resolve_source(Metric::Power, &priority, &[]), None);
        // The ordering is per metric: cadence has no configured priority and
        // resolves by registration order.
        assert_eq!(
            resolve_source(Metric::Cadence, &priority, &both),
            Some(kickr)
        );
    }

    #[test]
    fn metric_words_parse_both_wire_and_storage_spellings() {
        assert_eq!(Metric::parse("power"), Some(Metric::Power));
        assert_eq!(Metric::parse("cadence"), Some(Metric::Cadence));
        assert_eq!(Metric::parse("heartRate"), Some(Metric::HeartRate));
        assert_eq!(Metric::parse("heart_rate"), Some(Metric::HeartRate));
        assert_eq!(Metric::parse("hr"), Some(Metric::HeartRate));
        assert_eq!(Metric::parse("speed"), Some(Metric::Speed));
        assert_eq!(Metric::parse("spin"), None);
        assert_eq!(Metric::HeartRate.word(), "heartRate");
    }
}
