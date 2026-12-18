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

use sb_domain::{DeviceId, DeviceRole, DeviceState, Metric};
use sb_ports::{Capabilities, DiscoveredTrainer};

use crate::error::AppError;

/// The labelled reason control writes are refused on a ride that started with
/// no device connected at all (DEV-05): the clock and the record run, no
/// setpoint is written.
pub const NO_DEVICE_REASON: &str = "no device connected";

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

    /// Connected and usable right now (DEV-11): the one-word answer the home
    /// line and the pre-ride check need.
    pub fn ready(&self) -> bool {
        self.state == DeviceState::Ready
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

/// The registry itself: entries in the order they were registered, the last
/// advertised name of every device discovery has seen, and the transition log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceRegistry {
    entries: Vec<DeviceEntry>,
    /// Names seen in a scan, kept for devices that have no entry yet: a
    /// sensor's role is its metric, which only the connect answer carries.
    advertised: Vec<(DeviceId, String)>,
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
            .find(|(device, _)| device == id)
            .map(|(_, name)| name.as_str())
    }

    /// The default DEV-04 role a device's capabilities name: a controllable
    /// device holds `control`; a sensor holds the role of the metric it
    /// reports (heart rate, power, cadence before speed). The operator's own
    /// assignment is BE-16.
    pub fn default_role(capabilities: &Capabilities) -> DeviceRole {
        if capabilities.control {
            DeviceRole::Control
        } else if capabilities.heart_rate {
            DeviceRole::HeartRate
        } else if capabilities.power {
            DeviceRole::Power
        } else if capabilities.cadence {
            DeviceRole::Cadence
        } else if capabilities.speed {
            DeviceRole::Speed
        } else {
            // A connected device that reported no capability at all was still
            // the device the port answered for; it holds the control line so
            // the pre-ride check names it rather than hiding it.
            DeviceRole::Control
        }
    }

    /// One entry in `Idle` for a device that became known. An existing id
    /// keeps its entry as it is; a `Closed` entry is terminal (DEV-05), so a
    /// new connection starts a new lifecycle and replaces it.
    pub fn register(
        &mut self,
        id: DeviceId,
        name: impl Into<String>,
        role: DeviceRole,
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
        });
        self.entries.last().expect("just pushed")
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
            match self
                .advertised
                .iter_mut()
                .find(|(id, _)| id == &candidate.id)
            {
                Some((_, name)) => *name = candidate.name.clone(),
                None => self
                    .advertised
                    .push((candidate.id.clone(), candidate.name.clone())),
            }
            if !candidate.controllable {
                continue;
            }
            match self.get(&candidate.id).map(|entry| entry.state) {
                None => {
                    self.register(
                        candidate.id.clone(),
                        candidate.name.clone(),
                        DeviceRole::Control,
                    );
                    self.transition(&candidate.id, DeviceState::Scanning, at_epoch_ms)?;
                }
                Some(DeviceState::Idle) | Some(DeviceState::Lost) => {
                    self.transition(&candidate.id, DeviceState::Scanning, at_epoch_ms)?;
                }
                // Ready, Connecting or Closed: rediscovery changes nothing.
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
        let state = self.get(id).map(|entry| entry.state);
        match state {
            None | Some(DeviceState::Closed) => {
                self.register(id.clone(), name, Self::default_role(capabilities));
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
        registry.register(id("kickr"), "Wahoo Kickr", DeviceRole::Control);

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
        registry.register(id("kickr"), "Wahoo Kickr", DeviceRole::Control);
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
        let entry = registry.register(id("strap"), "Garmin HR", DeviceRole::HeartRate);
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
}
