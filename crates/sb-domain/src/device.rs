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

    /// Drop `device` from every metric's ordered list (DEV-11, BE-49), keeping
    /// the order of the remaining ids. Returns `true` when any list changed;
    /// a device the operator had not listed changes nothing.
    pub fn remove_device(&mut self, device: &DeviceId) -> bool {
        let mut changed = false;
        for list in [
            &mut self.power,
            &mut self.cadence,
            &mut self.heart_rate,
            &mut self.speed,
        ] {
            let before = list.len();
            list.retain(|entry| entry != device);
            changed |= list.len() != before;
        }
        changed
    }

    /// Replace `old` with `new` in every metric's ordered list, keeping its
    /// position (DEV-11, DEV-13, device report F5): a remembered device that
    /// answered under a changed platform address keeps the operator's source
    /// order. A list that already names `new` drops `old` instead of holding
    /// the device twice. Returns `true` when any list changed; a device the
    /// operator had not listed changes nothing.
    pub fn rename_device(&mut self, old: &DeviceId, new: &DeviceId) -> bool {
        if old == new {
            return false;
        }
        let mut changed = false;
        for list in [
            &mut self.power,
            &mut self.cadence,
            &mut self.heart_rate,
            &mut self.speed,
        ] {
            let Some(index) = list.iter().position(|entry| entry == old) else {
                continue;
            };
            if list.iter().any(|entry| entry == new) {
                list.remove(index);
            } else {
                list[index] = new.clone();
            }
            changed = true;
        }
        changed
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

/// The link-signal word a scan list shows for a peripheral's RSSI reading
/// (BE-46, A-BLE-3): the UI renders three bars plus this word, never a raw
/// number (DEV-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignalWord {
    /// −60 dBm or stronger.
    Good,
    /// Between −74 and −61 dBm.
    Fair,
    /// −76 dBm or weaker.
    Poor,
    /// The platform reported no RSSI reading.
    Unknown,
}

impl SignalWord {
    /// The stable wire word (`good`, `fair`, `poor`, `unknown`).
    pub const fn word(self) -> &'static str {
        match self {
            SignalWord::Good => "good",
            SignalWord::Fair => "fair",
            SignalWord::Poor => "poor",
            SignalWord::Unknown => "unknown",
        }
    }
}

/// The Good/Fair edge in dBm (inclusive): A-BLE-3.
pub const SIGNAL_GOOD_MIN_DBM: i8 = -60;

/// The Fair/Poor edge in dBm (inclusive): A-BLE-3.
pub const SIGNAL_FAIR_MIN_DBM: i8 = -75;

/// Map a link's RSSI reading to its signal word (BE-46, A-BLE-3): Good at
/// −60 dBm or stronger, Fair at −75 dBm or stronger, Poor below that, and
/// Unknown when there is no reading. One pure mapping in the domain so the
/// screen computes nothing (ADR-0006).
pub fn signal_word(rssi: Option<i8>) -> SignalWord {
    match rssi {
        None => SignalWord::Unknown,
        Some(dbm) if dbm >= SIGNAL_GOOD_MIN_DBM => SignalWord::Good,
        Some(dbm) if dbm >= SIGNAL_FAIR_MIN_DBM => SignalWord::Fair,
        Some(_) => SignalWord::Poor,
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
    fn forgetting_a_device_strips_it_from_every_metric_and_keeps_the_order() {
        let mut priority = SourcePriority::new();
        let kickr = id("kickr");
        let assioma = id("assioma");
        let strap = id("strap");
        priority
            .set_order(Metric::Power, vec![assioma.clone(), kickr.clone()])
            .unwrap();
        priority
            .set_order(Metric::Cadence, vec![kickr.clone(), assioma.clone()])
            .unwrap();
        priority
            .set_order(Metric::HeartRate, vec![strap.clone(), assioma.clone()])
            .unwrap();
        priority
            .set_order(Metric::Speed, vec![assioma.clone()])
            .unwrap();

        assert!(
            priority.remove_device(&assioma),
            "the meter was listed for every metric"
        );
        assert_eq!(priority.order(Metric::Power), std::slice::from_ref(&kickr));
        assert_eq!(
            priority.order(Metric::Cadence),
            std::slice::from_ref(&kickr)
        );
        assert_eq!(
            priority.order(Metric::HeartRate),
            std::slice::from_ref(&strap)
        );
        assert!(priority.order(Metric::Speed).is_empty());
        assert_eq!(priority.rank(Metric::Power, &assioma), None);
        assert!(
            !priority.remove_device(&assioma),
            "a second removal of the same device changes nothing"
        );
        assert_eq!(priority.order(Metric::Power), std::slice::from_ref(&kickr));
        assert!(!priority.is_empty(), "the kickr is still listed");
        assert!(priority.remove_device(&kickr));
        assert!(priority.remove_device(&strap));
        assert!(
            priority.is_empty(),
            "after removing every listed device the priority is empty"
        );
        for metric in Metric::ALL {
            assert!(priority.order(metric).is_empty());
        }
    }

    /// DEV-11, DEV-13 (device report F5): a remembered device that answered
    /// under a changed platform address keeps its place in the operator's
    /// per-metric source order — the new id replaces the old one in place, a
    /// list that already names the new id drops the stale one, and a device
    /// the operator had not listed changes nothing.
    #[test]
    fn dev11_dev13_renaming_a_device_replaces_its_id_in_place() {
        let mut priority = SourcePriority::new();
        let old = id("aa:bb:cc:dd:ee:01");
        let new = id("aa:bb:cc:dd:ee:02");
        let other = id("kickr");
        priority
            .set_order(Metric::Power, vec![other.clone(), old.clone()])
            .unwrap();
        priority
            .set_order(Metric::HeartRate, vec![old.clone()])
            .unwrap();
        priority
            .set_order(Metric::Speed, vec![new.clone(), old.clone()])
            .unwrap();

        assert!(priority.rename_device(&old, &new));
        assert_eq!(
            priority.order(Metric::Power),
            &[other.clone(), new.clone()],
            "the position is kept"
        );
        assert_eq!(
            priority.order(Metric::HeartRate),
            std::slice::from_ref(&new)
        );
        assert_eq!(
            priority.order(Metric::Speed),
            std::slice::from_ref(&new),
            "a list already naming the new id drops the stale one instead of duplicating it"
        );
        assert_eq!(priority.rank(Metric::Power, &old), None);
        assert!(
            !priority.rename_device(&old, &new),
            "a second rename of the same stale id changes nothing"
        );
        assert!(
            !priority.rename_device(&new, &new),
            "renaming to the same id changes nothing"
        );
        assert!(
            !priority.rename_device(&id("ghost"), &id("ghost-2")),
            "a device the operator had not listed changes nothing"
        );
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

    const STATES: [DeviceState; 8] = [
        DeviceState::Idle,
        DeviceState::Scanning,
        DeviceState::Connecting,
        DeviceState::Ready,
        DeviceState::Degraded,
        DeviceState::Reconnecting,
        DeviceState::Lost,
        DeviceState::Closed,
    ];

    /// The DEV-05 transition table from the doc block on `can_move_to`.
    fn documented_targets(from: DeviceState) -> &'static [DeviceState] {
        use DeviceState::*;
        match from {
            Idle => &[Scanning, Connecting, Closed],
            Scanning => &[Idle, Connecting, Lost, Closed],
            Connecting => &[Scanning, Ready, Lost, Closed],
            Ready => &[Degraded, Reconnecting, Lost, Closed],
            Degraded => &[Ready, Reconnecting, Lost, Closed],
            Reconnecting => &[Ready, Connecting, Lost, Closed],
            Lost => &[Reconnecting, Scanning, Closed],
            Closed => &[],
        }
    }

    #[test]
    fn every_dev05_transition_matches_the_documented_matrix() {
        use crate::error::DomainError;
        let mut checked = 0;
        for from in STATES {
            let allowed = documented_targets(from);
            for to in STATES {
                let expected = from != to && allowed.contains(&to);
                assert_eq!(
                    from.can_move_to(to),
                    expected,
                    "can_move_to({from:?} -> {to:?})"
                );
                let outcome = from.move_to(to);
                if from == to || expected {
                    assert_eq!(outcome, Ok(to), "move_to({from:?} -> {to:?})");
                } else {
                    match outcome {
                        Err(DomainError::IllegalDeviceTransition { from: f, to: t }) => {
                            assert_eq!(f, from.word());
                            assert_eq!(t, to.word());
                        }
                        other => panic!("expected IllegalDeviceTransition, got {other:?}"),
                    }
                }
                checked += 1;
            }
        }
        assert_eq!(checked, 64, "the whole 8x8 matrix is checked");
    }

    #[test]
    fn a_self_transition_is_a_noop() {
        for state in STATES {
            assert_eq!(state.move_to(state), Ok(state), "{state:?}");
        }
    }

    #[test]
    fn an_illegal_transition_names_both_words() {
        use crate::error::DomainError;
        let err = DeviceState::Lost
            .move_to(DeviceState::Ready)
            .expect_err("a lost link returns through reconnecting, never straight to ready");
        assert_eq!(
            err,
            DomainError::IllegalDeviceTransition {
                from: "lost",
                to: "ready"
            }
        );
        let text = err.to_string();
        assert!(text.contains("lost"), "{text}");
        assert!(text.contains("ready"), "{text}");

        let err = DeviceState::Idle
            .move_to(DeviceState::Degraded)
            .expect_err("idle cannot jump straight to degraded");
        assert_eq!(
            err,
            DomainError::IllegalDeviceTransition {
                from: "idle",
                to: "degraded"
            }
        );
        let text = err.to_string();
        assert!(text.contains("idle"), "{text}");
        assert!(text.contains("degraded"), "{text}");
    }

    #[test]
    fn closed_is_terminal() {
        assert!(DeviceState::Closed.is_terminal());
        for state in STATES {
            if state != DeviceState::Closed {
                assert!(!state.is_terminal(), "{state:?}");
            }
        }
        for next in STATES {
            assert!(!DeviceState::Closed.can_move_to(next), "{next:?}");
            if next != DeviceState::Closed {
                assert_eq!(
                    DeviceState::Closed.move_to(next),
                    Err(crate::error::DomainError::IllegalDeviceTransition {
                        from: "closed",
                        to: next.word(),
                    })
                );
            }
        }
        // Every live state can be closed; closed itself stays a no-op.
        for state in STATES {
            if state != DeviceState::Closed {
                assert_eq!(state.move_to(DeviceState::Closed), Ok(DeviceState::Closed));
            }
        }
        assert_eq!(
            DeviceState::Closed.move_to(DeviceState::Closed),
            Ok(DeviceState::Closed)
        );
    }

    #[test]
    fn lost_returns_only_through_reconnecting_or_scanning() {
        let allowed: Vec<DeviceState> = STATES
            .iter()
            .copied()
            .filter(|next| DeviceState::Lost.can_move_to(*next))
            .collect();
        assert_eq!(allowed.len(), 3);
        assert!(allowed.contains(&DeviceState::Reconnecting));
        assert!(allowed.contains(&DeviceState::Scanning));
        assert!(allowed.contains(&DeviceState::Closed));
        assert!(
            !DeviceState::Lost.can_move_to(DeviceState::Ready),
            "DEV-07: never directly from lost to ready"
        );
        assert!(!DeviceState::Lost.can_move_to(DeviceState::Connecting));
        assert!(!DeviceState::Lost.can_move_to(DeviceState::Degraded));
        assert_eq!(
            DeviceState::Lost
                .move_to(DeviceState::Reconnecting)
                .and_then(|reconnecting| reconnecting.move_to(DeviceState::Ready)),
            Ok(DeviceState::Ready)
        );
        assert_eq!(
            DeviceState::Lost.move_to(DeviceState::Scanning),
            Ok(DeviceState::Scanning)
        );
    }

    #[test]
    fn only_ready_accepts_control_writes_never_degraded() {
        for state in STATES {
            assert_eq!(
                state.accepts_control_writes(),
                state == DeviceState::Ready,
                "{state:?}"
            );
        }
        assert!(DeviceState::Ready.accepts_control_writes());
        assert!(
            !DeviceState::Degraded.accepts_control_writes(),
            "ERG-01: degraded gets no ERG target"
        );
    }

    #[test]
    fn every_state_has_its_dev05_word() {
        let words: Vec<&'static str> = STATES.iter().map(|state| state.word()).collect();
        assert_eq!(
            words,
            vec![
                "idle",
                "scanning",
                "connecting",
                "ready",
                "degraded",
                "reconnecting",
                "lost",
                "closed"
            ]
        );
        let mut unique = words.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), STATES.len(), "every word is distinct");
        assert_eq!(DeviceState::Idle.word(), "idle");
        assert_eq!(DeviceState::Ready.word(), "ready");
        assert_eq!(DeviceState::Closed.word(), "closed");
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
        assert_eq!(Metric::parse(""), None);
        assert_eq!(
            Metric::ALL,
            [
                Metric::Power,
                Metric::Cadence,
                Metric::HeartRate,
                Metric::Speed
            ],
            "fixed DEV-04 order"
        );
        assert_eq!(Metric::Power.word(), "power");
        assert_eq!(Metric::Cadence.word(), "cadence");
        assert_eq!(Metric::HeartRate.word(), "heartRate");
        assert_eq!(Metric::Speed.word(), "speed");
        for metric in Metric::ALL {
            assert_eq!(Metric::parse(metric.word()), Some(metric));
        }
    }

    #[test]
    fn source_id_key_uses_the_device_and_the_metric_slug() {
        let device = DeviceId::new("kickr");
        assert_eq!(device.as_str(), "kickr");
        assert_eq!(device.to_string(), "kickr");
        assert_eq!(
            SourceId::new(device.clone(), Metric::Power).key(),
            "kickr:power"
        );
        assert_eq!(
            SourceId::new(device.clone(), Metric::Cadence).key(),
            "kickr:cadence"
        );
        assert_eq!(
            SourceId::new(device.clone(), Metric::HeartRate).key(),
            "kickr:hr"
        );
        assert_eq!(SourceId::new(device, Metric::Speed).key(), "kickr:speed");
    }

    #[test]
    fn signal_word_thresholds_hold_at_every_edge() {
        use super::{SignalWord, signal_word};
        // Good ≥ −60 dBm, Fair ≥ −75 dBm, Poor below, Unknown without a
        // reading (A-BLE-3, BE-46).
        assert_eq!(signal_word(None), SignalWord::Unknown);
        assert_eq!(signal_word(Some(-59)), SignalWord::Good);
        assert_eq!(signal_word(Some(-60)), SignalWord::Good);
        assert_eq!(signal_word(Some(-61)), SignalWord::Fair);
        assert_eq!(signal_word(Some(-75)), SignalWord::Fair);
        assert_eq!(signal_word(Some(-76)), SignalWord::Poor);
        // A strong and a very weak reading follow the same two thresholds.
        assert_eq!(signal_word(Some(0)), SignalWord::Good);
        assert_eq!(signal_word(Some(i8::MIN)), SignalWord::Poor);
    }

    #[test]
    fn signal_word_words_are_the_contract_literals() {
        use super::SignalWord;
        assert_eq!(SignalWord::Good.word(), "good");
        assert_eq!(SignalWord::Fair.word(), "fair");
        assert_eq!(SignalWord::Poor.word(), "poor");
        assert_eq!(SignalWord::Unknown.word(), "unknown");
    }
}
