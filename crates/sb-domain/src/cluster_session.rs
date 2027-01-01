//! Cluster-session domain rules (CLU-04, CLU-05, CLU-06, CLU-07, CLU-11;
//! requirements §8.7.1–§8.7.3).
//!
//! One numbered table per rule in the requirement — the peripheral link score
//! (§8.7.1), the reach and the internal election weight (§8.7.1), the ranking
//! and the unseat rule (§8.7.1 rules 3, 5, 7, 9, 10), the quorum table per N
//! with the pair rule (§8.7.2) and the on-demand write permit with its fence
//! ordering (§8.7.3). The module is pure and clock-free: every time is a
//! caller-supplied monotonic millisecond value, so each table row and each
//! §8.7.5 worked example is a plain unit test.
//!
//! Two things the module deliberately does not offer:
//!
//! * `Weight` has no `word()`, no `Display` and no screen-shaped accessor —
//!   NFR-55 holds by construction; the weight is an internal ranking key;
//! * the permit table has no standing lease: a permit is granted on demand
//!   when the owner has something to write, renewed only while values change
//!   and released when writing stops (operator decision 2026-12-29, CLU-07).
//!
//! The one-shot actions carry the **acknowledgement rule** of CLU-10 (pending
//! until the Main's applied mark, `≈ 5 s` fallback) and the **shadow log**: the
//! local record of the replicated ride stream under the one ride id, from
//! which a cluster ride finalises once from the Main's log — a shadow log that
//! disagrees is a conflict for review, never a merge (PLT-17, DATA-02).

use std::collections::VecDeque;

use crate::content_hash::Hasher;
use crate::device::DeviceId;

// --- §4.7 constants (one source: this module) -------------------------------

/// CLU-11: heartbeat the Main every 500 ms.
pub const SESSION_HEARTBEAT_MS: i64 = 500;
/// CLU-11: declared lost after three missed beats (≈ 1.5 s).
pub const SESSION_LOST_AFTER_BEATS: u32 = 3;
/// CLU-04: the peripheral link score window.
pub const SCORE_WINDOW_MS: i64 = 10_000;
/// CLU-04: the link score is recomputed every 2 s.
pub const SCORE_RECOMPUTE_MS: i64 = 2_000;
/// CLU-04: reconnects are counted over the last 5 minutes.
pub const RECONNECT_WINDOW_MS: i64 = 300_000;
/// §8.7.1 rule 5: a challenger needs a weight at least one point higher.
pub const UNSEAT_MARGIN: u8 = 1;
/// §8.7.1 rule 5: the challenge must be sustained for 15 s.
pub const HYSTERESIS_MS: i64 = 15_000;
/// §8.7.1 rule 5: … across at least five consecutive computations.
pub const HYSTERESIS_TICKS: u32 = 5;
/// §8.7.1 rule 5: at most one election per 30 s; a demoted device waits 30 s.
pub const ELECTION_COOLDOWN_MS: i64 = 30_000;
/// §8.7.1 rule 8: the demoted device is Mirrored within 200 ms.
pub const DEMOTE_MS: i64 = 200;
/// CLU-06/§8.7.3: on quorum loss or a failed renewal an owner stops writing within 200 ms.
pub const STOP_WRITES_MS: i64 = 200;
/// CLU-07/§8.7.3: a write permit is valid for 3 s, renewed only while values change.
pub const PERMIT_TTL_MS: i64 = 3_000;
/// CLU-18: another member may claim and re-publish a peripheral within 10 s.
pub const CLAIM_REPUBLISH_MS: i64 = 10_000;
/// LIVE-06/CLU-16: a proxied reading goes stale within 2 s of losing its owner.
pub const PROXY_STALE_MS: i64 = 2_000;
/// CLU-09: the late-joiner snapshot carries the last 120 s of metrics at 1 Hz.
pub const SNAPSHOT_METRICS_MS: i64 = 120_000;
/// CLU-15: the peripheral inventory is refreshed at least every 1 s.
pub const INVENTORY_REFRESH_MS: i64 = 1_000;
/// CLU-15: the peripheral kind word of a trainer — the only kind that can be
/// controlled; a heart-rate strap, power meter or cadence sensor is read-only.
pub const TRAINER_KIND: &str = "trainer";
/// CLU-15: the capability word of a peripheral that can be written to.
pub const CAPABILITY_CONTROL: &str = "control";
/// CLU-15: the capability word of a read-only peripheral.
pub const CAPABILITY_READ: &str = "read";
/// §4.2: `SESSION_VERSION`. Version 2 adds the link-level probe frames
/// (`Frame::LinkProbe` / `Frame::LinkProbeReply`, CLU-04 issue 698): a peer
/// that speaks version 1 is refused with the contract word `protocol version`
/// instead of dying on an unknown frame.
pub const SESSION_PROTO: u16 = 2;
/// §4.2: raw bytes per session chunk (hex on the wire).
pub const SESSION_CHUNK_RAW_BYTES: usize = 1900;
/// §4.2: the largest reassembled session message.
pub const SESSION_MAX_MESSAGE_BYTES: usize = 1_048_576;
/// CLU-10/PLT-03: a non-Main control waits for the Main's acknowledgement; after
/// ~5 s it stops spinning and one quiet notice says the action was not applied.
pub const ACTION_ACK_TIMEOUT_MS: i64 = 5_000;

/// The ride phase words a host publishes into the replicated session document.
pub const RIDE_PHASE_RUNNING: &str = "running";
pub const RIDE_PHASE_PAUSED: &str = "paused";
pub const RIDE_PHASE_FINISHED: &str = "finished";
/// SYNC-18 discard: the ride ended without being finalised (no trace).
pub const RIDE_PHASE_DISCARDED: &str = "discarded";

/// Whether a ride document is a ride still being ridden or mirrored: `running`
/// or `paused`. `finished` and `discarded` end the mirror; any other word too.
pub fn ride_phase_is_live(phase: &str) -> bool {
    matches!(phase, RIDE_PHASE_RUNNING | RIDE_PHASE_PAUSED)
}

// --- §8.7.1 score and reach thresholds --------------------------------------

/// CLU-15: the record-only rule. A session is record-only while its inventory
/// holds **no controllable trainer** — the inventory is empty, holds only
/// read-only peripherals, or only a trainer whose capability is `read`
/// (DEV-01): the clock and the recording run, no setpoint is written, and the
/// notice names the missing trainer. A trainer that appears later is published
/// and controlled mid-ride without restarting the ride (DEV-05): the rule is
/// re-evaluated over the current inventory rows, never latched.
///
/// `peripherals` are the `(kind, capability)` words of the published rows.
pub fn record_only<'a>(peripherals: impl IntoIterator<Item = (&'a str, &'a str)>) -> bool {
    !peripherals
        .into_iter()
        .any(|(kind, capability)| kind == TRAINER_KIND && capability == CAPABILITY_CONTROL)
}

/// §8.7.1 score 3: wireless RSSI ≥ −60 dBm.
pub const SCORE_FULL_RSSI_MIN_DBM: i16 = -60;
/// §8.7.1 score 3: control round-trip p95 ≤ 30 ms.
pub const SCORE_FULL_RTT_P95_MAX_MS: u32 = 30;
/// §8.7.1 score 3: failed reads and writes ≤ 0.5 % (5 ‰).
pub const SCORE_FULL_LOSS_PERMILLE_MAX: u32 = 5;
/// §8.7.1 score 2: wireless RSSI ≥ −75 dBm.
pub const SCORE_USABLE_RSSI_MIN_DBM: i16 = -75;
/// §8.7.1 score 2: control round-trip p95 ≤ 80 ms.
pub const SCORE_USABLE_RTT_P95_MAX_MS: u32 = 80;
/// §8.7.1 score 2: failed reads and writes ≤ 2 % (20 ‰).
pub const SCORE_USABLE_LOSS_PERMILLE_MAX: u32 = 20;
/// §8.7.1 score 2: at most one reconnect in 5 min.
pub const SCORE_USABLE_RECONNECTS_MAX: u32 = 1;

/// §8.7.1 reach 6: wired Ethernet at ≥ 100 Mbit/s …
pub const REACH_WIRED_MIN_MBPS: u32 = 100;
/// … with RTT p95 ≤ 5 ms …
pub const REACH_WIRED_RTT_P95_MAX_MS: u32 = 5;
/// §8.7.1 reach 4: wireless with RTT p95 ≤ 30 ms …
pub const REACH_GOOD_RTT_P95_MAX_MS: u32 = 30;
/// … and loss ≤ 0.5 % (5 ‰).
pub const REACH_GOOD_LOSS_PERMILLE_MAX: u32 = 5;
/// §8.7.1 reach 2: wireless with RTT p95 ≤ 80 ms.
pub const REACH_USABLE_RTT_P95_MAX_MS: u32 = 80;
/// §8.7.1 rule 2: reach 2 and above is eligible for Main; 1 and 0 are not.
pub const REACH_ELIGIBLE_MIN: u8 = 2;
/// CLU-05 (issue 698): a reach band below the held reach lands only after
/// this many consecutive 2 s recomputes below it (4 s); a band at or above
/// the held reach lands on the first recompute.
pub const REACH_DOWN_RECOMPUTES: u32 = 2;

/// §8.7.1 rule 9: the warning word when every member's reach is marginal.
pub const NO_ELIGIBLE_MAIN: &str = "no eligible Main";
/// CLU-13: the member-kind word of a display-only member.
pub const DISPLAY_ONLY_WORD: &str = "display only";

// --- device identity --------------------------------------------------------

/// A cluster member's device id: 32 lowercase hex characters (128 bits), the
/// same text `sb-cluster`'s identity uses. Fixed width, so the lexicographic
/// order is the numeric order — the "smaller device id" tie-break of §8.7.1
/// rule 3 is therefore identical on every member.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClusterDeviceId(String);

impl ClusterDeviceId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The canonical 32-hex form of a 128-bit device id.
    pub fn from_bytes(bytes: &[u8; 16]) -> Self {
        let mut out = String::with_capacity(32);
        for byte in bytes {
            for nibble in [byte >> 4, byte & 0x0f] {
                out.push(char::from_digit(u32::from(nibble), 16).expect("a hex digit"));
            }
        }
        Self(out)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ClusterDeviceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

// --- roles, presence and member kind (CLU-03, CLU-11, CLU-13) ---------------

/// The membership role word (CLU-03, §4.6 DTO `role`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionRole {
    Main,
    Mirrored,
    Joining,
    Lost,
}

impl SessionRole {
    /// The contract word: `main`, `mirrored`, `joining`, `lost`.
    pub const fn word(self) -> &'static str {
        match self {
            SessionRole::Main => "main",
            SessionRole::Mirrored => "mirrored",
            SessionRole::Joining => "joining",
            SessionRole::Lost => "lost",
        }
    }
}

/// The membership presence word (CLU-03, CLU-11): `current` while the
/// heartbeat is on time, `silent` after one missed beat, `lost` after three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Presence {
    Current,
    Silent,
    Lost,
}

impl Presence {
    pub const fn word(self) -> &'static str {
        match self {
            Presence::Current => "current",
            Presence::Silent => "silent",
            Presence::Lost => "lost",
        }
    }
}

/// CLU-13: a member is ordinary or `display only` (no radio, owns nothing,
/// holds no permit, counts toward quorum, reach-only weight).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MemberKind {
    Standard,
    DisplayOnly,
}

impl MemberKind {
    pub const fn is_display_only(self) -> bool {
        matches!(self, MemberKind::DisplayOnly)
    }
}

/// CLU-11: presence from the last heartbeat — current within one beat
/// interval, silent after one missed beat, lost after three missed beats
/// (`SESSION_LOST_AFTER_BEATS`, ≈ 1.5 s). A member never heard is lost.
pub fn presence_from_heartbeat(last_beat_ms: Option<i64>, at_ms: i64) -> Presence {
    let Some(last_beat_ms) = last_beat_ms else {
        return Presence::Lost;
    };
    let elapsed = at_ms - last_beat_ms;
    if elapsed <= SESSION_HEARTBEAT_MS {
        Presence::Current
    } else if elapsed < i64::from(SESSION_LOST_AFTER_BEATS) * SESSION_HEARTBEAT_MS {
        Presence::Silent
    } else {
        Presence::Lost
    }
}

// --- §8.7.1 peripheral link score (CLU-04) ----------------------------------

/// The transport a peripheral link runs on (§8.7.1 score table).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkTransport {
    Cable,
    Wireless,
}

impl LinkTransport {
    /// The diagnostics-export word (`cable` | `wireless`, NFR-55 exception:
    /// the export file only, never a screen).
    pub const fn word(self) -> &'static str {
        match self {
            LinkTransport::Cable => "cable",
            LinkTransport::Wireless => "wireless",
        }
    }
}

/// The shown 1–3 peripheral link score (§8.7.1). `value()` is the DTO number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinkScore(u8);

impl LinkScore {
    pub const ONE: Self = Self(1);
    pub const TWO: Self = Self(2);
    pub const THREE: Self = Self(3);

    pub const fn value(self) -> u8 {
        self.0
    }

    /// The stored score back into a score (1..=3).
    pub const fn from_value(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::ONE),
            2 => Some(Self::TWO),
            3 => Some(Self::THREE),
            _ => None,
        }
    }
}

/// One peripheral link's measurements over the 10 s window, as its owner
/// collects them (§8.7.1 input table). `full_window` is false until a whole
/// window of measurements exists; `rssi_dbm` is `None` where the OS does not
/// expose the signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LinkMeasurements {
    pub transport: LinkTransport,
    pub rssi_dbm: Option<i16>,
    pub rtt_p95_ms: Option<u32>,
    pub loss_permille: u32,
    pub reconnects_5min: u32,
    pub full_window: bool,
}

/// The §8.7.1 score table, one function:
///
/// | Score | Condition |
/// |---|---|
/// | 3 | full window and (cable, or wireless RSSI ≥ −60 dBm, p95 ≤ 30 ms, loss ≤ 0.5 %, no reconnect) |
/// | 2 | full window and wireless RSSI ≥ −75 dBm, p95 ≤ 80 ms, loss ≤ 2 %, at most one reconnect |
/// | 1 | anything worse, including no full window |
///
/// A wireless link without an RSSI reading cannot satisfy an RSSI row and
/// scores 1; a peripheral at score 1 is still owned and controlled normally
/// (Q23 = a).
pub fn link_score(measurements: &LinkMeasurements) -> LinkScore {
    if !measurements.full_window {
        return LinkScore::ONE;
    }
    if measurements.transport == LinkTransport::Cable {
        return LinkScore::THREE;
    }
    let (Some(rssi), Some(rtt)) = (measurements.rssi_dbm, measurements.rtt_p95_ms) else {
        return LinkScore::ONE;
    };
    if rssi >= SCORE_FULL_RSSI_MIN_DBM
        && rtt <= SCORE_FULL_RTT_P95_MAX_MS
        && measurements.loss_permille <= SCORE_FULL_LOSS_PERMILLE_MAX
        && measurements.reconnects_5min == 0
    {
        return LinkScore::THREE;
    }
    if rssi >= SCORE_USABLE_RSSI_MIN_DBM
        && rtt <= SCORE_USABLE_RTT_P95_MAX_MS
        && measurements.loss_permille <= SCORE_USABLE_LOSS_PERMILLE_MAX
        && measurements.reconnects_5min <= SCORE_USABLE_RECONNECTS_MAX
    {
        return LinkScore::TWO;
    }
    LinkScore::ONE
}

// --- §8.7.1 reach and the internal weight (CLU-04, CLU-05, NFR-55) ----------

/// The reach points (0–6) of a device's own link to the mesh: `wired 6, good
/// wireless 4, usable 2, marginal 1, not yet measured 0` (CLU-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Reach(u8);

impl Reach {
    pub const UNMEASURED: Self = Self(0);
    pub const MARGINAL: Self = Self(1);
    pub const USABLE: Self = Self(2);
    pub const GOOD: Self = Self(4);
    pub const WIRED: Self = Self(6);

    pub const fn points(self) -> u8 {
        self.0
    }

    /// §8.7.1 rule 2: eligibility is about reach — 1 or 0 is not a Main
    /// candidate, 2 and above is.
    pub const fn is_eligible(self) -> bool {
        self.0 >= REACH_ELIGIBLE_MIN
    }
}

/// A device's own link to the mesh (§8.7.1 reach component). No measurement
/// yet is the `UNMEASURED` reach (0), never a guessed value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReachMeasurements {
    pub wired_mbps: Option<u32>,
    pub rtt_p95_ms: Option<u32>,
    pub loss_permille: Option<u32>,
}

/// The §8.7.1 reach table:
///
/// | Reach | Condition |
/// |---|---|
/// | 6 | wired Ethernet ≥ 100 Mbit/s with RTT p95 ≤ 5 ms and 0 % loss |
/// | 4 | wireless with RTT p95 ≤ 30 ms and loss ≤ 0.5 % |
/// | 2 | wireless with RTT p95 ≤ 80 ms |
/// | 1 | worse (including a wired link below the wired bar) |
/// | 0 | not yet measured (no RTT or no loss sample) |
pub fn reach(measurements: &ReachMeasurements) -> Reach {
    let (Some(rtt), Some(loss)) = (measurements.rtt_p95_ms, measurements.loss_permille) else {
        return Reach::UNMEASURED;
    };
    if let Some(mbps) = measurements.wired_mbps {
        if mbps >= REACH_WIRED_MIN_MBPS && rtt <= REACH_WIRED_RTT_P95_MAX_MS && loss == 0 {
            return Reach::WIRED;
        }
        return Reach::MARGINAL;
    }
    if rtt <= REACH_GOOD_RTT_P95_MAX_MS && loss <= REACH_GOOD_LOSS_PERMILLE_MAX {
        return Reach::GOOD;
    }
    if rtt <= REACH_USABLE_RTT_P95_MAX_MS {
        return Reach::USABLE;
    }
    Reach::MARGINAL
}

/// The internal election weight, 0–9 (§8.7.1). **Never shown** (NFR-55): the
/// type deliberately has no `word()`, no `Display` and no screen accessor, so
/// the weight cannot leak into a view, badge, notice or accessibility node by
/// accident; `points()` exists for the ranking only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Weight(u8);

impl Weight {
    /// The numeric weight for the ranking. Not a value for display.
    pub const fn points(self) -> u8 {
        self.0
    }
}

/// Weight = reach points + the highest owned peripheral link score (0 if the
/// device owns none): 0–9 (§8.7.1 weight table).
pub const fn weight_of(reach: Reach, highest_owned: Option<LinkScore>) -> Weight {
    let owned = match highest_owned {
        Some(score) => score.value(),
        None => 0,
    };
    Weight(reach.points() + owned)
}

// --- §8.7.1 rule 3 ranking and rule 7 preferred candidate (CLU-11) ----------

/// One member as the election sees it: reach, the link scores of the
/// peripherals it owns, how many it published and its peripheral round-trip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElectionCandidate {
    pub device_id: ClusterDeviceId,
    pub reach: Reach,
    pub owned_scores: Vec<LinkScore>,
    pub published_peripherals: u32,
    pub peripheral_rtt_p95_ms: Option<u32>,
}

impl ElectionCandidate {
    /// The internal weight: reach + the highest owned link score.
    pub fn weight(&self) -> Weight {
        weight_of(self.reach, self.owned_scores.iter().max().copied())
    }

    pub fn owns_peripheral(&self) -> bool {
        !self.owned_scores.is_empty()
    }

    /// §8.7.1 rule 2: eligibility is reach 2 or above.
    pub fn eligible(&self) -> bool {
        self.reach.is_eligible()
    }
}

/// Sort the candidates by the one ranking every member computes identically
/// (§8.7.1 rule 3): highest weight, then more published peripherals, then the
/// lower peripheral round-trip (a device with no peripheral to measure sorts
/// after any measured round-trip), then the smaller device id.
fn rank_refs(mut ranked: Vec<&ElectionCandidate>) -> Vec<&ElectionCandidate> {
    ranked.sort_by(|a, b| {
        b.weight()
            .points()
            .cmp(&a.weight().points())
            .then_with(|| b.published_peripherals.cmp(&a.published_peripherals))
            .then_with(|| {
                a.peripheral_rtt_p95_ms
                    .unwrap_or(u32::MAX)
                    .cmp(&b.peripheral_rtt_p95_ms.unwrap_or(u32::MAX))
            })
            .then_with(|| a.device_id.cmp(&b.device_id))
    });
    ranked
}

/// Every candidate in ranking order, best first (§8.7.1 rule 3).
pub fn rank_candidates(candidates: &[ElectionCandidate]) -> Vec<&ElectionCandidate> {
    rank_refs(candidates.iter().collect())
}

/// The preferred Main every member picks from the same table (§8.7.1 rules 3
/// and 7): the highest-ranked eligible candidate. `None` is the `no eligible
/// Main` state of rule 9 — every member's reach is marginal or unmeasured.
pub fn preferred_candidate(candidates: &[ElectionCandidate]) -> Option<&ElectionCandidate> {
    rank_candidates(candidates)
        .into_iter()
        .find(|candidate| candidate.eligible())
}

// --- §8.7.1 rule 10 owner-loss fallback (Q22 = b) ---------------------------

/// Q22 = b / §8.7.1 rule 10: when the Main owns nothing and its only owner
/// leaves, authority falls to the best remaining member that owns a
/// peripheral — a second election with ownership as criterion 1.
///
/// `candidates` are the remaining members (the incumbent excluded). Returns
/// `None` when no fallback applies: the incumbent owns a peripheral itself, or
/// no remaining eligible member owns one (then the ordinary weight rule holds
/// and the incumbent keeps the fence).
///
/// Authority gained this way is kept while that member is healthy
/// ([`AuthorityBasis::OwnerLossFallback`]): a returning owner does not preempt
/// it.
pub fn owner_loss_fallback(
    candidates: &[ElectionCandidate],
    incumbent_owns_nothing: bool,
) -> Option<&ElectionCandidate> {
    if !incumbent_owns_nothing {
        return None;
    }
    let owners: Vec<&ElectionCandidate> = candidates
        .iter()
        .filter(|candidate| candidate.eligible() && candidate.owns_peripheral())
        .collect();
    rank_refs(owners).into_iter().next()
}

// --- §8.7.1 rules 5, 6, 8: unseat decision, hysteresis, cooldown (CLU-11) ---

/// How the incumbent holds the session fence (Q22 = b, §8.7.1 rule 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuthorityBasis {
    /// Won in the weight election at session start or after a failure.
    WeightElection,
    /// Gained through the owner-loss fallback: kept while the holder is
    /// healthy, so a challenger — a returning owner included — does not
    /// preempt it while it is healthy.
    OwnerLossFallback,
}

/// The incumbent Main as the decision needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncumbentFacts {
    pub weight: Weight,
    pub published_peripherals: u32,
    pub reach: Reach,
    pub presence: Presence,
    pub basis: AuthorityBasis,
}

/// The best-ranked other member as the decision needs it. A candidate whose
/// reach is below 2 never unseats (it is not eligible for Main).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChallengerFacts {
    pub device_id: ClusterDeviceId,
    pub weight: Weight,
    pub published_peripherals: u32,
    pub reach: Reach,
}

/// One computation of the unseat rule: the incumbent, the best challenger and
/// the clock (`at_ms` is the caller's monotonic session time, as is
/// `last_election_at_ms`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElectionObservation {
    pub at_ms: i64,
    pub incumbent: IncumbentFacts,
    pub challenger: Option<ChallengerFacts>,
    pub last_election_at_ms: Option<i64>,
}

/// What triggered an election call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ElectionTrigger {
    /// §8.7.1 rule 5: a challenger outranks the incumbent and held it for the
    /// hysteresis window and cooldown.
    ChallengerBeatsIncumbent,
    /// §8.7.1 rules 2, 5, 9: the incumbent's reach dropped below 2 — the
    /// cooldown is waived and the election is immediate.
    IncumbentIneligible,
    /// CLU-11: the incumbent missed three heartbeats (presence `lost`) — the
    /// cooldown is waived and the election is immediate.
    IncumbentSilent,
}

/// The decision of one computation (§8.7.1 rules 5, 6, 7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElectionDecision {
    /// The incumbent keeps the session fence; no election is called.
    Keep,
    /// A challenger beats the incumbent but the 15 s / five-computation window
    /// is not met yet.
    Hysteresis { elapsed_ms: i64, ticks: u32 },
    /// Call an election now; the quorum grants one new session fence.
    Call { trigger: ElectionTrigger },
    /// The rule wants an election but the 30 s cooldown blocks it.
    Cooldown { remaining_ms: i64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Campaign {
    challenger: ClusterDeviceId,
    since_ms: i64,
    ticks: u32,
}

/// The per-member memory of a running challenge: which challenger, since when
/// and across how many consecutive computations (§8.7.1 rule 5).
#[derive(Debug, Clone, Default)]
pub struct UnseatTracker {
    campaign: Option<Campaign>,
}

impl UnseatTracker {
    pub fn new() -> Self {
        Self::default()
    }
}

/// The 30 s bar of §8.7.1 rules 5 and 8 as one function: 0 while no election
/// ran within `ELECTION_COOLDOWN_MS` (or none ever ran), otherwise the
/// milliseconds still to wait. A demoted device uses it with its own demotion
/// time (it may not call an election for 30 s); the challenger rule uses it
/// with the last election time.
pub fn cooldown_remaining_ms(at_ms: i64, since_ms: Option<i64>) -> i64 {
    match since_ms {
        Some(since_ms) => (since_ms + ELECTION_COOLDOWN_MS - at_ms).max(0),
        None => 0,
    }
}

/// §8.7.1 rule 5: a challenger outranks the incumbent with a weight at least
/// `UNSEAT_MARGIN` (one point) higher, or with an equal weight and strictly
/// more published peripherals. The remaining tie-breaks never unseat: one
/// dropped packet or one RSSI sample changes nothing (NFR-53).
pub fn challenger_beats_incumbent(
    incumbent: &IncumbentFacts,
    challenger: &ChallengerFacts,
) -> bool {
    let challenger_weight = challenger.weight.points();
    let incumbent_weight = incumbent.weight.points();
    if challenger_weight.saturating_sub(incumbent_weight) >= UNSEAT_MARGIN {
        return true;
    }
    challenger_weight == incumbent_weight
        && challenger.published_peripherals > incumbent.published_peripherals
}

/// The §8.7.1 rules 5–9 unseat rule, evaluated on every score computation:
///
/// 1. an incumbent whose reach dropped below 2, or whose heartbeat is lost,
///    is re-elected at once — the cooldown is waived (rules 2, 5, 9; CLU-11);
/// 2. an incumbent that holds the fence through the owner-loss fallback is not
///    preempted while it is healthy (rule 10, Q22 = b);
/// 3. otherwise an eligible challenger must beat it by the margin for 15 s
///    across at least five consecutive computations, and at most one election
///    runs per 30 s.
pub fn decide_election(
    tracker: &mut UnseatTracker,
    observation: &ElectionObservation,
) -> ElectionDecision {
    let incumbent = &observation.incumbent;
    if !incumbent.reach.is_eligible() {
        tracker.campaign = None;
        return ElectionDecision::Call {
            trigger: ElectionTrigger::IncumbentIneligible,
        };
    }
    if incumbent.presence == Presence::Lost {
        tracker.campaign = None;
        return ElectionDecision::Call {
            trigger: ElectionTrigger::IncumbentSilent,
        };
    }
    if incumbent.basis == AuthorityBasis::OwnerLossFallback {
        tracker.campaign = None;
        return ElectionDecision::Keep;
    }
    let Some(challenger) = &observation.challenger else {
        tracker.campaign = None;
        return ElectionDecision::Keep;
    };
    if !challenger.reach.is_eligible() || !challenger_beats_incumbent(incumbent, challenger) {
        tracker.campaign = None;
        return ElectionDecision::Keep;
    }
    let ticks = match &mut tracker.campaign {
        Some(campaign) if campaign.challenger == challenger.device_id => {
            campaign.ticks += 1;
            campaign.ticks
        }
        _ => {
            tracker.campaign = Some(Campaign {
                challenger: challenger.device_id.clone(),
                since_ms: observation.at_ms,
                ticks: 1,
            });
            1
        }
    };
    let since_ms = tracker
        .campaign
        .as_ref()
        .map_or(observation.at_ms, |campaign| campaign.since_ms);
    let elapsed_ms = (observation.at_ms - since_ms).max(0);
    if elapsed_ms < HYSTERESIS_MS || ticks < HYSTERESIS_TICKS {
        return ElectionDecision::Hysteresis { elapsed_ms, ticks };
    }
    let remaining_ms = cooldown_remaining_ms(observation.at_ms, observation.last_election_at_ms);
    if remaining_ms > 0 {
        return ElectionDecision::Cooldown { remaining_ms };
    }
    tracker.campaign = None;
    ElectionDecision::Call {
        trigger: ElectionTrigger::ChallengerBeatsIncumbent,
    }
}

// --- §8.7.2 quorum per N and the pair rule (CLU-06) --------------------------

/// The quorum of a session with `members` devices (§8.7.2, CLU-06): N = 1 is
/// the device itself; N = 2 is the pair rule — `quorum = 1` because only the
/// Main participates (`pair = true`); from N = 3 the majority `floor(N/2)+1`.
/// `members == 0` is the empty row no session can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Quorum {
    pub members: u32,
    pub quorum: u32,
    pub pair: bool,
}

impl Quorum {
    pub fn of(members: u32) -> Self {
        match members {
            0 => Quorum {
                members: 0,
                quorum: 0,
                pair: false,
            },
            1 => Quorum {
                members: 1,
                quorum: 1,
                pair: false,
            },
            2 => Quorum {
                members: 2,
                quorum: 1,
                pair: true,
            },
            n => Quorum {
                members: n,
                quorum: n / 2 + 1,
                pair: false,
            },
        }
    }
}

/// §8.7.2 table per N: is a quorum held? `alive` is the number of live
/// members, `main_alive` whether this set's Main is alive.
///
/// * N = 2 (pair): held while the Main is alive alone — a Mirror that sleeps,
///   backgrounds or leaves never takes the quorum away; a lost Main leaves no
///   quorum that could grant anything.
/// * N ≥ 3: held while a majority of the set is alive (re-electing only if the
///   lost device was Main).
pub fn quorum_held(members: u32, alive: u32, main_alive: bool) -> bool {
    if members == 0 {
        return false;
    }
    let quorum = Quorum::of(members);
    if quorum.pair {
        main_alive
    } else {
        alive >= quorum.quorum
    }
}

/// CLU-06/CLU-13: may this member hold a write permit? Only the Main in a
/// pair (a Mirror is never a permit holder at N = 2); from N = 3 every present
/// member may, because every member may own and control its peripherals; a
/// display-only member holds no permit at any N; joining and lost members
/// never do.
pub fn may_hold_permit(role: SessionRole, kind: MemberKind, members: u32) -> bool {
    if kind.is_display_only() {
        return false;
    }
    match role {
        SessionRole::Main => true,
        SessionRole::Mirrored => !Quorum::of(members).pair && members >= 3,
        SessionRole::Joining | SessionRole::Lost => false,
    }
}

/// §8.7.2 rule 4: a clean leave reconfigures N with the consent of a quorum
/// of the old set. `accepting` are the old members that accept, `main_accepts`
/// whether the old Main does (the pair rule turns on it at N = 2). The last
/// member's leave ends the session rather than reconfiguring N.
pub fn clean_leave_accepted(members: u32, accepting: u32, main_accepts: bool) -> bool {
    members > 1 && quorum_held(members, accepting, main_accepts)
}

/// §8.7.2: the membership after an accepted clean leave — N = N − 1, and the
/// session continues under the new row of the quorum table (N = 4 → 3 with
/// quorum 2, N = 3 → the N = 2 pair, N = 2 → a single-device session).
pub fn members_after_clean_leave(members: u32) -> u32 {
    members.saturating_sub(1)
}

// --- §8.7.3 on-demand permit and fence ordering (CLU-07) --------------------

/// One on-demand write permit for one peripheral (§8.7.3 permit table): the
/// owner requests it when it has something to write, the quorum grants it at
/// the next fence, the owner writes while it is valid and releases it when it
/// stops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permit {
    pub peripheral: DeviceId,
    /// The owner — the only writer; a permit is never granted to a non-owner.
    pub holder: ClusterDeviceId,
    /// Monotonic fence token from the same quorum as the election fence.
    pub fence: u64,
    pub issued_at_ms: i64,
    pub expires_at_ms: i64,
}

impl Permit {
    /// Valid from `issued_at_ms` (inclusive) to `expires_at_ms` (exclusive).
    pub fn is_valid_at(&self, at_ms: i64) -> bool {
        at_ms >= self.issued_at_ms && at_ms < self.expires_at_ms
    }
}

/// Why a grant was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GrantRefusal {
    /// Without quorum there is no permit and no write — the session records only.
    NoQuorum,
    /// The device may not hold a permit: display only, or a Mirror at N = 2.
    NotPermitted,
}

impl GrantRefusal {
    /// The contract word of the refusal (`no quorum` | `not permitted`),
    /// carried in the cluster log's `reason` (issue 738).
    pub fn word(self) -> &'static str {
        match self {
            GrantRefusal::NoQuorum => "no quorum",
            GrantRefusal::NotPermitted => "not permitted",
        }
    }

    /// Parse a refusal word; an unknown word is `None`, never a fallback.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "no quorum" => Some(GrantRefusal::NoQuorum),
            "not permitted" => Some(GrantRefusal::NotPermitted),
            _ => None,
        }
    }
}

/// The answer to a permit request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrantOutcome {
    Granted(Permit),
    Refused(GrantRefusal),
}

/// What a permit request is allowed to do: the quorum state and the
/// requester's own membership facts (CLU-06, CLU-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GrantAuthority {
    pub quorum_held: bool,
    pub role: SessionRole,
    pub kind: MemberKind,
    pub members: u32,
}

/// The answer to a renewal. Renewal is the on-demand rule in one place: it
/// extends the TTL only while values change and only on a quorum
/// acknowledgement; a failed renewal leaves the permit to expire and the owner
/// stops writing within `STOP_WRITES_MS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenewOutcome {
    Renewed(Permit),
    /// Nothing changed — no renewal is requested or applied.
    Unchanged,
    /// The renewal could not reach the quorum: a failed renewal.
    NoQuorum,
    /// No valid permit for this (peripheral, owner) at this time — after
    /// expiry the owner must request a fresh grant at the next fence.
    NoPermit,
}

/// The verdict on a write at the owner's door (§8.7.3 invariant 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WriteVerdict {
    Allowed,
    NoPermit,
    /// The stored permit names another holder than the writer.
    NotHolder,
    /// The command does not carry the permit's current fence.
    FenceMismatch,
    /// The permit expired (or is not valid yet).
    Expired,
    /// The writer is not the owner of the peripheral — one radio writer only.
    NotOwner,
    /// The owner accepted the command under its permit but its trainer write
    /// did not complete (issue 734): the controller's ladder asks again.
    WriteFailed,
}

impl WriteVerdict {
    /// Every verdict, in the order of the enum.
    pub const ALL: [WriteVerdict; 7] = [
        WriteVerdict::Allowed,
        WriteVerdict::NoPermit,
        WriteVerdict::NotHolder,
        WriteVerdict::FenceMismatch,
        WriteVerdict::Expired,
        WriteVerdict::NotOwner,
        WriteVerdict::WriteFailed,
    ];

    /// The wire word of a verdict carried on the routed command
    /// acknowledgement back to the controller (CLU-16).
    pub const fn word(self) -> &'static str {
        match self {
            WriteVerdict::Allowed => "allowed",
            WriteVerdict::NoPermit => "no_permit",
            WriteVerdict::NotHolder => "not_holder",
            WriteVerdict::FenceMismatch => "fence_mismatch",
            WriteVerdict::Expired => "expired",
            WriteVerdict::NotOwner => "not_owner",
            WriteVerdict::WriteFailed => "write_failed",
        }
    }

    /// Parse the wire word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|verdict| verdict.word() == word)
    }
}

/// LIVE-06 / CLU-16: a proxied stream whose last reading is at least
/// `PROXY_STALE_MS` old is stale — the consumer marks it instead of showing
/// the last value as live. It clears with the first fresh reading.
pub fn proxied_reading_stale(age_ms: i64) -> bool {
    age_ms >= PROXY_STALE_MS
}

/// The outcome of two claimants for one physical peripheral (CLU-17, §8.7.3):
/// the quorum-issued higher fence wins and the loser stops and becomes a
/// reader within `STOP_WRITES_MS`. Two equal fences cannot come from one
/// quorum; if they are seen, both stop until a higher fence is granted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClaimOutcome {
    IncumbentWins,
    ChallengerWins,
    BothStop,
}

/// §8.7.3 two-claimants rule on the two fences.
pub fn competing_claim(incumbent_fence: u64, challenger_fence: u64) -> ClaimOutcome {
    if challenger_fence > incumbent_fence {
        ClaimOutcome::ChallengerWins
    } else if incumbent_fence > challenger_fence {
        ClaimOutcome::IncumbentWins
    } else {
        ClaimOutcome::BothStop
    }
}

/// The live permit table of one member: at most one permit per peripheral,
/// never a standing lease (`PERMIT_TTL_MS` = 3 s), every grant on the next
/// fence. Authority-bearing facts live in the Raft log; this type holds the
/// pure rule over them.
#[derive(Debug, Clone, Default)]
pub struct PermitTable {
    permits: Vec<Permit>,
    last_fence: u64,
}

impl PermitTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// The last fence issued, election or permit (starts at 0: no grant yet).
    pub fn last_fence(&self) -> u64 {
        self.last_fence
    }

    /// The stored row for a peripheral (valid or expired until pruned).
    pub fn permit(&self, peripheral: &DeviceId) -> Option<&Permit> {
        self.permits
            .iter()
            .find(|permit| &permit.peripheral == peripheral)
    }

    pub fn permit_count(&self) -> usize {
        self.permits.len()
    }

    /// Seed the table with a permit the quorum already committed: the fence
    /// arrives from the log (the grant entry's index), not from `last_fence +
    /// 1`, and the verdict rule over it is the same. The fence counter never
    /// moves below it and a fresh grant replaces the row of that peripheral.
    pub fn insert(&mut self, permit: Permit) {
        self.last_fence = self.last_fence.max(permit.fence);
        match self
            .permits
            .iter_mut()
            .find(|stored| stored.peripheral == permit.peripheral)
        {
            Some(stored) => *stored = permit,
            None => self.permits.push(permit),
        }
    }

    /// Grant an on-demand permit for one peripheral to its owner, at the next
    /// fence, valid for `PERMIT_TTL_MS`. One permit per peripheral: a fresh
    /// grant replaces the row.
    pub fn grant(
        &mut self,
        peripheral: &DeviceId,
        owner: &ClusterDeviceId,
        at_ms: i64,
        authority: GrantAuthority,
    ) -> GrantOutcome {
        if !authority.quorum_held {
            return GrantOutcome::Refused(GrantRefusal::NoQuorum);
        }
        if !may_hold_permit(authority.role, authority.kind, authority.members) {
            return GrantOutcome::Refused(GrantRefusal::NotPermitted);
        }
        let fence = self.last_fence.saturating_add(1);
        self.last_fence = fence;
        let permit = Permit {
            peripheral: peripheral.clone(),
            holder: owner.clone(),
            fence,
            issued_at_ms: at_ms,
            expires_at_ms: at_ms + PERMIT_TTL_MS,
        };
        match self
            .permits
            .iter_mut()
            .find(|stored| &stored.peripheral == peripheral)
        {
            Some(stored) => *stored = permit.clone(),
            None => self.permits.push(permit.clone()),
        }
        GrantOutcome::Granted(permit)
    }

    /// Renew a valid permit for its owner: only while values change, and only
    /// on a quorum acknowledgement. The fence stays; the expiry moves.
    pub fn renew(
        &mut self,
        peripheral: &DeviceId,
        owner: &ClusterDeviceId,
        at_ms: i64,
        values_changed: bool,
        quorum_ack: bool,
    ) -> RenewOutcome {
        if !quorum_ack {
            return RenewOutcome::NoQuorum;
        }
        let Some(stored) = self
            .permits
            .iter_mut()
            .find(|permit| &permit.peripheral == peripheral && &permit.holder == owner)
        else {
            return RenewOutcome::NoPermit;
        };
        if !stored.is_valid_at(at_ms) {
            return RenewOutcome::NoPermit;
        }
        if !values_changed {
            return RenewOutcome::Unchanged;
        }
        stored.expires_at_ms = at_ms + PERMIT_TTL_MS;
        RenewOutcome::Renewed(stored.clone())
    }

    /// The owner releases its permit when it stops writing. Only the holder
    /// can release it; there is no standing permit afterwards.
    pub fn release(&mut self, peripheral: &DeviceId, owner: &ClusterDeviceId) -> bool {
        let before = self.permits.len();
        self.permits
            .retain(|permit| !(&permit.peripheral == peripheral && &permit.holder == owner));
        self.permits.len() != before
    }

    /// May `writer` write to `peripheral` with `fence` at `at_ms`? Only the
    /// owner, under a valid permit whose stored holder it is, at the permit's
    /// current fence (§8.7.3 invariants 1 and 2).
    pub fn write_verdict(
        &self,
        peripheral: &DeviceId,
        owner: &ClusterDeviceId,
        writer: &ClusterDeviceId,
        fence: u64,
        at_ms: i64,
    ) -> WriteVerdict {
        if writer != owner {
            return WriteVerdict::NotOwner;
        }
        let Some(permit) = self.permit(peripheral) else {
            return WriteVerdict::NoPermit;
        };
        if &permit.holder != writer {
            return WriteVerdict::NotHolder;
        }
        if permit.fence != fence {
            return WriteVerdict::FenceMismatch;
        }
        if !permit.is_valid_at(at_ms) {
            return WriteVerdict::Expired;
        }
        WriteVerdict::Allowed
    }

    /// Drop the rows whose expiry has passed (`at_ms >= expires_at_ms`); the
    /// fence counter never moves back.
    pub fn prune_expired(&mut self, at_ms: i64) -> usize {
        let before = self.permits.len();
        self.permits.retain(|permit| at_ms < permit.expires_at_ms);
        before - self.permits.len()
    }
}

// --- §8.7.3 events: one shape, applied exactly once (CLU-08, CLU-10) --------

/// Every one-shot session action, as a semantic action name — never a UI
/// button id (§8.7.3 "two shapes of change").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionAction {
    SkipInterval,
    Next,
    Stop,
    EndRide,
    Pause,
    Resume,
}

impl SessionAction {
    /// The semantic word carried in the shared state.
    pub const fn word(self) -> &'static str {
        match self {
            SessionAction::SkipInterval => "skip interval",
            SessionAction::Next => "Next",
            SessionAction::Stop => "stop",
            SessionAction::EndRide => "end ride",
            SessionAction::Pause => "pause",
            SessionAction::Resume => "resume",
        }
    }
}

/// One event of the one event shape: a semantic action name, a unique id and
/// a `requested at` timestamp, plus the Main's applied mark so that a re-sync
/// never applies it twice (CLU-08, CLU-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEvent {
    /// The unique id of this request; two devices requesting the same action
    /// are two events with two ids.
    pub id: String,
    pub action: SessionAction,
    pub requested_at_ms: i64,
    pub applied: bool,
}

/// The answer to submitting an event into the shared state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubmitOutcome {
    /// A new request; the Main will order and apply it.
    Queued,
    /// The same unique id is already known (a re-sync): not a second request.
    AlreadyKnown,
}

/// The answer to applying one event by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ApplyOutcome {
    /// Pending and applied now: the caller advances the session state.
    Applied(SessionAction),
    /// Already applied — a re-sync never applies it twice.
    AlreadyApplied,
    /// No event with this id.
    Unknown,
}

/// The event list of one session: submission deduplicates by unique id, the
/// Main orders pending events by `requested at` (ties by unique id) and
/// applies each exactly once.
#[derive(Debug, Clone, Default)]
pub struct EventLedger {
    events: Vec<SessionEvent>,
}

impl EventLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> &[SessionEvent] {
        &self.events
    }

    /// Submit a new request as a pending event.
    pub fn submit(
        &mut self,
        id: impl Into<String>,
        action: SessionAction,
        requested_at_ms: i64,
    ) -> SubmitOutcome {
        self.insert(SessionEvent {
            id: id.into(),
            action,
            requested_at_ms,
            applied: false,
        })
    }

    /// Merge an event as it arrives from the shared state or a snapshot; an
    /// id already present (applied or not) is never taken twice.
    pub fn insert(&mut self, event: SessionEvent) -> SubmitOutcome {
        if self.events.iter().any(|known| known.id == event.id) {
            return SubmitOutcome::AlreadyKnown;
        }
        self.events.push(event);
        SubmitOutcome::Queued
    }

    pub fn is_applied(&self, id: &str) -> bool {
        self.events
            .iter()
            .any(|event| event.id == id && event.applied)
    }

    /// The pending events in the Main's order: `requested at` ascending, ties
    /// by the unique id.
    pub fn pending(&self) -> Vec<&SessionEvent> {
        let mut pending: Vec<&SessionEvent> =
            self.events.iter().filter(|event| !event.applied).collect();
        pending.sort_by(|a, b| {
            a.requested_at_ms
                .cmp(&b.requested_at_ms)
                .then_with(|| a.id.cmp(&b.id))
        });
        pending
    }

    /// Apply one event by its id, exactly once.
    pub fn apply_once(&mut self, id: &str) -> ApplyOutcome {
        let Some(event) = self.events.iter_mut().find(|event| event.id == id) else {
            return ApplyOutcome::Unknown;
        };
        if event.applied {
            return ApplyOutcome::AlreadyApplied;
        }
        event.applied = true;
        ApplyOutcome::Applied(event.action)
    }

    /// Apply every pending event in order; the returned actions are the state
    /// advances to make. A second call applies nothing.
    pub fn apply_pending(&mut self) -> Vec<SessionAction> {
        let ids: Vec<String> = self
            .pending()
            .into_iter()
            .map(|event| event.id.clone())
            .collect();
        let mut applied = Vec::with_capacity(ids.len());
        for id in ids {
            let event = self
                .events
                .iter_mut()
                .find(|event| event.id == id)
                .expect("a pending event is in the ledger");
            event.applied = true;
            applied.push(event.action);
        }
        applied
    }
}

// --- §8.7.1 measurement windows (CLU-04, NFR-51) -----------------------------

/// The nearest-rank p95 of `samples` in milliseconds: the smallest sample with
/// at least 95 % of the samples at or below it. `None` without a sample, so a
/// window that measured nothing reads as "no measurement", never as zero.
pub fn p95_ms(samples: &[u32]) -> Option<u32> {
    if samples.is_empty() {
        return None;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let rank = (95 * sorted.len()).div_ceil(100).max(1);
    sorted.get(rank - 1).copied()
}

/// The nearest-rank p50 (median) of `samples` in milliseconds: the smallest
/// sample with at least 50 % of the samples at or below it. `None` without a
/// sample — the same nearest-rank rule as [`p95_ms`].
pub fn p50_ms(samples: &[u32]) -> Option<u32> {
    if samples.is_empty() {
        return None;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let rank = (50 * sorted.len()).div_ceil(100).max(1);
    sorted.get(rank - 1).copied()
}

/// The raw measurement window of one link (the device's own reach or one
/// cluster link) for the diagnostics export only (NFR-55 exception): the
/// counts of the 10 s window, the nearest-rank RTT p50/p95 and the maximum,
/// the loss share and the reconnects of the last 5 minutes. Absent values are
/// `None` — never a guessed zero; nothing here reaches a DTO, a screen, a
/// notice or a cluster-log line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowStats {
    pub total: u32,
    pub answered: u32,
    pub lost: u32,
    pub rtt_p50_ms: Option<u32>,
    pub rtt_p95_ms: Option<u32>,
    pub rtt_max_ms: Option<u32>,
    pub loss_permille: Option<u32>,
    pub reconnects_5min: u32,
}

/// One attempt on a peripheral link: a control write or a read, with its
/// outcome. `rtt_ms` is the control round trip the device acknowledged; a
/// failed attempt carries no round trip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkAttempt {
    pub at_ms: i64,
    pub ok: bool,
    pub rtt_ms: Option<u32>,
}

/// The owner's measurement window of ONE peripheral link (§8.7.1): the
/// attempts of the last `SCORE_WINDOW_MS` (10 s), the reconnects of the last
/// `RECONNECT_WINDOW_MS` (5 min), the transport class and the 2 s recompute
/// (`SCORE_RECOMPUTE_MS`) that turns them into the shown 1–3 link score.
///
/// Pure and clock-free: every instant is a caller-supplied monotonic
/// millisecond value. A link without a full 10 s window always scores 1, and
/// a peripheral at score 1 stays owned and controlled (Q23 = a) — the meter
/// never refuses a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkMeter {
    transport: LinkTransport,
    attempts: VecDeque<LinkAttempt>,
    reconnects: VecDeque<i64>,
    first_at_ms: Option<i64>,
    last_recompute_ms: Option<i64>,
    score: LinkScore,
}

impl LinkMeter {
    /// A fresh meter of a link on `transport`: no measurement yet, score 1.
    pub fn new(transport: LinkTransport) -> Self {
        Self {
            transport,
            attempts: VecDeque::new(),
            reconnects: VecDeque::new(),
            first_at_ms: None,
            last_recompute_ms: None,
            score: LinkScore::ONE,
        }
    }

    pub fn transport(&self) -> LinkTransport {
        self.transport
    }

    /// The transport class changed (a plug was inserted or pulled).
    pub fn set_transport(&mut self, transport: LinkTransport) {
        self.transport = transport;
    }

    /// Record one attempt at `at_ms`: `ok` with the acknowledged round trip,
    /// or a failed read/write (`ok = false`, no round trip).
    pub fn record_attempt(&mut self, at_ms: i64, ok: bool, rtt_ms: Option<u32>) {
        self.prune(at_ms);
        if self.first_at_ms.is_none() {
            self.first_at_ms = Some(at_ms);
        }
        self.attempts.push_back(LinkAttempt {
            at_ms,
            ok,
            rtt_ms: if ok { rtt_ms } else { None },
        });
    }

    /// Record one reconnect (the link dropped and came back) at `at_ms`; it is
    /// counted for `RECONNECT_WINDOW_MS`.
    pub fn record_reconnect(&mut self, at_ms: i64) {
        self.prune(at_ms);
        self.reconnects.push_back(at_ms);
    }

    /// The measurements of the window at `now_ms` with the signal reading
    /// `rssi_dbm` — the §8.7.1 input table as [`link_score`] consumes it.
    pub fn measurements(&self, now_ms: i64, rssi_dbm: Option<i16>) -> LinkMeasurements {
        let window = |at_ms: i64| now_ms - at_ms < SCORE_WINDOW_MS && at_ms <= now_ms;
        let in_window = self.attempts.iter().filter(|attempt| window(attempt.at_ms));
        let mut total: u32 = 0;
        let mut failed: u32 = 0;
        let mut rtts: Vec<u32> = Vec::new();
        for attempt in in_window {
            total += 1;
            if !attempt.ok {
                failed += 1;
            } else if let Some(rtt) = attempt.rtt_ms {
                rtts.push(rtt);
            }
        }
        let loss_permille = failed.saturating_mul(1_000).checked_div(total).unwrap_or(0);
        let reconnects_5min = self
            .reconnects
            .iter()
            .filter(|at| now_ms - **at < RECONNECT_WINDOW_MS && **at <= now_ms)
            .count() as u32;
        LinkMeasurements {
            transport: self.transport,
            rssi_dbm,
            rtt_p95_ms: p95_ms(&rtts),
            loss_permille,
            reconnects_5min,
            full_window: self
                .first_at_ms
                .is_some_and(|first| now_ms - first >= SCORE_WINDOW_MS),
        }
    }

    /// The raw window counts, percentiles (p50/p95/max) and reconnects at
    /// `now_ms` for the diagnostics export (NFR-55 exception): the same 10 s
    /// and 5 min windows as [`LinkMeter::measurements`], with the median and
    /// the maximum alongside the p95 and the answered/lost counts.
    pub fn window_stats(&self, now_ms: i64) -> WindowStats {
        let window = |at_ms: i64| now_ms - at_ms < SCORE_WINDOW_MS && at_ms <= now_ms;
        let mut total: u32 = 0;
        let mut lost: u32 = 0;
        let mut rtts: Vec<u32> = Vec::new();
        for attempt in self.attempts.iter().filter(|attempt| window(attempt.at_ms)) {
            total += 1;
            if attempt.ok {
                if let Some(rtt) = attempt.rtt_ms {
                    rtts.push(rtt);
                }
            } else {
                lost += 1;
            }
        }
        let reconnects_5min = self
            .reconnects
            .iter()
            .filter(|at| now_ms - **at < RECONNECT_WINDOW_MS && **at <= now_ms)
            .count() as u32;
        WindowStats {
            total,
            answered: rtts.len() as u32,
            lost,
            rtt_p50_ms: p50_ms(&rtts),
            rtt_p95_ms: p95_ms(&rtts),
            rtt_max_ms: rtts.iter().copied().max(),
            loss_permille: (total > 0).then(|| lost.saturating_mul(1_000) / total),
            reconnects_5min,
        }
    }

    /// The 2 s recompute (§8.7.1 "every 2 s"): answers the new score when
    /// `SCORE_RECOMPUTE_MS` passed since the previous computation (or none
    /// happened yet) and `None` while the cadence is not due.
    pub fn recompute(&mut self, now_ms: i64, rssi_dbm: Option<i16>) -> Option<LinkScore> {
        self.recompute_with(now_ms, |measurements| {
            link_score(&LinkMeasurements {
                rssi_dbm,
                ..*measurements
            })
        })
    }

    /// The same 2 s recompute against another score rule over the same
    /// window (CLU-19 amendment, issue 633: the cluster link's own
    /// measurements go through `cluster_link::cluster_link_score`, which has
    /// no RSSI row).
    pub fn recompute_with(
        &mut self,
        now_ms: i64,
        score_of: impl FnOnce(&LinkMeasurements) -> LinkScore,
    ) -> Option<LinkScore> {
        if self
            .last_recompute_ms
            .is_some_and(|last| now_ms - last < SCORE_RECOMPUTE_MS)
        {
            return None;
        }
        self.last_recompute_ms = Some(now_ms);
        self.prune(now_ms);
        let measurements = self.measurements(now_ms, None);
        self.score = score_of(&measurements);
        Some(self.score)
    }

    /// The score of the last computation (1 before the first one).
    pub fn score(&self) -> LinkScore {
        self.score
    }

    /// Drop what fell out of both windows, so a long ride keeps a bounded
    /// meter.
    fn prune(&mut self, now_ms: i64) {
        while let Some(oldest) = self.attempts.front() {
            if now_ms - oldest.at_ms < SCORE_WINDOW_MS {
                break;
            }
            self.attempts.pop_front();
        }
        while let Some(oldest) = self.reconnects.front() {
            if now_ms - *oldest < RECONNECT_WINDOW_MS {
                break;
            }
            self.reconnects.pop_front();
        }
    }
}

/// One session RPC round trip of this device's own link to the mesh at
/// `at_ms`: `rtt_ms` is `Some` when the peer answered, `None` when the probe
/// got no reply — one lost message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReachProbe {
    pub at_ms: i64,
    pub rtt_ms: Option<u32>,
}

/// The held reach of the device's own link with the hysteresis of CLU-05
/// (issue 698, NFR-53): a band **below** the held reach lands only after
/// [`REACH_DOWN_RECOMPUTES`] consecutive recomputes below it; a band at or
/// above the held reach lands on the first recompute; the first measurement
/// of an unmeasured device always lands. One bad recompute never flips
/// eligibility, the notice or the election trigger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachHysteresis {
    reach: Reach,
    lower_recomputes: u32,
}

impl Default for ReachHysteresis {
    fn default() -> Self {
        Self::new()
    }
}

impl ReachHysteresis {
    /// Before any measurement: reach 0 (not yet measured).
    pub const fn new() -> Self {
        Self {
            reach: Reach::UNMEASURED,
            lower_recomputes: 0,
        }
    }

    /// The held reach.
    pub const fn reach(&self) -> Reach {
        self.reach
    }

    /// One 2 s recompute at the measured reach: answers the held reach.
    pub fn observe(&mut self, measured: Reach) -> Reach {
        if self.reach == Reach::UNMEASURED || measured >= self.reach {
            self.reach = measured;
            self.lower_recomputes = 0;
        } else {
            self.lower_recomputes += 1;
            if self.lower_recomputes >= REACH_DOWN_RECOMPUTES {
                self.reach = measured;
                self.lower_recomputes = 0;
            }
        }
        self.reach
    }

    /// The link class or the link changed: the next measurement starts a
    /// fresh baseline.
    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

/// The measurement window of the device's own reach (CLU-04, CS-07): the
/// round trips of the link-level echo probes over the last `SCORE_WINDOW_MS`,
/// the loss share over the same window and the 2 s recompute into the reach
/// points of the §8.7.1 reach table, held by [`ReachHysteresis`].
///
/// A device without a probe in the window has no measurement and stays at
/// reach 0 (`Reach::UNMEASURED`) — it is never guessed eligible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachMeter {
    probes: VecDeque<ReachProbe>,
    last_recompute_ms: Option<i64>,
    hysteresis: ReachHysteresis,
}

impl Default for ReachMeter {
    fn default() -> Self {
        Self::new()
    }
}

impl ReachMeter {
    /// A fresh meter: not yet measured (`Reach::UNMEASURED`).
    pub fn new() -> Self {
        Self {
            probes: VecDeque::new(),
            last_recompute_ms: None,
            hysteresis: ReachHysteresis::new(),
        }
    }

    /// Record one probe outcome at `at_ms`: `Some(rtt_ms)` for an answer,
    /// `None` for a probe that got no reply.
    pub fn record_probe(&mut self, at_ms: i64, rtt_ms: Option<u32>) {
        self.prune(at_ms);
        self.probes.push_back(ReachProbe { at_ms, rtt_ms });
    }

    /// The measurements at `now_ms`; `wired_mbps` is the wired link class of
    /// this device (`Some` on wired Ethernet, `None` on the radio).
    pub fn measurements(&self, now_ms: i64, wired_mbps: Option<u32>) -> ReachMeasurements {
        let mut total: u32 = 0;
        let mut lost: u32 = 0;
        let mut rtts: Vec<u32> = Vec::new();
        for probe in self.probes.iter() {
            if now_ms - probe.at_ms >= SCORE_WINDOW_MS || probe.at_ms > now_ms {
                continue;
            }
            total += 1;
            match probe.rtt_ms {
                Some(rtt) => rtts.push(rtt),
                None => lost += 1,
            }
        }
        ReachMeasurements {
            wired_mbps,
            rtt_p95_ms: p95_ms(&rtts),
            loss_permille: (total > 0).then(|| lost.saturating_mul(1_000) / total),
        }
    }

    /// The raw window counts and percentiles (p50/p95/max) at `now_ms` for
    /// the diagnostics export (NFR-55 exception). The reach meter counts no
    /// reconnects, so `reconnects_5min` stays 0 here.
    pub fn window_stats(&self, now_ms: i64) -> WindowStats {
        let mut total: u32 = 0;
        let mut lost: u32 = 0;
        let mut rtts: Vec<u32> = Vec::new();
        for probe in self.probes.iter() {
            if now_ms - probe.at_ms >= SCORE_WINDOW_MS || probe.at_ms > now_ms {
                continue;
            }
            total += 1;
            match probe.rtt_ms {
                Some(rtt) => rtts.push(rtt),
                None => lost += 1,
            }
        }
        WindowStats {
            total,
            answered: rtts.len() as u32,
            lost,
            rtt_p50_ms: p50_ms(&rtts),
            rtt_p95_ms: p95_ms(&rtts),
            rtt_max_ms: rtts.iter().copied().max(),
            loss_permille: (total > 0).then(|| lost.saturating_mul(1_000) / total),
            reconnects_5min: 0,
        }
    }

    /// The 2 s recompute: answers the new reach when `SCORE_RECOMPUTE_MS`
    /// passed since the previous computation (or none happened yet).
    pub fn recompute(&mut self, now_ms: i64, wired_mbps: Option<u32>) -> Option<Reach> {
        if self
            .last_recompute_ms
            .is_some_and(|last| now_ms - last < SCORE_RECOMPUTE_MS)
        {
            return None;
        }
        self.last_recompute_ms = Some(now_ms);
        self.prune(now_ms);
        let measured = reach(&self.measurements(now_ms, wired_mbps));
        Some(self.hysteresis.observe(measured))
    }

    /// The held reach of the last computation (0 before the first one).
    pub fn reach(&self) -> Reach {
        self.hysteresis.reach()
    }

    /// The link class or the link changed: a fresh baseline, the first
    /// measurement lands again.
    pub fn reset(&mut self) {
        self.hysteresis.reset();
    }

    fn prune(&mut self, now_ms: i64) {
        while let Some(oldest) = self.probes.front() {
            if now_ms - oldest.at_ms < SCORE_WINDOW_MS {
                break;
            }
            self.probes.pop_front();
        }
    }
}

// --- §8.7.3 the acknowledgement rule of a control (CLU-10, PLT-03) ----------

/// The unique id of one action request: the device that pressed the control,
/// the instant it was pressed (epoch milliseconds) and that member's request
/// counter. Two devices requesting the same action are two requests with two
/// ids; the same request re-synced carries the same id and is never queued
/// twice (CLU-08, CLU-10).
pub fn action_event_id(device_id: &str, requested_at_ms: i64, seq: u64) -> String {
    format!("{device_id}:{requested_at_ms}:{seq}")
}

/// Where a control pressed on a member stands (CLU-10, PLT-03): `Pending`
/// until the Main's applied mark arrives, `Acknowledged` once it did, and
/// `NotApplied` after `ACTION_ACK_TIMEOUT_MS` without it — one quiet notice
/// and the screen unchanged. Never an optimistic apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AckState {
    Pending,
    Acknowledged,
    NotApplied,
}

/// The wait of one control press: the event it submitted — the unique id, the
/// action and the `requested at` instant in epoch milliseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionWait {
    pub id: String,
    pub action: SessionAction,
    pub requested_at_ms: i64,
}

impl ActionWait {
    pub fn new(id: impl Into<String>, action: SessionAction, requested_at_ms: i64) -> Self {
        Self {
            id: id.into(),
            action,
            requested_at_ms,
        }
    }

    /// The state of the wait at `now_ms` (epoch milliseconds): the Main's
    /// applied mark wins at every instant — an applied event is acknowledged
    /// whatever the clock says; without it a wait older than
    /// `ACTION_ACK_TIMEOUT_MS` is `NotApplied`.
    pub fn state(&self, now_ms: i64, applied_by_main: bool) -> AckState {
        if applied_by_main {
            AckState::Acknowledged
        } else if self.timed_out(now_ms) {
            AckState::NotApplied
        } else {
            AckState::Pending
        }
    }

    /// `≈ 5 s` without the Main's acknowledgement (CLU-10).
    pub fn timed_out(&self, now_ms: i64) -> bool {
        now_ms.saturating_sub(self.requested_at_ms) >= ACTION_ACK_TIMEOUT_MS
    }
}

// --- the shadow log and finalise once (CLU-10, PLT-17, DATA-02) --------------

/// The notice id of the §7 point 8 conflict record: one `ride_connection_log`
/// `notice` row when a member's shadow log disagrees with the Main's log
/// (recorded for review, never merged).
pub const SHADOW_CONFLICT_NOTICE: &str = "shadow_log_conflict";

/// One row of a member's shadow log of the replicated ride stream (CLU-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShadowRow {
    /// One event the Main applied: its unique id, its semantic action and the
    /// `requested at` instant.
    Event {
        id: String,
        action: SessionAction,
        requested_at_ms: i64,
    },
    /// One 1 Hz metric sample as its owner published it.
    Metric {
        device_id: String,
        peripheral_id: String,
        metric: String,
        at_ms: i64,
        value: i64,
    },
}

/// The one finalisation of a cluster ride (CLU-10, DATA-02): always from the
/// Main's log — its digest and row count — never merged with a shadow log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShadowFinalisation {
    pub ride_id: String,
    /// The digest of the Main's log the ride was finalised from.
    pub digest: String,
    /// The number of rows of the Main's log.
    pub rows: usize,
    /// `true` while this member's shadow log agreed with the Main's log, or
    /// was a partial shadow (the member joined the ride mid-way).
    pub agreed: bool,
    /// The instant of the finalisation (epoch milliseconds).
    pub at_ms: i64,
}

/// The answer to the one finalisation of a ride.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinalisationOutcome {
    /// Finalised once from the Main's log; the local shadow log agreed.
    Agreed(ShadowFinalisation),
    /// Finalised once from the Main's log; the local shadow log disagrees —
    /// recorded for review (`SHADOW_CONFLICT_NOTICE`), never merged.
    Conflict(ShadowFinalisation),
    /// The ride already finalised: nothing is compared, written or merged
    /// again.
    AlreadyFinalised(ShadowFinalisation),
}

/// The local shadow log of the replicated ride stream (CLU-10): every event
/// the Main applied and every 1 Hz metric sample this member saw, under the
/// one ride id and for the whole ride (not the document's 120 s window), so a
/// failover loses nothing the survivor saw. A cluster ride finalises once
/// from the Main's log; a shadow log that disagrees is a conflict for review
/// (PLT-17, DATA-02), never a merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShadowLog {
    ride_id: String,
    complete: bool,
    rows: Vec<ShadowRow>,
    finalisation: Option<ShadowFinalisation>,
}

impl ShadowLog {
    /// A fresh shadow log of `ride_id`; `complete` is `true` when the member
    /// held the ride from its start, `false` for a shadow that began mid-way
    /// (a member that joined the session after the ride started).
    pub fn new(ride_id: impl Into<String>, complete: bool) -> Self {
        Self {
            ride_id: ride_id.into(),
            complete,
            rows: Vec::new(),
            finalisation: None,
        }
    }

    pub fn ride_id(&self) -> &str {
        &self.ride_id
    }

    /// `true` when this log covers the ride from its start.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    pub fn rows(&self) -> &[ShadowRow] {
        &self.rows
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The finalisation of this member, `None` until the ride finalised.
    pub fn finalisation(&self) -> Option<&ShadowFinalisation> {
        self.finalisation.as_ref()
    }

    pub fn is_finalised(&self) -> bool {
        self.finalisation.is_some()
    }

    /// Record one applied event; a pending event is not a ride row yet and an
    /// id already recorded is never recorded twice.
    pub fn record_event(&mut self, event: &SessionEvent) -> bool {
        if !event.applied {
            return false;
        }
        if self
            .rows
            .iter()
            .any(|row| matches!(row, ShadowRow::Event { id, .. } if *id == event.id))
        {
            return false;
        }
        self.rows.push(ShadowRow::Event {
            id: event.id.clone(),
            action: event.action,
            requested_at_ms: event.requested_at_ms,
        });
        true
    }

    /// Record one 1 Hz metric sample; the same sample (source and instant)
    /// seen again with the same value changes nothing, and a value that
    /// changed for that instant updates the row the way the document does.
    pub fn record_metric(
        &mut self,
        device_id: &str,
        peripheral_id: &str,
        metric: &str,
        at_ms: i64,
        value: i64,
    ) -> bool {
        for row in self.rows.iter_mut() {
            if let ShadowRow::Metric {
                device_id: row_device,
                peripheral_id: row_peripheral,
                metric: row_metric,
                at_ms: row_at,
                value: row_value,
            } = row
                && row_device == device_id
                && row_peripheral == peripheral_id
                && row_metric == metric
                && *row_at == at_ms
            {
                if *row_value == value {
                    return false;
                }
                *row_value = value;
                return true;
            }
        }
        self.rows.push(ShadowRow::Metric {
            device_id: device_id.to_string(),
            peripheral_id: peripheral_id.to_string(),
            metric: metric.to_string(),
            at_ms,
            value,
        });
        true
    }

    /// The content digest of the log (`fnv1a64:<16 hex digits>`, the same
    /// FNV-1a 64-bit hash the ride's content hash uses): independent of the
    /// order the rows arrived in — the events by `(requested_at, id)`, the
    /// metric samples by `(device, peripheral, metric, at_ms)`.
    pub fn digest(&self) -> String {
        let mut events: Vec<(&str, SessionAction, i64)> = Vec::new();
        let mut metrics: Vec<(&str, &str, &str, i64, i64)> = Vec::new();
        for row in &self.rows {
            match row {
                ShadowRow::Event {
                    id,
                    action,
                    requested_at_ms,
                } => events.push((id, *action, *requested_at_ms)),
                ShadowRow::Metric {
                    device_id,
                    peripheral_id,
                    metric,
                    at_ms,
                    value,
                } => metrics.push((
                    device_id.as_str(),
                    peripheral_id.as_str(),
                    metric.as_str(),
                    *at_ms,
                    *value,
                )),
            }
        }
        events.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(b.0)));
        metrics.sort_by(|a, b| {
            a.0.cmp(b.0)
                .then_with(|| a.1.cmp(b.1))
                .then_with(|| a.2.cmp(b.2))
                .then_with(|| a.3.cmp(&b.3))
        });
        let mut hasher = Hasher::new();
        hasher.str("ride_id", &self.ride_id);
        hasher.u64("rows", self.rows.len() as u64);
        for (id, action, requested_at_ms) in &events {
            hasher.str("event", id);
            hasher.str("action", action.word());
            hasher.i64("requested_at_ms", *requested_at_ms);
        }
        for (device_id, peripheral_id, metric, at_ms, value) in &metrics {
            hasher.str("device", device_id);
            hasher.str("peripheral", peripheral_id);
            hasher.str("metric", metric);
            hasher.i64("at_ms", *at_ms);
            hasher.i64("value", *value);
        }
        format!("fnv1a64:{:016x}", hasher.finish())
    }

    /// Finalise the ride once from the Main's log (its `digest` and `rows`):
    /// a second call answers `AlreadyFinalised` and writes, compares or
    /// merges nothing. A complete shadow log whose digest differs from the
    /// Main's is a `Conflict` (recorded for review, never merged); a partial
    /// shadow log — the member joined the ride mid-way — cannot disagree.
    pub fn finalise_once(
        &mut self,
        main_digest: &str,
        main_rows: usize,
        at_ms: i64,
    ) -> FinalisationOutcome {
        if let Some(finalisation) = self.finalisation.clone() {
            return FinalisationOutcome::AlreadyFinalised(finalisation);
        }
        let agreed = !self.complete || self.digest() == main_digest;
        let finalisation = ShadowFinalisation {
            ride_id: self.ride_id.clone(),
            digest: main_digest.to_string(),
            rows: main_rows,
            agreed,
            at_ms,
        };
        self.finalisation = Some(finalisation.clone());
        if agreed {
            FinalisationOutcome::Agreed(finalisation)
        } else {
            FinalisationOutcome::Conflict(finalisation)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: &str) -> ClusterDeviceId {
        ClusterDeviceId::new(value)
    }

    fn candidate(
        device: &str,
        reach: Reach,
        owned: &[u8],
        published: u32,
        rtt: Option<u32>,
    ) -> ElectionCandidate {
        ElectionCandidate {
            device_id: ClusterDeviceId::new(device),
            reach,
            owned_scores: owned
                .iter()
                .map(|value| LinkScore::from_value(*value).expect("score 1..=3"))
                .collect(),
            published_peripherals: published,
            peripheral_rtt_p95_ms: rtt,
        }
    }

    fn wireless(
        rssi_dbm: Option<i16>,
        rtt_p95_ms: Option<u32>,
        loss_permille: u32,
        reconnects_5min: u32,
    ) -> LinkMeasurements {
        LinkMeasurements {
            transport: LinkTransport::Wireless,
            rssi_dbm,
            rtt_p95_ms,
            loss_permille,
            reconnects_5min,
            full_window: true,
        }
    }

    fn cable() -> LinkMeasurements {
        LinkMeasurements {
            transport: LinkTransport::Cable,
            rssi_dbm: None,
            rtt_p95_ms: Some(4),
            loss_permille: 0,
            reconnects_5min: 0,
            full_window: true,
        }
    }

    fn mesh(wired_mbps: Option<u32>, rtt: Option<u32>, loss: Option<u32>) -> ReachMeasurements {
        ReachMeasurements {
            wired_mbps,
            rtt_p95_ms: rtt,
            loss_permille: loss,
        }
    }

    fn incumbent_facts(
        weight: Weight,
        published_peripherals: u32,
        reach: Reach,
        presence: Presence,
        basis: AuthorityBasis,
    ) -> IncumbentFacts {
        IncumbentFacts {
            weight,
            published_peripherals,
            reach,
            presence,
            basis,
        }
    }

    fn challenger_facts(
        device: &str,
        weight: Weight,
        published_peripherals: u32,
        reach: Reach,
    ) -> ChallengerFacts {
        ChallengerFacts {
            device_id: id(device),
            weight,
            published_peripherals,
            reach,
        }
    }

    fn observe(
        tracker: &mut UnseatTracker,
        at_ms: i64,
        incumbent: IncumbentFacts,
        challenger: Option<ChallengerFacts>,
        last_election_at_ms: Option<i64>,
    ) -> ElectionDecision {
        decide_election(
            tracker,
            &ElectionObservation {
                at_ms,
                incumbent,
                challenger,
                last_election_at_ms,
            },
        )
    }

    fn authority(
        quorum: bool,
        role: SessionRole,
        kind: MemberKind,
        members: u32,
    ) -> GrantAuthority {
        GrantAuthority {
            quorum_held: quorum,
            role,
            kind,
            members,
        }
    }

    fn grant(
        table: &mut PermitTable,
        peripheral: &DeviceId,
        owner: &ClusterDeviceId,
        at_ms: i64,
    ) -> Permit {
        match table.grant(
            peripheral,
            owner,
            at_ms,
            authority(true, SessionRole::Main, MemberKind::Standard, 1),
        ) {
            GrantOutcome::Granted(permit) => permit,
            other => panic!("expected a grant, got {other:?}"),
        }
    }

    // --- §4.7 constants -------------------------------------------------

    #[test]
    fn constants_match_the_cluster_session_contract() {
        assert_eq!(SESSION_HEARTBEAT_MS, 500);
        assert_eq!(SESSION_LOST_AFTER_BEATS, 3);
        assert_eq!(SCORE_WINDOW_MS, 10_000);
        assert_eq!(SCORE_RECOMPUTE_MS, 2_000);
        assert_eq!(RECONNECT_WINDOW_MS, 300_000);
        assert_eq!(UNSEAT_MARGIN, 1);
        assert_eq!(HYSTERESIS_MS, 15_000);
        assert_eq!(HYSTERESIS_TICKS, 5);
        assert_eq!(ELECTION_COOLDOWN_MS, 30_000);
        assert_eq!(DEMOTE_MS, 200);
        assert_eq!(STOP_WRITES_MS, 200);
        assert_eq!(PERMIT_TTL_MS, 3_000);
        assert_eq!(CLAIM_REPUBLISH_MS, 10_000);
        assert_eq!(PROXY_STALE_MS, 2_000);
        assert_eq!(SNAPSHOT_METRICS_MS, 120_000);
        assert_eq!(INVENTORY_REFRESH_MS, 1_000);
        assert_eq!(SESSION_PROTO, 2);
        assert_eq!(REACH_DOWN_RECOMPUTES, 2);
        assert_eq!(SESSION_CHUNK_RAW_BYTES, 1900);
        assert_eq!(SESSION_MAX_MESSAGE_BYTES, 1_048_576);
        assert_eq!(ACTION_ACK_TIMEOUT_MS, 5_000);
        const { assert!(SESSION_LOST_AFTER_BEATS * 500 == 1_500) };
        const { assert!(UNSEAT_MARGIN == 1) };
    }

    // --- CLU-16: the routed-command verdict words and the 2 s stale rule --

    #[test]
    fn clu16_the_write_verdicts_round_trip_their_wire_words() {
        let mut words: Vec<&str> = WriteVerdict::ALL
            .into_iter()
            .map(WriteVerdict::word)
            .collect();
        assert_eq!(words.len(), 7);
        for verdict in WriteVerdict::ALL {
            assert_eq!(WriteVerdict::parse(verdict.word()), Some(verdict));
        }
        assert_eq!(WriteVerdict::Allowed.word(), "allowed");
        assert_eq!(
            WriteVerdict::parse("fence_mismatch"),
            Some(WriteVerdict::FenceMismatch)
        );
        assert_eq!(
            WriteVerdict::parse("write_failed"),
            Some(WriteVerdict::WriteFailed)
        );
        assert_eq!(WriteVerdict::parse("allowed!"), None);
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), 7, "every verdict has its own word");
    }

    #[test]
    fn clu16_a_proxied_reading_is_stale_at_two_seconds_and_clears_before() {
        // LIVE-06: one second of silence is still fresh, two seconds marks the
        // stream stale; a fresh reading after the resume is not stale.
        assert!(!proxied_reading_stale(0));
        assert!(!proxied_reading_stale(PROXY_STALE_MS - 1));
        assert!(proxied_reading_stale(PROXY_STALE_MS));
        assert!(proxied_reading_stale(PROXY_STALE_MS + 5_000));
        assert!(!proxied_reading_stale(1));
    }

    // --- device id ordering (CLU-11 / §8.7.1 rule 3) --------------------

    #[test]
    fn clu11_device_id_is_32_hex_and_orders_like_the_number() {
        let low = ClusterDeviceId::from_bytes(&[0u8; 16]);
        let high_bytes = {
            let mut bytes = [0u8; 16];
            bytes[15] = 1;
            bytes
        };
        let high = ClusterDeviceId::from_bytes(&high_bytes);
        assert_eq!(low.as_str(), "00000000000000000000000000000000");
        assert_eq!(high.as_str().len(), 32);
        assert!(low < high, "smaller device id wins the final tie-break");
        assert_eq!(
            ClusterDeviceId::from_bytes(&[0xab; 16]).as_str(),
            "abababababababababababababababab"
        );
        assert_eq!(id("tv").as_str(), "tv");
        assert_eq!(format!("{}", id("tv")), "tv");
    }

    // --- §8.7.1 peripheral link score (CLU-04) ---------------------------

    #[test]
    fn clu04_link_score_table_cable_is_always_3_with_a_full_window() {
        assert_eq!(link_score(&cable()), LinkScore::THREE);
        let degraded = LinkMeasurements {
            transport: LinkTransport::Cable,
            rssi_dbm: None,
            rtt_p95_ms: Some(5),
            loss_permille: 500,
            reconnects_5min: 9,
            full_window: true,
        };
        assert_eq!(
            link_score(&degraded),
            LinkScore::THREE,
            "cable = 3 regardless of the radio columns"
        );
        let short = LinkMeasurements {
            full_window: false,
            ..cable()
        };
        assert_eq!(
            link_score(&short),
            LinkScore::ONE,
            "no full window is always 1"
        );
    }

    #[test]
    fn clu04_link_score_table_wireless_3_row_and_its_edges() {
        // RSSI >= -60, p95 <= 30 ms, loss <= 0.5 %, no reconnect in 5 min.
        assert_eq!(
            link_score(&wireless(Some(-60), Some(30), 5, 0)),
            LinkScore::THREE
        );
        assert_eq!(
            link_score(&wireless(Some(-52), Some(18), 2, 0)),
            LinkScore::THREE
        );
        // each single failing column drops to 2 (the 2-row still holds)
        assert_eq!(
            link_score(&wireless(Some(-61), Some(30), 5, 0)),
            LinkScore::TWO
        );
        assert_eq!(
            link_score(&wireless(Some(-60), Some(31), 5, 0)),
            LinkScore::TWO
        );
        assert_eq!(
            link_score(&wireless(Some(-60), Some(30), 6, 0)),
            LinkScore::TWO
        );
        assert_eq!(
            link_score(&wireless(Some(-60), Some(30), 5, 1)),
            LinkScore::TWO
        );
    }

    #[test]
    fn clu04_link_score_table_wireless_2_row_and_its_edges() {
        // RSSI >= -75, p95 <= 80 ms, loss <= 2 %, at most one reconnect.
        assert_eq!(
            link_score(&wireless(Some(-75), Some(80), 20, 1)),
            LinkScore::TWO
        );
        assert_eq!(
            link_score(&wireless(Some(-70), Some(50), 10, 0)),
            LinkScore::TWO
        );
        // each single failing column drops to 1
        assert_eq!(
            link_score(&wireless(Some(-76), Some(80), 20, 1)),
            LinkScore::ONE
        );
        assert_eq!(
            link_score(&wireless(Some(-75), Some(81), 20, 1)),
            LinkScore::ONE
        );
        assert_eq!(
            link_score(&wireless(Some(-75), Some(80), 21, 1)),
            LinkScore::ONE
        );
        assert_eq!(
            link_score(&wireless(Some(-75), Some(80), 20, 2)),
            LinkScore::ONE
        );
    }

    #[test]
    fn clu04_link_score_is_1_without_a_full_window_or_without_the_columns() {
        let good = LinkMeasurements {
            full_window: false,
            ..wireless(Some(-40), Some(5), 0, 0)
        };
        assert_eq!(link_score(&good), LinkScore::ONE);
        assert_eq!(
            link_score(&wireless(None, Some(10), 0, 0)),
            LinkScore::ONE,
            "RSSI not exposed cannot pass an RSSI row"
        );
        assert_eq!(
            link_score(&wireless(Some(-50), None, 0, 0)),
            LinkScore::ONE,
            "no RTT measurement cannot pass a row"
        );
    }

    #[test]
    fn clu04_link_score_value_and_from_value_cover_1_to_3() {
        assert_eq!(LinkScore::ONE.value(), 1);
        assert_eq!(LinkScore::TWO.value(), 2);
        assert_eq!(LinkScore::THREE.value(), 3);
        assert_eq!(LinkScore::from_value(1), Some(LinkScore::ONE));
        assert_eq!(LinkScore::from_value(3), Some(LinkScore::THREE));
        assert_eq!(LinkScore::from_value(0), None);
        assert_eq!(LinkScore::from_value(4), None);
    }

    // --- §8.7.1 reach (CLU-04) -------------------------------------------

    #[test]
    fn clu04_reach_table_rows() {
        // wired >= 100 Mbit/s, RTT p95 <= 5 ms, 0 % loss = 6
        assert_eq!(reach(&mesh(Some(100), Some(5), Some(0))), Reach::WIRED);
        assert_eq!(reach(&mesh(Some(1_000), Some(1), Some(0))), Reach::WIRED);
        // wired worse = 1 (marginal)
        assert_eq!(reach(&mesh(Some(99), Some(5), Some(0))), Reach::MARGINAL);
        assert_eq!(reach(&mesh(Some(100), Some(6), Some(0))), Reach::MARGINAL);
        assert_eq!(reach(&mesh(Some(100), Some(5), Some(1))), Reach::MARGINAL);
        // wireless: p95 <= 30 ms and loss <= 0.5 % = 4
        assert_eq!(reach(&mesh(None, Some(30), Some(5))), Reach::GOOD);
        // wireless: p95 <= 80 ms = 2
        assert_eq!(reach(&mesh(None, Some(31), Some(0))), Reach::USABLE);
        assert_eq!(reach(&mesh(None, Some(80), Some(0))), Reach::USABLE);
        assert_eq!(
            reach(&mesh(None, Some(30), Some(6))),
            Reach::USABLE,
            "too lossy for 4, still usable for 2"
        );
        // wireless worse = 1
        assert_eq!(reach(&mesh(None, Some(81), Some(0))), Reach::MARGINAL);
        // not yet measured = 0
        assert_eq!(reach(&mesh(None, None, None)), Reach::UNMEASURED);
        assert_eq!(reach(&mesh(Some(1_000), None, Some(0))), Reach::UNMEASURED);
        assert_eq!(reach(&mesh(None, Some(5), None)), Reach::UNMEASURED);
    }

    #[test]
    fn clu05_eligibility_is_reach_2_and_above() {
        assert_eq!(Reach::UNMEASURED.points(), 0);
        assert_eq!(Reach::MARGINAL.points(), 1);
        assert_eq!(Reach::USABLE.points(), 2);
        assert_eq!(Reach::GOOD.points(), 4);
        assert_eq!(Reach::WIRED.points(), 6);
        assert!(!Reach::UNMEASURED.is_eligible());
        assert!(!Reach::MARGINAL.is_eligible());
        assert!(Reach::USABLE.is_eligible());
        assert!(Reach::GOOD.is_eligible());
        assert!(Reach::WIRED.is_eligible());
        assert_eq!(REACH_ELIGIBLE_MIN, 2);
    }

    // --- §8.7.1 weight and the §8.7.5 worked examples (CLU-04, NFR-55) ---

    #[test]
    fn clu04_weight_is_reach_plus_highest_owned_score() {
        assert_eq!(
            weight_of(Reach::WIRED, None).points(),
            6,
            "a device that owns nothing weighs reach only"
        );
        assert_eq!(weight_of(Reach::UNMEASURED, None).points(), 0);
        assert_eq!(weight_of(Reach::MARGINAL, Some(LinkScore::ONE)).points(), 2);
        assert_eq!(weight_of(Reach::USABLE, Some(LinkScore::ONE)).points(), 3);
        assert_eq!(weight_of(Reach::GOOD, Some(LinkScore::THREE)).points(), 7);
        assert_eq!(
            weight_of(Reach::WIRED, Some(LinkScore::THREE)).points(),
            9,
            "the maximum is 9"
        );
        // the weight is reproducible from the same inputs on every member
        assert_eq!(
            weight_of(Reach::GOOD, Some(LinkScore::THREE)),
            weight_of(Reach::GOOD, Some(LinkScore::THREE))
        );
    }

    #[test]
    fn clu04_weight_uses_the_highest_owned_score_not_the_sum() {
        let phone = candidate("phone", Reach::GOOD, &[3, 3], 2, Some(18));
        assert_eq!(
            phone.weight().points(),
            7,
            "4 + 3, even with trainer and strap both at 3"
        );
        assert!(phone.owns_peripheral());
        let tv = candidate("tv", Reach::WIRED, &[], 0, None);
        assert_eq!(tv.weight().points(), 6);
        assert!(!tv.owns_peripheral());
        assert_eq!(
            candidate("phone", Reach::GOOD, &[1], 1, Some(40))
                .weight()
                .points(),
            5
        );
    }

    #[test]
    fn clu04_section_8_7_5_wired_tv_beats_the_phone_on_weak_wifi() {
        // Wired TV 6 against a phone on weak Wi-Fi (2) owning a trainer link of 1 (2 + 1 = 3).
        let tv = candidate("tv", Reach::WIRED, &[], 0, None);
        let phone = candidate("phone", Reach::USABLE, &[1], 1, Some(120));
        let all = [phone, tv.clone()];
        let ranked = rank_candidates(&all);
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].device_id, tv.device_id);
        assert_eq!(
            preferred_candidate(&all).map(|c| &c.device_id),
            Some(&tv.device_id)
        );
    }

    #[test]
    fn clu04_section_8_7_5_phone_on_good_wifi_owning_a_trainer_at_3_leads() {
        // Wired TV 6 against phone on good Wi-Fi owning a trainer at 3 (4 + 3 = 7).
        let tv = candidate("tv", Reach::WIRED, &[], 0, None);
        let phone = candidate("phone", Reach::GOOD, &[3], 1, Some(18));
        let all = [tv, phone.clone()];
        let winner = preferred_candidate(&all).expect("a candidate");
        assert_eq!(winner.device_id, phone.device_id);
        assert_eq!(winner.weight().points(), 7);
    }

    #[test]
    fn clu04_section_8_7_5_phone_owning_two_peripherals_is_main_owner_and_controller() {
        let phone = candidate("phone", Reach::GOOD, &[3, 3], 2, Some(15));
        let laptop = candidate("laptop", Reach::USABLE, &[], 0, None);
        assert_eq!(
            preferred_candidate(&[phone.clone(), laptop]).map(|c| &c.device_id),
            Some(&phone.device_id)
        );
    }

    // --- §8.7.1 rule 3 ranking (CLU-11, NFR-55) --------------------------

    #[test]
    fn clu11_ranking_tie_chain_weight_published_rtt_device_id() {
        // weight tie -> more published peripherals
        let a = candidate("a", Reach::GOOD, &[3], 1, Some(10));
        let b = candidate("b", Reach::GOOD, &[3], 2, Some(90));
        assert_eq!(
            preferred_candidate(&[a.clone(), b.clone()]).map(|c| &c.device_id),
            Some(&b.device_id)
        );

        // weight and published tie -> lower peripheral round-trip
        let c = candidate("c", Reach::GOOD, &[3], 1, Some(40));
        let d = candidate("d", Reach::GOOD, &[3], 1, Some(20));
        assert_eq!(
            preferred_candidate(&[c.clone(), d.clone()]).map(|c| &c.device_id),
            Some(&d.device_id)
        );

        // weight, published and rtt tie -> smaller device id
        let e = candidate("e", Reach::GOOD, &[3], 1, Some(10));
        assert_eq!(
            preferred_candidate(&[e, a.clone()]).map(|c| &c.device_id),
            Some(&a.device_id)
        );

        // a device with no peripheral to measure sorts after any measured round-trip
        let none = candidate("0none", Reach::GOOD, &[3], 1, None);
        let measured = candidate("9measured", Reach::GOOD, &[3], 1, Some(80));
        assert_eq!(
            preferred_candidate(&[none, measured.clone()]).map(|c| &c.device_id),
            Some(&measured.device_id)
        );
    }

    #[test]
    fn clu11_ranking_is_identical_regardless_of_input_order() {
        let a = candidate("a", Reach::GOOD, &[3], 1, Some(18));
        let b = candidate("b", Reach::GOOD, &[3], 1, Some(18));
        let c = candidate("c", Reach::WIRED, &[], 0, None);
        let forward =
            preferred_candidate(&[a.clone(), b.clone(), c.clone()]).map(|x| x.device_id.clone());
        let backward = preferred_candidate(&[c, b, a]).map(|x| x.device_id.clone());
        assert_eq!(forward, backward);
        assert_eq!(
            forward,
            Some(id("a")),
            "4 + 3 = 7 beats the wired TV's 6; the smaller id breaks the tie"
        );
    }

    #[test]
    fn clu05_preferred_candidate_skips_ineligible_members() {
        // reach 1 owns a peripheral at 3 -> weight 4, but ineligible for Main.
        let weak = candidate("weak", Reach::MARGINAL, &[3], 1, Some(5));
        let usable = candidate("usable", Reach::USABLE, &[], 0, None);
        assert_eq!(usable.weight().points(), 2);
        let all = [weak.clone(), usable.clone()];
        let winner = preferred_candidate(&all).expect("eligible candidate");
        assert_eq!(winner.device_id, usable.device_id);
        assert!(!weak.eligible());
        assert!(usable.eligible());
    }

    #[test]
    fn clu05_no_eligible_candidate_is_no_eligible_main() {
        let a = candidate("a", Reach::MARGINAL, &[2], 1, Some(10));
        let b = candidate("b", Reach::UNMEASURED, &[], 0, None);
        assert!(preferred_candidate(&[a, b]).is_none());
        assert!(preferred_candidate(&[]).is_none());
        assert_eq!(NO_ELIGIBLE_MAIN, "no eligible Main");
    }

    // --- §8.7.1 rule 10 owner-loss fallback, no preemption (Q22 = b) ------

    #[test]
    fn clu11_owner_loss_fallback_picks_the_best_remaining_owner() {
        let tv = candidate("tv", Reach::WIRED, &[], 0, None);
        let phone_a = candidate("phone-a", Reach::GOOD, &[3], 1, Some(18));
        let phone_b = candidate("phone-b", Reach::WIRED, &[], 0, None);
        let remaining = [phone_b.clone(), phone_a.clone()];
        let pick =
            owner_loss_fallback(&remaining, tv.owned_scores.is_empty()).expect("fallback applies");
        assert_eq!(
            pick.device_id, phone_a.device_id,
            "the remaining owner takes the fence over an owner-less TV"
        );
        assert!(tv.owned_scores.is_empty());
    }

    #[test]
    fn clu11_owner_loss_fallback_has_ownership_as_criterion_1() {
        // A wired owner-less member (weight 6) loses to an eligible owner of a score-1 strap (weight 3):
        // ownership is criterion 1, not weight.
        let wired = candidate("tv2", Reach::WIRED, &[], 0, None);
        let owner = candidate("phone", Reach::USABLE, &[1], 1, Some(70));
        let remaining = [wired, owner.clone()];
        let pick = owner_loss_fallback(&remaining, true).expect("fallback applies");
        assert_eq!(pick.device_id, owner.device_id);
    }

    #[test]
    fn clu11_owner_loss_fallback_needs_an_incumbent_that_owns_nothing_and_a_remaining_owner() {
        let phone = candidate("phone", Reach::GOOD, &[3], 1, Some(18));
        // the incumbent owns a peripheral itself: no fallback
        assert!(owner_loss_fallback(std::slice::from_ref(&phone), false).is_none());
        // no remaining member owns a peripheral: no fallback
        let tv2 = candidate("tv2", Reach::WIRED, &[], 0, None);
        let tv3 = candidate("tv3", Reach::GOOD, &[], 0, None);
        assert!(owner_loss_fallback(&[tv2, tv3], true).is_none());
        // an ineligible owner (reach 1) cannot take the fence
        let marginal = candidate("marginal", Reach::MARGINAL, &[3], 1, Some(10));
        assert!(owner_loss_fallback(&[marginal], true).is_none());
    }

    #[test]
    fn clu11_owner_loss_authority_is_kept_while_healthy_and_a_returning_owner_does_not_preempt() {
        let mut tracker = UnseatTracker::new();
        let fallback_holder = incumbent_facts(
            weight_of(Reach::USABLE, Some(LinkScore::ONE)),
            1,
            Reach::USABLE,
            Presence::Current,
            AuthorityBasis::OwnerLossFallback,
        );
        let returning_owner = challenger_facts(
            "phone",
            weight_of(Reach::GOOD, Some(LinkScore::THREE)),
            1,
            Reach::GOOD,
        );
        // A challenger that would win the weight election by three points never unseats the
        // fallback holder while it is healthy — not at once and not after 60 s.
        for at_ms in (0..=60_000).step_by(2_000) {
            let decision = observe(
                &mut tracker,
                at_ms,
                fallback_holder.clone(),
                Some(returning_owner.clone()),
                Some(0),
            );
            assert_eq!(
                decision,
                ElectionDecision::Keep,
                "no preemption at {at_ms} ms"
            );
        }
    }

    #[test]
    fn clu11_owner_loss_authority_ends_when_its_holder_becomes_unhealthy() {
        let mut tracker = UnseatTracker::new();
        let lost = incumbent_facts(
            weight_of(Reach::USABLE, Some(LinkScore::ONE)),
            1,
            Reach::USABLE,
            Presence::Lost,
            AuthorityBasis::OwnerLossFallback,
        );
        assert_eq!(
            observe(&mut tracker, 20_000, lost, None, Some(19_000)),
            ElectionDecision::Call {
                trigger: ElectionTrigger::IncumbentSilent
            }
        );
        let ineligible = incumbent_facts(
            weight_of(Reach::MARGINAL, Some(LinkScore::ONE)),
            1,
            Reach::MARGINAL,
            Presence::Current,
            AuthorityBasis::OwnerLossFallback,
        );
        assert_eq!(
            observe(&mut tracker, 21_000, ineligible, None, Some(20_999)),
            ElectionDecision::Call {
                trigger: ElectionTrigger::IncumbentIneligible
            }
        );
    }

    // --- §8.7.1 rule 5 margin and hysteresis (CLU-11, NFR-53) ------------

    fn normal_incumbent(weight: Weight) -> IncumbentFacts {
        incumbent_facts(
            weight,
            1,
            Reach::GOOD,
            Presence::Current,
            AuthorityBasis::WeightElection,
        )
    }

    #[test]
    fn clu11_challenger_needs_a_one_point_margin_or_equal_weight_and_more_published() {
        let incumbent = normal_incumbent(weight_of(Reach::GOOD, Some(LinkScore::THREE))); // 7
        let higher = challenger_facts(
            "a",
            weight_of(Reach::WIRED, Some(LinkScore::THREE)),
            1,
            Reach::WIRED,
        ); // 9
        let equal_same = challenger_facts(
            "b",
            weight_of(Reach::GOOD, Some(LinkScore::THREE)),
            1,
            Reach::GOOD,
        );
        let equal_more = challenger_facts(
            "c",
            weight_of(Reach::GOOD, Some(LinkScore::THREE)),
            2,
            Reach::GOOD,
        );
        let lower = challenger_facts(
            "d",
            weight_of(Reach::USABLE, Some(LinkScore::THREE)),
            3,
            Reach::USABLE,
        );
        assert!(challenger_beats_incumbent(&incumbent, &higher));
        assert!(!challenger_beats_incumbent(&incumbent, &equal_same));
        assert!(challenger_beats_incumbent(&incumbent, &equal_more));
        assert!(!challenger_beats_incumbent(&incumbent, &lower));
        // exactly one point higher is enough
        let one_point = challenger_facts(
            "e",
            weight_of(Reach::GOOD, Some(LinkScore::THREE)),
            0,
            Reach::GOOD,
        );
        let incumbent_weight_6 = normal_incumbent(weight_of(Reach::WIRED, None));
        assert!(challenger_beats_incumbent(&incumbent_weight_6, &one_point));
    }

    #[test]
    fn clu11_challenge_must_be_sustained_15_s_and_five_ticks() {
        let mut tracker = UnseatTracker::new();
        let incumbent = normal_incumbent(weight_of(Reach::WIRED, None)); // 6
        let challenger = challenger_facts(
            "phone",
            weight_of(Reach::GOOD, Some(LinkScore::THREE)),
            1,
            Reach::GOOD,
        ); // 7

        assert_eq!(
            observe(
                &mut tracker,
                0,
                incumbent.clone(),
                Some(challenger.clone()),
                None
            ),
            ElectionDecision::Hysteresis {
                elapsed_ms: 0,
                ticks: 1
            }
        );
        let mut at_ms = 2_000;
        while at_ms < 15_000 {
            let ticks = (at_ms / 2_000) as u32 + 1;
            assert_eq!(
                observe(
                    &mut tracker,
                    at_ms,
                    incumbent.clone(),
                    Some(challenger.clone()),
                    None
                ),
                ElectionDecision::Hysteresis {
                    elapsed_ms: at_ms,
                    ticks
                }
            );
            at_ms += 2_000;
        }
        // at 15 s the challenger has nine consecutive computations: the election is called.
        assert_eq!(
            observe(
                &mut tracker,
                15_000,
                incumbent.clone(),
                Some(challenger.clone()),
                None
            ),
            ElectionDecision::Call {
                trigger: ElectionTrigger::ChallengerBeatsIncumbent
            }
        );
    }

    #[test]
    fn clu11_hysteresis_needs_both_the_15_s_and_the_five_consecutive_computations() {
        let mut tracker = UnseatTracker::new();
        let incumbent = normal_incumbent(weight_of(Reach::WIRED, None));
        let challenger = challenger_facts(
            "phone",
            weight_of(Reach::GOOD, Some(LinkScore::THREE)),
            1,
            Reach::GOOD,
        );
        // 15 s elapsed across only two computations is not five consecutive ones.
        assert_eq!(
            observe(
                &mut tracker,
                0,
                incumbent.clone(),
                Some(challenger.clone()),
                None
            ),
            ElectionDecision::Hysteresis {
                elapsed_ms: 0,
                ticks: 1
            }
        );
        assert_eq!(
            observe(
                &mut tracker,
                15_000,
                incumbent.clone(),
                Some(challenger.clone()),
                None
            ),
            ElectionDecision::Hysteresis {
                elapsed_ms: 15_000,
                ticks: 2
            }
        );
        // five ticks inside 8 s still wait for the 15 s clock.
        let mut fast = UnseatTracker::new();
        for step in 0..5 {
            let decision = observe(
                &mut fast,
                step * 1_000,
                incumbent.clone(),
                Some(challenger.clone()),
                None,
            );
            assert!(matches!(decision, ElectionDecision::Hysteresis { .. }));
        }
        assert!(matches!(
            observe(
                &mut fast,
                5_000,
                incumbent.clone(),
                Some(challenger.clone()),
                None
            ),
            ElectionDecision::Hysteresis { .. }
        ));
        assert_eq!(
            observe(&mut fast, 6_000, incumbent, Some(challenger), None),
            ElectionDecision::Hysteresis {
                elapsed_ms: 6_000,
                ticks: 7
            }
        );
    }

    #[test]
    fn clu11_one_dropped_sample_or_a_different_challenger_restarts_the_hysteresis() {
        let mut tracker = UnseatTracker::new();
        let incumbent = normal_incumbent(weight_of(Reach::WIRED, None));
        let challenger = challenger_facts(
            "phone",
            weight_of(Reach::GOOD, Some(LinkScore::THREE)),
            1,
            Reach::GOOD,
        );
        let other = challenger_facts(
            "laptop",
            weight_of(Reach::GOOD, Some(LinkScore::THREE)),
            1,
            Reach::GOOD,
        );

        // a single beating sample followed by a non-beating one changes nothing
        assert_eq!(
            observe(
                &mut tracker,
                0,
                incumbent.clone(),
                Some(challenger.clone()),
                None
            ),
            ElectionDecision::Hysteresis {
                elapsed_ms: 0,
                ticks: 1
            }
        );
        assert_eq!(
            observe(
                &mut tracker,
                2_000,
                incumbent.clone(),
                Some(other.clone()),
                None
            ),
            ElectionDecision::Hysteresis {
                elapsed_ms: 0,
                ticks: 1
            }
        );
        // alternating beats never reach five consecutive computations
        for step in 0..30 {
            let at_ms = 4_000 + step * 2_000;
            let decision = if step % 2 == 0 {
                observe(
                    &mut tracker,
                    at_ms,
                    incumbent.clone(),
                    Some(challenger.clone()),
                    None,
                )
            } else {
                observe(&mut tracker, at_ms, incumbent.clone(), None, None)
            };
            assert!(
                !matches!(decision, ElectionDecision::Call { .. }),
                "no election at {at_ms} ms"
            );
        }
    }

    #[test]
    fn clu11_at_most_one_election_per_30_s_and_cooldown_remaining() {
        let mut tracker = UnseatTracker::new();
        let incumbent = normal_incumbent(weight_of(Reach::WIRED, None));
        let challenger = challenger_facts(
            "phone",
            weight_of(Reach::GOOD, Some(LinkScore::THREE)),
            1,
            Reach::GOOD,
        );
        // the challenger has been sustained since 0 (via a fresh tracker at 15 s) but an
        // election ran 10 s ago: wait out the cooldown.
        observe(
            &mut tracker,
            0,
            incumbent.clone(),
            Some(challenger.clone()),
            None,
        );
        for at_ms in (2_000..15_000).step_by(2_000) {
            observe(
                &mut tracker,
                at_ms,
                incumbent.clone(),
                Some(challenger.clone()),
                None,
            );
        }
        assert_eq!(
            observe(
                &mut tracker,
                15_000,
                incumbent.clone(),
                Some(challenger.clone()),
                Some(5_000)
            ),
            ElectionDecision::Cooldown {
                remaining_ms: 20_000
            }
        );
        assert_eq!(
            observe(
                &mut tracker,
                34_000,
                incumbent.clone(),
                Some(challenger.clone()),
                Some(5_000)
            ),
            ElectionDecision::Cooldown {
                remaining_ms: 1_000
            }
        );
        assert_eq!(
            observe(
                &mut tracker,
                35_000,
                incumbent.clone(),
                Some(challenger.clone()),
                Some(5_000)
            ),
            ElectionDecision::Call {
                trigger: ElectionTrigger::ChallengerBeatsIncumbent
            }
        );
        assert_eq!(cooldown_remaining_ms(29_999, Some(0)), 1);
        assert_eq!(cooldown_remaining_ms(30_000, Some(0)), 0);
        assert_eq!(cooldown_remaining_ms(100, None), 0);
        // a demoted device carries the same 30 s campaign bar (§8.7.1 rule 8)
        assert_eq!(cooldown_remaining_ms(29_999, Some(0)), 1);
        assert_eq!(cooldown_remaining_ms(30_000, Some(0)), 0);
    }

    #[test]
    fn clu11_cooldown_is_waived_when_the_incumbent_is_silent_or_ineligible() {
        let mut tracker = UnseatTracker::new();
        let silent = incumbent_facts(
            weight_of(Reach::WIRED, None),
            1,
            Reach::WIRED,
            Presence::Lost,
            AuthorityBasis::WeightElection,
        );
        assert_eq!(
            observe(&mut tracker, 1_000, silent, None, Some(0)),
            ElectionDecision::Call {
                trigger: ElectionTrigger::IncumbentSilent
            }
        );
        let ineligible = incumbent_facts(
            weight_of(Reach::MARGINAL, None),
            1,
            Reach::MARGINAL,
            Presence::Current,
            AuthorityBasis::WeightElection,
        );
        assert_eq!(
            observe(&mut tracker, 1_000, ineligible, None, Some(0)),
            ElectionDecision::Call {
                trigger: ElectionTrigger::IncumbentIneligible
            }
        );
    }

    #[test]
    fn clu11_presence_silent_is_not_yet_lost_and_an_ineligible_challenger_never_unseats() {
        let mut tracker = UnseatTracker::new();
        let quiet = incumbent_facts(
            weight_of(Reach::WIRED, None),
            1,
            Reach::WIRED,
            Presence::Silent,
            AuthorityBasis::WeightElection,
        );
        let weak = challenger_facts(
            "phone",
            weight_of(Reach::WIRED, Some(LinkScore::THREE)),
            1,
            Reach::MARGINAL,
        );
        assert_eq!(
            observe(&mut tracker, 0, quiet.clone(), Some(weak.clone()), None),
            ElectionDecision::Keep,
            "an ineligible challenger (reach 1) never unseats"
        );
        assert_eq!(
            observe(&mut tracker, 2_000, quiet, None, None),
            ElectionDecision::Keep
        );
    }

    // --- presence from the heartbeat (CLU-11) -----------------------------

    #[test]
    fn clu11_presence_from_the_500_ms_heartbeat() {
        assert_eq!(
            presence_from_heartbeat(None, 10_000),
            Presence::Lost,
            "never heard is lost"
        );
        assert_eq!(
            presence_from_heartbeat(Some(10_000), 10_000),
            Presence::Current
        );
        assert_eq!(
            presence_from_heartbeat(Some(10_000), 10_500),
            Presence::Current,
            "a beat on time"
        );
        assert_eq!(
            presence_from_heartbeat(Some(10_000), 10_501),
            Presence::Silent,
            "one beat missed"
        );
        assert_eq!(
            presence_from_heartbeat(Some(10_000), 11_499),
            Presence::Silent
        );
        assert_eq!(
            presence_from_heartbeat(Some(10_000), 11_500),
            Presence::Lost,
            "three missed beats"
        );
        assert_eq!(
            presence_from_heartbeat(Some(10_000), 9_900),
            Presence::Current,
            "a beat ahead of the clock"
        );
        assert_eq!(Presence::Current.word(), "current");
        assert_eq!(Presence::Silent.word(), "silent");
        assert_eq!(Presence::Lost.word(), "lost");
    }

    // --- §8.7.2 quorum (CLU-06) -------------------------------------------

    #[test]
    fn clu06_quorum_table_per_n() {
        assert_eq!(
            Quorum::of(0),
            Quorum {
                members: 0,
                quorum: 0,
                pair: false
            }
        );
        assert_eq!(
            Quorum::of(1),
            Quorum {
                members: 1,
                quorum: 1,
                pair: false
            }
        );
        assert_eq!(
            Quorum::of(2),
            Quorum {
                members: 2,
                quorum: 1,
                pair: true
            }
        );
        assert_eq!(
            Quorum::of(3),
            Quorum {
                members: 3,
                quorum: 2,
                pair: false
            }
        );
        assert_eq!(
            Quorum::of(4),
            Quorum {
                members: 4,
                quorum: 3,
                pair: false
            }
        );
        assert_eq!(
            Quorum::of(5),
            Quorum {
                members: 5,
                quorum: 3,
                pair: false
            }
        );
        assert_eq!(
            Quorum::of(6),
            Quorum {
                members: 6,
                quorum: 4,
                pair: false
            }
        );
    }

    #[test]
    fn clu06_quorum_held_rows_of_the_table() {
        // N = 1: self, Main
        assert!(quorum_held(1, 1, true));
        assert!(!quorum_held(1, 0, false));
        assert!(
            !quorum_held(0, 0, false),
            "no members can never hold a quorum"
        );
        // N = 2: the pair rule — the Main alone holds the quorum
        assert!(
            quorum_held(2, 1, true),
            "the Mirror sleeps or leaves: quorum held, control continues"
        );
        assert!(quorum_held(2, 2, true));
        assert!(
            !quorum_held(2, 1, false),
            "Main lost at N = 2: nothing can be granted"
        );
        assert!(!quorum_held(2, 0, false));
        // N = 3: majority 2
        assert!(
            quorum_held(3, 2, false),
            "one device drops: the remaining two keep writing"
        );
        assert!(quorum_held(3, 3, true));
        assert!(!quorum_held(3, 1, true), "two devices drop: quorum lost");
        // N = 4: majority 3
        assert!(quorum_held(4, 3, false));
        assert!(!quorum_held(4, 2, true));
    }

    #[test]
    fn clu06_mirror_is_never_a_permit_holder_at_n_2() {
        // the pair rule: only the Main participates in writes
        assert!(may_hold_permit(SessionRole::Main, MemberKind::Standard, 2));
        assert!(!may_hold_permit(
            SessionRole::Mirrored,
            MemberKind::Standard,
            2
        ));
        assert!(may_hold_permit(SessionRole::Main, MemberKind::Standard, 1));
        // from N = 3 a Mirrored member owns and controls its peripherals
        assert!(may_hold_permit(
            SessionRole::Mirrored,
            MemberKind::Standard,
            3
        ));
        assert!(may_hold_permit(SessionRole::Main, MemberKind::Standard, 3));
        // joining and lost members never hold one
        assert!(!may_hold_permit(
            SessionRole::Joining,
            MemberKind::Standard,
            3
        ));
        assert!(!may_hold_permit(SessionRole::Lost, MemberKind::Standard, 3));
        // a display-only member holds no permit at any N, even as Main (CLU-13)
        assert!(!may_hold_permit(
            SessionRole::Main,
            MemberKind::DisplayOnly,
            3
        ));
        assert!(!may_hold_permit(
            SessionRole::Mirrored,
            MemberKind::DisplayOnly,
            4
        ));
        assert!(!may_hold_permit(
            SessionRole::Main,
            MemberKind::DisplayOnly,
            1
        ));
    }

    #[test]
    fn clu06_clean_leave_reconfigures_n_with_a_quorum_of_the_old_set() {
        // N = 3: accepted at 2
        assert!(clean_leave_accepted(3, 2, false));
        assert!(clean_leave_accepted(3, 3, true));
        assert!(!clean_leave_accepted(3, 1, true));
        // N = 4: accepted at 3
        assert!(clean_leave_accepted(4, 3, false));
        assert!(!clean_leave_accepted(4, 2, true));
        // N = 2: the pair quorum is the Main
        assert!(clean_leave_accepted(2, 1, true));
        assert!(!clean_leave_accepted(2, 1, false));
        // the last member's leave ends the session rather than reconfiguring N
        assert!(!clean_leave_accepted(1, 1, true));
        assert!(!clean_leave_accepted(0, 0, false));
        assert_eq!(members_after_clean_leave(3), 2);
        assert_eq!(members_after_clean_leave(4), 3);
        assert_eq!(members_after_clean_leave(2), 1);
        assert_eq!(members_after_clean_leave(1), 0);
    }

    // --- §8.7.3 on-demand permit and fence ordering (CLU-07) ---------------

    #[test]
    fn clu07_nobody_holds_write_authority_while_nothing_is_written() {
        let table = PermitTable::new();
        let trainer = DeviceId::new("trainer");
        let owner = id("phone");
        assert!(table.permit(&trainer).is_none());
        assert_eq!(table.permit_count(), 0);
        assert_eq!(table.last_fence(), 0);
        assert_eq!(
            table.write_verdict(&trainer, &owner, &owner, 0, 1_000),
            WriteVerdict::NoPermit
        );
    }

    #[test]
    fn clu07_grant_needs_quorum_and_a_member_who_may_hold_one() {
        let mut table = PermitTable::new();
        let trainer = DeviceId::new("trainer");
        let owner = id("phone");

        // no quota: no permit and no write — the session records only
        assert_eq!(
            table.grant(
                &trainer,
                &owner,
                1_000,
                authority(false, SessionRole::Main, MemberKind::Standard, 3)
            ),
            GrantOutcome::Refused(GrantRefusal::NoQuorum)
        );
        assert_eq!(table.last_fence(), 0);
        assert!(table.permit(&trainer).is_none());

        // a display-only member holds no permit
        assert_eq!(
            table.grant(
                &trainer,
                &owner,
                1_000,
                authority(true, SessionRole::Main, MemberKind::DisplayOnly, 3)
            ),
            GrantOutcome::Refused(GrantRefusal::NotPermitted)
        );
        // a Mirror at N = 2 never holds a permit
        assert_eq!(
            table.grant(
                &trainer,
                &owner,
                1_000,
                authority(true, SessionRole::Mirrored, MemberKind::Standard, 2)
            ),
            GrantOutcome::Refused(GrantRefusal::NotPermitted)
        );
        assert_eq!(table.permit_count(), 0);
    }

    #[test]
    fn clu07_grant_carries_peripheral_owner_fence_and_3_s_ttl() {
        let mut table = PermitTable::new();
        let trainer = DeviceId::new("trainer");
        let owner = id("phone");
        let permit = grant(&mut table, &trainer, &owner, 1_000);
        assert_eq!(permit.peripheral, trainer);
        assert_eq!(
            permit.holder, owner,
            "a permit is never granted to a non-owner"
        );
        assert_eq!(permit.fence, 1);
        assert_eq!(permit.issued_at_ms, 1_000);
        assert_eq!(permit.expires_at_ms, 1_000 + PERMIT_TTL_MS);
        assert_eq!(table.last_fence(), 1);
        assert_eq!(table.permit(&trainer), Some(&permit));
    }

    #[test]
    fn clu07_one_permit_per_peripheral_and_a_monotonic_fence_across_grants() {
        let mut table = PermitTable::new();
        let trainer = DeviceId::new("trainer");
        let strap = DeviceId::new("strap");
        let owner = id("phone");
        let first = grant(&mut table, &trainer, &owner, 1_000);
        let second = grant(&mut table, &strap, &owner, 1_100);
        assert_eq!(first.fence, 1);
        assert_eq!(second.fence, 2, "the fence is monotonic across peripherals");
        assert_eq!(table.permit_count(), 2);
        // a re-grant for the same peripheral replaces the row with the next fence
        let third = grant(&mut table, &trainer, &owner, 4_500);
        assert_eq!(third.fence, 3);
        assert_eq!(table.permit_count(), 2, "still one permit per peripheral");
        assert_eq!(table.permit(&trainer).map(|p| p.fence), Some(3));
        assert_eq!(table.last_fence(), 3);
    }

    #[test]
    fn clu07_a_committed_permit_seeds_the_table_at_its_log_fence() {
        let mut table = PermitTable::new();
        let trainer = DeviceId::new("trainer");
        let owner = id("phone");
        // the replicated row carries fence 12 (the grant entry's log index)
        table.insert(Permit {
            peripheral: trainer.clone(),
            holder: owner.clone(),
            fence: 12,
            issued_at_ms: 1_000,
            expires_at_ms: 4_000,
        });
        assert_eq!(table.last_fence(), 12);
        assert_eq!(table.permit_count(), 1);
        assert_eq!(
            table.write_verdict(&trainer, &owner, &owner, 12, 2_000),
            WriteVerdict::Allowed
        );
        assert_eq!(
            table.write_verdict(&trainer, &owner, &owner, 11, 2_000),
            WriteVerdict::FenceMismatch
        );
        // the next grant takes the next fence above the seeded one, one permit
        // per peripheral
        match table.grant(
            &trainer,
            &owner,
            2_000,
            authority(true, SessionRole::Main, MemberKind::Standard, 3),
        ) {
            GrantOutcome::Granted(permit) => assert_eq!(permit.fence, 13),
            other => panic!("expected a grant, got {other:?}"),
        }
        assert_eq!(table.permit_count(), 1, "one permit per peripheral");
    }

    #[test]
    fn clu07_the_owner_writes_at_the_current_fence_while_the_permit_is_valid() {
        let mut table = PermitTable::new();
        let trainer = DeviceId::new("trainer");
        let owner = id("phone");
        let other = id("laptop");
        let permit = grant(&mut table, &trainer, &owner, 1_000);

        assert_eq!(
            table.write_verdict(&trainer, &owner, &owner, permit.fence, 1_000),
            WriteVerdict::Allowed
        );
        assert_eq!(
            table.write_verdict(&trainer, &owner, &owner, permit.fence, 3_999),
            WriteVerdict::Allowed
        );
        // the owner refuses any write that does not carry the current fence
        assert_eq!(
            table.write_verdict(&trainer, &owner, &owner, 0, 2_000),
            WriteVerdict::FenceMismatch
        );
        assert_eq!(
            table.write_verdict(&trainer, &owner, &owner, permit.fence + 1, 2_000),
            WriteVerdict::FenceMismatch
        );
        // only the owner writes: another member is not the radio writer
        assert_eq!(
            table.write_verdict(&trainer, &owner, &other, permit.fence, 2_000),
            WriteVerdict::NotOwner
        );
        // on expiry the owner stops accepting
        assert_eq!(
            table.write_verdict(&trainer, &owner, &owner, permit.fence, 4_000),
            WriteVerdict::Expired
        );
        assert!(!permit.is_valid_at(4_000));
        assert!(permit.is_valid_at(3_999));
        assert!(!permit.is_valid_at(999));
    }

    #[test]
    fn clu07_write_verdict_names_a_permit_held_by_someone_else() {
        let mut table = PermitTable::new();
        let trainer = DeviceId::new("trainer");
        let phone = id("phone");
        let laptop = id("laptop");
        let permit = grant(&mut table, &trainer, &phone, 1_000);
        // ownership moved to the laptop: the stored permit still names the phone as holder,
        // so the new owner's write at the stored fence is refused as NotHolder
        assert_eq!(
            table.write_verdict(&trainer, &laptop, &laptop, permit.fence, 2_000),
            WriteVerdict::NotHolder
        );
        // a writer that is not the owner is refused before the permit is consulted
        assert_eq!(
            table.write_verdict(&trainer, &phone, &laptop, permit.fence, 2_000),
            WriteVerdict::NotOwner
        );
    }

    #[test]
    fn clu07_renewal_extends_the_ttl_only_while_values_change_and_only_while_valid() {
        let mut table = PermitTable::new();
        let trainer = DeviceId::new("trainer");
        let owner = id("phone");
        let permit = grant(&mut table, &trainer, &owner, 1_000);

        assert_eq!(
            table.renew(&trainer, &owner, 2_000, false, true),
            RenewOutcome::Unchanged
        );
        assert_eq!(
            table.permit(&trainer).map(|p| p.expires_at_ms),
            Some(4_000),
            "no renewal while the values stand still"
        );

        let renewed = match table.renew(&trainer, &owner, 2_000, true, true) {
            RenewOutcome::Renewed(p) => p,
            other => panic!("expected a renewal, got {other:?}"),
        };
        assert_eq!(renewed.fence, permit.fence, "a renewal keeps the fence");
        assert_eq!(renewed.issued_at_ms, 1_000);
        assert_eq!(renewed.expires_at_ms, 5_000);
        assert_eq!(table.last_fence(), 1, "no new fence for a renewal");

        // a failed renewal stops writes, and the expired row cannot be renewed at all
        assert_eq!(
            table.renew(&trainer, &owner, 3_000, true, false),
            RenewOutcome::NoQuorum
        );
        assert_eq!(table.permit(&trainer).map(|p| p.expires_at_ms), Some(5_000));
        assert_eq!(
            table.renew(&trainer, &owner, 5_000, true, true),
            RenewOutcome::NoPermit
        );
        // nothing for another device, nothing for another peripheral
        assert_eq!(
            table.renew(&trainer, &id("laptop"), 2_000, true, true),
            RenewOutcome::NoPermit
        );
        assert_eq!(
            table.renew(&DeviceId::new("strap"), &owner, 2_000, true, true),
            RenewOutcome::NoPermit
        );
        // a fresh grant after expiry takes the next fence
        let fresh = grant(&mut table, &trainer, &owner, 5_000);
        assert_eq!(fresh.fence, 2);
    }

    #[test]
    fn clu07_release_is_the_owners_and_leaves_no_standing_permit() {
        let mut table = PermitTable::new();
        let trainer = DeviceId::new("trainer");
        let owner = id("phone");
        grant(&mut table, &trainer, &owner, 1_000);
        assert!(!table.release(&trainer, &id("laptop")));
        assert_eq!(table.permit_count(), 1);
        assert!(table.release(&trainer, &owner));
        assert!(table.permit(&trainer).is_none());
        assert_eq!(table.permit_count(), 0);
        assert!(
            !table.release(&trainer, &owner),
            "a second release finds nothing"
        );
        assert_eq!(table.last_fence(), 1, "the fence never goes back");
    }

    #[test]
    fn clu07_prune_expired_drops_only_expired_rows() {
        let mut table = PermitTable::new();
        let trainer = DeviceId::new("trainer");
        let strap = DeviceId::new("strap");
        let owner = id("phone");
        grant(&mut table, &trainer, &owner, 1_000);
        grant(&mut table, &strap, &owner, 2_000);
        assert_eq!(table.prune_expired(1_999), 0);
        assert_eq!(table.prune_expired(4_000), 1, "trainer expired at 4_000");
        assert!(table.permit(&trainer).is_none());
        assert!(table.permit(&strap).is_some());
        assert_eq!(table.prune_expired(5_000), 1);
        assert_eq!(table.permit_count(), 0);
        assert_eq!(table.last_fence(), 2);
    }

    #[test]
    fn clu07_a_competing_claim_stops_both_unless_one_fence_is_higher() {
        assert_eq!(competing_claim(7, 6), ClaimOutcome::IncumbentWins);
        assert_eq!(competing_claim(6, 7), ClaimOutcome::ChallengerWins);
        assert_eq!(competing_claim(7, 7), ClaimOutcome::BothStop);
        const { assert!(STOP_WRITES_MS == 200) };
    }

    // --- §8.7.3 events: one shape, applied exactly once (CLU-08, CLU-10) --

    #[test]
    fn clu08_one_shot_actions_are_semantic_words_never_button_ids() {
        assert_eq!(SessionAction::SkipInterval.word(), "skip interval");
        assert_eq!(SessionAction::Next.word(), "Next");
        assert_eq!(SessionAction::Stop.word(), "stop");
        assert_eq!(SessionAction::EndRide.word(), "end ride");
        assert_eq!(SessionAction::Pause.word(), "pause");
        assert_eq!(SessionAction::Resume.word(), "resume");
    }

    #[test]
    fn clu08_an_event_is_the_same_action_name_unique_id_and_requested_at() {
        let mut ledger = EventLedger::new();
        assert_eq!(
            ledger.submit("e1", SessionAction::Next, 1_700),
            SubmitOutcome::Queued
        );
        // the same unique id arriving again (a re-sync) is not a second request
        assert_eq!(
            ledger.submit("e1", SessionAction::Next, 1_700),
            SubmitOutcome::AlreadyKnown
        );
        assert_eq!(ledger.events().len(), 1);
        assert_eq!(ledger.events()[0].id, "e1");
        assert_eq!(ledger.events()[0].action, SessionAction::Next);
        assert_eq!(ledger.events()[0].requested_at_ms, 1_700);
        assert!(!ledger.events()[0].applied);
        // two devices requesting the same action are two requests
        assert_eq!(
            ledger.submit("e2", SessionAction::Next, 1_700),
            SubmitOutcome::Queued
        );
        assert_eq!(ledger.events().len(), 2);
    }

    #[test]
    fn clu08_applied_exactly_once_a_resync_never_applies_an_event_twice() {
        let mut ledger = EventLedger::new();
        ledger.submit("e1", SessionAction::Pause, 100);
        assert!(!ledger.is_applied("e1"));
        assert_eq!(
            ledger.apply_once("e1"),
            ApplyOutcome::Applied(SessionAction::Pause)
        );
        assert!(ledger.is_applied("e1"));
        assert_eq!(ledger.apply_once("e1"), ApplyOutcome::AlreadyApplied);
        assert_eq!(ledger.apply_once("e2"), ApplyOutcome::Unknown);
        assert!(!ledger.is_applied("e2"));
    }

    #[test]
    fn clu08_the_main_orders_pending_events_by_requested_at_then_id() {
        let mut ledger = EventLedger::new();
        ledger.submit("c", SessionAction::Stop, 300);
        ledger.submit("b", SessionAction::Pause, 100);
        ledger.submit("a", SessionAction::Pause, 100);
        ledger.submit("d", SessionAction::Resume, 200);
        let ordered: Vec<&str> = ledger.pending().iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ordered, vec!["a", "b", "d", "c"]);
        let applied = ledger.apply_pending();
        assert_eq!(
            applied,
            vec![
                SessionAction::Pause,
                SessionAction::Pause,
                SessionAction::Resume,
                SessionAction::Stop
            ]
        );
        assert!(ledger.pending().is_empty());
        assert!(
            ledger.apply_pending().is_empty(),
            "nothing is applied twice"
        );
        assert!(ledger.is_applied("a"));
        assert!(ledger.is_applied("b"));
        assert!(ledger.is_applied("d"));
        assert!(ledger.is_applied("c"));
    }

    #[test]
    fn clu08_a_snapshot_restores_applied_events_and_they_are_not_applied_again() {
        let mut ledger = EventLedger::new();
        assert_eq!(
            ledger.insert(SessionEvent {
                id: "e1".to_string(),
                action: SessionAction::EndRide,
                requested_at_ms: 5_000,
                applied: true,
            }),
            SubmitOutcome::Queued
        );
        assert_eq!(
            ledger.insert(SessionEvent {
                id: "e1".to_string(),
                action: SessionAction::EndRide,
                requested_at_ms: 5_000,
                applied: false,
            }),
            SubmitOutcome::AlreadyKnown
        );
        assert!(ledger.pending().is_empty());
        assert_eq!(ledger.apply_once("e1"), ApplyOutcome::AlreadyApplied);
        assert!(ledger.apply_pending().is_empty());
        ledger.submit("e2", SessionAction::Resume, 6_000);
        assert_eq!(ledger.pending().len(), 1);
    }

    // --- words of roles and member kinds ---------------------------------

    #[test]
    fn session_role_words_follow_the_contract() {
        assert_eq!(SessionRole::Main.word(), "main");
        assert_eq!(SessionRole::Mirrored.word(), "mirrored");
        assert_eq!(SessionRole::Joining.word(), "joining");
        assert_eq!(SessionRole::Lost.word(), "lost");
    }

    #[test]
    fn clu13_display_only_is_a_member_kind_word() {
        assert!(!MemberKind::Standard.is_display_only());
        assert!(MemberKind::DisplayOnly.is_display_only());
        assert_eq!(DISPLAY_ONLY_WORD, "display only");
    }

    // --- §8.7.1 measurement windows (CLU-04, NFR-51) ----------------------

    #[test]
    fn clu04_p95_is_nearest_rank_and_empty_is_no_measurement() {
        assert_eq!(p95_ms(&[]), None);
        assert_eq!(p95_ms(&[17]), Some(17));
        // 20 samples: rank ceil(0.95 * 20) = 19 → the 19th value.
        let twenty: Vec<u32> = (1..=20).collect();
        assert_eq!(p95_ms(&twenty), Some(19));
        // 40 samples: rank 38.
        let forty: Vec<u32> = (1..=40).collect();
        assert_eq!(p95_ms(&forty), Some(38));
        // unsorted input gives the same answer.
        assert_eq!(p95_ms(&[40, 3, 7, 1, 2]), Some(40));
    }

    /// A scripted profile of `seconds` seconds at 2 Hz: every attempt
    /// acknowledged with `rtt_ms`, every `fail_every`-th one failed instead.
    fn script_writes(meter: &mut LinkMeter, seconds: i64, rtt_ms: u32, fail_every: Option<u32>) {
        for tick in 0..seconds * 2 {
            let at = tick * 500;
            let failed = fail_every.is_some_and(|every| (tick as u32).is_multiple_of(every));
            meter.record_attempt(at, !failed, (!failed).then_some(rtt_ms));
        }
    }

    #[test]
    fn clu04_link_meter_scores_a_scripted_wireless_profile_over_a_full_window() {
        let mut meter = LinkMeter::new(LinkTransport::Wireless);
        assert_eq!(meter.score(), LinkScore::ONE, "no window, no score");
        assert_eq!(meter.transport(), LinkTransport::Wireless);
        script_writes(&mut meter, 11, 18, None);
        let now = 11_000;
        assert!(
            meter.measurements(now, Some(-52)).full_window,
            "a full 10 s window exists at 11 s"
        );
        assert_eq!(meter.recompute(now, Some(-52)), Some(LinkScore::THREE));
        assert_eq!(meter.score(), LinkScore::THREE);
        assert_eq!(
            meter.measurements(now, Some(-52)).rtt_p95_ms,
            Some(18),
            "p95 of the acknowledged round trips"
        );
        // The same link with a weaker signal drops to 2 (RSSI column only).
        assert_eq!(
            meter.recompute(now + SCORE_RECOMPUTE_MS, Some(-70)),
            Some(LinkScore::TWO)
        );
        // And below the usable signal row it is 1 — still owned and controlled.
        assert_eq!(
            meter.recompute(now + 2 * SCORE_RECOMPUTE_MS, Some(-90)),
            Some(LinkScore::ONE)
        );
    }

    #[test]
    fn clu04_link_meter_never_scores_three_without_a_full_window() {
        let mut meter = LinkMeter::new(LinkTransport::Wireless);
        script_writes(&mut meter, 5, 18, None);
        let measurements = meter.measurements(5_000, Some(-50));
        assert!(!measurements.full_window);
        assert_eq!(link_score(&measurements), LinkScore::ONE);
        assert_eq!(meter.recompute(5_000, Some(-50)), Some(LinkScore::ONE));
        // Cable scores 3 only once a full window exists as well.
        let mut cable = LinkMeter::new(LinkTransport::Cable);
        cable.record_attempt(0, true, Some(4));
        assert_eq!(cable.recompute(1_000, None), Some(LinkScore::ONE));
        cable.record_reconnect(0);
        assert!(cable.measurements(10_500, None).full_window);
        assert_eq!(cable.recompute(10_500, None), Some(LinkScore::THREE));
    }

    #[test]
    fn clu04_link_meter_loses_a_step_on_failed_attempts_and_reconnects() {
        // 10 attempts/s for 10 s with one failure: 10 ‰ loss fails the 3-row
        // (≤ 5 ‰) and passes the 2-row (≤ 20 ‰).
        let mut meter = LinkMeter::new(LinkTransport::Wireless);
        for tick in 0..100 {
            let at = tick * 100;
            meter.record_attempt(at, tick != 50, Some(20));
        }
        let measurements = meter.measurements(10_000, Some(-55));
        assert_eq!(measurements.loss_permille, 10, "1 of 100 failed = 10 ‰");
        assert_eq!(meter.recompute(10_000, Some(-55)), Some(LinkScore::TWO));
        // One reconnect in the last 5 min also drops a clean link to 2.
        let mut reconnected = LinkMeter::new(LinkTransport::Wireless);
        for tick in 0..100 {
            reconnected.record_attempt(tick * 100, true, Some(15));
        }
        assert_eq!(
            reconnected.recompute(10_000, Some(-55)),
            Some(LinkScore::THREE)
        );
        reconnected.record_reconnect(11_000);
        assert_eq!(
            reconnected.recompute(12_000, Some(-55)),
            Some(LinkScore::TWO),
            "one reconnect in 5 min is the 2-row"
        );
        // Two reconnects fail the 2-row (at most one).
        reconnected.record_reconnect(12_500);
        assert_eq!(
            reconnected.recompute(14_000, Some(-55)),
            Some(LinkScore::ONE)
        );
        // Five minutes later the reconnects are out of the window again.
        assert_eq!(
            reconnected
                .measurements(11_000 + RECONNECT_WINDOW_MS, Some(-55))
                .reconnects_5min,
            1
        );
    }

    #[test]
    fn clu04_link_meter_recomputes_only_every_two_seconds() {
        let mut meter = LinkMeter::new(LinkTransport::Cable);
        assert_eq!(meter.recompute(1_000, None), Some(LinkScore::ONE));
        assert_eq!(
            meter.recompute(2_999, None),
            None,
            "the cadence is 2 s, not per tick"
        );
        assert_eq!(meter.recompute(3_000, None), Some(LinkScore::ONE));
        assert_eq!(meter.recompute(4_999, None), None);
        assert_eq!(meter.recompute(5_000, None), Some(LinkScore::ONE));
    }

    #[test]
    fn clu04_link_meter_keeps_a_bounded_window_and_a_changed_transport() {
        let mut meter = LinkMeter::new(LinkTransport::Wireless);
        for tick in 0..600 {
            meter.record_attempt(tick * 100, true, Some(9));
        }
        assert!(meter.measurements(60_000, Some(-50)).full_window);
        // 60 s of attempts pruned down to the 10 s window.
        let after_prune = meter.measurements(60_000, Some(-50));
        assert_eq!(after_prune.rtt_p95_ms, Some(9));
        let mut meter = LinkMeter::new(LinkTransport::Wireless);
        meter.set_transport(LinkTransport::Cable);
        assert_eq!(meter.transport(), LinkTransport::Cable);
        assert_eq!(meter.measurements(0, None).transport, LinkTransport::Cable);
    }

    #[test]
    fn nfr55_p50_ms_uses_the_nearest_rank_like_p95() {
        assert_eq!(p50_ms(&[]), None);
        assert_eq!(p50_ms(&[17]), Some(17));
        // n = 40: rank ceil(50 % of 40) = 20 -> the 20th smallest (lower median).
        let forty: Vec<u32> = (1..=40).collect();
        assert_eq!(p50_ms(&forty), Some(20));
        // n = 4: rank ceil(2) = 2 -> 2nd smallest.
        assert_eq!(p50_ms(&[40, 3, 7, 1]), Some(3));
        assert_eq!(p50_ms(&[9, 2]), Some(2));
    }

    #[test]
    fn nfr55_link_meter_window_stats_answer_counts_percentiles_loss_and_reconnects() {
        let mut meter = LinkMeter::new(LinkTransport::Wireless);
        // Nothing measured: counts are zero and every derived value is absent.
        assert_eq!(meter.window_stats(0), WindowStats::default());
        // 10 attempts in the window: 8 answered (10..80 ms), 2 lost.
        for (index, at) in [0i64, 1_000, 2_000, 3_000, 4_000, 5_000, 6_000, 7_000]
            .iter()
            .enumerate()
        {
            meter.record_attempt(*at, true, Some((index as u32 + 1) * 10));
        }
        meter.record_attempt(8_000, false, Some(99));
        meter.record_attempt(9_000, false, None);
        meter.record_reconnect(9_500);
        let stats = meter.window_stats(9_999);
        assert_eq!(stats.total, 10);
        assert_eq!(stats.answered, 8);
        assert_eq!(stats.lost, 2);
        assert_eq!(stats.rtt_p50_ms, Some(40), "rank 4 of the 8 answered");
        assert_eq!(stats.rtt_p95_ms, Some(80), "rank 8 of the 8 answered");
        assert_eq!(stats.rtt_max_ms, Some(80));
        assert_eq!(stats.loss_permille, Some(200), "2 of 10 = 200 ‰");
        assert_eq!(stats.reconnects_5min, 1);
        // Out of both windows the stats read empty again.
        let later = meter.window_stats(9_500 + RECONNECT_WINDOW_MS);
        assert_eq!(later, WindowStats::default());
    }

    #[test]
    fn nfr55_reach_meter_window_stats_count_answers_losses_and_percentiles() {
        let mut meter = ReachMeter::new();
        assert_eq!(meter.window_stats(0), WindowStats::default());
        meter.record_probe(1_000, Some(10));
        meter.record_probe(1_500, Some(20));
        meter.record_probe(2_000, Some(90));
        meter.record_probe(2_500, None);
        let stats = meter.window_stats(3_000);
        assert_eq!(stats.total, 4);
        assert_eq!(stats.answered, 3);
        assert_eq!(stats.lost, 1);
        assert_eq!(stats.rtt_p50_ms, Some(20), "rank 2 of the 3 answered");
        assert_eq!(stats.rtt_p95_ms, Some(90));
        assert_eq!(stats.rtt_max_ms, Some(90));
        assert_eq!(stats.loss_permille, Some(250), "1 of 4 = 250 ‰");
        assert_eq!(
            stats.reconnects_5min, 0,
            "the reach meter tracks no reconnects"
        );
        // A probe after `now_ms` and one outside the 10 s window stay out.
        meter.record_probe(3_500, Some(5));
        let earlier = meter.window_stats(2_000);
        assert_eq!(
            earlier.total, 3,
            "only probes at or before now, inside 10 s"
        );
        assert_eq!(later_stats_total(&meter, 13_000), 1);
    }

    fn later_stats_total(meter: &ReachMeter, now_ms: i64) -> u32 {
        meter.window_stats(now_ms).total
    }

    #[test]
    fn clu04_reach_meter_scores_the_scripted_delay_and_loss_profile() {
        let mut meter = ReachMeter::new();
        assert_eq!(meter.reach(), Reach::UNMEASURED, "nothing measured yet");
        assert_eq!(
            meter.measurements(0, None),
            ReachMeasurements {
                wired_mbps: None,
                rtt_p95_ms: None,
                loss_permille: None
            },
            "no probe is no measurement, never zero"
        );
        assert_eq!(meter.recompute(2_000, None), Some(Reach::UNMEASURED));
        assert_eq!(meter.recompute(3_000, None), None, "2 s cadence");
        // Good wireless: 4 probes/s for 10 s, 12 ms, no loss → reach 4.
        for tick in 0..40 {
            meter.record_probe(4_000 + tick * 250, Some(12));
        }
        assert_eq!(meter.recompute(14_000, None), Some(Reach::GOOD));
        assert_eq!(meter.reach(), Reach::GOOD);
        // 1 lost of 40 = 25 ‰ (> 5 ‰) but the round trip is still ≤ 80 ms → 2.
        let mut lossy = ReachMeter::new();
        for tick in 0..40 {
            lossy.record_probe(250 + tick * 250, (tick != 0).then_some(12));
        }
        assert_eq!(lossy.measurements(10_000, None).loss_permille, Some(25));
        assert_eq!(lossy.recompute(10_000, None), Some(Reach::USABLE));
        // A delayed link: p95 120 ms → marginal (1), not a Main candidate.
        let mut slow = ReachMeter::new();
        for tick in 0..40 {
            slow.record_probe(250 + tick * 250, Some(120));
        }
        assert_eq!(slow.recompute(10_000, None), Some(Reach::MARGINAL));
        assert!(!slow.reach().is_eligible());
        // Wired Ethernet at the wired class with a 4 ms round trip and no loss → 6.
        let mut wired = ReachMeter::new();
        for tick in 0..40 {
            wired.record_probe(250 + tick * 250, Some(4));
        }
        assert_eq!(
            wired.recompute(10_000, Some(REACH_WIRED_MIN_MBPS)),
            Some(Reach::WIRED)
        );
        // … and a wired link with one lost probe leaves the wired row → 1:
        // the measured band is below the held reach, so it lands only after
        // two consecutive 2 s recomputes below it (CLU-05 hysteresis).
        wired.record_probe(10_250, None);
        assert_eq!(
            wired.recompute(12_250, Some(REACH_WIRED_MIN_MBPS)),
            Some(Reach::WIRED),
            "one lower recompute holds the reach"
        );
        assert_eq!(
            wired.recompute(14_250, Some(REACH_WIRED_MIN_MBPS)),
            Some(Reach::MARGINAL),
            "the second consecutive lower recompute lands"
        );
        assert_eq!(meter.recompute(14_000, None), None);
    }

    #[test]
    fn clu05_reach_hysteresis_holds_a_lower_band_for_two_recomputes_and_takes_a_higher_one_at_once()
    {
        // First measurement of an unmeasured device always lands, even at 1.
        let mut hysteresis = ReachHysteresis::new();
        assert_eq!(hysteresis.reach(), Reach::UNMEASURED);
        assert_eq!(hysteresis.observe(Reach::MARGINAL), Reach::MARGINAL);
        // Up on the first recompute.
        assert_eq!(hysteresis.observe(Reach::GOOD), Reach::GOOD);
        assert_eq!(hysteresis.observe(Reach::WIRED), Reach::WIRED);
        // Down only after exactly two consecutive recomputes below the held.
        assert_eq!(hysteresis.observe(Reach::GOOD), Reach::WIRED);
        assert_eq!(hysteresis.observe(Reach::MARGINAL), Reach::MARGINAL);
        // A recompute at or above the held reach resets the down count.
        assert_eq!(hysteresis.observe(Reach::USABLE), Reach::USABLE);
        assert_eq!(hysteresis.observe(Reach::USABLE), Reach::USABLE);
        assert_eq!(hysteresis.observe(Reach::MARGINAL), Reach::USABLE);
        assert_eq!(hysteresis.observe(Reach::UNMEASURED), Reach::UNMEASURED);
        // Up again immediately.
        assert_eq!(hysteresis.observe(Reach::USABLE), Reach::USABLE);
        // Reset: fresh baseline, the next measurement lands on the first
        // recompute.
        hysteresis.reset();
        assert_eq!(hysteresis.reach(), Reach::UNMEASURED);
        assert_eq!(hysteresis.observe(Reach::USABLE), Reach::USABLE);
        // The meter carries the same latch: one lower recompute holds the
        // reach, the second lands; a reset makes the next one land at once.
        let mut meter = ReachMeter::new();
        for tick in 0..40 {
            meter.record_probe(tick * 250, Some(12));
        }
        assert_eq!(meter.recompute(10_000, None), Some(Reach::GOOD));
        for tick in 0..40 {
            meter.record_probe(10_000 + tick * 250, Some(120));
        }
        assert_eq!(
            meter.recompute(12_000, None),
            Some(Reach::GOOD),
            "held for one lower recompute"
        );
        assert_eq!(meter.recompute(14_000, None), Some(Reach::MARGINAL));
        meter.reset();
        assert_eq!(meter.reach(), Reach::UNMEASURED);
        assert_eq!(
            meter.recompute(16_000, None),
            Some(Reach::MARGINAL),
            "the first measurement after a reset lands at once"
        );
    }

    #[test]
    fn clu04_reach_meter_drops_probes_that_left_the_window() {
        let mut meter = ReachMeter::new();
        for tick in 0..40 {
            meter.record_probe(tick * 250, Some(12));
        }
        assert_eq!(meter.recompute(10_000, None), Some(Reach::GOOD));
        // 10 s later every probe is out of the window: no measurement → 0,
        // landing after the two consecutive lower recomputes (CLU-05).
        assert_eq!(meter.recompute(20_000, None), Some(Reach::GOOD));
        assert_eq!(meter.recompute(22_000, None), Some(Reach::UNMEASURED));
        assert_eq!(meter.measurements(20_000, None).rtt_p95_ms, None);
        assert_eq!(meter.measurements(20_000, None).loss_permille, None);
    }

    // --- CS-10: the acknowledgement rule and the shadow log ----------------

    fn applied_event(id: &str, action: SessionAction, requested_at_ms: i64) -> SessionEvent {
        SessionEvent {
            id: id.to_string(),
            action,
            requested_at_ms,
            applied: true,
        }
    }

    #[test]
    fn clu10_an_action_event_id_is_unique_per_device_instant_and_request() {
        assert_eq!(action_event_id("dev-a", 1_700, 0), "dev-a:1700:0");
        assert_eq!(action_event_id("dev-a", 1_700, 1), "dev-a:1700:1");
        // Two devices requesting the same action at the same instant are two
        // requests with two ids.
        assert_ne!(
            action_event_id("dev-a", 1_700, 0),
            action_event_id("dev-b", 1_700, 0)
        );
    }

    #[test]
    fn clu10_a_control_is_pending_until_the_ack_and_not_applied_after_five_seconds() {
        let wait = ActionWait::new("dev-a:1000:0", SessionAction::Next, 1_000);
        assert_eq!(wait.id, "dev-a:1000:0");
        assert_eq!(wait.action, SessionAction::Next);
        assert!(!wait.timed_out(5_999));
        // No optimistic apply: pending for the whole timeout window.
        assert_eq!(wait.state(1_000, false), AckState::Pending);
        assert_eq!(wait.state(5_999, false), AckState::Pending);
        // ~5 s unacknowledged: the one quiet `not applied` fallback.
        assert!(wait.timed_out(6_000));
        assert_eq!(wait.state(6_000, false), AckState::NotApplied);
        // The Main's applied mark wins at every instant.
        assert_eq!(wait.state(5_000, true), AckState::Acknowledged);
        assert_eq!(wait.state(9_000, true), AckState::Acknowledged);
        // A clock that reads before the press stays pending, never negative.
        assert_eq!(wait.state(0, false), AckState::Pending);
    }

    #[test]
    fn clu10_the_shadow_log_records_each_row_once_and_digests_it_in_a_canonical_order() {
        let mut a = ShadowLog::new("ride-1", true);
        assert_eq!(a.ride_id(), "ride-1");
        assert!(a.is_complete());
        assert!(a.is_empty());
        assert!(a.record_event(&applied_event("e-2", SessionAction::Next, 2_000)));
        assert!(a.record_event(&applied_event("e-1", SessionAction::Pause, 1_000)));
        assert!(
            !a.record_event(&applied_event("e-1", SessionAction::Pause, 1_000)),
            "a duplicate id is never recorded twice"
        );
        // A pending event is not a ride row yet.
        let pending = SessionEvent {
            applied: false,
            ..applied_event("e-3", SessionAction::Stop, 3_000)
        };
        assert!(!a.record_event(&pending));
        assert!(a.record_metric("dev-a", "trainer-1", "power", 1_000, 210));
        assert!(a.record_metric("dev-a", "trainer-1", "power", 2_000, 215));
        assert!(!a.record_metric("dev-a", "trainer-1", "power", 2_000, 215));
        // The same instant with a new value updates the row, as the document
        // does; the row count stays.
        assert!(a.record_metric("dev-a", "trainer-1", "power", 2_000, 216));
        assert_eq!(a.len(), 4);
        let digest = a.digest();
        assert!(
            digest.starts_with("fnv1a64:") && digest.len() == "fnv1a64:".len() + 16,
            "{digest}"
        );
        assert_eq!(digest, a.clone().digest(), "deterministic");
        assert_eq!(a.rows().len(), 4);

        // The same rows in another arrival order digest equal.
        let mut b = ShadowLog::new("ride-1", true);
        b.record_metric("dev-a", "trainer-1", "power", 1_000, 210);
        b.record_metric("dev-a", "trainer-1", "power", 2_000, 216);
        b.record_event(&applied_event("e-1", SessionAction::Pause, 1_000));
        b.record_event(&applied_event("e-2", SessionAction::Next, 2_000));
        assert_eq!(b.digest(), digest);

        // One row more, one number different or another ride: another digest.
        let mut more = b.clone();
        more.record_metric("dev-a", "trainer-1", "power", 3_000, 219);
        assert_ne!(more.digest(), digest);
        let mut changed = b.clone();
        changed.record_metric("dev-a", "trainer-1", "power", 2_000, 217);
        assert_ne!(changed.digest(), digest);
        let mut other_ride = ShadowLog::new("ride-2", true);
        other_ride.record_metric("dev-a", "trainer-1", "power", 1_000, 210);
        other_ride.record_metric("dev-a", "trainer-1", "power", 2_000, 216);
        other_ride.record_event(&applied_event("e-1", SessionAction::Pause, 1_000));
        other_ride.record_event(&applied_event("e-2", SessionAction::Next, 2_000));
        assert_ne!(
            other_ride.digest(),
            digest,
            "the ride id is part of the digest"
        );
    }

    #[test]
    fn clu10_a_ride_finalises_once_from_the_mains_log_and_a_disagreement_is_a_conflict() {
        let mut log = ShadowLog::new("ride-1", true);
        log.record_event(&applied_event("e-1", SessionAction::EndRide, 2_000));
        let main_digest = log.digest();

        // The first finalisation comes from the Main's log and agrees.
        let outcome = log.finalise_once(&main_digest, 1, 3_000);
        let FinalisationOutcome::Agreed(first) = outcome.clone() else {
            panic!("the same log agrees: {outcome:?}");
        };
        assert_eq!(first.ride_id, "ride-1");
        assert_eq!(first.digest, main_digest);
        assert_eq!(first.rows, 1);
        assert!(first.agreed);
        assert_eq!(first.at_ms, 3_000);
        assert!(log.is_finalised());
        assert_eq!(log.finalisation(), Some(&first));
        // Finalise once: a second call writes, compares and merges nothing.
        assert_eq!(
            log.finalise_once(&main_digest, 1, 4_000),
            FinalisationOutcome::AlreadyFinalised(first)
        );

        // A complete shadow log holding a row the Main's log lacks disagrees.
        let mut other = ShadowLog::new("ride-1", true);
        other.record_event(&applied_event("e-1", SessionAction::EndRide, 2_000));
        other.record_metric("dev-a", "hr-1", "heart_rate", 1_500, 142);
        let outcome = other.finalise_once(&main_digest, 1, 3_000);
        let FinalisationOutcome::Conflict(recorded) = outcome else {
            panic!("the extra row disagrees: {outcome:?}");
        };
        assert!(!recorded.agreed);
        // Never merged: the finalisation carries the Main's digest and rows
        // and the shadow log keeps its own rows untouched.
        assert_eq!(recorded.digest, main_digest);
        assert_eq!(recorded.rows, 1);
        assert_eq!(other.len(), 2);
        assert_ne!(other.digest(), main_digest);
        assert_eq!(
            other.finalise_once(&main_digest, 1, 4_000),
            FinalisationOutcome::AlreadyFinalised(recorded)
        );
        assert_eq!(SHADOW_CONFLICT_NOTICE, "shadow_log_conflict");

        // A partial shadow log (joined mid-way) never records a conflict.
        let mut partial = ShadowLog::new("ride-1", false);
        assert!(!partial.is_complete());
        let outcome = partial.finalise_once(&main_digest, 1, 3_000);
        assert!(
            matches!(outcome, FinalisationOutcome::Agreed(_)),
            "{outcome:?}"
        );
        assert!(matches!(
            partial.finalise_once(&main_digest, 1, 4_000),
            FinalisationOutcome::AlreadyFinalised(_)
        ));
    }

    #[test]
    fn clu15_a_session_is_record_only_while_no_controllable_trainer_is_published() {
        // No trainer at all (only a strap and a power meter): record-only.
        assert!(record_only([]));
        assert!(record_only([("heart_rate", "read"), ("power", "read")]));
        // A read-only trainer (DEV-01: FTMS without Control Point) cannot be
        // written to either — the ride still records only.
        assert!(record_only([("trainer", CAPABILITY_READ)]));
        assert!(record_only([
            ("trainer", CAPABILITY_READ),
            ("heart_rate", CAPABILITY_READ)
        ]));
        // One controllable trainer makes the session writable — whatever else
        // is in the inventory.
        assert!(!record_only([(TRAINER_KIND, CAPABILITY_CONTROL)]));
        assert!(!record_only([
            ("heart_rate", "read"),
            (TRAINER_KIND, CAPABILITY_CONTROL),
            ("power", "read")
        ]));
        // The words are the contract words.
        assert_eq!(TRAINER_KIND, "trainer");
        assert_eq!(CAPABILITY_CONTROL, "control");
        assert_eq!(CAPABILITY_READ, "read");
    }

    /// Issue 738 (CLU-07): a grant refusal rounds trips its contract word; an
    /// unknown word is `None`, never a fallback.
    #[test]
    fn issue738_a_grant_refusal_round_trips_its_word() {
        assert_eq!(GrantRefusal::NoQuorum.word(), "no quorum");
        assert_eq!(GrantRefusal::NotPermitted.word(), "not permitted");
        assert_eq!(
            GrantRefusal::parse("no quorum"),
            Some(GrantRefusal::NoQuorum)
        );
        assert_eq!(
            GrantRefusal::parse("not permitted"),
            Some(GrantRefusal::NotPermitted)
        );
        assert_eq!(GrantRefusal::parse("unknown"), None);
    }

    #[test]
    fn cu08_a_ride_document_is_a_live_mirror_only_while_its_phase_is_running_or_paused() {
        // CLU-08 / CLU-10: running and paused are live; an ended ride is not.
        assert!(ride_phase_is_live(RIDE_PHASE_RUNNING));
        assert!(ride_phase_is_live(RIDE_PHASE_PAUSED));
        assert!(!ride_phase_is_live(RIDE_PHASE_FINISHED));
        assert!(!ride_phase_is_live(RIDE_PHASE_DISCARDED));
        assert!(!ride_phase_is_live(""));
        assert!(!ride_phase_is_live("unknown"));
        // The contract words themselves.
        assert_eq!(RIDE_PHASE_RUNNING, "running");
        assert_eq!(RIDE_PHASE_PAUSED, "paused");
        assert_eq!(RIDE_PHASE_FINISHED, "finished");
        assert_eq!(RIDE_PHASE_DISCARDED, "discarded");
    }
}
