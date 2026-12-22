//! Conflict resolution — keep local, keep remote metadata, detach (BE-66,
//! SYNC-05, SYNC-08).
//!
//! [`sync_conflict`] reads the stored conflict record for the conflict sheet,
//! and [`resolve`] closes an open conflict with the athlete's choice:
//!
//! - **`keepLocal`** — local stays authoritative: the conflict is closed, the
//!   ride returns to `synced` with its existing remote id and upload instant
//!   and **no request is made** (the remote copy is never overwritten). A
//!   `remoteMissing` conflict resolved this way keeps its remote-missing
//!   marker; only a manual repair re-uploads it and records a new remote id
//!   (BE-64).
//! - **`keepRemoteMetadata`** — the remote's differing metadata is adopted as
//!   recorded metadata beside the ride's sync state: the ride stays `synced`
//!   with its remote id, the conflict's insert-only field rows keep the remote
//!   values (`remoteMetadata`) and the resolution names the choice. The ride
//!   record itself is **never rewritten** (ADR-0004, DATA-11: the native
//!   record is canonical, FIT is derived).
//! - **`detach`** — the link to the remote copy is dropped: the remote id and
//!   upload instant are cleared with the per-ride state row, the ride reads
//!   `localOnly` and is no longer tracked as synced; the local record is
//!   untouched and only a manual repair queues it again.
//!
//! Every choice is one durable transaction over the port
//! ([`SyncQueuePort::apply_conflict_resolution`] closes the conflict and
//! settles the state) plus **one audit row** — category `rideUpload`, event
//! `resolve`, outcome the choice word, actor `manual`, no HTTP status and no
//! error text. A second resolve of a closed (or never recorded) conflict is
//! refused non-retryably and writes nothing, not even an audit row.
//!
//! No wall clock (every instant is passed in), no socket, no adapter type and
//! no credential: the queue port is the only I/O.

use sb_domain::{
    AUDIT_CATEGORY_RIDE_UPLOAD, AUDIT_EVENT_RESOLVE, ConflictResolution, RideId, SyncConflictField,
    SyncConflictReason,
};
use sb_ports::{PortError, SyncActor, SyncAuditEntry, SyncDestination, SyncQueuePort};

use crate::error::AppError;

/// The stored conflict of one ride as the conflict sheet reads it (BE-66,
/// RC-11 `SyncConflictDto`): the destination, the reason word, the differing
/// fields as recorded evidence and the detection instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictView {
    /// The conflicted ride.
    pub ride_id: String,
    /// The destination word: `intervals` (D-V4-2).
    pub destination: &'static str,
    /// Why the ride is in conflict: `remoteEdited` or `remoteMissing`.
    pub reason: SyncConflictReason,
    /// The differing fields in recorded order (`name`, `startTime`,
    /// `duration`); empty for `remoteMissing`.
    pub fields: Vec<SyncConflictField>,
    /// When the remote check detected the conflict, epoch milliseconds.
    pub detected_at_ms: i64,
}

/// What [`resolve`] recorded (BE-66, SYNC-05): the ride, the destination, the
/// choice and its instant — the facts of the audit row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedConflict {
    /// The ride whose conflict was closed.
    pub ride_id: String,
    /// The destination the conflict belonged to.
    pub destination: SyncDestination,
    /// The athlete's choice.
    pub choice: ConflictResolution,
    /// When the conflict was closed, epoch milliseconds.
    pub resolved_at_ms: i64,
}

/// Read the stored conflict record of one ride (BE-66, SYNC-05) for the
/// conflict sheet: the reason, the differing fields (insert-only evidence,
/// never an overwrite of the local record) and the detection instant. A ride
/// with no conflict record at all is a loud, permanent [`PortError::Store`].
pub fn sync_conflict(
    queue: &dyn SyncQueuePort,
    ride_id: &str,
    destination: SyncDestination,
) -> Result<ConflictView, AppError> {
    let ride = RideId::new(ride_id)?;
    let record = queue.conflict(&ride, destination)?.ok_or_else(|| {
        AppError::Port(PortError::Store(format!(
            "sync conflicts: ride {ride_id} has no conflict for {}",
            destination.word()
        )))
    })?;
    Ok(ConflictView {
        ride_id: record.ride_id.as_str().to_owned(),
        destination: destination.word(),
        reason: record.reason,
        fields: record.fields,
        detected_at_ms: record.detected_at_ms,
    })
}

/// Close the open conflict of one ride with the athlete's choice (BE-66,
/// SYNC-05).
///
/// `choice` is the contract word: `keepLocal`, `keepRemoteMetadata` or
/// `detach`; any other word is a loud, permanent [`PortError::Store`] and
/// writes nothing. The port's one transaction closes the conflict row and
/// settles the ride's state for the choice (see the module docs); it refuses a
/// missing or already resolved conflict non-retryably without writing
/// anything, so no audit row is appended twice. On success one audit row is
/// appended: category `rideUpload`, event `resolve`, outcome the choice word,
/// actor `manual`. No request is made to the destination by this use case.
pub fn resolve(
    queue: &mut dyn SyncQueuePort,
    ride_id: &str,
    destination: SyncDestination,
    choice: &str,
    now_ms: i64,
) -> Result<ResolvedConflict, AppError> {
    let ride = RideId::new(ride_id)?;
    let choice = ConflictResolution::parse(choice).ok_or_else(|| {
        AppError::Port(PortError::Store(format!(
            "unknown conflict choice {choice:?} (expected \"keepLocal\", \
             \"keepRemoteMetadata\" or \"detach\")"
        )))
    })?;

    queue.apply_conflict_resolution(&ride, destination, choice, now_ms)?;

    // One audit row: the actor and the choice, never a key and never an HTTP
    // status (no request was made).
    queue.audit_append(&SyncAuditEntry {
        ride_id: Some(ride.clone()),
        at_ms: now_ms,
        destination,
        category: AUDIT_CATEGORY_RIDE_UPLOAD.to_string(),
        event: AUDIT_EVENT_RESOLVE.to_string(),
        outcome: choice.word().to_string(),
        http_status: None,
        error_text: None,
        actor: SyncActor::Manual,
    })?;

    Ok(ResolvedConflict {
        ride_id: ride.as_str().to_owned(),
        destination,
        choice,
        resolved_at_ms: now_ms,
    })
}
