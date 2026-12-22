//! The sync vocabulary and the pure sync transition rules the core owns
//! (SYNC-01, SYNC-02, SYNC-03, SYNC-06, SYNC-07, SYNC-09, BE-56, BE-58, BE-60,
//! D-V4-7, D-V4-9, D-V4-10).
//!
//! One rule lives here because two layers need the same answer and cannot be
//! allowed to disagree: the **stable `external_id`** a destination sees for a
//! ride, `statsbiker:<ride id>`. It is derived from the ride id alone, so a
//! retry, a restart and a second trigger all send the same id and the
//! destination answers "already synced" instead of creating a second activity
//! (SYNC-01, SYNC-03). The upload use case builds it from this function and
//! `sb-adapter-sync::external_id` re-exports it — one definition, no copy.
//!
//! The **retry ladder** (`RETRY_LADDER`, `retry_after`) lives here for the same
//! reason: the sync run (BE-60) has to ask for the next wait and may not name
//! an adapter, so `sb-adapter-sync` re-exports the one definition (D-V4-10).
//!
//! The **transition rules** are pure too: what a finished attempt means for the
//! destination state ([`state_for_outcome`]), whether it stops the destination's
//! queue ([`stops_queue`]), how long the next wait is ([`next_wait`]: the longer
//! of the ladder step and the destination's `Retry-After` hint) and the ride's
//! own five-word word for a destination state ([`ride_sync_word`]). No I/O, no
//! clock: the use case passes the instant in.
//!
//! The rules are pure: no I/O, no clock, no host name. Two clients uploading the
//! same stored ride name it the same way.

use std::time::Duration;

use crate::ride::RideId;

/// The namespace every uploaded ride's external id starts with. The colon is
/// part of the prefix: `statsbiker:<ride id>` never collides with another
/// client's plain ride ids.
pub const EXTERNAL_ID_PREFIX: &str = "statsbiker:";

/// The stored sync state word of one (ride, destination) (D-V4-9, BE-58,
/// SYNC-02, SYNC-07): `queued`, `uploading`, `synced`, `conflict` or
/// `failed`.
///
/// This is the one enum behind the queue row and the ride's per-destination
/// state row: the same five CHECK words of migration 0021. The
/// destination-level word `notConfigured` is the absence of a stored row, not
/// a stored value: a ride with no state row has never been queued. The
/// transition rules (BE-60) and the ride-level five-word history vocabulary
/// (PLT-05) build on this enum; neither is a second definition of the stored
/// words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncState {
    /// Waiting for its next attempt (or for the runner to pick it up).
    Queued,
    /// An upload attempt is in flight.
    Uploading,
    /// The destination holds the ride.
    Synced,
    /// The remote copy differs or is gone (BE-65).
    Conflict,
    /// The last attempt failed; `next_attempt_at_ms` says whether it retries.
    Failed,
}

impl SyncState {
    /// Every stored state word, in the order the contract lists them.
    pub const ALL: [SyncState; 5] = [
        SyncState::Queued,
        SyncState::Uploading,
        SyncState::Synced,
        SyncState::Conflict,
        SyncState::Failed,
    ];

    /// The stored/wire word: `queued`, `uploading`, `synced`, `conflict` or
    /// `failed`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncState::Queued => "queued",
            SyncState::Uploading => "uploading",
            SyncState::Synced => "synced",
            SyncState::Conflict => "conflict",
            SyncState::Failed => "failed",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "queued" => Some(SyncState::Queued),
            "uploading" => Some(SyncState::Uploading),
            "synced" => Some(SyncState::Synced),
            "conflict" => Some(SyncState::Conflict),
            "failed" => Some(SyncState::Failed),
            _ => None,
        }
    }
}

/// Why a ride is in conflict with its remote copy (D-V4-9, RC-11, BE-58): the
/// remote copy was edited (`remoteEdited`) or is gone (`remoteMissing`).
///
/// The stored words of the conflict record (BE-65, migration 0023). BE-58's
/// `record_conflict` stores the conflict state and, for `remoteMissing`, the
/// `remote_missing` flag on the per-ride state row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncConflictReason {
    /// The remote activity still exists and its metadata differs.
    RemoteEdited,
    /// The remote activity is gone (404).
    RemoteMissing,
}

impl SyncConflictReason {
    /// Every conflict reason word, in the order the contract lists them.
    pub const ALL: [SyncConflictReason; 2] = [
        SyncConflictReason::RemoteEdited,
        SyncConflictReason::RemoteMissing,
    ];

    /// The stored/wire word: `remoteEdited` or `remoteMissing`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncConflictReason::RemoteEdited => "remoteEdited",
            SyncConflictReason::RemoteMissing => "remoteMissing",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "remoteEdited" => Some(SyncConflictReason::RemoteEdited),
            "remoteMissing" => Some(SyncConflictReason::RemoteMissing),
            _ => None,
        }
    }
}

/// The stored credential state word of one destination (RC-11, SYNC-09,
/// D-V4-12): `none` (no credential saved), `saved` or `rejected` (the
/// destination refused the key on a 401/403 and its queue stops until the key
/// is replaced).
///
/// Stated here so the credential record (BE-61), the sync run (BE-60) and the
/// contract carry one vocabulary; a `rejected` credential is reported without
/// ever printing the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncCredentialState {
    /// No credential is saved for the destination.
    None,
    /// A key is saved and the destination accepts it as far as is known.
    Saved,
    /// The destination refused the saved key (401/403); the queue stops until
    /// the key is replaced (SYNC-09).
    Rejected,
}

impl SyncCredentialState {
    /// Every credential state word, in the order the contract lists them.
    pub const ALL: [SyncCredentialState; 3] = [
        SyncCredentialState::None,
        SyncCredentialState::Saved,
        SyncCredentialState::Rejected,
    ];

    /// The stored/wire word: `none`, `saved` or `rejected`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncCredentialState::None => "none",
            SyncCredentialState::Saved => "saved",
            SyncCredentialState::Rejected => "rejected",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "none" => Some(SyncCredentialState::None),
            "saved" => Some(SyncCredentialState::Saved),
            "rejected" => Some(SyncCredentialState::Rejected),
            _ => None,
        }
    }
}

/// The ride-level sync word the history row and the summary show (PLT-05,
/// D-V4-9): `localOnly`, `pending`, `synced`, `conflict` or `failed`.
///
/// This is the ride's own five-word vocabulary beside the destination's
/// [`SyncState`]; [`ride_sync_word`] is the one rule that turns a destination
/// state into the ride's word, and the summary's destination-level
/// `notConfigured` word is never one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RideSyncWord {
    /// No destination is configured, or nothing was ever queued for the ride.
    LocalOnly,
    /// The ride waits in the queue (`queued` or `uploading` at the destination).
    Pending,
    /// The destination holds the ride.
    Synced,
    /// The remote copy differs or is gone (BE-65).
    Conflict,
    /// The last attempt failed; the destination decides whether it retries.
    Failed,
}

impl RideSyncWord {
    /// Every ride word, in the order the contract lists them.
    pub const ALL: [RideSyncWord; 5] = [
        RideSyncWord::LocalOnly,
        RideSyncWord::Pending,
        RideSyncWord::Synced,
        RideSyncWord::Conflict,
        RideSyncWord::Failed,
    ];

    /// The contract's lower-case literal: `localOnly`, `pending`, `synced`,
    /// `conflict` or `failed`.
    pub const fn word(self) -> &'static str {
        match self {
            RideSyncWord::LocalOnly => "localOnly",
            RideSyncWord::Pending => "pending",
            RideSyncWord::Synced => "synced",
            RideSyncWord::Conflict => "conflict",
            RideSyncWord::Failed => "failed",
        }
    }

    /// Parse the wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "localOnly" => Some(RideSyncWord::LocalOnly),
            "pending" => Some(RideSyncWord::Pending),
            "synced" => Some(RideSyncWord::Synced),
            "conflict" => Some(RideSyncWord::Conflict),
            "failed" => Some(RideSyncWord::Failed),
            _ => None,
        }
    }
}

/// What one upload attempt answered (SYNC-01, SYNC-03, D-V4-6, D-V4-10; BE-55,
/// BE-60).
///
/// The words are the core's own vocabulary — no serde, no wire literal, no HTTP
/// type — so a use case maps an answer to a state without knowing the
/// destination's status codes:
///
/// - `Uploaded` — the destination created the activity (201); `remote_id` is
///   the activity's id;
/// - `AlreadySynced` — the destination already held the activity (200, all
///   duplicates); `remote_id` is the existing remote id when the answer names
///   it, so a retry after a timed-out-but-accepted upload records it (SYNC-03);
/// - `AuthRejected` — 401/403: the credential was refused; stop the queue and
///   report the credential without printing the key (SYNC-09, D-V4-10) — no
///   retry hint is carried;
/// - `RateLimited` — 429: honour `Retry-After` when the answer carried one;
/// - `Retryable` — 5xx: the destination failed transiently;
/// - `Permanent` — any other answer (other 4xx, an unexpected 2xx/3xx): this
///   ride stops retrying until the athlete repairs it by hand (D-V4-10);
/// - `Unreachable` — no HTTP answer at all: a timeout, a refused connection,
///   a DNS/TLS/transport failure. Retried like `Retryable`.
///
/// Stated here (one definition) and re-exported by `sb-ports` under the same
/// name: the transition rules below need the outcome vocabulary, and a use case
/// may not name an adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UploadOutcome {
    Uploaded,
    AlreadySynced,
    AuthRejected,
    RateLimited,
    Retryable,
    Permanent,
    Unreachable,
}

impl UploadOutcome {
    /// Every outcome, in the order the contract lists them.
    pub const ALL: [UploadOutcome; 7] = [
        UploadOutcome::Uploaded,
        UploadOutcome::AlreadySynced,
        UploadOutcome::AuthRejected,
        UploadOutcome::RateLimited,
        UploadOutcome::Retryable,
        UploadOutcome::Permanent,
        UploadOutcome::Unreachable,
    ];

    /// The audit-log outcome word of a finished attempt (RC-11, SYNC-07,
    /// BE-60): `uploaded`, `alreadySynced`, `authRejected`, `rateLimited` or
    /// `failed`.
    pub const fn audit_word(self) -> &'static str {
        match self {
            UploadOutcome::Uploaded => AUDIT_OUTCOME_UPLOADED,
            UploadOutcome::AlreadySynced => AUDIT_OUTCOME_ALREADY_SYNCED,
            UploadOutcome::AuthRejected => AUDIT_OUTCOME_AUTH_REJECTED,
            UploadOutcome::RateLimited => AUDIT_OUTCOME_RATE_LIMITED,
            UploadOutcome::Retryable | UploadOutcome::Permanent | UploadOutcome::Unreachable => {
                AUDIT_OUTCOME_FAILED
            }
        }
    }
}

/// The audit-log category word of a ride upload (RC-11, SYNC-07, BE-60).
pub const AUDIT_CATEGORY_RIDE_UPLOAD: &str = "rideUpload";
/// The audit-log event word of a ride being queued (BE-60).
pub const AUDIT_EVENT_QUEUE: &str = "queue";
/// The audit-log event word of an upload attempt (BE-60).
pub const AUDIT_EVENT_UPLOAD: &str = "upload";
/// The audit-log event word of an authentication refusal that stopped the queue
/// (BE-60, SYNC-09).
pub const AUDIT_EVENT_AUTH: &str = "auth";
/// The audit-log outcome word of a ride that was queued (BE-60).
pub const AUDIT_OUTCOME_QUEUED: &str = "queued";
/// The audit-log outcome word of a created activity (BE-60).
pub const AUDIT_OUTCOME_UPLOADED: &str = "uploaded";
/// The audit-log outcome word of an answer that reported the ride already held
/// (BE-60).
pub const AUDIT_OUTCOME_ALREADY_SYNCED: &str = "alreadySynced";
/// The audit-log outcome word of a refused credential (BE-60, SYNC-09).
pub const AUDIT_OUTCOME_AUTH_REJECTED: &str = "authRejected";
/// The audit-log outcome word of a rate-limited attempt (BE-60).
pub const AUDIT_OUTCOME_RATE_LIMITED: &str = "rateLimited";
/// The audit-log outcome word of any other failed attempt (BE-60).
pub const AUDIT_OUTCOME_FAILED: &str = "failed";
/// The audit-log event word of a duplicate suppressed before any request was
/// made because another ride of the destination is already `synced` with the
/// same content hash (BE-63, SYNC-04).
pub const AUDIT_EVENT_SAME_CONTENT_HASH: &str = "sameContentHash";
/// The audit-log event word of a manual re-sync and repair (BE-64, SYNC-08):
/// the athlete put the ride back into the queue by hand — the backoff reset
/// (`attempts = 0`, no wait) — before the re-upload attempt. The row's actor
/// is `manual`; the attempt itself then appends its own `upload` row.
pub const AUDIT_EVENT_REPAIR: &str = "repair";
/// The audit-log outcome word of a suppressed duplicate (BE-63, SYNC-04):
/// the card's `suppressed · sameContentHash` row — no request was made and the
/// destination gained no new activity.
pub const AUDIT_OUTCOME_SUPPRESSED: &str = "suppressed";

/// SYNC-06, D-V4-10: the sync retry ladder — 1 m, 5 m, 30 m, 2 h, 6 h, then
/// hold at 6 h. `attempt` is 1-based: attempt 1 waits 1 m.
///
/// One definition, like [`external_id`]: `sb-adapter-sync` re-exports it so the
/// sync run (BE-60) can ask for the next wait without naming an adapter.
pub const RETRY_LADDER: [Duration; 5] = [
    Duration::from_secs(60),
    Duration::from_secs(300),
    Duration::from_secs(1_800),
    Duration::from_secs(7_200),
    Duration::from_secs(21_600),
];

/// The ladder step of `attempt` (1-based): 1 m, 5 m, 30 m, 2 h, 6 h, holding at
/// 6 h for every later attempt (SYNC-06).
pub fn retry_after(attempt: u32) -> Duration {
    let last = RETRY_LADDER.len() - 1;
    let index = usize::try_from(attempt.saturating_sub(1))
        .unwrap_or(last)
        .min(last);
    RETRY_LADDER[index]
}

/// The destination state a finished attempt leaves the ride in (BE-60,
/// D-V4-10, SYNC-06): a successful answer (`Uploaded`, `AlreadySynced`) is
/// `synced`; every other answer is `failed` for this attempt —
/// `RateLimited`, `Retryable` and `Unreachable` schedule the next wait through
/// [`next_wait`], `Permanent` schedules none, and an auth rejection stops the
/// queue ([`stops_queue`]).
pub fn state_for_outcome(outcome: UploadOutcome) -> SyncState {
    match outcome {
        UploadOutcome::Uploaded | UploadOutcome::AlreadySynced => SyncState::Synced,
        UploadOutcome::AuthRejected
        | UploadOutcome::RateLimited
        | UploadOutcome::Retryable
        | UploadOutcome::Permanent
        | UploadOutcome::Unreachable => SyncState::Failed,
    }
}

/// Whether a finished attempt stops the destination's queue (SYNC-06,
/// D-V4-10): only an authentication refusal (401/403) does — the credential is
/// reported rejected and the destination makes no further request until the key
/// is replaced (SYNC-09). Every other outcome keeps the queue going.
pub fn stops_queue(outcome: UploadOutcome) -> bool {
    matches!(outcome, UploadOutcome::AuthRejected)
}

/// The wait before the next automatic attempt of a finished attempt (BE-60,
/// D-V4-10, SYNC-06): `None` when no automatic attempt is scheduled (a
/// successful upload — the ride leaves the queue —, a permanent failure or an
/// auth stop); otherwise the longer of the ladder step for `attempt` (1-based)
/// and the destination's `Retry-After` hint in seconds.
///
/// A `Retry-After` larger than the ladder step wins (a 429 with `Retry-After:
/// 7200` waits 2 h, not 1 min); a shorter one never shortens the ladder.
pub fn next_wait(
    attempt: u32,
    outcome: UploadOutcome,
    retry_after_s: Option<u32>,
) -> Option<Duration> {
    match outcome {
        UploadOutcome::RateLimited | UploadOutcome::Retryable | UploadOutcome::Unreachable => {
            let ladder = retry_after(attempt);
            let hint = retry_after_s.map(|seconds| Duration::from_secs(u64::from(seconds)));
            Some(match hint {
                Some(hint) if hint > ladder => hint,
                _ => ladder,
            })
        }
        UploadOutcome::Uploaded
        | UploadOutcome::AlreadySynced
        | UploadOutcome::AuthRejected
        | UploadOutcome::Permanent => None,
    }
}

/// The ride's own word for a destination state (D-V4-9, PLT-05, BE-60): a ride
/// with no stored state for the destination (`None`) has never been queued and
/// reads `localOnly`; `queued` and `uploading` are both `pending` on the ride;
/// `synced`, `conflict` and `failed` keep their word.
pub fn ride_sync_word(state: Option<SyncState>) -> RideSyncWord {
    match state {
        None => RideSyncWord::LocalOnly,
        Some(SyncState::Queued | SyncState::Uploading) => RideSyncWord::Pending,
        Some(SyncState::Synced) => RideSyncWord::Synced,
        Some(SyncState::Conflict) => RideSyncWord::Conflict,
        Some(SyncState::Failed) => RideSyncWord::Failed,
    }
}

/// The ride's own word as history and the ride detail render it (BE-62,
/// PLT-05, D-V4-9, Q51 = a): while `ride upload` is off the ride reads
/// `localOnly` even when its queue row is kept (Q51 = a: the rows are kept,
/// the attempts stop); with the switch on the stored destination state maps
/// through [`ride_sync_word`] (`None` → `localOnly`, `queued`/`uploading` →
/// `pending`, `synced`/`conflict`/`failed` keep their word).
pub fn projected_ride_sync_word(ride_upload_on: bool, state: Option<SyncState>) -> RideSyncWord {
    if !ride_upload_on {
        return RideSyncWord::LocalOnly;
    }
    ride_sync_word(state)
}

/// The stable external id a destination sees for `ride` (SYNC-01, SYNC-03,
/// D-V4-7): `statsbiker:<ride id>`.
///
/// Derived from the ride id alone — the same ride answers the same id across
/// retries, restarts and a second upload trigger, which is what makes an
/// upload idempotent at the destination.
pub fn external_id(ride: &RideId) -> String {
    format!("{EXTERNAL_ID_PREFIX}{}", ride.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_id_is_the_namespaced_ride_id_and_stable_across_calls() {
        let ride = RideId::new("ride-0001").unwrap();
        assert_eq!(external_id(&ride), "statsbiker:ride-0001");
        assert!(external_id(&ride).starts_with(EXTERNAL_ID_PREFIX));
        assert_eq!(external_id(&ride), external_id(&ride.clone()));
    }

    #[test]
    fn two_rides_never_share_an_external_id() {
        let a = RideId::new("ride-1797444000000").unwrap();
        let b = RideId::new("ride-1797444000001").unwrap();
        assert_eq!(external_id(&a), "statsbiker:ride-1797444000000");
        assert_eq!(external_id(&b), "statsbiker:ride-1797444000001");
        assert_ne!(external_id(&a), external_id(&b));
    }

    #[test]
    fn sync_states_round_trip_through_their_stored_words() {
        let words: Vec<&str> = SyncState::ALL.iter().map(|state| state.word()).collect();
        assert_eq!(
            words,
            ["queued", "uploading", "synced", "conflict", "failed"]
        );
        for state in SyncState::ALL {
            assert_eq!(SyncState::parse(state.word()), Some(state));
        }
        assert_eq!(SyncState::parse("notConfigured"), None);
        assert_eq!(
            SyncState::parse("localOnly"),
            None,
            "the ride word is not a stored state"
        );
        assert_eq!(
            SyncState::parse("Queued"),
            None,
            "the words are lower-case literals"
        );
    }

    #[test]
    fn conflict_reasons_round_trip_through_their_stored_words() {
        let words: Vec<&str> = SyncConflictReason::ALL
            .iter()
            .map(|reason| reason.word())
            .collect();
        assert_eq!(words, ["remoteEdited", "remoteMissing"]);
        for reason in SyncConflictReason::ALL {
            assert_eq!(SyncConflictReason::parse(reason.word()), Some(reason));
        }
        assert_eq!(SyncConflictReason::parse("remote_edited"), None);
        assert_eq!(SyncConflictReason::parse("edited"), None);
    }

    #[test]
    fn the_retry_ladder_is_one_minute_to_six_hours_and_holds_at_six_hours() {
        let steps: Vec<Duration> = (1..=5).map(retry_after).collect();
        assert_eq!(
            steps,
            [
                Duration::from_secs(60),
                Duration::from_secs(300),
                Duration::from_secs(1_800),
                Duration::from_secs(7_200),
                Duration::from_secs(21_600),
            ]
        );
        assert_eq!(RETRY_LADDER, steps.as_slice());
        for attempt in [6u32, 7, 50, 1_000, u32::MAX] {
            assert_eq!(
                retry_after(attempt),
                Duration::from_secs(21_600),
                "attempt {attempt} holds at 6 h"
            );
        }
        assert_eq!(
            retry_after(0),
            Duration::from_secs(60),
            "a zero attempt is read as the first step, never a panic"
        );
    }

    #[test]
    fn a_larger_retry_after_hint_wins_and_a_shorter_one_never_shortens_the_ladder() {
        // 429 with Retry-After: 7200 — 2 h, not the ladder's 1 min for attempt 1.
        assert_eq!(
            next_wait(1, UploadOutcome::RateLimited, Some(7_200)),
            Some(Duration::from_secs(7_200))
        );
        // A hint shorter than the ladder step does not shorten it.
        assert_eq!(
            next_wait(3, UploadOutcome::RateLimited, Some(30)),
            Some(Duration::from_secs(1_800)),
            "attempt 3 waits its 30 min ladder step"
        );
        // Without a hint the ladder decides, on attempt 5 and beyond.
        assert_eq!(
            next_wait(5, UploadOutcome::Retryable, None),
            Some(Duration::from_secs(21_600))
        );
        assert_eq!(
            next_wait(9, UploadOutcome::Unreachable, None),
            Some(Duration::from_secs(21_600))
        );
        // An equal hint is the same wait either way.
        assert_eq!(
            next_wait(2, UploadOutcome::Retryable, Some(300)),
            Some(Duration::from_secs(300))
        );
        // No automatic attempt for the three outcomes that do not retry.
        for outcome in [
            UploadOutcome::Uploaded,
            UploadOutcome::AlreadySynced,
            UploadOutcome::AuthRejected,
            UploadOutcome::Permanent,
        ] {
            assert_eq!(next_wait(1, outcome, None), None, "{outcome:?}");
            assert_eq!(
                next_wait(1, outcome, Some(7_200)),
                None,
                "a Retry-After hint never schedules a wait for {outcome:?}"
            );
        }
    }

    #[test]
    fn the_run_state_comes_from_the_outcome_and_only_an_auth_refusal_stops_the_queue() {
        for outcome in [UploadOutcome::Uploaded, UploadOutcome::AlreadySynced] {
            assert_eq!(state_for_outcome(outcome), SyncState::Synced, "{outcome:?}");
            assert!(!stops_queue(outcome), "{outcome:?}");
        }
        for outcome in [
            UploadOutcome::AuthRejected,
            UploadOutcome::RateLimited,
            UploadOutcome::Retryable,
            UploadOutcome::Permanent,
            UploadOutcome::Unreachable,
        ] {
            assert_eq!(state_for_outcome(outcome), SyncState::Failed, "{outcome:?}");
        }
        assert!(stops_queue(UploadOutcome::AuthRejected));
        for outcome in UploadOutcome::ALL {
            assert_eq!(
                stops_queue(outcome),
                outcome == UploadOutcome::AuthRejected,
                "only 401/403 stops the destination's queue: {outcome:?}"
            );
        }
    }

    #[test]
    fn every_outcome_carries_its_audit_outcome_word() {
        let words: Vec<&str> = UploadOutcome::ALL
            .iter()
            .map(|outcome| outcome.audit_word())
            .collect();
        assert_eq!(
            words,
            [
                "uploaded",
                "alreadySynced",
                "authRejected",
                "rateLimited",
                "failed",
                "failed",
                "failed",
            ]
        );
        assert_eq!(UploadOutcome::Retryable.audit_word(), AUDIT_OUTCOME_FAILED);
    }

    #[test]
    fn the_duplicate_suppression_audit_words_are_the_cards_literals() {
        // BE-63, SYNC-04: the suppression row reads `suppressed ·
        // sameContentHash` (category `rideUpload`).
        assert_eq!(AUDIT_CATEGORY_RIDE_UPLOAD, "rideUpload");
        assert_eq!(AUDIT_EVENT_SAME_CONTENT_HASH, "sameContentHash");
        assert_eq!(AUDIT_OUTCOME_SUPPRESSED, "suppressed");
        assert_ne!(AUDIT_OUTCOME_SUPPRESSED, AUDIT_OUTCOME_UPLOADED);
        assert_ne!(AUDIT_OUTCOME_SUPPRESSED, AUDIT_OUTCOME_ALREADY_SYNCED);
    }

    #[test]
    fn the_repair_audit_event_is_the_cards_literal() {
        // BE-64, SYNC-08: a manual repair appends `repair` (actor `manual`)
        // beside the attempt's own `upload` row.
        assert_eq!(AUDIT_CATEGORY_RIDE_UPLOAD, "rideUpload");
        assert_eq!(AUDIT_EVENT_REPAIR, "repair");
        assert_ne!(AUDIT_EVENT_REPAIR, AUDIT_EVENT_UPLOAD);
        assert_ne!(AUDIT_EVENT_REPAIR, AUDIT_EVENT_QUEUE);
        assert_ne!(AUDIT_EVENT_REPAIR, AUDIT_EVENT_AUTH);
    }

    #[test]
    fn credential_state_words_round_trip() {
        let words: Vec<&str> = SyncCredentialState::ALL
            .iter()
            .map(|state| state.word())
            .collect();
        assert_eq!(words, ["none", "saved", "rejected"]);
        for state in SyncCredentialState::ALL {
            assert_eq!(SyncCredentialState::parse(state.word()), Some(state));
        }
        assert_eq!(SyncCredentialState::parse("Rejected"), None);
        assert_eq!(SyncCredentialState::parse("paused"), None);
    }

    #[test]
    fn the_projection_reads_local_only_while_the_switch_is_off_and_the_stored_word_when_on() {
        for state in [
            None,
            Some(SyncState::Queued),
            Some(SyncState::Uploading),
            Some(SyncState::Synced),
            Some(SyncState::Conflict),
            Some(SyncState::Failed),
        ] {
            assert_eq!(
                projected_ride_sync_word(false, state),
                RideSyncWord::LocalOnly,
                "Q51 = a: switch off reads localOnly for {state:?}"
            );
            assert_eq!(
                projected_ride_sync_word(true, state),
                ride_sync_word(state),
                "with the switch on the stored word applies for {state:?}"
            );
        }
        assert_eq!(
            projected_ride_sync_word(true, Some(SyncState::Queued)),
            RideSyncWord::Pending
        );
        assert_eq!(
            projected_ride_sync_word(true, Some(SyncState::Synced)),
            RideSyncWord::Synced
        );
    }

    #[test]
    fn the_ride_word_is_local_only_without_a_state_and_pending_while_queued_or_uploading() {
        assert_eq!(ride_sync_word(None), RideSyncWord::LocalOnly);
        assert_eq!(
            ride_sync_word(Some(SyncState::Queued)),
            RideSyncWord::Pending
        );
        assert_eq!(
            ride_sync_word(Some(SyncState::Uploading)),
            RideSyncWord::Pending
        );
        assert_eq!(
            ride_sync_word(Some(SyncState::Synced)),
            RideSyncWord::Synced
        );
        assert_eq!(
            ride_sync_word(Some(SyncState::Conflict)),
            RideSyncWord::Conflict
        );
        assert_eq!(
            ride_sync_word(Some(SyncState::Failed)),
            RideSyncWord::Failed
        );

        let words: Vec<&str> = RideSyncWord::ALL.iter().map(|word| word.word()).collect();
        assert_eq!(
            words,
            ["localOnly", "pending", "synced", "conflict", "failed"]
        );
        for word in RideSyncWord::ALL {
            assert_eq!(RideSyncWord::parse(word.word()), Some(word));
        }
        assert_eq!(
            RideSyncWord::parse("notConfigured"),
            None,
            "the destination word is not a ride word"
        );
    }
}
