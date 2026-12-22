//! Duplicate suppression before upload (BE-63, SYNC-04, SYNC-03).
//!
//! The sync run asks this module about a due queue row **before** it marks the
//! row `uploading` or calls the upload port. Three cases cover SYNC-04, and
//! two of them are decided here without a single request:
//!
//! - **(a) already synced** — the ride's own per-destination state is already
//!   `synced`: no request is made, the state stays `synced` (with its remote
//!   id and upload instant, D-V4-7), and a queue row that survived beside it
//!   is dropped with [`SyncQueuePort::clear_queue_row`]. No audit row is
//!   written: the ride's upload is already in the log.
//! - **(b) same content hash** — another ride of the same destination is
//!   already `synced` with the same content hash (`content_hash`, BE-41;
//!   [`SyncQueuePort::synced_with_content_hash`]). The ride is suppressed:
//!   it is recorded `synced` naming that ride's remote id
//!   ([`SyncQueuePort::record_uploaded`] drops the queue row), and one audit
//!   row is appended — outcome `suppressed`, event `sameContentHash` — whose
//!   detail line names the ride whose copy is already at the destination
//!   (`same content hash as <ride id>`, the `(r-2418)` of the DSN-07 audit
//!   row). Nothing claims a new remote activity.
//! - **(c) the destination's all-dups answer** — `UploadOutcome::AlreadySynced`
//!   from the server's own file-hash/`external_id` de-duplication — is not a
//!   suppression here: the request was made and the run records it `synced`
//!   with the remote id of the answer and the audit outcome `alreadySynced`
//!   (BE-60; `state_for_outcome` / `UploadOutcome::audit_word`).
//!
//! No new table: the comparison reads `ride_sync_state.content_hash` of the
//! `synced` rows (indexed by `ride_sync_state_by_content_hash`, migration
//! 0021). No wall clock (every instant is passed in) and no network: the
//! ports are the only I/O and the upload port is never touched here.

use sb_domain::{
    AUDIT_CATEGORY_RIDE_UPLOAD, AUDIT_EVENT_SAME_CONTENT_HASH, AUDIT_OUTCOME_SUPPRESSED, RideId,
    SyncState,
};
use sb_ports::{SyncActor, SyncAuditEntry, SyncJob, SyncQueuePort};

use crate::error::AppError;

/// What a duplicate check found before an attempt (BE-63, SYNC-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Suppressed {
    /// (a) The ride itself is already `synced` at the destination: no request
    /// was made, the state stays `synced` and a stale queue row was cleared.
    AlreadySynced,
    /// (b) Another ride is already `synced` with the same content hash: this
    /// ride was recorded `synced` naming that ride's remote id, its queue row
    /// was dropped and one audit row (`sameContentHash` / `suppressed`) was
    /// appended.
    SameContentHash {
        /// The ride whose copy of the same content is already at the
        /// destination.
        primary: RideId,
        /// The remote activity id this ride now names (the primary's).
        remote_id: String,
    },
}

/// Check one due queue row for a duplicate and suppress it when it is one
/// (BE-63, SYNC-04).
///
/// Answers `Ok(None)` when the ride must be attempted — nothing was written
/// and the caller marks the row `uploading` and calls the upload port.
/// Otherwise the supersession is already recorded:
///
/// - the ride's own per-destination state is `synced`: the stale queue row is
///   cleared, the state row is untouched and no request is made (a);
/// - another ride of the destination is `synced` with the same content hash:
///   the ride is recorded `synced` with that ride's remote id at `now_ms`
///   (the instant the core recorded it, not an invented upload time) and one
///   audit row with `actor` is appended — outcome `suppressed`, event
///   `sameContentHash`, no HTTP status, and the primary ride's id as the
///   detail line (b).
///
/// `job.content_hash` is the BE-41 content hash the ride was enqueued with;
/// the comparison is against the same stored hash of the `synced` rows, so a
/// re-recorded duplicate (same recorded content, another ride id or start)
/// matches while a ride with different content never does.
pub fn suppress_duplicate(
    queue: &mut dyn SyncQueuePort,
    job: &SyncJob,
    now_ms: i64,
    actor: SyncActor,
) -> Result<Option<Suppressed>, AppError> {
    // (a) The ride's own state is already `synced`: never upload it twice.
    if let Some(state) = queue.ride_state(&job.ride_id, job.destination)?
        && state.state == SyncState::Synced
    {
        queue.clear_queue_row(&job.ride_id, job.destination)?;
        return Ok(Some(Suppressed::AlreadySynced));
    }

    // (b) Another ride of the same destination with the same content hash is
    // already synced: suppress this one and name its remote id.
    let Some(primary) =
        queue.synced_with_content_hash(job.destination, &job.content_hash, &job.ride_id)?
    else {
        return Ok(None);
    };
    // The port only answers a synced row that carries a remote id; a row
    // without one cannot be named and therefore never suppresses.
    let Some(remote_id) = primary.remote_id.clone() else {
        return Ok(None);
    };

    queue.record_uploaded(&job.ride_id, job.destination, &remote_id, now_ms)?;
    let detail = format!("same content hash as {}", primary.ride_id);
    queue.audit_append(&SyncAuditEntry {
        ride_id: Some(job.ride_id.clone()),
        at_ms: now_ms,
        destination: job.destination,
        category: AUDIT_CATEGORY_RIDE_UPLOAD.to_string(),
        event: AUDIT_EVENT_SAME_CONTENT_HASH.to_string(),
        outcome: AUDIT_OUTCOME_SUPPRESSED.to_string(),
        http_status: None,
        error_text: Some(detail),
        actor,
    })?;
    Ok(Some(Suppressed::SameContentHash {
        primary: primary.ride_id,
        remote_id,
    }))
}
