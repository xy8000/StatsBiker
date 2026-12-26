//! The remote check and the conflict record (BE-65, SYNC-05, D-V4-9,
//! D-V4-11).
//!
//! [`check_remote`] compares one `synced` ride's remote copy at the destination
//! with the facts the app wrote, and [`check_remote_rides`] runs that check
//! over every `synced` ride of the destination — the pass the sync run's
//! cadence ([`remote_check_due`], `REMOTE_CHECK_INTERVAL_MS`) triggers after a
//! sync run and on `sync_now`.
//!
//! The order is the contract:
//!
//! 1. **Only a synced ride with a remote id** is checked: a ride whose stored
//!    state is not `synced`, or that carries no remote id, is skipped before
//!    any port call beyond the state read.
//! 2. **A ride that already has a conflict record is not checked again** — a
//!    second check on the same difference records nothing new (the conflict
//!    row and its field rows are written once per detection, D-V4-11), and a
//!    conflict the athlete resolved (BE-66) is a decision that stands. Such a
//!    ride is reported [`RemoteCheckSkip::AlreadyRecorded`] whether its state
//!    is still `conflict` or was returned to `synced`.
//! 3. **The switch and credential prelude** of the run ([`attempt_prelude`]):
//!    with `ride upload` off, no credential, a rejected credential or no
//!    keystore no request is made (Q51 = a, SYNC-16, SYNC-09, D-V4-15 — no
//!    third-party call by default).
//! 4. **The local copy is read only** ([`read_for_export`]): the three facts
//!    the upload wrote — the activity name ([`crate::sync_upload::activity_name`]'s
//!    rule), the ride's own start and its duration — never a write to the
//!    ride record (ADR-0004). A ride whose local record is gone is skipped.
//! 5. **One read** of the remote copy ([`RemoteActivityPort::fetch_activity`])
//!    with the credential as a [`Secret`]. The destination's 404 answers
//!    `exists: false` (`remoteMissing`); a failed read writes nothing and the
//!    ride keeps its stored state.
//! 6. **The pure comparison** (`compare_remote_activity`): identical →
//!    nothing is written and the ride stays `synced`; a differing name, start
//!    or duration → `remoteEdited` with the differing fields; gone →
//!    `remoteMissing` with no fields.
//! 7. **The conflict record** — one `record_conflict` transaction (the per-ride
//!    state `conflict`, the conflict row, the insert-only field evidence, any
//!    queue row dropped) and **one audit row**: category `rideUpload`, event
//!    `conflict`, outcome the reason word (`remoteEdited` / `remoteMissing`),
//!    HTTP status of the read (200 / 404), actor `automatic`, no error text.
//!    Nothing of the local record is overwritten (SYNC-05).
//!
//! No wall clock (every instant is passed in), no socket, no adapter type: the
//! ports are the only I/O and the key never reaches a state row, a conflict
//! field, an audit row or an error line (D-V4-12).

use sb_domain::{
    AUDIT_CATEGORY_RIDE_UPLOAD, AUDIT_EVENT_CONFLICT, ExportModel, RemoteCheck, RideId,
    SyncConflictField, SyncConflictReason, SyncState, WrittenActivity, compare_remote_activity,
};
use sb_ports::{
    ActivityRequest, RemoteActivityPort, RideLogPort, Secret, SecretPort, SyncActor,
    SyncAuditEntry, SyncDestination, SyncQueuePort, SyncSwitchesPort,
};

use crate::error::AppError;
use crate::export::read_for_export;
use crate::sync_run::{Prelude, RunCredential, RunStop, attempt_prelude};
use crate::sync_upload::activity_name;

/// The one destination of the slice (D-V4-2, Q43 = a): Intervals.icu.
const DESTINATION: SyncDestination = SyncDestination::Intervals;

/// The HTTP status of the read that answered a detected conflict: 200 when
/// the remote copy exists and differs, 404 when it is gone — the status the
/// conflict's audit row carries.
const EDITED_STATUS: u16 = 200;
/// The status of the read that found the remote activity gone.
const MISSING_STATUS: u16 = 404;

/// The ports one remote check works over (BE-65, SYNC-05).
pub struct RemoteCheckPorts<'a> {
    /// The four switches: `ride upload` off means no request (Q51 = a,
    /// SYNC-16).
    pub switches: &'a dyn SyncSwitchesPort,
    /// The queue, the per-ride state, the conflict record and the audit log.
    pub queue: &'a mut dyn SyncQueuePort,
    /// The keystore the credential is read from.
    pub secrets: &'a dyn SecretPort,
    /// The stored ride the facts the app wrote are read from.
    pub log: &'a dyn RideLogPort,
    /// The destination's single-activity read (BE-65).
    pub remote: &'a dyn RemoteActivityPort,
}

/// Why a ride was not checked (BE-65, SYNC-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteCheckSkip {
    /// The ride is not `synced`, or carries no remote id: there is no remote
    /// copy to compare.
    NotSynced,
    /// The ride already has a conflict record (open, or resolved by BE-66's
    /// decision): a second check records nothing new.
    AlreadyRecorded,
    /// The ride has no stored local record (unknown or tombstoned): nothing
    /// local to compare, no request.
    NoLocalRecord,
    /// The switch and credential prelude stopped the check; no request.
    Stopped(RunStop),
}

/// What one remote check found (BE-65, SYNC-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteCheckOutcome {
    /// The remote copy matches what the app wrote: nothing was written and the
    /// ride stays `synced`.
    Unchanged,
    /// A conflict was recorded: the state is `conflict`, the conflict row and
    /// its fields carry the difference (or none for `remoteMissing`) and one
    /// audit row was appended.
    Conflict {
        /// `remoteEdited` or `remoteMissing`.
        reason: SyncConflictReason,
        /// The differing fields; empty for `remoteMissing`.
        fields: Vec<SyncConflictField>,
    },
    /// Nothing was checked and nothing was written.
    Skipped(RemoteCheckSkip),
    /// The read failed (no 200/404 answer, transport error): nothing was
    /// written and the ride keeps its stored state.
    ReadFailed(String),
}

/// What one remote-check pass over the destination did (BE-65, SYNC-05).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RemoteCheckReport {
    /// How many rides were read at the destination (unchanged or in conflict).
    pub checked: u32,
    /// How many remote copies matched the app's facts.
    pub unchanged: u32,
    /// How many conflicts were recorded (`remoteEdited` and `remoteMissing`).
    pub conflicts: u32,
    /// How many reads failed without writing anything.
    pub failed: u32,
    /// How many rides were looked at and skipped (not synced, already
    /// recorded, no local record).
    pub skipped: u32,
    /// Why the pass stopped before reading, if it did.
    pub stop: Option<RunStop>,
}

/// Check the remote copy of one synced ride and record a conflict when the
/// destination's copy differs or is gone (BE-65, SYNC-05).
///
/// Nothing is written when the remote copy matches, when the ride is not
/// synced, when a conflict record already exists or when the read fails. The
/// switch and credential prelude of the run applies: no request with
/// `ride upload` off or without a usable credential. `now_ms` is the core's
/// instant (the conflict's `detectedAtEpochMs` and the audit row's time).
pub fn check_remote(
    ports: RemoteCheckPorts<'_>,
    credential: &RunCredential,
    ride_id: &str,
    now_ms: i64,
) -> Result<RemoteCheckOutcome, AppError> {
    let RemoteCheckPorts {
        switches,
        queue,
        secrets,
        log,
        remote,
    } = ports;
    let ride = RideId::new(ride_id)?;

    let Some(state) = queue.ride_state(&ride, DESTINATION)? else {
        return Ok(RemoteCheckOutcome::Skipped(RemoteCheckSkip::NotSynced));
    };
    // A recorded conflict stands — whether the ride is still in `conflict` or
    // was returned to `synced` by a resolution (BE-66): a second check on the
    // same difference writes nothing (D-V4-11).
    if queue.conflict(&ride, DESTINATION)?.is_some() {
        return Ok(RemoteCheckOutcome::Skipped(
            RemoteCheckSkip::AlreadyRecorded,
        ));
    }
    if state.state != SyncState::Synced {
        return Ok(RemoteCheckOutcome::Skipped(RemoteCheckSkip::NotSynced));
    }
    let Some(remote_id) = state.remote_id else {
        return Ok(RemoteCheckOutcome::Skipped(RemoteCheckSkip::NotSynced));
    };
    let key = match attempt_prelude(DESTINATION, switches, secrets, credential)? {
        Prelude::Ready(key) => key,
        Prelude::Stopped(stop) => {
            return Ok(RemoteCheckOutcome::Skipped(RemoteCheckSkip::Stopped(stop)));
        }
    };
    check_one(queue, log, remote, &ride, &remote_id, &key, now_ms)
}

/// Run one remote-check pass over every `synced` ride of the destination
/// (BE-65, SYNC-05) — the pass the sync run's cadence calls.
///
/// The switch and credential prelude is read once; when it stops, no request
/// is made and the report carries the stop reason. Otherwise each ride from
/// [`SyncQueuePort::synced_rides`] is checked through the same rule as
/// [`check_remote`]: a ride with a conflict record or without a local record
/// is skipped, an identical remote copy writes nothing, a differing or gone
/// copy records its conflict and one audit row, and a failed read is counted
/// without writing anything (one failure never stops the other rides).
pub fn check_remote_rides(
    ports: RemoteCheckPorts<'_>,
    credential: &RunCredential,
    now_ms: i64,
) -> Result<RemoteCheckReport, AppError> {
    let RemoteCheckPorts {
        switches,
        queue,
        secrets,
        log,
        remote,
    } = ports;
    let mut report = RemoteCheckReport::default();

    let key = match attempt_prelude(DESTINATION, switches, secrets, credential)? {
        Prelude::Ready(key) => key,
        Prelude::Stopped(stop) => {
            report.stop = Some(stop);
            return Ok(report);
        }
    };

    for state in queue.synced_rides(DESTINATION)? {
        let ride = state.ride_id;
        let Some(remote_id) = state.remote_id else {
            report.skipped = report.skipped.saturating_add(1);
            continue;
        };
        if queue.conflict(&ride, DESTINATION)?.is_some() {
            report.skipped = report.skipped.saturating_add(1);
            continue;
        }
        match check_one(queue, log, remote, &ride, &remote_id, &key, now_ms)? {
            RemoteCheckOutcome::Unchanged => {
                report.checked = report.checked.saturating_add(1);
                report.unchanged = report.unchanged.saturating_add(1);
            }
            RemoteCheckOutcome::Conflict { .. } => {
                report.checked = report.checked.saturating_add(1);
                report.conflicts = report.conflicts.saturating_add(1);
            }
            RemoteCheckOutcome::ReadFailed(_) => {
                report.checked = report.checked.saturating_add(1);
                report.failed = report.failed.saturating_add(1);
            }
            RemoteCheckOutcome::Skipped(_) => {
                report.skipped = report.skipped.saturating_add(1);
            }
        }
    }
    Ok(report)
}

/// Steps 4–7 of the check for one ride whose state, remote id and credential
/// are known: read the local facts, read the remote copy, compare, record.
fn check_one(
    queue: &mut dyn SyncQueuePort,
    log: &dyn RideLogPort,
    remote: &dyn RemoteActivityPort,
    ride: &RideId,
    remote_id: &str,
    key: &Secret,
    now_ms: i64,
) -> Result<RemoteCheckOutcome, AppError> {
    // The local copy is read only: a ride whose record is gone (unknown or
    // tombstoned) has nothing to compare, and no request is made for it.
    let stored = match read_for_export(log, ride.as_str()) {
        Ok(stored) => stored,
        Err(AppError::RideNotFound(_)) => {
            return Ok(RemoteCheckOutcome::Skipped(RemoteCheckSkip::NoLocalRecord));
        }
        Err(error) => return Err(error),
    };
    let written = written_activity(
        activity_name(
            stored.model.snapshot.workout_name.as_deref(),
            stored.free_ride,
            ride,
        ),
        &stored.model,
    );

    let request = ActivityRequest {
        destination: DESTINATION,
        remote_id: remote_id.to_owned(),
        api_key: key.clone(),
    };
    let remote_copy = match remote.fetch_activity(&request) {
        Ok(activity) => activity,
        Err(error) => return Ok(RemoteCheckOutcome::ReadFailed(error.to_string())),
    };

    let (reason, fields, http_status) = match compare_remote_activity(&written, &remote_copy) {
        RemoteCheck::Unchanged => return Ok(RemoteCheckOutcome::Unchanged),
        RemoteCheck::Edited(fields) => (SyncConflictReason::RemoteEdited, fields, EDITED_STATUS),
        RemoteCheck::Missing => (
            SyncConflictReason::RemoteMissing,
            Vec::new(),
            MISSING_STATUS,
        ),
    };

    // One transaction for the state, the conflict row and its insert-only
    // field evidence; then the one audit row of the detection.
    queue.record_conflict(ride, DESTINATION, reason, &fields, now_ms)?;
    queue.audit_append(&SyncAuditEntry {
        ride_id: Some(ride.clone()),
        at_ms: now_ms,
        destination: DESTINATION,
        category: AUDIT_CATEGORY_RIDE_UPLOAD.to_string(),
        event: AUDIT_EVENT_CONFLICT.to_string(),
        outcome: reason.word().to_string(),
        http_status: Some(http_status),
        error_text: None,
        actor: SyncActor::Automatic,
    })?;
    Ok(RemoteCheckOutcome::Conflict { reason, fields })
}

/// The facts the app wrote for a ride, from the export model alone (BE-65,
/// SYNC-05, D-V4-7): the activity name the upload sent, the ride's own start
/// (epoch milliseconds) and the duration the summary reads.
fn written_activity(name: String, model: &ExportModel) -> WrittenActivity {
    WrittenActivity {
        name,
        start_epoch_ms: i64::try_from(model.started_at_epoch_ms).unwrap_or(i64::MAX),
        duration_ms: model.duration_ms,
    }
}
