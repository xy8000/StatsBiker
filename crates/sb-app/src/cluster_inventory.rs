//! The shared peripheral inventory assembly (CS-08, CLU-15; Q66 = b).
//!
//! The shell's cluster lane feeds the session lane from the device registry on
//! every pass (plan §4.1): this module is the pure assembly of what goes out —
//!
//! * [`published_peripherals`] — the peripherals this device currently holds a
//!   live link to, as `PublishedPeripheral` rows: the device id, its name, its
//!   kind word, the link protocol, the capability word (`control` / `read`),
//!   the link score 1–3 and the measurements behind it from [`LinkMeters`]
//!   (CS-07). A device whose link is gone is absent from the list, so its
//!   inventory row leaves the table within 1 s (CLU-15, CLU-18). A trainer that
//!   appears later is in the next list — published and controlled mid-ride
//!   without restarting the ride (DEV-05).
//! * [`known_devices`] — the read-only `KNOWN` section of this member: the
//!   remembered device list from the device-local store with names, roles and
//!   the per-metric source-priority rank. No control affordance and no score.
//!
//! Nothing here names an adapter and nothing ranks a device (NFR-55).

use sb_domain::cluster_session::TRAINER_KIND;
use sb_domain::{DeviceId, DeviceRole, DeviceState, Metric, SourcePriority};
use sb_ports::{
    DeviceKind, KnownDevice, LinkScore, PeripheralCapability, PublishedPeripheral, RememberedDevice,
};

use crate::cluster_measure::LinkMeters;
use crate::devices::{DeviceEntry, DeviceRegistry};

/// The link protocol word of a peripheral this app holds (CLU-15): the app's
/// peripheral adapter is BLE (DEV-01) and it has no cable-backed peripheral.
pub const PERIPHERAL_PROTOCOL: &str = "ble";

/// The inventory kind word of a discovered peripheral (`trainer`,
/// `heart_rate`, `power`, `cadence`): the vocabulary CLU-15 publishes.
pub fn peripheral_kind_word(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Trainer => TRAINER_KIND,
        DeviceKind::HeartRate => "heart_rate",
        DeviceKind::CyclingPower => "power",
        DeviceKind::SpeedCadence => "cadence",
    }
}

/// CLU-15: a device holds a **live link** while its DEV-05 state is `ready` or
/// `degraded` — a degraded link is still connected, its readings are simply
/// impaired (it still scores and stays owned, Q23 = a). `idle`, `scanning`,
/// `connecting`, `reconnecting`, `lost` and `closed` hold no link: such a
/// peripheral is not in the list and leaves the inventory (CLU-18).
pub fn is_live_link(state: DeviceState) -> bool {
    matches!(state, DeviceState::Ready | DeviceState::Degraded)
}

/// The capability word of a peripheral row (CLU-15): `control` only for a
/// trainer whose connect answer granted the control channel (DEV-01); a
/// read-only trainer and every sensor read `read`.
fn capability_of(entry: &DeviceEntry) -> PeripheralCapability {
    if entry.kind == DeviceKind::Trainer && entry.capabilities.control {
        PeripheralCapability::Control
    } else {
        PeripheralCapability::Read
    }
}

/// The inventory rows of the peripherals this device currently holds a live
/// link to (CLU-15): one row per live device in registry order, with the link
/// score and measurements of its [`LinkMeters`] entry at `now_ms`. The score
/// is recomputed when the 2 s cadence of the meter is due; a peripheral with
/// no attempt recorded yet scores 1 (no full 10 s window, §8.7.1) and carries
/// no round-trip or loss measurement.
///
/// A device that is no longer live is absent from the list: the lane diffs
/// the list against what it published and removes the row (CLU-18).
pub fn published_peripherals(
    registry: &DeviceRegistry,
    meters: &mut LinkMeters,
    now_ms: i64,
) -> Vec<PublishedPeripheral> {
    registry
        .entries()
        .iter()
        .filter(|entry| is_live_link(entry.state))
        .map(|entry| {
            // Recompute the score when the meter's 2 s cadence is due; the
            // meter's last score stands in between (1 without a window).
            let _ = meters.recompute(&entry.id, entry, now_ms);
            let score = meters.score(&entry.id).unwrap_or(LinkScore::ONE);
            let measurements = meters.measurements(&entry.id, entry, now_ms);
            PublishedPeripheral {
                peripheral_id: entry.id.as_str().to_string(),
                name: entry.name.clone(),
                kind: peripheral_kind_word(entry.kind).to_string(),
                protocol: PERIPHERAL_PROTOCOL.to_string(),
                capability: capability_of(entry),
                score,
                rssi_dbm: entry.rssi.map(i16::from),
                rtt_p95_ms: measurements.as_ref().and_then(|m| m.rtt_p95_ms),
                loss_permille: measurements.as_ref().map(|m| m.loss_permille),
            }
        })
        .collect()
}

/// The read-only `KNOWN` rows of this member (Q66 = b): every remembered
/// device of the store in its first-remembered order, with the DEV-04 role
/// word and the 1-based rank in the source-priority list of the role's metric
/// (the `PRIORITY n` column of the Devices screen; `None` for `control` and
/// for a device the priority does not list). Names, roles and priority only —
/// no control and no score.
pub fn known_devices(
    remembered: &[RememberedDevice],
    priority: &SourcePriority,
) -> Vec<KnownDevice> {
    remembered
        .iter()
        .map(|device| KnownDevice {
            device_id: device.id.as_str().to_string(),
            name: device.name.clone(),
            role: device.role.as_str().to_string(),
            priority: priority_rank(device.role, &device.id, priority),
        })
        .collect()
}

fn priority_rank(role: DeviceRole, id: &DeviceId, priority: &SourcePriority) -> Option<u32> {
    let metric: Metric = role.metric()?;
    priority.rank(metric, id).map(|rank| rank as u32 + 1)
}

/// CLU-16: the live readings this device owns, as `publish_reading` hands
/// them to the cluster port — every fresh metric of a live-linked peripheral
/// with its **owner receipt timestamp** (`now - age of the sample`) and this
/// device as `via`. A stale sample or a device that is not in the published
/// inventory is left out.
pub fn owned_proxied_readings(
    readings: &crate::readings::DeviceReadings,
    published: &[PublishedPeripheral],
    own_device_id: &str,
    now_epoch_ms: i64,
) -> Vec<sb_ports::ProxiedReading> {
    let mut out = Vec::new();
    for row in &readings.devices {
        let peripheral_id = row.device_id.as_str();
        if !published
            .iter()
            .any(|peripheral| peripheral.peripheral_id == peripheral_id)
        {
            continue;
        }
        for reading in &row.readings {
            let (Some(value), Some(age_ms)) = (reading.value, reading.age_ms) else {
                continue;
            };
            if reading.stale {
                continue;
            }
            let metric = match reading.metric {
                Metric::Power => "power",
                Metric::HeartRate => "heart_rate",
                Metric::Cadence => "cadence",
                Metric::Speed => continue,
            };
            out.push(sb_ports::ProxiedReading {
                peripheral_id: peripheral_id.to_string(),
                metric: metric.to_string(),
                value: i64::from(value),
                owner_receipt_ms: now_epoch_ms - age_ms.max(0),
                via_device_id: own_device_id.to_string(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::Capabilities;

    fn controllable() -> Capabilities {
        Capabilities {
            control: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        }
    }

    fn heart_rate() -> Capabilities {
        Capabilities {
            heart_rate: true,
            ..Capabilities::default()
        }
    }

    /// A trainer linked with the given capabilities (`connected`): a
    /// controllable trainer answers `control`, the default capabilities
    /// answer a read-only trainer (no control channel). The discovery
    /// registered the device with its signal reading (`FAKE_RSSI_DBM`).
    fn trainer_linked(registry: &mut DeviceRegistry, id: &str, name: &str, caps: &Capabilities) {
        let device = DeviceId::new(id);
        let role = if caps.control {
            DeviceRole::Control
        } else if caps.heart_rate {
            DeviceRole::HeartRate
        } else {
            DeviceRole::Power
        };
        registry.register(
            device.clone(),
            name,
            role,
            DeviceRegistry::kind_for_capabilities(caps),
            Some(-58),
        );
        registry
            .connected(&device, name, caps, 1_000)
            .expect("the trainer link comes up");
    }

    /// A registered peripheral walked to `Ready` through the DEV-05 machine
    /// without a connect answer (its capabilities stay the default).
    fn registered_ready(
        registry: &mut DeviceRegistry,
        id: &str,
        name: &str,
        role: DeviceRole,
        kind: DeviceKind,
        rssi: Option<i8>,
    ) {
        let device = DeviceId::new(id);
        registry.register(device.clone(), name, role, kind, rssi);
        for state in [
            DeviceState::Scanning,
            DeviceState::Connecting,
            DeviceState::Ready,
        ] {
            registry
                .transition(&device, state, 1_000)
                .expect("the DEV-05 step is allowed");
        }
    }

    #[test]
    fn clu15_the_inventory_lists_live_links_with_kind_protocol_and_capability_word() {
        let mut registry = DeviceRegistry::new();
        trainer_linked(&mut registry, "fake-kickr", "Fake Kickr", &controllable());
        trainer_linked(&mut registry, "fake-hr", "Fake HR", &heart_rate());
        // Read-only trainer: kind Trainer, no control channel (DEV-01).
        let ro = DeviceId::new("fake-ro");
        registry.register(
            ro.clone(),
            "Read-only trainer",
            DeviceRole::Control,
            DeviceKind::Trainer,
            None,
        );
        for state in [
            DeviceState::Scanning,
            DeviceState::Connecting,
            DeviceState::Ready,
        ] {
            registry.transition(&ro, state, 1_000).unwrap();
        }
        // Devices without a live link: lost and reconnecting.
        registered_ready(
            &mut registry,
            "fake-lost",
            "Lost meter",
            DeviceRole::Power,
            DeviceKind::CyclingPower,
            Some(-60),
        );
        registry
            .transition(&DeviceId::new("fake-lost"), DeviceState::Lost, 1_000)
            .unwrap();
        registered_ready(
            &mut registry,
            "fake-reconnecting",
            "Reconnecting strap",
            DeviceRole::HeartRate,
            DeviceKind::HeartRate,
            Some(-60),
        );
        registry
            .transition(
                &DeviceId::new("fake-reconnecting"),
                DeviceState::Lost,
                1_000,
            )
            .unwrap();
        registry
            .transition(
                &DeviceId::new("fake-reconnecting"),
                DeviceState::Reconnecting,
                1_001,
            )
            .unwrap();

        let mut meters = LinkMeters::new();
        let rows = published_peripherals(&registry, &mut meters, 2_000);
        assert_eq!(rows.len(), 3, "only the live links are published: {rows:?}");
        let trainer = &rows[0];
        assert_eq!(trainer.peripheral_id, "fake-kickr");
        assert_eq!(trainer.name, "Fake Kickr");
        assert_eq!(trainer.kind, "trainer");
        assert_eq!(trainer.protocol, "ble");
        assert_eq!(trainer.capability, PeripheralCapability::Control);
        assert_eq!(trainer.capability.word(), "control");
        assert_eq!(trainer.rssi_dbm, Some(-58));
        // No attempt recorded yet: no full 10 s window → score 1, no
        // round-trip or loss measurement (never a guessed value).
        assert_eq!(trainer.score, LinkScore::ONE);
        assert_eq!(trainer.rtt_p95_ms, None);
        assert_eq!(trainer.loss_permille, None);

        let strap = &rows[1];
        assert_eq!(strap.kind, "heart_rate");
        assert_eq!(strap.capability, PeripheralCapability::Read);
        assert_eq!(strap.capability.word(), "read");

        let read_only = &rows[2];
        assert_eq!(read_only.kind, "trainer");
        assert_eq!(
            read_only.capability,
            PeripheralCapability::Read,
            "a trainer without the control channel is read-only (DEV-01)"
        );
        assert_eq!(read_only.rssi_dbm, None);
        assert!(
            rows.iter()
                .all(|row| row.peripheral_id != "fake-lost"
                    && row.peripheral_id != "fake-reconnecting"),
            "no row of a device without a live link: {rows:?}"
        );
    }

    #[test]
    fn clu15_a_degraded_link_stays_published_and_a_gone_link_leaves_the_list() {
        let mut registry = DeviceRegistry::new();
        trainer_linked(&mut registry, "fake-kickr", "Fake Kickr", &controllable());
        registry
            .transition(&DeviceId::new("fake-kickr"), DeviceState::Degraded, 1_000)
            .unwrap();
        let mut meters = LinkMeters::new();
        let rows = published_peripherals(&registry, &mut meters, 1_000);
        assert_eq!(
            rows.len(),
            1,
            "a degraded link is still a live link (Q23 = a: score 1 stays owned)"
        );
        // The link drops: the next list is empty — the lane removes the row.
        registry
            .transition(&DeviceId::new("fake-kickr"), DeviceState::Lost, 2_000)
            .unwrap();
        let rows = published_peripherals(&registry, &mut meters, 2_000);
        assert!(rows.is_empty(), "a lost link leaves the list: {rows:?}");
    }

    #[test]
    fn clu15_a_measured_link_carries_its_score_and_measurements() {
        let mut registry = DeviceRegistry::new();
        trainer_linked(&mut registry, "fake-kickr", "Fake Kickr", &controllable());
        let mut meters = LinkMeters::new();
        // A full 10 s window of acknowledged writes at an 18 ms round trip.
        for tick in 0..15u32 {
            let requested = i64::from(tick) * 1_000;
            let ack = sb_ports::Ack {
                at: sb_domain::Millis::from_millis(0),
            };
            meters.record_write(
                &DeviceId::new("fake-kickr"),
                requested,
                &Ok(ack),
                requested + 18,
            );
        }
        let rows = published_peripherals(&registry, &mut meters, 15_000);
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].score,
            LinkScore::THREE,
            "RSSI -58 ≥ −60, p95 18 ms, no loss"
        );
        assert_eq!(rows[0].rtt_p95_ms, Some(18));
        assert_eq!(rows[0].loss_permille, Some(0));
        assert_eq!(rows[0].rssi_dbm, Some(-58));
    }

    #[test]
    fn clu15_a_late_trainer_is_in_the_next_list_without_any_restart() {
        // Pre-ride: only a strap is linked → no trainer row yet.
        let mut registry = DeviceRegistry::new();
        trainer_linked(&mut registry, "fake-hr", "Fake HR", &heart_rate());
        let mut meters = LinkMeters::new();
        let before = published_peripherals(&registry, &mut meters, 1_000);
        assert_eq!(before.len(), 1);
        assert!(before.iter().all(|row| row.kind != "trainer"));
        // The trainer connects mid-ride: the next refresh publishes it.
        trainer_linked(&mut registry, "fake-kickr", "Fake Kickr", &controllable());
        let after = published_peripherals(&registry, &mut meters, 2_000);
        assert_eq!(after.len(), 2);
        assert!(
            after.iter().any(|row| row.kind == "trainer"
                && row.capability == PeripheralCapability::Control)
        );
    }

    #[test]
    fn q66_b_the_known_section_carries_names_roles_and_priority_without_control_or_score() {
        let remembered = vec![
            RememberedDevice::new(
                DeviceId::new("fake-kickr"),
                "Fake Kickr",
                DeviceRole::Control,
            ),
            RememberedDevice::new(DeviceId::new("fake-hr"), "Fake HR", DeviceRole::HeartRate),
            RememberedDevice::new(DeviceId::new("fake-mps"), "Fake MPS", DeviceRole::Power),
        ];
        let mut priority = SourcePriority::new();
        priority
            .set_order(
                Metric::Power,
                vec![DeviceId::new("fake-mps"), DeviceId::new("fake-kickr")],
            )
            .expect("a distinct order is stored");
        let rows = known_devices(&remembered, &priority);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].device_id, "fake-kickr");
        assert_eq!(rows[0].name, "Fake Kickr");
        assert_eq!(rows[0].role, "control");
        assert_eq!(rows[0].priority, None, "control holds no metric priority");
        assert_eq!(rows[1].name, "Fake HR");
        assert_eq!(rows[1].role, "heart_rate");
        assert_eq!(
            rows[1].priority, None,
            "a device the priority does not list has no rank"
        );
        assert_eq!(rows[2].role, "power");
        assert_eq!(rows[2].priority, Some(1), "first in the power list");
        // No control affordance and no score: the row shape carries neither.
        let debug = format!("{:?}", rows[0]).to_lowercase();
        assert!(!debug.contains("score"), "{debug}");
        assert!(!debug.contains("capability"), "{debug}");
        assert!(!debug.contains("permit"), "{debug}");
        assert!(!debug.contains("link"), "{debug}");
    }
}
