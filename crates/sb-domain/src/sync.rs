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
//! The **remote check** (BE-65, SYNC-05) is pure here as well: the fields the
//! app wrote to the destination ([`WrittenActivity`]) against the remote copy
//! the destination reports ([`RemoteActivity`]) yield
//! [`RemoteCheck::Unchanged`], [`RemoteCheck::Edited`] with the differing
//! fields `(field, local, remote)` or [`RemoteCheck::Missing`] when the remote
//! activity is gone — never an overwrite of the local record. The interval of
//! the check ([`REMOTE_CHECK_INTERVAL_MS`], [`remote_check_due`]) is the core's
//! too, and the values the sheet prints are formatted here
//! ([`format_utc_stamp`], [`format_duration_hms`]).
//!
//! The rules are pure: no I/O, no clock, no host name. Two clients uploading the
//! same stored ride name it the same way.

use std::time::Duration;

use crate::date::civil_from_days;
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
/// The audit-log event word of a conflict the remote check detected (BE-65,
/// SYNC-05): the ride's remote copy differs (`remoteEdited`) or is gone
/// (`remoteMissing`). The outcome word of the row is the conflict reason
/// ([`SyncConflictReason::word`]) and its actor is `automatic`.
pub const AUDIT_EVENT_CONFLICT: &str = "conflict";
/// The audit-log outcome word of a suppressed duplicate (BE-63, SYNC-04): the
/// card's `suppressed · sameContentHash` row — no request was made and the
/// destination gained no new activity.
pub const AUDIT_OUTCOME_SUPPRESSED: &str = "suppressed";
/// The audit-log event word of one remote delete the athlete asked for at
/// delete time (SYNC-13, Q48 = c, issue 417): one row per requested
/// destination, category `rideUpload`, actor `manual`, outcome
/// [`AUDIT_OUTCOME_REMOTE_DELETED`] or [`AUDIT_OUTCOME_REMOTE_DELETE_FAILED`].
pub const AUDIT_EVENT_DELETE: &str = "delete";
/// The audit-log outcome word of a remote delete the destination confirmed
/// (SYNC-13, Q48 = c, issue 417): a 2xx or the destination's own 404 ("already
/// gone" counts as gone).
pub const AUDIT_OUTCOME_REMOTE_DELETED: &str = "remoteDeleted";
/// The audit-log outcome word of a remote delete that failed (SYNC-13,
/// Q48 = c, issue 417): an auth refusal, a rate limit, a server/transport
/// failure — the ride stays local and `synced` with its remote id.
pub const AUDIT_OUTCOME_REMOTE_DELETE_FAILED: &str = "remoteDeleteFailed";

/// What one remote delete attempt answered (SYNC-13, Q48 = c, issue 417): the
/// port's outcome vocabulary for `DELETE` of one uploaded activity.
///
/// Only the destination that offers an activity delete endpoint answers it
/// (Intervals.icu, `DELETE /api/v1/activity/{id}`) — Strava has no delete
/// operation and never answers this enum. [`RemoteDeleteOutcome::succeeded`]
/// is the one rule the use case and the audit log share: a 2xx (`Deleted`) and
/// the destination's 404 (`AlreadyGone`) both mean the remote copy is gone;
/// every other outcome is a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RemoteDeleteOutcome {
    /// The destination deleted the activity (200/204).
    Deleted,
    /// The destination answered 404: the remote activity is already gone.
    AlreadyGone,
    /// 401/403: the destination refused the credential.
    AuthRejected,
    /// 429: the destination rate-limited the request.
    RateLimited,
    /// Any other status or no HTTP answer at all (server error, transport).
    Failed,
}

impl RemoteDeleteOutcome {
    /// Every outcome word, in the contract's order.
    pub const ALL: [RemoteDeleteOutcome; 5] = [
        RemoteDeleteOutcome::Deleted,
        RemoteDeleteOutcome::AlreadyGone,
        RemoteDeleteOutcome::AuthRejected,
        RemoteDeleteOutcome::RateLimited,
        RemoteDeleteOutcome::Failed,
    ];

    /// The port's lower-case word: `deleted`, `alreadyGone`, `authRejected`,
    /// `rateLimited` or `failed`.
    pub const fn word(self) -> &'static str {
        match self {
            RemoteDeleteOutcome::Deleted => "deleted",
            RemoteDeleteOutcome::AlreadyGone => "alreadyGone",
            RemoteDeleteOutcome::AuthRejected => "authRejected",
            RemoteDeleteOutcome::RateLimited => "rateLimited",
            RemoteDeleteOutcome::Failed => "failed",
        }
    }

    /// Parse the port word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "deleted" => Some(RemoteDeleteOutcome::Deleted),
            "alreadyGone" => Some(RemoteDeleteOutcome::AlreadyGone),
            "authRejected" => Some(RemoteDeleteOutcome::AuthRejected),
            "rateLimited" => Some(RemoteDeleteOutcome::RateLimited),
            "failed" => Some(RemoteDeleteOutcome::Failed),
            _ => None,
        }
    }

    /// Whether the remote activity is gone: a 2xx delete (`Deleted`) or the
    /// destination's 404 (`AlreadyGone`). Only a succeeded outcome lets the
    /// use case remove the local ride.
    pub const fn succeeded(self) -> bool {
        matches!(
            self,
            RemoteDeleteOutcome::Deleted | RemoteDeleteOutcome::AlreadyGone
        )
    }

    /// The audit-log outcome word (SYNC-07, Q48 = c): `remoteDeleted` for a
    /// succeeded delete, `remoteDeleteFailed` for every failure.
    pub const fn audit_word(self) -> &'static str {
        if self.succeeded() {
            AUDIT_OUTCOME_REMOTE_DELETED
        } else {
            AUDIT_OUTCOME_REMOTE_DELETE_FAILED
        }
    }
}

/// The audit-log event word of a conflict the athlete closed (BE-66, SYNC-05):
/// the outcome word of the row is the choice itself
/// ([`ConflictResolution::word`] — `keepLocal`, `keepRemoteMetadata` or
/// `detach`), the category is `rideUpload` and the actor is `manual`. One row
/// per resolved conflict; a refused second resolve writes nothing.
pub const AUDIT_EVENT_RESOLVE: &str = "resolve";

/// How the athlete closes a conflict (RC-11 `ResolveConflictDto.choice`,
/// SYNC-05, BE-66): `keepLocal` (the local copy stays authoritative, the ride
/// returns to `synced` with its remote id), `keepRemoteMetadata` (the remote
/// metadata is recorded on the sync state, the ride record is never rewritten)
/// or `detach` (the link to the remote copy is dropped).
///
/// The stored words of `ride_sync_conflicts.resolution` (migration 0023) and
/// the contract's lower-case literals; the vocabulary is stated here beside
/// the conflict reason (BE-65) so the store, the use case and the sheet carry
/// one definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConflictResolution {
    /// Local stays authoritative; the conflict is closed, the ride `synced`.
    KeepLocal,
    /// The remote's differing metadata is kept beside the state; the ride
    /// record is untouched (ADR-0004).
    KeepRemoteMetadata,
    /// The link to the remote copy is dropped.
    Detach,
}

impl ConflictResolution {
    /// Every choice of the sheet, in the order the contract lists them.
    pub const ALL: [ConflictResolution; 3] = [
        ConflictResolution::KeepLocal,
        ConflictResolution::KeepRemoteMetadata,
        ConflictResolution::Detach,
    ];

    /// The stored/wire word: `keepLocal`, `keepRemoteMetadata` or `detach`.
    pub const fn word(self) -> &'static str {
        match self {
            ConflictResolution::KeepLocal => "keepLocal",
            ConflictResolution::KeepRemoteMetadata => "keepRemoteMetadata",
            ConflictResolution::Detach => "detach",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "keepLocal" => Some(ConflictResolution::KeepLocal),
            "keepRemoteMetadata" => Some(ConflictResolution::KeepRemoteMetadata),
            "detach" => Some(ConflictResolution::Detach),
            _ => None,
        }
    }
}

/// The contract field word of the activity name in a conflict record (BE-65,
/// RC-11 `ConflictFieldDto.field`, e.g. `name`).
pub const CONFLICT_FIELD_NAME: &str = "name";
/// The contract field word of the ride's start instant (BE-65).
pub const CONFLICT_FIELD_START: &str = "startTime";
/// The contract field word of the ride's duration (BE-65).
pub const CONFLICT_FIELD_DURATION: &str = "duration";

/// One differing field of a conflict (BE-65, SYNC-05, RC-11
/// `ConflictFieldDto`): the field's contract word and the local and remote
/// values as the sheet prints them — the remote value is evidence, never an
/// overwrite of the local record (ADR-0004).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncConflictField {
    /// The field's contract word: `name`, `startTime` or `duration`.
    pub field: String,
    /// The local value as the sheet prints it.
    pub local_value: String,
    /// The remote value as the sheet prints it.
    pub remote_value: String,
}

/// The facts the app wrote to the destination for one ride (BE-65, SYNC-05,
/// D-V4-7): the activity name the upload sent, the ride's own start instant
/// and its duration as the summary reads them. Derived from the stored record
/// alone; the remote check compares the remote copy against exactly these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenActivity {
    /// The activity name the upload sent (the workout's name, `Free ride` or
    /// the ride id).
    pub name: String,
    /// The ride's own start instant, epoch milliseconds.
    pub start_epoch_ms: i64,
    /// The ride's duration, milliseconds (the export model's `duration_ms`).
    pub duration_ms: i64,
}

/// The remote copy of one synced activity as the destination reports it
/// (BE-65, SYNC-05, `RemoteActivityPort::fetch_activity`).
///
/// `exists: false` is the destination's 404 — the ride was deleted remotely —
/// and carries no fields. When the activity exists, every `Some` field is a
/// fact the destination reports; a `None` field was absent from the answer
/// and is never compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteActivity {
    /// Whether the remote activity still exists (`false` = 404).
    pub exists: bool,
    /// The remote activity's name.
    pub name: Option<String>,
    /// The remote activity's start instant, epoch milliseconds.
    pub start_epoch_ms: Option<i64>,
    /// The remote activity's duration, milliseconds.
    pub duration_ms: Option<i64>,
}

/// What comparing the local copy with the remote copy found (BE-65, SYNC-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteCheck {
    /// The remote copy matches what the app wrote: no conflict, nothing to
    /// record.
    Unchanged,
    /// The remote copy exists and differs: the differing fields, in the
    /// fixed order `name`, `startTime`, `duration`.
    Edited(Vec<SyncConflictField>),
    /// The remote activity is gone (404): `remoteMissing`.
    Missing,
}

/// Compare the facts the app wrote with the remote copy the destination
/// reports (BE-65, SYNC-05, D-V4-9): the pure rule behind the conflict record.
///
/// - `exists: false` → [`RemoteCheck::Missing`] (`remoteMissing`).
/// - `name`: a reported name that differs from what the app wrote is a field.
/// - `start`: compared at the whole second — the destination keeps second
///   resolution (the uploaded FIT timestamps and the API fields), so a
///   sub-second difference is not an edit.
/// - `duration`: compared at the whole second as well.
/// - A field the destination left out (`None`) is never compared, and an
///   identical copy is [`RemoteCheck::Unchanged`].
///
/// No write, no clock: the caller records the answer.
pub fn compare_remote_activity(written: &WrittenActivity, remote: &RemoteActivity) -> RemoteCheck {
    if !remote.exists {
        return RemoteCheck::Missing;
    }
    let mut fields = Vec::new();
    if let Some(name) = &remote.name
        && name != &written.name
    {
        fields.push(SyncConflictField {
            field: CONFLICT_FIELD_NAME.to_string(),
            local_value: written.name.clone(),
            remote_value: name.clone(),
        });
    }
    if let Some(start) = remote.start_epoch_ms {
        let local_s = written.start_epoch_ms.div_euclid(1_000);
        let remote_s = start.div_euclid(1_000);
        if local_s != remote_s {
            fields.push(SyncConflictField {
                field: CONFLICT_FIELD_START.to_string(),
                local_value: format_utc_stamp(local_s * 1_000),
                remote_value: format_utc_stamp(remote_s * 1_000),
            });
        }
    }
    if let Some(duration) = remote.duration_ms {
        let local_s = written.duration_ms.div_euclid(1_000).max(0);
        let remote_s = duration.div_euclid(1_000).max(0);
        if local_s != remote_s {
            fields.push(SyncConflictField {
                field: CONFLICT_FIELD_DURATION.to_string(),
                local_value: format_duration_hms(local_s * 1_000),
                remote_value: format_duration_hms(remote_s * 1_000),
            });
        }
    }
    if fields.is_empty() {
        RemoteCheck::Unchanged
    } else {
        RemoteCheck::Edited(fields)
    }
}

/// The core's remote-check cadence (BE-65, SYNC-05): a synced ride's remote
/// copy is checked at most once an hour — after a sync run when the interval
/// has passed, and on a manual `sync_now`. One definition, like the retry
/// ladder.
pub const REMOTE_CHECK_INTERVAL_MS: i64 = 3_600_000;

/// Whether a remote-check pass is due at `now_ms`, given the instant of the
/// last pass (`None` = no pass yet, so the first run checks). A clock that
/// moved backwards (the last pass lies in the future) answers `false` — a
/// pass never runs in a loop on a reset clock.
pub fn remote_check_due(last_checked_at_ms: Option<i64>, now_ms: i64) -> bool {
    match last_checked_at_ms {
        None => true,
        Some(last) => now_ms.saturating_sub(last) >= REMOTE_CHECK_INTERVAL_MS,
    }
}

/// An epoch-millisecond instant as the UTC stamp the conflict sheet prints:
/// `2026-12-22T15:30:05Z` (second resolution, the destination's). An instant
/// before the epoch saturates at `1970-01-01T00:00:00Z`.
pub fn format_utc_stamp(epoch_ms: i64) -> String {
    let ms = epoch_ms.max(0);
    let days = ms / 86_400_000;
    let of_day = ms % 86_400_000;
    let (year, month, day) = civil_from_days(days);
    let hour = of_day / 3_600_000;
    let minute = (of_day % 3_600_000) / 60_000;
    let second = (of_day % 60_000) / 1_000;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// A duration in milliseconds as the `HH:MM:SS` the conflict sheet prints
/// (second resolution; hours are not capped at 24, a negative value
/// saturates at `00:00:00`).
pub fn format_duration_hms(duration_ms: i64) -> String {
    let seconds = duration_ms.max(0) / 1_000;
    let hours = seconds / 3_600;
    let minutes = (seconds % 3_600) / 60;
    let secs = seconds % 60;
    format!("{hours:02}:{minutes:02}:{secs:02}")
}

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

/// Whether a destination holds a remote copy of the ride that a confirmed
/// delete may offer to remove with it (DATA-09, SYNC-13, issue 419): the
/// stored state is `synced` **and** the remote id is present and not blank.
///
/// Only a destination with the activity's id is a remote target of the batch
/// delete dialog: a `conflict` (the remote copy differs or is gone), a
/// `failed`, `queued` or `uploading` row, or a state with no id is not one,
/// and an id of only whitespace is no id at all.
pub fn holds_remote_copy(state: Option<SyncState>, remote_id: Option<&str>) -> bool {
    state == Some(SyncState::Synced) && remote_id.is_some_and(|id| !id.trim().is_empty())
}

/// The ride-level gate of the batch manual sync (`sync_rides`, SYNC-08 §6,
/// issue 419): a ride with no finalisation row — unknown, unfinished or
/// tombstoned, because the confirmed delete removes the row with the ride's
/// data — is [`SyncBatchSkip::NotFound`]; a duplicate merged into a primary is
/// [`SyncBatchSkip::Merged`]; every other finalised ride is evaluated per
/// destination with [`batch_sync_step`].
pub fn batch_sync_gate(finalised: bool, merged: bool) -> Option<SyncBatchSkip> {
    if !finalised {
        Some(SyncBatchSkip::NotFound)
    } else if merged {
        Some(SyncBatchSkip::Merged)
    } else {
        None
    }
}

/// Why the batch manual sync (`sync_rides`, SYNC-08 §6, issue 419) skipped one
/// ride of the selection: `alreadySynced`, `conflict`, `merged` or `notFound`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncBatchSkip {
    /// The destination already holds the ride (state `synced`).
    AlreadySynced,
    /// The remote copy differs or is gone (state `conflict`): a batch sync
    /// never resolves or overwrites a conflict — that is the conflict dialog's
    /// decision.
    Conflict,
    /// The ride is a duplicate merged into a primary; the primary uploads.
    Merged,
    /// No finalised ride with this id (unknown, unfinished or tombstoned): a
    /// tombstoned ride is never queued.
    NotFound,
}

impl SyncBatchSkip {
    /// Every skip word, in the order the contract lists them.
    pub const ALL: [SyncBatchSkip; 4] = [
        SyncBatchSkip::AlreadySynced,
        SyncBatchSkip::Conflict,
        SyncBatchSkip::Merged,
        SyncBatchSkip::NotFound,
    ];

    /// The contract's literal: `alreadySynced`, `conflict`, `merged` or
    /// `notFound`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncBatchSkip::AlreadySynced => "alreadySynced",
            SyncBatchSkip::Conflict => "conflict",
            SyncBatchSkip::Merged => "merged",
            SyncBatchSkip::NotFound => "notFound",
        }
    }

    /// Parse the wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "alreadySynced" => Some(SyncBatchSkip::AlreadySynced),
            "conflict" => Some(SyncBatchSkip::Conflict),
            "merged" => Some(SyncBatchSkip::Merged),
            "notFound" => Some(SyncBatchSkip::NotFound),
            _ => None,
        }
    }
}

/// What the batch manual sync (`sync_rides`, SYNC-08 §6, issue 419) does with
/// one requested ride at one outbound destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchSyncStep {
    /// Never queued or synced there yet (`localOnly`): queue it (audit
    /// `queue` / `queued`, actor `manual`).
    Queue,
    /// The last attempt failed: reset the backoff and queue it again (audit
    /// `repair` / `queued`, actor `manual`).
    Repair,
    /// Already waiting in the queue (`queued` or `uploading`): keep it as it
    /// is — no second queue row and no second audit row.
    Pending,
    /// Nothing to do at this destination; the ride is reported with this skip
    /// word when no destination queues it.
    Skip(SyncBatchSkip),
}

/// The per-destination step of the batch manual sync (`sync_rides`, SYNC-08
/// §6, issue 419): `localOnly` (no stored state) is queued; `failed` is reset
/// for repair and queued; `queued`/`uploading` stay pending; `synced` and
/// `conflict` are skipped (`alreadySynced` / `conflict`).
pub fn batch_sync_step(state: Option<SyncState>) -> BatchSyncStep {
    match state {
        None => BatchSyncStep::Queue,
        Some(SyncState::Queued | SyncState::Uploading) => BatchSyncStep::Pending,
        Some(SyncState::Synced) => BatchSyncStep::Skip(SyncBatchSkip::AlreadySynced),
        Some(SyncState::Conflict) => BatchSyncStep::Skip(SyncBatchSkip::Conflict),
        Some(SyncState::Failed) => BatchSyncStep::Repair,
    }
}

/// Why the batch manual sync stopped instead of queueing anything (`sync_rides`,
/// SYNC-08 §6, issue 419): `switchOff` or `authRejected`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncBatchStop {
    /// No outbound destination has `ride upload` on: nothing is queued and
    /// nothing is read per ride (SYNC-16).
    SwitchOff,
    /// An outbound destination with `ride upload` on has no usable credential
    /// (`none`, `rejected`, no key in the keystore): nothing is queued
    /// (SYNC-09).
    AuthRejected,
}

impl SyncBatchStop {
    /// The contract's literal: `switchOff` or `authRejected`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncBatchStop::SwitchOff => "switchOff",
            SyncBatchStop::AuthRejected => "authRejected",
        }
    }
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

    #[test]
    fn conflict_resolution_words_and_field_words_are_the_contract_literals() {
        let words: Vec<&str> = ConflictResolution::ALL
            .iter()
            .map(|choice| choice.word())
            .collect();
        assert_eq!(words, ["keepLocal", "keepRemoteMetadata", "detach"]);
        for choice in ConflictResolution::ALL {
            assert_eq!(ConflictResolution::parse(choice.word()), Some(choice));
        }
        assert_eq!(ConflictResolution::parse("KeepLocal"), None);
        assert_eq!(ConflictResolution::parse("keep"), None);
        assert_eq!(CONFLICT_FIELD_NAME, "name");
        assert_eq!(CONFLICT_FIELD_START, "startTime");
        assert_eq!(CONFLICT_FIELD_DURATION, "duration");
        assert_eq!(AUDIT_EVENT_CONFLICT, "conflict");
        assert_ne!(AUDIT_EVENT_CONFLICT, AUDIT_EVENT_UPLOAD);
        assert_eq!(AUDIT_EVENT_RESOLVE, "resolve");
        assert_ne!(AUDIT_EVENT_RESOLVE, AUDIT_EVENT_CONFLICT);
        assert_ne!(AUDIT_EVENT_RESOLVE, AUDIT_EVENT_REPAIR);
    }

    fn written() -> WrittenActivity {
        WrittenActivity {
            name: "Sweet Spot 60".to_string(),
            start_epoch_ms: 1_797_953_405_000,
            duration_ms: 2_530_000,
        }
    }

    #[test]
    fn an_identical_remote_copy_is_unchanged_at_second_resolution() {
        let same = RemoteActivity {
            exists: true,
            name: Some("Sweet Spot 60".to_string()),
            start_epoch_ms: Some(1_797_953_405_000),
            duration_ms: Some(2_530_000),
        };
        assert_eq!(
            compare_remote_activity(&written(), &same),
            RemoteCheck::Unchanged
        );
        // The destination keeps whole seconds: a sub-second difference is
        // not an edit, and a field the answer left out is never compared.
        let coarser = RemoteActivity {
            exists: true,
            name: None,
            start_epoch_ms: Some(1_797_953_405_900),
            duration_ms: Some(2_530_400),
        };
        assert_eq!(
            compare_remote_activity(&written(), &coarser),
            RemoteCheck::Unchanged
        );
        let all_absent = RemoteActivity {
            exists: true,
            name: None,
            start_epoch_ms: None,
            duration_ms: None,
        };
        assert_eq!(
            compare_remote_activity(&written(), &all_absent),
            RemoteCheck::Unchanged
        );
    }

    #[test]
    fn a_gone_remote_is_missing_and_never_edited() {
        let gone = RemoteActivity {
            exists: false,
            name: None,
            start_epoch_ms: None,
            duration_ms: None,
        };
        assert_eq!(
            compare_remote_activity(&written(), &gone),
            RemoteCheck::Missing
        );
    }

    #[test]
    fn every_differing_field_is_listed_as_name_start_and_duration_in_order() {
        let edited = RemoteActivity {
            exists: true,
            name: Some("Sweet Spot".to_string()),
            start_epoch_ms: Some(1_797_953_405_000 + 90_000),
            duration_ms: Some(2_700_000),
        };
        assert_eq!(
            compare_remote_activity(&written(), &edited),
            RemoteCheck::Edited(vec![
                SyncConflictField {
                    field: "name".to_string(),
                    local_value: "Sweet Spot 60".to_string(),
                    remote_value: "Sweet Spot".to_string(),
                },
                SyncConflictField {
                    field: "startTime".to_string(),
                    local_value: "2026-12-22T15:30:05Z".to_string(),
                    remote_value: "2026-12-22T15:31:35Z".to_string(),
                },
                SyncConflictField {
                    field: "duration".to_string(),
                    local_value: "00:42:10".to_string(),
                    remote_value: "00:45:00".to_string(),
                },
            ])
        );

        // Only the duration differs: one field, the other two identical.
        let shorter = RemoteActivity {
            exists: true,
            name: Some("Sweet Spot 60".to_string()),
            start_epoch_ms: Some(1_797_953_405_000),
            duration_ms: Some(2_520_000),
        };
        assert_eq!(
            compare_remote_activity(&written(), &shorter),
            RemoteCheck::Edited(vec![SyncConflictField {
                field: "duration".to_string(),
                local_value: "00:42:10".to_string(),
                remote_value: "00:42:00".to_string(),
            }])
        );
    }

    #[test]
    fn the_stamp_and_duration_formatters_are_core_arithmetic() {
        assert_eq!(format_utc_stamp(1_797_953_405_000), "2026-12-22T15:30:05Z");
        assert_eq!(format_utc_stamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(
            format_utc_stamp(-5_000),
            "1970-01-01T00:00:00Z",
            "an instant before the epoch saturates"
        );
        assert_eq!(format_utc_stamp(1_797_953_405_999), "2026-12-22T15:30:05Z");
        assert_eq!(format_duration_hms(2_530_000), "00:42:10");
        assert_eq!(format_duration_hms(0), "00:00:00");
        assert_eq!(format_duration_hms(-1), "00:00:00");
        assert_eq!(format_duration_hms(3_665_000), "01:01:05");
        assert_eq!(format_duration_hms(90_000_000), "25:00:00");
    }

    #[test]
    fn the_remote_check_cadence_is_one_hour_and_a_first_pass_is_due() {
        assert_eq!(REMOTE_CHECK_INTERVAL_MS, 3_600_000);
        assert!(remote_check_due(None, 5_000));
        assert!(!remote_check_due(Some(5_000), 5_000));
        assert!(!remote_check_due(
            Some(5_000),
            5_000 + REMOTE_CHECK_INTERVAL_MS - 1
        ));
        assert!(remote_check_due(
            Some(5_000),
            5_000 + REMOTE_CHECK_INTERVAL_MS
        ));
        assert!(
            !remote_check_due(Some(9_000), 5_000),
            "a clock moved backwards"
        );
    }

    /// SYNC-13, Q48 = c (issue 417): a remote delete answers one of five port
    /// words, succeeds only when the activity is gone (200/204 `deleted` or the
    /// destination's 404 `alreadyGone`), and the audit log records exactly
    /// `remoteDeleted` on success and `remoteDeleteFailed` on every failure.
    #[test]
    fn sync13_the_remote_delete_outcome_maps_to_the_audit_words() {
        assert_eq!(
            RemoteDeleteOutcome::ALL.map(RemoteDeleteOutcome::word),
            [
                "deleted",
                "alreadyGone",
                "authRejected",
                "rateLimited",
                "failed",
            ]
        );
        for outcome in RemoteDeleteOutcome::ALL {
            assert_eq!(RemoteDeleteOutcome::parse(outcome.word()), Some(outcome));
            assert_eq!(
                outcome.succeeded(),
                matches!(
                    outcome,
                    RemoteDeleteOutcome::Deleted | RemoteDeleteOutcome::AlreadyGone
                ),
                "{outcome:?}: only a gone activity is a success"
            );
        }
        assert!(RemoteDeleteOutcome::Deleted.succeeded());
        assert!(RemoteDeleteOutcome::AlreadyGone.succeeded());
        for outcome in [
            RemoteDeleteOutcome::AuthRejected,
            RemoteDeleteOutcome::RateLimited,
            RemoteDeleteOutcome::Failed,
        ] {
            assert!(!outcome.succeeded(), "{outcome:?} is not a success");
        }
        assert_eq!(
            RemoteDeleteOutcome::Deleted.audit_word(),
            AUDIT_OUTCOME_REMOTE_DELETED
        );
        assert_eq!(
            RemoteDeleteOutcome::AlreadyGone.audit_word(),
            AUDIT_OUTCOME_REMOTE_DELETED
        );
        assert_eq!(
            RemoteDeleteOutcome::AuthRejected.audit_word(),
            AUDIT_OUTCOME_REMOTE_DELETE_FAILED
        );
        assert_eq!(
            RemoteDeleteOutcome::RateLimited.audit_word(),
            AUDIT_OUTCOME_REMOTE_DELETE_FAILED
        );
        assert_eq!(
            RemoteDeleteOutcome::Failed.audit_word(),
            AUDIT_OUTCOME_REMOTE_DELETE_FAILED
        );
        assert_eq!(AUDIT_EVENT_DELETE, "delete");
        assert_ne!(AUDIT_EVENT_DELETE, AUDIT_EVENT_UPLOAD);
        assert_eq!(AUDIT_OUTCOME_REMOTE_DELETED, "remoteDeleted");
        assert_eq!(AUDIT_OUTCOME_REMOTE_DELETE_FAILED, "remoteDeleteFailed");
        assert_ne!(
            AUDIT_OUTCOME_REMOTE_DELETED,
            AUDIT_OUTCOME_REMOTE_DELETE_FAILED
        );
        assert_eq!(RemoteDeleteOutcome::parse("somethingElse"), None);
    }

    /// DATA-09, SYNC-13 (issue 419): a destination is a remote target of a
    /// delete only while its stored state is `synced` and it carries a
    /// non-blank remote id — the batch delete dialog offers `Also delete in
    /// Intervals.icu` only for such a destination.
    #[test]
    fn data09_only_a_synced_destination_with_a_remote_id_is_a_remote_target() {
        assert!(holds_remote_copy(
            Some(SyncState::Synced),
            Some("i55751783")
        ));
        assert!(
            !holds_remote_copy(Some(SyncState::Synced), None),
            "synced without a remote id"
        );
        assert!(
            !holds_remote_copy(Some(SyncState::Synced), Some("   ")),
            "a blank remote id is no id"
        );
        assert!(!holds_remote_copy(None, Some("i55751783")));
        for state in [
            SyncState::Queued,
            SyncState::Uploading,
            SyncState::Conflict,
            SyncState::Failed,
        ] {
            assert!(
                !holds_remote_copy(Some(state), Some("i55751783")),
                "{state:?} holds no remote copy the delete may offer"
            );
        }
    }

    /// SYNC-08 §6 (issue 419): `sync_rides` queues a never-synced ride,
    /// resets a failed one for repair and queues it again, leaves a pending
    /// one alone, and skips `synced`/`conflict` with their named word.
    #[test]
    fn sync08_the_batch_sync_step_maps_every_destination_state() {
        assert_eq!(batch_sync_step(None), BatchSyncStep::Queue);
        assert_eq!(
            batch_sync_step(Some(SyncState::Failed)),
            BatchSyncStep::Repair
        );
        assert_eq!(
            batch_sync_step(Some(SyncState::Queued)),
            BatchSyncStep::Pending
        );
        assert_eq!(
            batch_sync_step(Some(SyncState::Uploading)),
            BatchSyncStep::Pending
        );
        assert_eq!(
            batch_sync_step(Some(SyncState::Synced)),
            BatchSyncStep::Skip(SyncBatchSkip::AlreadySynced)
        );
        assert_eq!(
            batch_sync_step(Some(SyncState::Conflict)),
            BatchSyncStep::Skip(SyncBatchSkip::Conflict)
        );
        assert_eq!(
            SyncBatchSkip::ALL.map(SyncBatchSkip::word),
            ["alreadySynced", "conflict", "merged", "notFound"]
        );
        for skip in SyncBatchSkip::ALL {
            assert_eq!(SyncBatchSkip::parse(skip.word()), Some(skip));
        }
        assert_eq!(SyncBatchSkip::parse("pending"), None);
    }

    /// SYNC-08 §6 (issue 419): the ride gate skips an unknown or tombstoned
    /// ride as `notFound` and a merged duplicate as `merged`; the missing ride
    /// wins when both apply (a merged ride that is gone is not found).
    #[test]
    fn sync08_the_batch_sync_gate_skips_unknown_and_merged_rides() {
        assert_eq!(batch_sync_gate(true, false), None);
        assert_eq!(batch_sync_gate(false, false), Some(SyncBatchSkip::NotFound));
        assert_eq!(batch_sync_gate(false, true), Some(SyncBatchSkip::NotFound));
        assert_eq!(batch_sync_gate(true, true), Some(SyncBatchSkip::Merged));
        assert_eq!(SyncBatchStop::SwitchOff.word(), "switchOff");
        assert_eq!(SyncBatchStop::AuthRejected.word(), "authRejected");
    }
}
