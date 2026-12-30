//! The device row's link: presence, the three-bar link level and the redial
//! backoff of the cluster link (CLU-01, CLU-04, CLU-19 amended 2026-12-30,
//! NFR-53 — design comment on issue 633).
//!
//! The Cluster screen renders one three-bar indicator per paired device row
//! (levels 0–3) instead of a `connected` / `not reachable` word. The scale is
//! `CLU-04`'s 1–3 peripheral scale applied to the cluster link's own
//! measurements; the RSSI row does not exist on an IP link, so it is not
//! carried over. Everything here is pure: the adapter feeds measurements and
//! instants, the service keeps the debounced state.

use crate::cluster_session::{
    LinkMeasurements, LinkScore, LinkTransport, SCORE_FULL_LOSS_PERMILLE_MAX,
    SCORE_FULL_RTT_P95_MAX_MS, SCORE_USABLE_LOSS_PERMILLE_MAX, SCORE_USABLE_RECONNECTS_MAX,
    SCORE_USABLE_RTT_P95_MAX_MS,
};

/// CLU-01 (issue 633 §3): connected → lost only after 5 s without an answered
/// keepalive (`Ping` every second); lost → connected on the first answered
/// keepalive. More than one keepalive window, so a single missed window never
/// flips the presented state.
pub const LINK_LOST_SILENCE_MS: u64 = 5_000;

/// CLU-19 amendment (issue 633 §3): a down step of the shown link level renders
/// only after two consecutive 2 s recomputes at the lower level (4 s); an up
/// step renders on the first recompute at the higher level.
pub const LINK_LEVEL_DOWN_RECOMPUTES: u32 = 2;

/// CLU-01 (issue 633 §1): the redial backoff of a paired peer after a dropped
/// link — 1 s → 2 s → 4 s → 8 s → 15 s cap, reset on a successful connection.
pub const REDIAL_BACKOFF_MS: [u64; 5] = [1_000, 2_000, 4_000, 8_000, 15_000];

/// Whether a link with this silence (milliseconds since the last answered
/// keepalive) is still presented as connected. CLU-01: lost only after 5 s
/// without an answered keepalive; `None` (never seen) is not connected.
pub fn link_present(last_seen_age_ms: Option<u64>) -> bool {
    last_seen_age_ms.is_some_and(|age| age < LINK_LOST_SILENCE_MS)
}

/// CLU-01 (issue 669): whether the reconnect driver may dial a paired peer
/// now. Only a peer without an installed link is dialled: an installed link
/// is owned by its loop, which ends the link itself once its frames stop
/// flowing ([`link_silence_ended`]) and thereby arms the redial. The
/// debounced presence of [`link_present`] is a presentation reading and never
/// a redial signal — a long catch-up once aged it out and replaced a link
/// that was still installed.
pub fn link_redial_due(link_installed: bool) -> bool {
    !link_installed
}

/// CLU-01 (issue 669): whether a link loop's channel is over because nothing
/// was heard for the lost-silence window. The loop ends the channel on the
/// same window [`link_present`] debounces, instead of leaving a silent link
/// installed while the reconnect driver would have replaced it.
pub fn link_silence_ended(silence_ms: u64) -> bool {
    !link_present(Some(silence_ms))
}

/// The wait before the next redial after `failed_attempts` consecutive failed
/// attempts (CLU-01). `0` — a paired peer seen on the network that was never
/// connected in this process — is dialled at once; `1` (the link just dropped)
/// waits 1 s, then 2 s, 4 s, 8 s and the 15 s cap. A successful connection
/// resets the count to `0`.
pub fn redial_delay_ms(failed_attempts: u32) -> u64 {
    match failed_attempts {
        0 => 0,
        count => REDIAL_BACKOFF_MS[(count as usize - 1).min(REDIAL_BACKOFF_MS.len() - 1)],
    }
}

/// CLU-04/CLU-19 amendment: the 1–3 level of the cluster link's own
/// measurements (`keepalive RTT over 10 s, missed pongs as loss, reconnect
/// count in 5 min, wired flag`; no RSSI row on an IP link):
///
/// | Level | Condition |
/// |---|---|
/// | 3 | wired, or RTT p95 ≤ 30 ms, loss ≤ 0.5 % and no reconnect in the last 5 min |
/// | 2 | RTT p95 ≤ 80 ms, loss ≤ 2 % and at most one reconnect in the last 5 min |
/// | 1 | anything worse while the link is live (no RTT sample yet included) |
///
/// Level 0 is not a score: it comes only from the lost rule of
/// [`link_present`] and is applied by the snapshot.
pub fn cluster_link_score(measurements: &LinkMeasurements) -> LinkScore {
    if measurements.transport == LinkTransport::Cable {
        return LinkScore::THREE;
    }
    let Some(rtt) = measurements.rtt_p95_ms else {
        return LinkScore::ONE;
    };
    if rtt <= SCORE_FULL_RTT_P95_MAX_MS
        && measurements.loss_permille <= SCORE_FULL_LOSS_PERMILLE_MAX
        && measurements.reconnects_5min == 0
    {
        return LinkScore::THREE;
    }
    if rtt <= SCORE_USABLE_RTT_P95_MAX_MS
        && measurements.loss_permille <= SCORE_USABLE_LOSS_PERMILLE_MAX
        && measurements.reconnects_5min <= SCORE_USABLE_RECONNECTS_MAX
    {
        return LinkScore::TWO;
    }
    LinkScore::ONE
}

/// The shown link level with the hysteresis of the design comment (CLU-19
/// amendment, NFR-53): recomputed every 2 s, an up step renders on the first
/// recompute at the higher level, a down step only after
/// [`LINK_LEVEL_DOWN_RECOMPUTES`] consecutive recomputes strictly below the
/// shown level. Level 0 is never held here — it comes from the lost rule — and
/// a dropped link resets the shown level to the fresh baseline of 1 so a
/// reconnect starts from measured values instead of a stale bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkLevelHysteresis {
    level: u8,
    lower_recomputes: u32,
}

impl Default for LinkLevelHysteresis {
    fn default() -> Self {
        Self::new()
    }
}

impl LinkLevelHysteresis {
    /// The baseline before any measurement: level 1 (anything worse while the
    /// link is live).
    pub const fn new() -> Self {
        Self {
            level: 1,
            lower_recomputes: 0,
        }
    }

    /// The shown level (1..=3).
    pub const fn level(&self) -> u8 {
        self.level
    }

    /// One 2 s recompute at the raw score: answers the shown level.
    pub fn observe(&mut self, score: LinkScore) -> u8 {
        let raw = score.value();
        if raw >= self.level {
            self.level = raw;
            self.lower_recomputes = 0;
        } else {
            self.lower_recomputes += 1;
            if self.lower_recomputes >= LINK_LEVEL_DOWN_RECOMPUTES {
                self.level = raw;
                self.lower_recomputes = 0;
            }
        }
        self.level
    }

    /// The link dropped: the next connection starts from the fresh baseline.
    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measurements(
        transport: LinkTransport,
        rtt_p95_ms: Option<u32>,
        loss_permille: u32,
        reconnects_5min: u32,
    ) -> LinkMeasurements {
        LinkMeasurements {
            transport,
            rssi_dbm: None,
            rtt_p95_ms,
            loss_permille,
            reconnects_5min,
            full_window: true,
        }
    }

    #[test]
    fn clu19_the_level_rows_of_the_design_comment_and_their_edges() {
        let wireless = |rtt, loss, reconnects| {
            cluster_link_score(&measurements(
                LinkTransport::Wireless,
                rtt,
                loss,
                reconnects,
            ))
        };
        // 3 — RTT p95 <= 30 ms, loss <= 0.5 %, no reconnect in the last 5 min.
        assert_eq!(wireless(Some(30), 5, 0), LinkScore::THREE);
        assert_eq!(wireless(Some(4), 0, 0), LinkScore::THREE);
        // 2 — RTT p95 <= 80 ms, loss <= 2 %, at most one reconnect.
        assert_eq!(wireless(Some(31), 5, 0), LinkScore::TWO);
        assert_eq!(wireless(Some(30), 6, 0), LinkScore::TWO);
        assert_eq!(wireless(Some(30), 5, 1), LinkScore::TWO);
        assert_eq!(wireless(Some(80), 20, 1), LinkScore::TWO);
        // 1 — anything worse, the link is still live.
        assert_eq!(wireless(Some(81), 0, 0), LinkScore::ONE);
        assert_eq!(wireless(Some(10), 21, 0), LinkScore::ONE);
        assert_eq!(wireless(Some(10), 0, 2), LinkScore::ONE);
        // No RTT sample yet is never a good link (CLU-04 `full window` rule).
        assert_eq!(wireless(None, 0, 0), LinkScore::ONE);
    }

    #[test]
    fn clu04_the_cluster_link_ignores_the_rssi_row_and_scores_wired_3() {
        // A wired (cable) cluster link is level 3 with no RTT sample at all.
        assert_eq!(
            cluster_link_score(&measurements(LinkTransport::Cable, None, 0, 3)),
            LinkScore::THREE
        );
        // An IP link has no RSSI: a wifi-class link with a good RTT is 3 even
        // with `rssi_dbm: None`.
        assert_eq!(
            cluster_link_score(&measurements(LinkTransport::Wireless, Some(12), 0, 0)),
            LinkScore::THREE
        );
    }

    #[test]
    fn clu19_the_level_hysteresis_steps_up_at_once_and_down_after_two_recomputes() {
        let mut hysteresis = LinkLevelHysteresis::default();
        assert_eq!(hysteresis.level(), 1);
        // Up step on the first recompute at the higher level.
        assert_eq!(hysteresis.observe(LinkScore::THREE), 3);
        // One recompute lower does not move the shown level.
        assert_eq!(hysteresis.observe(LinkScore::ONE), 3);
        // Two consecutive recomputes lower: the down step renders.
        assert_eq!(hysteresis.observe(LinkScore::ONE), 1);
        // A recompute back at the higher level clears the pending down step
        // and renders at once.
        assert_eq!(hysteresis.observe(LinkScore::TWO), 2);
        assert_eq!(hysteresis.observe(LinkScore::ONE), 2);
        assert_eq!(hysteresis.observe(LinkScore::TWO), 2);
        let mut two = LinkLevelHysteresis::new();
        assert_eq!(two.observe(LinkScore::THREE), 3);
        assert_eq!(two.observe(LinkScore::TWO), 3);
        assert_eq!(two.observe(LinkScore::TWO), 2);
    }

    #[test]
    fn nfr53_one_missed_window_keeps_presence_and_a_drop_resets_the_level_baseline() {
        // CLU-01: 3 s of silence is inside the 5 s window — still connected.
        assert!(!link_present(None));
        assert!(link_present(Some(0)));
        assert!(link_present(Some(3_000)));
        assert!(link_present(Some(LINK_LOST_SILENCE_MS - 1)));
        // 5 s without an answered keepalive: lost.
        assert!(!link_present(Some(LINK_LOST_SILENCE_MS)));
        assert!(!link_present(Some(5_001)));
        // NFR-53: after a drop the shown level starts again at 1 (no stale 3).
        let mut hysteresis = LinkLevelHysteresis::new();
        assert_eq!(hysteresis.observe(LinkScore::THREE), 3);
        hysteresis.reset();
        assert_eq!(hysteresis.level(), 1);
        assert_eq!(hysteresis.observe(LinkScore::THREE), 3);
    }

    #[test]
    fn clu01_issue669_an_installed_link_is_never_redialled_and_silence_ends_its_loop() {
        // A peer with an installed link is owned by that link's loop: even a
        // debounced presence that aged out (5 s without a keepalive) is not a
        // redial signal while the link is installed.
        assert!(link_present(Some(2_000)));
        assert!(!link_redial_due(true), "an installed link is not redialled");
        assert!(!link_present(Some(LINK_LOST_SILENCE_MS + 100)));
        assert!(
            !link_redial_due(true),
            "an aged-out presence alone never redials an installed link"
        );
        assert!(link_redial_due(false), "a peer without a link is dialled");
        // The loop itself ends the channel on the lost-silence window.
        assert!(!link_silence_ended(0));
        assert!(!link_silence_ended(LINK_LOST_SILENCE_MS - 1));
        assert!(link_silence_ended(LINK_LOST_SILENCE_MS));
        assert!(link_silence_ended(LINK_LOST_SILENCE_MS + 1));
        assert!(link_silence_ended(12_000));
    }

    #[test]
    fn clu01_the_redial_backoff_is_1_2_4_8_15_seconds_and_resets_on_success() {
        assert_eq!(redial_delay_ms(0), 0);
        assert_eq!(redial_delay_ms(1), 1_000);
        assert_eq!(redial_delay_ms(2), 2_000);
        assert_eq!(redial_delay_ms(3), 4_000);
        assert_eq!(redial_delay_ms(4), 8_000);
        assert_eq!(redial_delay_ms(5), 15_000);
        assert_eq!(redial_delay_ms(99), 15_000);
    }
}
