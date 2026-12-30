//! Per-peripheral link measurement assembly (CS-07, CLU-04; requirements
//! §8.7.1).
//!
//! The domain owns the tables and the windows ([`sb_domain::cluster_session`]
//! `LinkMeter`, `link_score`, `ReachMeter`, `reach`); this module assembles the
//! §8.7.1 **input table** for one peripheral this device owns from the facts
//! the app holds:
//!
//! | Input | Source here |
//! |---|---|
//! | Transport | the radio: a BLE peripheral is [`LinkTransport::Wireless`] (the app has no cable-backed peripheral yet) |
//! | Signal | `DeviceEntry.rssi` (the discovery reading, BE-46) |
//! | Latency | the control round trip: the write's request instant to `Ack.at` |
//! | Loss | failed writes (`Result<Ack, PortError>`) and failed reads over the 10 s window |
//! | Reconnects | a `Ready` after `Reconnecting`/`Lost` in the last 5 min |
//!
//! The 10 s window, the 2 s recompute (`SCORE_RECOMPUTE_MS`) and the score
//! itself stay in the domain meter; this is only the feeding. The shell's
//! inventory publication (CS-08) reads [`LinkMeters::score`] and
//! [`LinkMeters::measurements`] to fill `PublishedPeripheral`.
//!
//! **No weight, no reach**: nothing here ranks devices (NFR-55). A peripheral
//! at score 1 stays owned and controlled (Q23 = a) — the meter never refuses a
//! link.

use std::collections::BTreeMap;

use sb_domain::cluster_session::{LinkMeasurements, LinkMeter, LinkScore, LinkTransport};
use sb_domain::{DeviceId, DeviceState};
use sb_ports::{Ack, PortError};

use crate::devices::DeviceEntry;

/// The transport of a peripheral link the app holds. BLE is a radio link; the
/// app has no cable-backed peripheral (DEV-01), so the cable row of the score
/// table is not reachable from this assembly yet.
pub const PERIPHERAL_TRANSPORT: LinkTransport = LinkTransport::Wireless;

/// The control round trip of one write in milliseconds: the request instant to
/// the moment the device acknowledged it (`Ack.at`). The adapters that
/// acknowledge synchronously leave `Ack.at` at zero (BLE), so the completion
/// instant the caller read from the clock stands in; a completion before the
/// request never yields a negative round trip.
pub fn write_rtt_ms(requested_at_ms: i64, ack: &Ack, completed_at_ms: i64) -> u32 {
    let acked_at = if ack.at.as_millis() > 0 {
        ack.at.as_millis()
    } else {
        completed_at_ms
    };
    let rtt = acked_at.saturating_sub(requested_at_ms);
    u32::try_from(rtt.max(0)).unwrap_or(u32::MAX)
}

/// The link meters of the peripherals this device holds (CLU-04): one domain
/// [`LinkMeter`] per peripheral, fed from the device registry (signal and the
/// reconnect state), the control write outcomes and the failed reads.
///
/// One instant type throughout: epoch milliseconds from the clock port.
#[derive(Debug, Default, Clone)]
pub struct LinkMeters {
    meters: BTreeMap<DeviceId, LinkMeter>,
    states: BTreeMap<DeviceId, DeviceState>,
}

impl LinkMeters {
    pub fn new() -> Self {
        Self::default()
    }

    /// A control write of `device` requested at `requested_at_ms` with the
    /// port's `outcome`, completed at `completed_at_ms`: an acknowledgement
    /// records the round trip, a failure records a lost attempt (no round
    /// trip — the write is one of the failed writes of the §8.7.1 loss row).
    pub fn record_write(
        &mut self,
        device: &DeviceId,
        requested_at_ms: i64,
        outcome: &Result<Ack, PortError>,
        completed_at_ms: i64,
    ) {
        match outcome {
            Ok(ack) => {
                let rtt = write_rtt_ms(requested_at_ms, ack, completed_at_ms);
                self.meter(device)
                    .record_attempt(completed_at_ms, true, Some(rtt));
            }
            Err(_) => {
                self.meter(device)
                    .record_attempt(completed_at_ms, false, None);
            }
        }
    }

    /// One read attempt of a sensor at `at_ms`: `ok = false` is a reading the
    /// device did not deliver (the failed-read half of the loss row).
    pub fn record_read(&mut self, device: &DeviceId, at_ms: i64, ok: bool) {
        self.meter(device).record_attempt(at_ms, ok, None);
    }

    /// The registry moved `device` to `state` at `at_ms`: a `Ready` after the
    /// link was `Reconnecting` or `Lost` (or a `Reconnecting` itself) is one
    /// reconnect of the §8.7.1 reconnect row.
    pub fn observe_state(&mut self, device: &DeviceId, state: DeviceState, at_ms: i64) {
        let previous = self.states.insert(device.clone(), state);
        let was_down = previous
            .is_some_and(|state| matches!(state, DeviceState::Reconnecting | DeviceState::Lost));
        if was_down && state == DeviceState::Ready {
            self.meter(device).record_reconnect(at_ms);
        }
    }

    /// The device is no longer held (forgotten, unpaired, gone from the
    /// registry): its meter goes with it.
    pub fn forget(&mut self, device: &DeviceId) {
        self.meters.remove(device);
        self.states.remove(device);
    }

    /// The measurements of `device` at `now_ms` with the entry's live signal
    /// reading (`DeviceEntry.rssi`); `None` while this device has no meter
    /// for the peripheral.
    pub fn measurements(
        &self,
        device: &DeviceId,
        entry: &DeviceEntry,
        now_ms: i64,
    ) -> Option<LinkMeasurements> {
        let meter = self.meters.get(device)?;
        Some(meter.measurements(now_ms, entry.rssi.map(i16::from)))
    }

    /// The 2 s recompute of `device`'s score: `Some(score)` when the cadence
    /// is due, `None` while it is not — and `None` while this device has no
    /// meter for the peripheral (no attempt recorded yet). The score between
    /// two computations is [`LinkMeters::score`].
    pub fn recompute(
        &mut self,
        device: &DeviceId,
        entry: &DeviceEntry,
        now_ms: i64,
    ) -> Option<LinkScore> {
        let meter = self.meters.get_mut(device)?;
        meter.recompute(now_ms, entry.rssi.map(i16::from))
    }

    /// The score of the last computation of `device` (1 without a full 10 s
    /// window); `None` while this device has no meter for the peripheral.
    pub fn score(&self, device: &DeviceId) -> Option<LinkScore> {
        self.meters.get(device).map(LinkMeter::score)
    }

    /// The domains the meters cover, in device order.
    pub fn devices(&self) -> Vec<DeviceId> {
        self.meters.keys().cloned().collect()
    }

    fn meter(&mut self, device: &DeviceId) -> &mut LinkMeter {
        self.meters
            .entry(device.clone())
            .or_insert_with(|| LinkMeter::new(PERIPHERAL_TRANSPORT))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::Millis;
    use sb_domain::cluster_session::SCORE_RECOMPUTE_MS;
    use sb_ports::{Capabilities, DeviceKind};

    fn device(id: &str) -> DeviceId {
        DeviceId::new(id)
    }

    fn entry(rssi: Option<i8>) -> DeviceEntry {
        DeviceEntry {
            id: device("tacx-neo-2t"),
            name: "Tacx NEO 2T".to_string(),
            role: sb_domain::DeviceRole::Control,
            state: DeviceState::Ready,
            capabilities: Capabilities::default(),
            kind: DeviceKind::Trainer,
            rssi,
            contention: None,
            connection_limit: None,
        }
    }

    fn ack(at_ms: i64) -> Ack {
        Ack {
            at: Millis::from_millis(at_ms),
        }
    }

    /// Scripted profile: one write per second for 15 s, acknowledged after
    /// `rtt_ms` (every `fail_every`-th one fails).
    fn script_writes(meters: &mut LinkMeters, id: &DeviceId, rtt_ms: i64, fail_every: Option<u32>) {
        for tick in 0..15u32 {
            let requested = i64::from(tick) * 1_000;
            let outcome = if fail_every.is_some_and(|every| tick % every == 0) {
                Err(PortError::Disconnected("lost".to_string()))
            } else {
                Ok(ack(0))
            };
            meters.record_write(id, requested, &outcome, requested + rtt_ms);
        }
    }

    #[test]
    fn clu04_the_write_round_trip_comes_from_ack_at_or_the_completion_instant() {
        // `Ack.at` carries the acknowledgement moment when the adapter fills it.
        assert_eq!(write_rtt_ms(1_000, &ack(1_018), 9_999), 18);
        // A synchronous adapter (BLE) leaves `Ack.at` zero: the completion
        // instant the caller read stands in.
        assert_eq!(write_rtt_ms(1_000, &ack(0), 1_012), 12);
        // A clock that moved backwards never produces a negative round trip.
        assert_eq!(write_rtt_ms(1_000, &ack(0), 900), 0);
        assert_eq!(write_rtt_ms(1_000, &ack(500), 1_000), 0);
        assert_eq!(write_rtt_ms(i64::MAX - 1, &ack(0), i64::MAX), 1);
        assert_eq!(
            write_rtt_ms(i64::MIN, &ack(0), i64::MAX),
            u32::MAX,
            "an absurd span saturates instead of wrapping"
        );
    }

    #[test]
    fn clu04_a_scripted_delay_profile_produces_the_expected_score() {
        let id = device("tacx-neo-2t");
        let mut meters = LinkMeters::new();
        assert_eq!(meters.score(&id), None, "no meter before the first attempt");
        // Score 3: RSSI ≥ −60, p95 ≤ 30 ms, no loss, no reconnect, full window.
        script_writes(&mut meters, &id, 18, None);
        let now = 15_000;
        let measurements = meters.measurements(&id, &entry(Some(-52)), now).unwrap();
        assert!(measurements.full_window);
        assert_eq!(measurements.rtt_p95_ms, Some(18));
        assert_eq!(measurements.loss_permille, 0);
        assert_eq!(
            meters.recompute(&id, &entry(Some(-52)), now),
            Some(LinkScore::THREE)
        );
        assert_eq!(meters.score(&id), Some(LinkScore::THREE));
        assert_eq!(meters.devices(), vec![id.clone()]);
        // The recompute honours the 2 s cadence.
        assert_eq!(meters.recompute(&id, &entry(Some(-52)), now + 1_000), None);
        // A weak signal drops it a step: score 2 keeps the peripheral owned
        // and controlled.
        assert_eq!(
            meters.recompute(&id, &entry(Some(-70)), now + SCORE_RECOMPUTE_MS),
            Some(LinkScore::TWO)
        );
        assert_eq!(meters.score(&id), Some(LinkScore::TWO));
    }

    #[test]
    fn clu04_failed_writes_reconnects_and_reads_feed_the_loss_and_reconnect_rows() {
        let id = device("hr-strap");
        // Two failed reads in the window of 39 remaining attempts = 51 ‰:
        // fails the 3-row and the 2-row (≤ 20 ‰) → score 1, still owned and
        // controlled.
        let mut meters = LinkMeters::new();
        for tick in 0..=20 {
            meters.record_read(&id, tick * 500, tick != 3 && tick != 4);
            meters.record_write(&id, tick * 500, &Ok(ack(0)), tick * 500 + 15);
        }
        let measurements = meters.measurements(&id, &entry(Some(-55)), 10_000).unwrap();
        assert!(measurements.full_window);
        assert_eq!(measurements.loss_permille, 51, "2 of 39 attempts failed");
        assert_eq!(measurements.rtt_p95_ms, Some(15));
        assert_eq!(
            meters.recompute(&id, &entry(Some(-55)), 10_000),
            Some(LinkScore::ONE),
            "a peripheral at score 1 stays owned and controlled (Q23 = a)"
        );
        // A failed write is an attempt without a round trip as well.
        let mut meters = LinkMeters::new();
        meters.record_write(&id, 1_000, &Err(PortError::Disconnected("x".into())), 1_020);
        assert_eq!(
            meters
                .measurements(&id, &entry(None), 1_020)
                .unwrap()
                .rtt_p95_ms,
            None,
            "a failed write has no round trip"
        );
        // One reconnect in the last 5 min drops a clean link to score 2.
        let mut meters = LinkMeters::new();
        script_writes(&mut meters, &id, 15, None);
        meters.observe_state(&id, DeviceState::Ready, 0);
        meters.observe_state(&id, DeviceState::Reconnecting, 15_100);
        meters.observe_state(&id, DeviceState::Ready, 15_400);
        let measurements = meters.measurements(&id, &entry(Some(-55)), 15_400).unwrap();
        assert_eq!(measurements.reconnects_5min, 1);
        assert_eq!(
            meters.recompute(&id, &entry(Some(-55)), 15_400),
            Some(LinkScore::TWO)
        );
        // A state that was never down is no reconnect.
        meters.observe_state(&id, DeviceState::Ready, 16_000);
        assert_eq!(
            meters
                .measurements(&id, &entry(Some(-55)), 16_000)
                .unwrap()
                .reconnects_5min,
            1
        );
    }

    #[test]
    fn clu04_forget_drops_the_meter_and_unknown_devices_read_none() {
        let id = device("tacx-neo-2t");
        let mut meters = LinkMeters::new();
        assert!(meters.measurements(&id, &entry(Some(-50)), 1_000).is_none());
        assert_eq!(meters.recompute(&id, &entry(Some(-50)), 1_000), None);
        script_writes(&mut meters, &id, 20, None);
        assert_eq!(
            meters.recompute(&id, &entry(Some(-50)), 15_000),
            Some(LinkScore::THREE)
        );
        meters.forget(&id);
        assert_eq!(meters.score(&id), None);
        assert!(meters.devices().is_empty());
        // A device that came back after a forgotten state starts fresh.
        meters.observe_state(&id, DeviceState::Ready, 20_000);
        assert_eq!(
            meters.score(&id),
            None,
            "observing a state alone makes no meter"
        );
    }
}
