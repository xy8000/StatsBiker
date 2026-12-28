//! The devices read use case (BE-50, DEV-04, A-BLE-5 — UI-34's `L08 Devices`).
//!
//! One read of the whole device surface from what the host already holds: one
//! row per registry entry, the operator's per-metric [`SourcePriority`] as four
//! rows in the fixed metric order, the resolved source of each metric from
//! [`ResolvedSources::resolve`] as four rows in the same order, and the host
//! capability probe's answer read **per call** (PLT-12: never cached at boot).
//!
//! Nothing here names an adapter: the probe is the [`HostCapabilitiesPort`] the
//! shell wired. The four metrics always produce a priority row and a
//! resolved-source row (the domain's [`Metric::ALL`]); a metric without a ready
//! source resolves to `None`, a priority naming a device the registry does not
//! know keeps that id listed and falls through to the next ready source, and a
//! device that does not supply a metric never resolves for it (DEV-04).

use sb_domain::{DeviceId, Metric, SourcePriority};
use sb_ports::{HostCapabilities, HostCapabilitiesPort};

use crate::devices::{DeviceEntry, DeviceRegistry, ResolvedSources};
use crate::flow::SessionHost;

/// One priority row of the devices read (BE-50): a metric and the ordered
/// device ids the operator stored for it, highest priority first. Empty means
/// no preference; a stored id the registry does not know stays listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricPriorityRow {
    pub metric: Metric,
    pub device_ids: Vec<DeviceId>,
}

/// One resolved-source row of the devices read (BE-50): the device that
/// supplies the metric right now and its name as the registry knows it — both
/// `None` where nothing ready supplies the metric (the §8.6 `3 + 1` case is an
/// answer, not an error).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSourceRow {
    pub metric: Metric,
    pub device_id: Option<DeviceId>,
    pub device_name: Option<String>,
}

/// The devices read (BE-50, A-BLE-5): the capability probe's answer, one row
/// per registry entry, the four priority rows and the four resolved-source
/// rows — each always in the fixed order power, cadence, heart rate, speed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicesState {
    /// What this host can do, from the probe at the moment of the read.
    pub capabilities: HostCapabilities,
    /// One entry per device in the registry, in registration order.
    pub devices: Vec<DeviceEntry>,
    /// The four priority rows in the fixed metric order.
    pub priorities: Vec<MetricPriorityRow>,
    /// The four resolved-source rows in the fixed metric order.
    pub resolved: Vec<ResolvedSourceRow>,
}

impl DevicesState {
    /// Read the device surface (BE-50): the probe's answer as it is right now,
    /// the registry's entries, the stored per-metric priority and the resolved
    /// source of every metric. Pure read — nothing connects, writes or moves.
    pub fn read(
        probe: &dyn HostCapabilitiesPort,
        registry: &DeviceRegistry,
        priority: &SourcePriority,
    ) -> Self {
        let resolved = ResolvedSources::resolve(registry, priority);
        Self {
            capabilities: probe.host_capabilities(),
            devices: registry.entries().to_vec(),
            priorities: Metric::ALL
                .iter()
                .map(|metric| MetricPriorityRow {
                    metric: *metric,
                    device_ids: priority.order(*metric).to_vec(),
                })
                .collect(),
            resolved: Metric::ALL
                .iter()
                .map(|metric| {
                    let device_id = resolved.get(*metric).cloned();
                    let device_name = device_id
                        .as_ref()
                        .and_then(|id| registry.get(id))
                        .map(|entry| entry.name.clone());
                    ResolvedSourceRow {
                        metric: *metric,
                        device_id,
                        device_name,
                    }
                })
                .collect(),
        }
    }
}

impl SessionHost {
    /// The devices read over this host's registry and per-metric priority with
    /// the capability probe's answer read per call (BE-50, DEV-04, A-BLE-5).
    pub fn devices_state(&self, probe: &dyn HostCapabilitiesPort) -> DevicesState {
        DevicesState::read(probe, self.devices(), self.source_priority())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::DeviceRegistry;
    use sb_domain::DeviceRole;
    use sb_ports::{Capabilities, DeviceKind, LocalNetworkAccess};
    use sb_testkit::FakeProbe;

    fn controllable() -> Capabilities {
        Capabilities {
            control: true,
            simulation: true,
            resistance: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        }
    }

    fn power_meter() -> Capabilities {
        Capabilities {
            power: true,
            ..Capabilities::default()
        }
    }

    fn probe(ble: bool) -> FakeProbe {
        FakeProbe::new(HostCapabilities {
            ble,
            ant: false,
            background_recording: false,
            notifications: false,
            local_network: LocalNetworkAccess::NotAsked,
        })
    }

    /// A registry with a ready control trainer and a ready power meter.
    fn registry() -> DeviceRegistry {
        let mut registry = DeviceRegistry::new();
        registry.register(
            DeviceId::new("kikr"),
            "Wahoo Kickr",
            DeviceRole::Control,
            DeviceKind::Trainer,
            Some(-59),
        );
        registry
            .connected(
                &DeviceId::new("kikr"),
                "Wahoo Kickr",
                &controllable(),
                1_000,
            )
            .expect("the trainer connects");
        registry.register(
            DeviceId::new("assioma"),
            "Assioma Duo",
            DeviceRole::Power,
            DeviceKind::CyclingPower,
            Some(-66),
        );
        registry
            .connected(
                &DeviceId::new("assioma"),
                "Assioma Duo",
                &power_meter(),
                1_000,
            )
            .expect("the meter connects");
        registry
    }

    #[test]
    fn a_fresh_read_answers_the_probe_answer_empty_rows_and_four_fixed_metric_rows() {
        let state =
            DevicesState::read(&probe(true), &DeviceRegistry::new(), &SourcePriority::new());
        assert_eq!(
            state.capabilities,
            HostCapabilities {
                ble: true,
                ant: false,
                background_recording: false,
                notifications: false,
                local_network: LocalNetworkAccess::NotAsked,
            }
        );
        assert!(state.devices.is_empty());
        let metrics: Vec<Metric> = state.priorities.iter().map(|row| row.metric).collect();
        assert_eq!(
            metrics,
            vec![
                Metric::Power,
                Metric::Cadence,
                Metric::HeartRate,
                Metric::Speed
            ]
        );
        assert!(state.priorities.iter().all(|row| row.device_ids.is_empty()));
        assert_eq!(
            state
                .resolved
                .iter()
                .map(|row| row.metric)
                .collect::<Vec<_>>(),
            metrics
        );
        assert_eq!(
            state
                .resolved
                .iter()
                .map(|row| (row.device_id.as_ref(), row.device_name.as_deref()))
                .collect::<Vec<_>>(),
            vec![(None, None), (None, None), (None, None), (None, None)]
        );
    }

    #[test]
    fn the_probe_answer_is_read_per_call_and_never_cached() {
        let probe = probe(false);
        let registry = DeviceRegistry::new();
        let priority = SourcePriority::new();
        let first = DevicesState::read(&probe, &registry, &priority);
        assert!(!first.capabilities.ble);
        probe.set_answer(HostCapabilities {
            ble: true,
            ant: false,
            background_recording: false,
            notifications: false,
            local_network: LocalNetworkAccess::NotAsked,
        });
        let second = DevicesState::read(&probe, &registry, &priority);
        assert!(second.capabilities.ble);
    }

    #[test]
    fn a_priority_row_naming_the_power_meter_resolves_to_it_while_control_stays_the_trainer() {
        let registry = registry();
        let mut priority = SourcePriority::new();
        priority
            .set_order(
                Metric::Power,
                vec![DeviceId::new("assioma"), DeviceId::new("kikr")],
            )
            .expect("two distinct ids");
        let state = DevicesState::read(&probe(true), &registry, &priority);

        let power = state
            .resolved
            .iter()
            .find(|row| row.metric == Metric::Power)
            .expect("power row");
        assert_eq!(power.device_id, Some(DeviceId::new("assioma")));
        assert_eq!(power.device_name.as_deref(), Some("Assioma Duo"));

        // The control device stays the trainer; its own power capability is
        // not the source the operator named first.
        let control = state
            .devices
            .iter()
            .find(|entry| entry.id == DeviceId::new("kikr"))
            .expect("trainer row");
        assert_eq!(control.role, DeviceRole::Control);
        assert_eq!(
            state
                .priorities
                .iter()
                .find(|row| row.metric == Metric::Power)
                .expect("power priority row")
                .device_ids,
            vec![DeviceId::new("assioma"), DeviceId::new("kikr")]
        );
    }

    #[test]
    fn a_priority_naming_an_absent_device_stays_listed_and_resolves_to_the_next_ready_source() {
        let registry = registry();
        let mut priority = SourcePriority::new();
        priority
            .set_order(
                Metric::Power,
                vec![
                    DeviceId::new("ghost"),
                    DeviceId::new("assioma"),
                    DeviceId::new("kikr"),
                ],
            )
            .expect("distinct ids");
        let state = DevicesState::read(&probe(true), &registry, &priority);

        let power_priority = state
            .priorities
            .iter()
            .find(|row| row.metric == Metric::Power)
            .expect("power priority row");
        assert_eq!(
            power_priority.device_ids,
            vec![
                DeviceId::new("ghost"),
                DeviceId::new("assioma"),
                DeviceId::new("kikr")
            ],
            "an id the registry does not know stays listed"
        );
        let power = state
            .resolved
            .iter()
            .find(|row| row.metric == Metric::Power)
            .expect("power row");
        assert_eq!(power.device_id, Some(DeviceId::new("assioma")));
        assert_eq!(power.device_name.as_deref(), Some("Assioma Duo"));
    }

    #[test]
    fn a_device_that_lacks_a_capability_never_resolves_for_that_metric() {
        let mut registry = DeviceRegistry::new();
        registry.register(
            DeviceId::new("kikr"),
            "Wahoo Kickr",
            DeviceRole::Control,
            DeviceKind::Trainer,
            Some(-59),
        );
        let read_only_erg = Capabilities {
            control: true,
            cadence: true,
            ..Capabilities::default()
        };
        registry
            .connected(&DeviceId::new("kikr"), "Wahoo Kickr", &read_only_erg, 1_000)
            .expect("the trainer connects");
        let mut priority = SourcePriority::new();
        priority
            .set_order(Metric::Power, vec![DeviceId::new("kikr")])
            .expect("one id");
        let state = DevicesState::read(&probe(true), &registry, &priority);

        let power = state
            .resolved
            .iter()
            .find(|row| row.metric == Metric::Power)
            .expect("power row");
        assert_eq!(
            power.device_id, None,
            "no power capability, no power source"
        );
        assert_eq!(power.device_name, None);
        // Its cadence capability still resolves.
        let cadence = state
            .resolved
            .iter()
            .find(|row| row.metric == Metric::Cadence)
            .expect("cadence row");
        assert_eq!(cadence.device_id, Some(DeviceId::new("kikr")));
    }

    #[test]
    fn a_registered_device_that_is_not_ready_does_not_resolve() {
        let mut registry = DeviceRegistry::new();
        registry.register(
            DeviceId::new("kikr"),
            "Wahoo Kickr",
            DeviceRole::Control,
            DeviceKind::Trainer,
            Some(-59),
        );
        let state = DevicesState::read(&probe(true), &registry, &SourcePriority::new());
        assert_eq!(state.devices.len(), 1);
        assert!(
            state.resolved.iter().all(|row| row.device_id.is_none()),
            "an idle entry supplies nothing yet"
        );
    }
}
