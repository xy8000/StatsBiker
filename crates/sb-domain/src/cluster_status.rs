//! The cluster status head: the replication word of a paired peer, the
//! CLU-23 sample words, the eight head words of the Cluster screen and the
//! settle latch that keeps the head from flickering (NFR-53 — design comment
//! §3.1 and §3.3 on issue 668).
//!
//! The Cluster screen prints **one** word big at the top, `clusterStatus`:
//! `no session`, `joining`, `reconnecting`, `no quorum`, `synced`, `syncing`,
//! `degraded` or `error` (never empty). [`cluster_status_head`] is the
//! precedence table of §3.1 (first match wins) over the session block and the
//! aggregate of the paired rows; [`aggregate_cluster_state`] and
//! [`peer_cluster_state`] are the CLU-23 aggregate the Diagnostics cluster log
//! keeps (`clusterState`, the worst of the rows).
//!
//! Everything here is pure: the service feeds samples and instants, the latch
//! keeps the settled word. Nothing in the UI debounces anything (ADR-0006).

/// The settle latch's recompute cadence (§3.3): the head is re-sampled on the
/// 2 s replication recompute, at the same place as the issue 633 debounces.
pub const STATUS_RECOMPUTE_MS: u64 = 2_000;

/// §3.3: a sample-derived word moves to a **worse** word only after two
/// consecutive recomputes (≥ 4 s) — the rule of the issue 633 down-step.
pub const STATUS_DOWN_RECOMPUTES: u32 = 2;

/// §3.3: a sample-derived word moves to a **better** word only after five
/// consecutive recomputes (≥ 10 s).
pub const STATUS_UP_RECOMPUTES: u32 = 5;

/// §3.3: … and at least 10 s since the current word was entered.
pub const STATUS_MIN_DWELL_MS: u64 = 10_000;

/// The state word of one paired peer's replication (plan §3 PLT-05, §4.6):
/// exactly the four words the DSN-10 REPLICATION table shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplicationState {
    /// Connected, nothing pending, the digests agree.
    Current,
    /// Connected with changes this peer has not confirmed yet, or a running
    /// exchange.
    Pending,
    /// Not connected.
    Stale,
    /// The last exchange ended in an error (the cursor keeps the state).
    Blocked,
}

impl ReplicationState {
    /// Every state, in the order of the DTO words.
    pub const ALL: [ReplicationState; 4] = [
        ReplicationState::Current,
        ReplicationState::Pending,
        ReplicationState::Stale,
        ReplicationState::Blocked,
    ];

    /// The contract word (`current` | `pending` | `stale` | `blocked`).
    pub fn word(self) -> &'static str {
        match self {
            ReplicationState::Current => "current",
            ReplicationState::Pending => "pending",
            ReplicationState::Stale => "stale",
            ReplicationState::Blocked => "blocked",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.word() == word)
    }
}

/// The cluster state words of CLU-23 (issue 635, design comment 2026-12-30):
/// `synced`, `syncing`, `degraded`, `error` — one per paired device row and
/// one aggregate cluster word. The replication engine's own `current` /
/// `pending` / `stale` / `blocked` words never reach the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClusterStateWord {
    Synced,
    Syncing,
    Degraded,
    Error,
}

impl ClusterStateWord {
    /// Every state, from best to worst (the aggregate takes the worst).
    pub const ALL: [ClusterStateWord; 4] = [
        ClusterStateWord::Synced,
        ClusterStateWord::Syncing,
        ClusterStateWord::Degraded,
        ClusterStateWord::Error,
    ];

    /// The contract word (`synced`, `syncing`, `degraded`, `error`).
    pub fn word(self) -> &'static str {
        match self {
            ClusterStateWord::Synced => "synced",
            ClusterStateWord::Syncing => "syncing",
            ClusterStateWord::Degraded => "degraded",
            ClusterStateWord::Error => "error",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.word() == word)
    }

    /// The severity rank of the aggregate: `error` > `degraded` > `syncing` >
    /// `synced`.
    pub fn severity(self) -> u8 {
        match self {
            ClusterStateWord::Synced => 0,
            ClusterStateWord::Syncing => 1,
            ClusterStateWord::Degraded => 2,
            ClusterStateWord::Error => 3,
        }
    }
}

/// CLU-23: the state word of one paired device — evaluated in the design
/// comment's order, first match wins:
///
/// 1. replication `blocked` → `error` (a share that cannot proceed is the
///    actionable fault even when the peer has also gone quiet);
/// 2. no link (`connected` false after the 5 s presence rule) → `degraded`;
/// 3. replication `stale` → `degraded`;
/// 4. replication `pending` or `pending_count > 0` → `syncing`;
/// 5. replication `current` with no pending change and a live link → `synced`.
pub fn peer_cluster_state(
    connected: bool,
    replication_state: ReplicationState,
    pending_count: u32,
) -> ClusterStateWord {
    if replication_state == ReplicationState::Blocked {
        return ClusterStateWord::Error;
    }
    if !connected || replication_state == ReplicationState::Stale {
        return ClusterStateWord::Degraded;
    }
    if replication_state == ReplicationState::Pending || pending_count > 0 {
        return ClusterStateWord::Syncing;
    }
    ClusterStateWord::Synced
}

/// CLU-23: the cluster word — the worst of the paired rows; `None` when no
/// device is paired (no cluster word on the screen). `clusterState` keeps this
/// word for the Diagnostics cluster log; the head reads
/// [`ClusterStatus::word`] of the settled [`ClusterStatusLatch`] only.
pub fn aggregate_cluster_state(
    states: impl IntoIterator<Item = ClusterStateWord>,
) -> Option<ClusterStateWord> {
    states.into_iter().max_by_key(|state| state.severity())
}

/// The eight words of the cluster status head (design comment §3.1, issue
/// 668): `no session`, `joining`, `reconnecting`, `no quorum`, `synced`,
/// `syncing`, `degraded`, `error`. The word is never empty and never `null`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClusterStatus {
    NoSession,
    Joining,
    Reconnecting,
    NoQuorum,
    Synced,
    Syncing,
    Degraded,
    Error,
}

impl ClusterStatus {
    /// Every head word, in the order of the precedence table (§3.1).
    pub const ALL: [ClusterStatus; 8] = [
        ClusterStatus::NoSession,
        ClusterStatus::Joining,
        ClusterStatus::Reconnecting,
        ClusterStatus::NoQuorum,
        ClusterStatus::Synced,
        ClusterStatus::Syncing,
        ClusterStatus::Degraded,
        ClusterStatus::Error,
    ];

    /// The contract word: `no session`, `joining`, `reconnecting`,
    /// `no quorum`, `synced`, `syncing`, `degraded`, `error`.
    pub fn word(self) -> &'static str {
        match self {
            ClusterStatus::NoSession => "no session",
            ClusterStatus::Joining => "joining",
            ClusterStatus::Reconnecting => "reconnecting",
            ClusterStatus::NoQuorum => "no quorum",
            ClusterStatus::Synced => "synced",
            ClusterStatus::Syncing => "syncing",
            ClusterStatus::Degraded => "degraded",
            ClusterStatus::Error => "error",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.word() == word)
    }

    /// §3.3: the sample-derived words and their rank, best first
    /// (`synced` < `syncing` < `degraded`); `None` for the discrete words,
    /// which are facts and apply at once.
    pub fn sample_rank(self) -> Option<u8> {
        match self {
            ClusterStatus::Synced => Some(0),
            ClusterStatus::Syncing => Some(1),
            ClusterStatus::Degraded => Some(2),
            ClusterStatus::NoSession
            | ClusterStatus::Joining
            | ClusterStatus::Reconnecting
            | ClusterStatus::NoQuorum
            | ClusterStatus::Error => None,
        }
    }

    /// §3.3: whether this word is derived from a sample and therefore settled
    /// by the latch. `error` (a blocked replication) is a state, not a sample.
    pub fn is_sample_derived(self) -> bool {
        self.sample_rank().is_some()
    }
}

/// The session-side facts of the precedence table (§3.1): the session exists,
/// `session.role === "joining"`, `session.reconnecting === true` and
/// `session.quorum.held`. A session with all three clear leaves the head to
/// the replication aggregate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionHead {
    pub joining: bool,
    pub reconnecting: bool,
    pub quorum_held: bool,
}

/// The precedence table of the design comment §3.1 (first match wins): the
/// session facts first, then the aggregate word of the paired rows, and
/// `synced` as the resting word of a formed session with nothing paired.
pub fn cluster_status_head(
    session: Option<SessionHead>,
    aggregate: Option<ClusterStateWord>,
) -> ClusterStatus {
    let Some(head) = session else {
        return ClusterStatus::NoSession;
    };
    if head.joining {
        return ClusterStatus::Joining;
    }
    if head.reconnecting {
        return ClusterStatus::Reconnecting;
    }
    if !head.quorum_held {
        return ClusterStatus::NoQuorum;
    }
    match aggregate {
        Some(ClusterStateWord::Error) => ClusterStatus::Error,
        Some(ClusterStateWord::Degraded) => ClusterStatus::Degraded,
        Some(ClusterStateWord::Syncing) => ClusterStatus::Syncing,
        Some(ClusterStateWord::Synced) | None => ClusterStatus::Synced,
    }
}

/// The settle latch of the head word (design comment §3.3, NFR-53): the head
/// never flickers on a single sample.
///
/// * The **discrete** words — `no session`, `joining`, `reconnecting`,
///   `no quorum`, `error` — are consensus and flag facts, not samples: they
///   apply at once on the next observation.
/// * The **sample-derived** words — `synced`, `syncing`, `degraded`, ordered
///   `synced < syncing < degraded` — are settled on the 2 s recompute
///   ([`STATUS_RECOMPUTE_MS`]; an observation inside the window is no
///   recompute): a worse word after [`STATUS_DOWN_RECOMPUTES`] consecutive
///   recomputes (≥ 4 s), a better word after [`STATUS_UP_RECOMPUTES`]
///   consecutive recomputes (≥ 10 s) and at least [`STATUS_MIN_DWELL_MS`]
///   since the current word was entered.
/// * A sample word observed while a discrete fact still holds is not reached
///   at all (the precedence table wins); once the fact clears the sample
///   regime starts at once — there is no sample word the head could flicker
///   from, so the first sample word renders and the settle runs from there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterStatusLatch {
    word: ClusterStatus,
    candidate: Option<ClusterStatus>,
    streak: u32,
    entered_ms: Option<u64>,
    sampled_ms: Option<u64>,
}

impl Default for ClusterStatusLatch {
    fn default() -> Self {
        Self::new()
    }
}

impl ClusterStatusLatch {
    /// The resting head before the first observation: `no session`.
    pub const fn new() -> Self {
        Self {
            word: ClusterStatus::NoSession,
            candidate: None,
            streak: 0,
            entered_ms: None,
            sampled_ms: None,
        }
    }

    /// The settled head word.
    pub const fn word(&self) -> ClusterStatus {
        self.word
    }

    /// One observation of the precedence word at `now_ms`; answers the settled
    /// head word. The service calls this on every snapshot — the latch itself
    /// keeps the 2 s recompute cadence, so a 1 Hz read never counts twice.
    pub fn observe(&mut self, now_ms: u64, candidate: ClusterStatus) -> ClusterStatus {
        // §3.3: the discrete words are facts, not samples — immediate.
        if !candidate.is_sample_derived() {
            self.sampled_ms = Some(now_ms);
            return self.enter(now_ms, candidate);
        }
        // §3.3: a sample word once the discrete fact cleared — the sample
        // regime starts at once (the head holds no sample word yet).
        if !self.word.is_sample_derived() {
            self.sampled_ms = Some(now_ms);
            return self.enter(now_ms, candidate);
        }
        // The 2 s recompute cadence: a read inside the window is no recompute.
        if self
            .sampled_ms
            .is_some_and(|at| now_ms < at + STATUS_RECOMPUTE_MS)
        {
            return self.word;
        }
        self.sampled_ms = Some(now_ms);
        if candidate == self.word {
            // The head still holds: the settle count starts from zero.
            self.candidate = None;
            self.streak = 0;
            return self.word;
        }
        if self.candidate == Some(candidate) {
            self.streak += 1;
        } else {
            self.candidate = Some(candidate);
            self.streak = 1;
        }
        let worse = candidate.sample_rank() > self.word.sample_rank();
        let settled = if worse {
            self.streak >= STATUS_DOWN_RECOMPUTES
        } else {
            self.streak >= STATUS_UP_RECOMPUTES
                && self
                    .entered_ms
                    .is_none_or(|at| now_ms.saturating_sub(at) >= STATUS_MIN_DWELL_MS)
        };
        if settled {
            self.enter(now_ms, candidate)
        } else {
            self.word
        }
    }

    /// Enter `word`, starting a fresh settle count; the entry instant of the
    /// dwell only moves when the word really changes.
    fn enter(&mut self, now_ms: u64, word: ClusterStatus) -> ClusterStatus {
        if self.word != word {
            self.word = word;
            self.entered_ms = Some(now_ms);
        }
        self.candidate = None;
        self.streak = 0;
        self.word
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr53_the_head_prints_exactly_the_eight_contract_words() {
        let words: Vec<&str> = ClusterStatus::ALL
            .iter()
            .map(|status| status.word())
            .collect();
        assert_eq!(
            words,
            vec![
                "no session",
                "joining",
                "reconnecting",
                "no quorum",
                "synced",
                "syncing",
                "degraded",
                "error"
            ]
        );
        for status in ClusterStatus::ALL {
            assert_eq!(ClusterStatus::parse(status.word()), Some(status));
        }
        assert_eq!(ClusterStatus::parse(""), None);
        assert_eq!(ClusterStatus::parse("connected"), None);
        // Only the three sample words are settled; `error` is a fact.
        let settled: Vec<&str> = ClusterStatus::ALL
            .iter()
            .filter(|status| status.is_sample_derived())
            .map(|status| status.word())
            .collect();
        assert_eq!(settled, vec!["synced", "syncing", "degraded"]);
        assert!(ClusterStatus::Synced.sample_rank() < ClusterStatus::Syncing.sample_rank());
        assert!(ClusterStatus::Syncing.sample_rank() < ClusterStatus::Degraded.sample_rank());
        assert_eq!(ClusterStatus::Error.sample_rank(), None);
    }

    #[test]
    fn clu23_the_replication_word_and_the_sample_words_round_trip() {
        for state in ReplicationState::ALL {
            assert_eq!(ReplicationState::parse(state.word()), Some(state));
        }
        assert_eq!(ReplicationState::parse("synced"), None);
        for word in ClusterStateWord::ALL {
            assert_eq!(ClusterStateWord::parse(word.word()), Some(word));
        }
        assert_eq!(ClusterStateWord::parse("current"), None);
        // Severity of the aggregate: error > degraded > syncing > synced.
        assert!(ClusterStateWord::Error.severity() > ClusterStateWord::Degraded.severity());
        assert!(ClusterStateWord::Degraded.severity() > ClusterStateWord::Syncing.severity());
        assert!(ClusterStateWord::Syncing.severity() > ClusterStateWord::Synced.severity());
    }

    #[test]
    fn clu23_the_peer_word_and_the_aggregate_are_the_worst_row() {
        use ReplicationState::{Blocked, Current, Pending, Stale};
        // 1. blocked → error, whatever the link says.
        assert_eq!(
            peer_cluster_state(true, Blocked, 0),
            ClusterStateWord::Error
        );
        assert_eq!(
            peer_cluster_state(false, Blocked, 5),
            ClusterStateWord::Error
        );
        // 2. no link → degraded (after the 5 s presence rule).
        assert_eq!(
            peer_cluster_state(false, Current, 0),
            ClusterStateWord::Degraded
        );
        // 3. stale → degraded.
        assert_eq!(
            peer_cluster_state(true, Stale, 0),
            ClusterStateWord::Degraded
        );
        // 4. pending, or a pending count, → syncing.
        assert_eq!(
            peer_cluster_state(true, Pending, 0),
            ClusterStateWord::Syncing
        );
        assert_eq!(
            peer_cluster_state(true, Current, 3),
            ClusterStateWord::Syncing
        );
        // 5. current with nothing pending → synced.
        assert_eq!(
            peer_cluster_state(true, Current, 0),
            ClusterStateWord::Synced
        );
        // The aggregate is the worst of the rows; nothing paired is `None`.
        assert_eq!(aggregate_cluster_state(Vec::new()), None);
        assert_eq!(
            aggregate_cluster_state([ClusterStateWord::Synced]),
            Some(ClusterStateWord::Synced)
        );
        assert_eq!(
            aggregate_cluster_state([ClusterStateWord::Synced, ClusterStateWord::Syncing]),
            Some(ClusterStateWord::Syncing)
        );
        assert_eq!(
            aggregate_cluster_state([
                ClusterStateWord::Synced,
                ClusterStateWord::Syncing,
                ClusterStateWord::Degraded,
            ]),
            Some(ClusterStateWord::Degraded)
        );
        assert_eq!(
            aggregate_cluster_state([
                ClusterStateWord::Degraded,
                ClusterStateWord::Error,
                ClusterStateWord::Syncing,
            ]),
            Some(ClusterStateWord::Error)
        );
    }

    #[test]
    fn nfr53_the_precedence_table_picks_the_first_matching_word() {
        let formed = SessionHead {
            joining: false,
            reconnecting: false,
            quorum_held: true,
        };
        // 1. no session wins over everything.
        assert_eq!(
            cluster_status_head(None, Some(ClusterStateWord::Error)),
            ClusterStatus::NoSession
        );
        // 2. joining beats reconnecting, no quorum and the aggregate.
        assert_eq!(
            cluster_status_head(
                Some(SessionHead {
                    joining: true,
                    reconnecting: true,
                    quorum_held: false,
                }),
                Some(ClusterStateWord::Degraded)
            ),
            ClusterStatus::Joining
        );
        // 3. reconnecting beats no quorum and the aggregate.
        assert_eq!(
            cluster_status_head(
                Some(SessionHead {
                    joining: false,
                    reconnecting: true,
                    quorum_held: false,
                }),
                Some(ClusterStateWord::Degraded)
            ),
            ClusterStatus::Reconnecting
        );
        // 4. no quorum beats the aggregate.
        assert_eq!(
            cluster_status_head(
                Some(SessionHead {
                    joining: false,
                    reconnecting: false,
                    quorum_held: false,
                }),
                Some(ClusterStateWord::Syncing)
            ),
            ClusterStatus::NoQuorum
        );
        // 5-8. a formed session reads the aggregate, `synced` at rest.
        assert_eq!(
            cluster_status_head(Some(formed), Some(ClusterStateWord::Error)),
            ClusterStatus::Error
        );
        assert_eq!(
            cluster_status_head(Some(formed), Some(ClusterStateWord::Degraded)),
            ClusterStatus::Degraded
        );
        assert_eq!(
            cluster_status_head(Some(formed), Some(ClusterStateWord::Syncing)),
            ClusterStatus::Syncing
        );
        assert_eq!(
            cluster_status_head(Some(formed), Some(ClusterStateWord::Synced)),
            ClusterStatus::Synced
        );
        assert_eq!(
            cluster_status_head(Some(formed), None),
            ClusterStatus::Synced
        );
    }

    #[test]
    fn nfr53_a_discrete_word_applies_at_once() {
        let mut latch = ClusterStatusLatch::new();
        assert_eq!(latch.word(), ClusterStatus::NoSession);
        // The resting head and repeated observations of it: no session.
        assert_eq!(
            latch.observe(0, ClusterStatus::NoSession),
            ClusterStatus::NoSession
        );
        // The session forms: the sample regime starts at once.
        assert_eq!(
            latch.observe(1_000, ClusterStatus::Synced),
            ClusterStatus::Synced
        );
        // Every discrete word applies on the very next read, inside the 2 s
        // cadence and without any count.
        for (at, word) in [
            (1_500, ClusterStatus::Joining),
            (1_600, ClusterStatus::Reconnecting),
            (1_700, ClusterStatus::NoQuorum),
            (1_800, ClusterStatus::Error),
            (1_900, ClusterStatus::NoSession),
        ] {
            assert_eq!(
                latch.observe(at, word),
                word,
                "the discrete word {} applies at {at} ms",
                word.word()
            );
            assert_eq!(latch.word(), word);
        }
    }

    #[test]
    fn nfr53_a_worse_sample_word_settles_after_two_recomputes() {
        let mut latch = ClusterStatusLatch::new();
        assert_eq!(
            latch.observe(0, ClusterStatus::Synced),
            ClusterStatus::Synced
        );
        // A read inside the 2 s cadence is no recompute: nothing is counted.
        assert_eq!(
            latch.observe(1_000, ClusterStatus::Degraded),
            ClusterStatus::Synced
        );
        // First recompute at the worse word: still synced.
        assert_eq!(
            latch.observe(2_000, ClusterStatus::Degraded),
            ClusterStatus::Synced
        );
        // A single sample back at the shown word clears the count.
        assert_eq!(
            latch.observe(4_000, ClusterStatus::Synced),
            ClusterStatus::Synced
        );
        // One sample at the worse word is not enough, however long it waits.
        assert_eq!(
            latch.observe(6_000, ClusterStatus::Degraded),
            ClusterStatus::Synced
        );
        assert_eq!(
            latch.observe(7_500, ClusterStatus::Degraded),
            ClusterStatus::Synced
        );
        // Two consecutive recomputes at the worse word (≥ 4 s after the
        // change) render it.
        assert_eq!(
            latch.observe(8_000, ClusterStatus::Degraded),
            ClusterStatus::Degraded
        );
        // One step worse (`degraded` → `error`) is discrete and immediate.
        assert_eq!(
            latch.observe(8_100, ClusterStatus::Error),
            ClusterStatus::Error
        );
    }

    #[test]
    fn nfr53_a_better_sample_word_settles_after_five_recomputes() {
        let mut latch = ClusterStatusLatch::new();
        assert_eq!(
            latch.observe(0, ClusterStatus::Degraded),
            ClusterStatus::Degraded
        );
        // Four consecutive recomputes at the better word: still degraded.
        for at in [2_000, 4_000, 6_000, 8_000] {
            assert_eq!(
                latch.observe(at, ClusterStatus::Synced),
                ClusterStatus::Degraded,
                "the better word at {at} ms waits"
            );
        }
        // The fifth consecutive recompute at 10 s renders it.
        assert_eq!(
            latch.observe(10_000, ClusterStatus::Synced),
            ClusterStatus::Synced
        );
        // `syncing` → `degraded` is a worse step again: two recomputes.
        assert_eq!(
            latch.observe(12_000, ClusterStatus::Degraded),
            ClusterStatus::Synced
        );
        assert_eq!(
            latch.observe(14_000, ClusterStatus::Degraded),
            ClusterStatus::Degraded
        );
        // `degraded` → `syncing` is one step better, same settle.
        for at in [16_000, 18_000, 20_000, 22_000] {
            assert_eq!(
                latch.observe(at, ClusterStatus::Syncing),
                ClusterStatus::Degraded
            );
        }
        assert_eq!(
            latch.observe(24_000, ClusterStatus::Syncing),
            ClusterStatus::Syncing
        );
    }

    #[test]
    fn nfr53_a_better_sample_word_waits_for_the_ten_second_dwell() {
        // The word is entered at t = 0; the better word is observed on every
        // 2 s recompute from the start.
        let mut latch = ClusterStatusLatch::new();
        assert_eq!(
            latch.observe(0, ClusterStatus::Degraded),
            ClusterStatus::Degraded
        );
        assert_eq!(
            latch.observe(2_000, ClusterStatus::Syncing),
            ClusterStatus::Degraded
        );
        assert_eq!(
            latch.observe(4_000, ClusterStatus::Syncing),
            ClusterStatus::Degraded
        );
        assert_eq!(
            latch.observe(6_000, ClusterStatus::Syncing),
            ClusterStatus::Degraded
        );
        assert_eq!(
            latch.observe(8_000, ClusterStatus::Syncing),
            ClusterStatus::Degraded
        );
        // Still degraded at 9 999 ms: the dwell has not elapsed.
        assert_eq!(
            latch.observe(9_999, ClusterStatus::Syncing),
            ClusterStatus::Degraded
        );
        // Ten seconds after the word was entered the better word renders.
        assert_eq!(
            latch.observe(10_000, ClusterStatus::Syncing),
            ClusterStatus::Syncing
        );
    }

    #[test]
    fn nfr53_a_single_sample_never_moves_the_head_and_the_head_starts_at_no_session() {
        let mut latch = ClusterStatusLatch::default();
        assert_eq!(latch.word(), ClusterStatus::NoSession);
        assert_eq!(
            latch.observe(0, ClusterStatus::Synced),
            ClusterStatus::Synced
        );
        // A single bad sample at the first recompute: nothing changes.
        assert_eq!(
            latch.observe(2_000, ClusterStatus::Degraded),
            ClusterStatus::Synced
        );
        // The next recompute is back at synced: the count never reached two.
        assert_eq!(
            latch.observe(4_000, ClusterStatus::Synced),
            ClusterStatus::Synced
        );
        assert_eq!(
            latch.observe(6_000, ClusterStatus::Degraded),
            ClusterStatus::Synced
        );
        assert_eq!(
            latch.observe(8_000, ClusterStatus::Synced),
            ClusterStatus::Synced
        );
        // A different candidate replaces the counted one, never adds to it.
        assert_eq!(
            latch.observe(10_000, ClusterStatus::Degraded),
            ClusterStatus::Synced
        );
        assert_eq!(
            latch.observe(12_000, ClusterStatus::Syncing),
            ClusterStatus::Synced
        );
        assert_eq!(
            latch.observe(14_000, ClusterStatus::Degraded),
            ClusterStatus::Synced,
            "the syncing count does not carry over into degraded"
        );
        assert_eq!(
            latch.observe(16_000, ClusterStatus::Degraded),
            ClusterStatus::Degraded
        );
    }
}
