//! Manual re-sync and repair of one ride at one destination (BE-64, SYNC-08,
//! SYNC-05, D-V4-7, D-V4-10).
//!
//! [`repair`] is the athlete's per-ride, per-destination action that is safe
//! to run repeatedly:
//!
//! 1. **The ride gate** — an unknown, unfinished or tombstoned ride (every
//!    ride without a finalisation index row, because the confirmed delete
//!    removes the ride's rows in the tombstone's transaction) is the
//!    non-retryable [`AppError::RideNotFound`]; a ride merged into a primary
//!    is [`AppError::RideMerged`] (the primary is the ride that uploads).
//!    Nothing is queued or sent for a refused ride.
//! 2. **The switch and credential prelude** — the one rule of SYNC-16 and
//!    SYNC-09 (Q51 = a): with `ride upload` off nothing is queued and nothing
//!    is attempted; without a usable credential (none, rejected, no key, no
//!    keystore) nothing is attempted. The report answers why it stopped.
//! 3. **The backoff reset** — [`SyncQueuePort::reset_for_repair`] puts the
//!    ride back into the queue with `attempts = 0`, `next_attempt_at_ms =
//!    NULL` and state `queued`, keeping the ride's original `queued_at_ms`
//!    (its own start time). A finalised ride that was never uploaded is
//!    queued here too (D-V4-10: a permanent failure is retried only by hand or
//!    by repair), as is an already `synced` ride whose manual re-sync was
//!    asked for.
//! 4. **One audit row with actor `manual`** — event `repair`, outcome
//!    `queued` (SYNC-07: the manual repair is a distinct actor). The attempt
//!    below appends its own `upload` row with the same actor; neither can
//!    hold a key.
//! 5. **The attempt** — the very [`crate::sync_run::attempt_job`] path of the
//!    run: the FIT bytes are derived from the stored record (never a cached
//!    file, D-V4-7) and the request carries the stable `external_id =
//!    statsbiker:<ride id>`. Duplicate suppression is deliberately not
//!    applied: a manual re-sync is allowed to send the same ride again, and
//!    the destination's own de-duplication answers all-dups with the existing
//!    remote id (SYNC-08's "safe to run repeatedly" — still one remote
//!    activity). A repaired ride after a `remoteMissing` conflict is this one
//!    path that re-uploads it and records the **new** remote id (SYNC-05:
//!    [`SyncQueuePort::record_uploaded`] replaces the conflict state and the
//!    old remote id with the new one; an all-dups answer naming the same
//!    remote id keeps the first upload instant).
//!
//! No wall clock (every instant is passed in), no socket and no adapter type:
//! the ports are the only I/O and the key crosses only as a [`Secret`]
//! (D-V4-12).

use sb_domain::{AUDIT_CATEGORY_RIDE_UPLOAD, AUDIT_EVENT_REPAIR, AUDIT_OUTCOME_QUEUED, RideId};
use sb_ports::{PortError, SyncActor, SyncAuditEntry, SyncDestination, SyncQueuePort};

use crate::error::AppError;
use crate::sync_run::{
    Attempted, Prelude, RunCredential, RunStop, SyncRunPorts, SyncRunReport, attempt_job,
    attempt_prelude,
};

/// Manually re-sync and repair one ride at one destination (BE-64, SYNC-08).
///
/// Refuses an unknown, unfinished or tombstoned ride ([`AppError::RideNotFound`])
/// and a merged duplicate ([`AppError::RideMerged`]) before touching any
/// queue row. Otherwise it resets the backoff (`attempts = 0`,
/// `next_attempt_at_ms = NULL`), queues a ride that was never uploaded, writes
/// one audit row with actor `manual` and attempts the upload immediately from
/// the stored record through the shared run path — the same `external_id` on
/// every repair, so a repeat leaves one remote activity and answers `synced`.
///
/// The switch and credential rules of the run still hold: with `ride upload`
/// off or without a usable credential the report answers the stop reason, no
/// queue row is written and no request is made.
///
/// The destination is `ports.destination` and `ports.upload` that
/// destination's adapter (BE-80, SYNC-11: one `UploadPort` per destination,
/// wired in the shell); the queue rows, the audit row and the keystore
/// reference are the destination's own.
pub fn repair(
    ports: SyncRunPorts<'_>,
    credential: &mut RunCredential,
    ride_id: &str,
    now_ms: i64,
) -> Result<SyncRunReport, AppError> {
    let SyncRunPorts {
        destination,
        switches,
        field_mapping,
        queue,
        secrets,
        log,
        history,
        file,
        upload,
    } = ports;
    let mut report = SyncRunReport::default();

    let ride = RideId::new(ride_id)?;

    // 1. The ride gate: an unknown, unfinished or tombstoned ride has no
    //    finalisation row; a merged duplicate is not uploaded on its own.
    let not_found = || AppError::RideNotFound(ride.as_str().to_owned());
    let Some(finalised) = log.finalisation(&ride)? else {
        return Err(not_found());
    };
    let Some(record) = log.read_record(&ride)? else {
        return Err(not_found());
    };
    if let Some(primary) = history.merged_sources(&ride)?.merged_into {
        return Err(AppError::RideMerged {
            ride: ride.as_str().to_owned(),
            into: primary.as_str().to_owned(),
        });
    }

    // 2. The switch and credential prelude: nothing is queued and no request
    //    is made while `ride upload` is off or the credential is not usable.
    let key = match attempt_prelude(destination, switches, secrets, credential)? {
        Prelude::Ready(key) => key,
        Prelude::Stopped(stop) => {
            report.stop = Some(stop);
            return Ok(report);
        }
    };

    // 3. The backoff reset: the ride goes back into the queue with zero
    //    attempts and no wait, at its own start time (SYNC-02) and with the
    //    stored content hash.
    let started_at_ms = i64::try_from(record.header.started_at_epoch_ms).map_err(|_| {
        AppError::Port(PortError::Store(
            "the ride start time is outside the supported epoch-millisecond range".to_string(),
        ))
    })?;
    queue.reset_for_repair(
        &ride,
        destination,
        started_at_ms,
        &finalised.content_hash,
        now_ms,
    )?;

    // 4. One audit row with actor `manual`: the repair itself (SYNC-07,
    //    SYNC-08). Never a key, never an HTTP status.
    append_repair_audit(queue, &ride, destination, now_ms)?;

    // 5. The immediate attempt from the local copy, through the shared run
    //    path; the answer appends its own `upload` row with actor `manual`.
    let Some(job) = queue.queue_row(&ride, destination)? else {
        return Err(AppError::Port(PortError::Store(format!(
            "sync repair: the queue row of ride {ride} is missing after the reset"
        ))));
    };
    report.attempted = 1;
    match attempt_job(
        destination,
        queue,
        log,
        history,
        switches,
        field_mapping,
        file,
        upload,
        credential,
        &key,
        &job,
        now_ms,
        SyncActor::Manual,
    )? {
        Attempted::Synced => report.synced = 1,
        Attempted::Failed => report.failed = 1,
        Attempted::AuthRejected => {
            report.failed = 1;
            report.stop = Some(RunStop::AuthRejected);
        }
    }
    Ok(report)
}

/// Append the repair's own audit row: category `rideUpload`, event `repair`,
/// outcome `queued`, actor `manual`, no HTTP status and no error text.
pub(crate) fn append_repair_audit(
    queue: &mut dyn SyncQueuePort,
    ride: &RideId,
    destination: SyncDestination,
    now_ms: i64,
) -> Result<(), AppError> {
    queue.audit_append(&SyncAuditEntry {
        ride_id: Some(ride.clone()),
        at_ms: now_ms,
        destination,
        category: AUDIT_CATEGORY_RIDE_UPLOAD.to_string(),
        event: AUDIT_EVENT_REPAIR.to_string(),
        outcome: AUDIT_OUTCOME_QUEUED.to_string(),
        http_status: None,
        error_text: None,
        actor: SyncActor::Manual,
    })?;
    Ok(())
}
