//! The remote delete at the sync destination (SYNC-13, Q48 = c, issue 417):
//! [`delete_ride_with_remote`] removes a ride locally **and**, when the caller
//! asks for it, deletes its uploaded copy at the destination first.
//!
//! **Q48 = c is the cut:** the default delete path ([`crate::delete_ride`])
//! makes zero remote calls; a remote delete happens only for a destination the
//! caller names in `remote` and only for the destination that offers a delete
//! endpoint — Intervals.icu ([`SyncDestination::supports_remote_delete`]).
//! Strava has no delete-activity operation in its public API and Garmin is a
//! pull-only import source, so both are refused before any call or write.
//!
//! **The order and its failure rule** (review 2026-12-26, binding):
//!
//! 1. The `confirmed` gate comes first (Q29 = a): without it nothing is read,
//!    called or written.
//! 2. The requested words are validated before any request: each must name a
//!    destination with [`SyncDestination::supports_remote_delete`]; the ride
//!    must be `synced` there **with a non-empty remote id**; and the switch and
//!    credential prelude of the sync run must yield a usable key
//!    ([`attempt_prelude`]). A refusal is [`AppError::RemoteDeleteUnavailable`]
//!    and touches nothing.
//! 3. One [`RemoteDeletePort::delete_activity`] call per requested destination
//!    (never queued, never retried), followed by **one** audit row: category
//!    `rideUpload`, event `delete`, outcome `remoteDeleted` (a 2xx or the
//!    destination's 404) or `remoteDeleteFailed`, actor `manual`, the HTTP
//!    status and the credential-redacted error text. The audit log is
//!    append-only, so the row outlives the local delete.
//! 4. **Only when every requested remote delete succeeded** the local delete
//!    runs: the `athlete` tombstone and the removal of the ride's rows and its
//!    working sync rows in one transaction ([`RetentionPort::delete_ride`]).
//!    A failed remote delete is a named, retryable
//!    [`AppError::RemoteDeleteFailed`] and leaves the ride, its `synced`
//!    state, its remote id and the queue/conflice rows exactly as they were —
//!    a later remote check finds the ride consistent (SYNC-05).
//!
//! A local store failure *after* a succeeded remote delete leaves the ride
//! locally while the remote copy is gone; the next remote check records
//! `remoteMissing` (SYNC-05) and the repair path re-uploads it (documented in
//! SYNC-13).

use sb_domain::{
    AUDIT_CATEGORY_RIDE_UPLOAD, AUDIT_EVENT_DELETE, RemoteDeleteOutcome, RideId, SyncState,
};
use sb_ports::{
    ActivityRequest, ClockPort, DeletionReason, PortError, RemoteDeletePort, RetentionPort,
    RideDeletion, SecretPort, SyncActor, SyncAuditEntry, SyncCredentialsPort, SyncDestination,
    SyncQueuePort, SyncSwitchesPort, redact_credentials,
};

use crate::error::AppError;
use crate::sync_run::{Prelude, RunCredential, RunStop, attempt_prelude};

/// The one store the remote delete writes: the local delete (the tombstone,
/// the ride's rows and its working sync rows in one transaction) and the sync
/// queue, per-ride state and audit log. A production store implements both
/// ports, so the use case takes one connection — a test double that mirrors
/// the store (the testkit's `InMemoryLog`) does too.
pub trait RideDeleteStore: RetentionPort + SyncQueuePort {}
impl<T: RetentionPort + SyncQueuePort + ?Sized> RideDeleteStore for T {}

/// The ports one remote delete works over (SYNC-13, Q48 = c).
pub struct RemoteDeletePorts<'a> {
    /// The store: local delete, per-ride sync state, audit log.
    pub store: &'a mut dyn RideDeleteStore,
    /// The four switches: `ride upload` off means no request (SYNC-16).
    pub switches: &'a dyn SyncSwitchesPort,
    /// The stored credential record: whether a key is saved or rejected.
    pub records: &'a dyn SyncCredentialsPort,
    /// The keystore the credential is read from.
    pub secrets: &'a dyn SecretPort,
    /// The destination's delete endpoint (Intervals.icu only).
    pub remote_delete: &'a dyn RemoteDeletePort,
}

/// One remote delete the use case performed and audited (SYNC-13, Q48 = c):
/// the destination, the port outcome word and the HTTP status when one
/// reached the destination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteDeleteRecord {
    /// The destination the delete was sent to.
    pub destination: SyncDestination,
    /// What the destination answered (`deleted`, `alreadyGone`, `authRejected`,
    /// `rateLimited` or `failed`).
    pub outcome: RemoteDeleteOutcome,
    /// The HTTP status of an answer, `None` when no HTTP answer arrived.
    pub http_status: Option<u16>,
}

/// What a succeeded `delete_ride_with_remote` did (SYNC-13, Q48 = c): the
/// local tombstone the delete wrote and one record per requested remote
/// destination (empty for the default local delete).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideWithRemoteDeletion {
    /// The tombstone the local delete wrote.
    pub deletion: RideDeletion,
    /// Every remote delete that was requested and succeeded, in request order.
    pub remote: Vec<RemoteDeleteRecord>,
}

/// Delete one ride, and its uploaded copy at the destination(s) the caller asks
/// for (SYNC-13, Q48 = c, issue 417).
///
/// Trailing empties or duplicates in `remote` collapse to one request per
/// destination in first-seen order; `remote = []` makes **zero** remote calls
/// and behaves exactly like [`crate::delete_ride`]. See the module docs for the
/// order, the pre-flight refusals and the failure rule.
pub fn delete_ride_with_remote(
    ports: RemoteDeletePorts<'_>,
    clock: &dyn ClockPort,
    ride_id: &str,
    confirmed: bool,
    remote: &[String],
) -> Result<RideWithRemoteDeletion, AppError> {
    if !confirmed {
        return Err(AppError::DeleteRefused {
            reason: "a ride is deleted only after the explicit confirmation",
        });
    }
    let ride = RideId::new(ride_id)?;
    let now = clock.epoch_millis();
    let now_ms = now as i64;
    let RemoteDeletePorts {
        store,
        switches,
        records,
        secrets,
        remote_delete,
    } = ports;

    let requested = requested_destinations(remote)?;
    if requested.is_empty() {
        let deletion = store.delete_ride(&ride, true, DeletionReason::Athlete, now)?;
        return Ok(RideWithRemoteDeletion {
            deletion,
            remote: Vec::new(),
        });
    }

    // A ride that already carries a tombstone has no remote copy to remove.
    if store.ride_deletion(&ride)?.is_some() {
        return Err(AppError::DeleteRefused {
            reason: "the ride was already deleted",
        });
    }

    // The pre-flight check of every requested destination before any request:
    // a synced state with a remote id and a usable credential.
    let mut planned: Vec<(SyncDestination, String, sb_ports::Secret)> =
        Vec::with_capacity(requested.len());
    for &destination in &requested {
        let state = store.ride_state(&ride, destination)?;
        let Some(state) = state else {
            return Err(AppError::RemoteDeleteUnavailable {
                destination: destination.word().to_string(),
                reason: "the ride is not synced at this destination",
            });
        };
        if state.state != SyncState::Synced {
            return Err(AppError::RemoteDeleteUnavailable {
                destination: destination.word().to_string(),
                reason: "the ride is not synced at this destination",
            });
        }
        let Some(remote_id) = state.remote_id.filter(|id| !id.trim().is_empty()) else {
            return Err(AppError::RemoteDeleteUnavailable {
                destination: destination.word().to_string(),
                reason: "the ride carries no remote id",
            });
        };
        let credential_state = records
            .credential_record(destination)?
            .map(|record| record.state)
            .unwrap_or(sb_domain::SyncCredentialState::None);
        let key = match attempt_prelude(
            destination,
            switches,
            secrets,
            &RunCredential::new(credential_state),
        )? {
            Prelude::Ready(key) => key,
            Prelude::Stopped(stop) => {
                return Err(AppError::RemoteDeleteUnavailable {
                    destination: destination.word().to_string(),
                    reason: stop_reason(stop),
                });
            }
        };
        planned.push((destination, remote_id, key));
    }

    // One remote call and one audit row per requested destination.
    let mut performed = Vec::with_capacity(planned.len());
    for (destination, remote_id, key) in planned {
        let request = ActivityRequest {
            destination,
            remote_id,
            api_key: key,
        };
        let (outcome, http_status, error_text) = match remote_delete.delete_activity(&request) {
            Ok(report) => (report.outcome, report.http_status, report.error_text),
            Err(error) => (
                RemoteDeleteOutcome::Failed,
                None,
                Some(port_error_text(&error)),
            ),
        };
        let error_text = error_text.map(|text| redact_credentials(&text));
        store.audit_append(&SyncAuditEntry {
            ride_id: Some(ride.clone()),
            at_ms: now_ms,
            destination,
            category: AUDIT_CATEGORY_RIDE_UPLOAD.to_string(),
            event: AUDIT_EVENT_DELETE.to_string(),
            outcome: outcome.audit_word().to_string(),
            http_status,
            error_text,
            actor: SyncActor::Manual,
        })?;
        if !outcome.succeeded() {
            return Err(AppError::RemoteDeleteFailed {
                destination: destination.word().to_string(),
                reason: outcome.word(),
            });
        }
        performed.push(RemoteDeleteRecord {
            destination,
            outcome,
            http_status,
        });
    }

    // Every requested remote copy is gone: now the local delete.
    let deletion = store.delete_ride(&ride, true, DeletionReason::Athlete, now)?;
    Ok(RideWithRemoteDeletion {
        deletion,
        remote: performed,
    })
}

/// One requested ride of a batch delete that did not go through (DATA-09,
/// SYNC-13, issue 419): the ride id as the caller named it and the core's
/// error text. The ride keeps its rows, its sync state, its remote id and its
/// queue rows exactly as the failed attempt left them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchDeleteFailure {
    /// The ride the caller asked to delete.
    pub ride_id: String,
    /// The named core error of that ride (for a refused remote delete the
    /// destination and reason, for a failed one `remote delete failed for …`).
    pub message: String,
}

/// What a confirmed batch delete did (DATA-09, SYNC-13, issue 419):
/// [`BatchDeleteOutcome::deleted`] in request order and
/// [`BatchDeleteOutcome::failed`] in request order — a ride is in exactly one
/// of the two lists.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BatchDeleteOutcome {
    /// Every ride that was deleted (remote copy first when asked, then the
    /// local tombstone).
    pub deleted: Vec<RideWithRemoteDeletion>,
    /// Every ride whose delete was refused or failed; the batch went on.
    pub failed: Vec<BatchDeleteFailure>,
}

/// Delete the selected rides, one through the confirmed [`delete_ride_with_remote`]
/// path each (DATA-09, SYNC-13, issue 419).
///
/// The confirmation and the requested destination words are validated **once**
/// before any ride is touched: `confirmed: false` is the non-retryable
/// [`AppError::DeleteRefused`], an unknown or non-deletable destination word is
/// the non-retryable [`AppError::RemoteDeleteUnavailable`], and neither reads,
/// calls or writes anything. Duplicate ids collapse to their first appearance.
///
/// Then the batch loops over the ids and applies the unchanged per-ride rules
/// of #417 (SYNC-13, Q48 = c) to each: the tombstone guard, no remote call
/// unless the caller asks in `remote`, the requested remote deletes before the
/// local one, one audit row per remote delete attempt with actor `manual`. A
/// failure on one ride — a tombstoned ride, a ride not synced at the requested
/// destination, a failed remote delete, an invalid id — is recorded in
/// [`BatchDeleteOutcome::failed`] with the error text and the batch **goes on
/// with the next id**: one failing ride never aborts the other rides' deletes.
pub fn delete_rides(
    ports: RemoteDeletePorts<'_>,
    clock: &dyn ClockPort,
    ride_ids: &[String],
    confirmed: bool,
    remote: &[String],
) -> Result<BatchDeleteOutcome, AppError> {
    if !confirmed {
        return Err(AppError::DeleteRefused {
            reason: "rides are deleted only after the explicit confirmation",
        });
    }
    requested_destinations(remote)?;
    let RemoteDeletePorts {
        store,
        switches,
        records,
        secrets,
        remote_delete,
    } = ports;
    let mut outcome = BatchDeleteOutcome::default();
    let mut seen: Vec<&str> = Vec::with_capacity(ride_ids.len());
    for ride_id in ride_ids {
        if seen.contains(&ride_id.as_str()) {
            continue;
        }
        seen.push(ride_id.as_str());
        let ports = RemoteDeletePorts {
            store: &mut *store,
            switches,
            records,
            secrets,
            remote_delete,
        };
        match delete_ride_with_remote(ports, clock, ride_id, true, remote) {
            Ok(deleted) => outcome.deleted.push(deleted),
            Err(error) => outcome.failed.push(BatchDeleteFailure {
                ride_id: ride_id.clone(),
                message: error.to_string(),
            }),
        }
    }
    Ok(outcome)
}

/// Parse and validate the requested destination words: each must name a
/// destination that offers a remote delete; duplicates collapse, order stays.
fn requested_destinations(remote: &[String]) -> Result<Vec<SyncDestination>, AppError> {
    let mut requested: Vec<SyncDestination> = Vec::with_capacity(remote.len());
    for word in remote {
        let trimmed = word.trim();
        let Some(destination) = SyncDestination::parse(trimmed) else {
            return Err(AppError::RemoteDeleteUnavailable {
                destination: trimmed.to_string(),
                reason: "unknown sync destination",
            });
        };
        if !destination.is_outbound() || !destination.supports_remote_delete() {
            return Err(AppError::RemoteDeleteUnavailable {
                destination: destination.word().to_string(),
                reason: "the destination offers no remote delete",
            });
        }
        if !requested.contains(&destination) {
            requested.push(destination);
        }
    }
    Ok(requested)
}

/// The named reason word of a stopped prelude ([`attempt_prelude`]), the
/// `RemoteDeleteUnavailable` answer.
fn stop_reason(stop: RunStop) -> &'static str {
    match stop {
        RunStop::SwitchOff => "ride upload is off",
        RunStop::NoCredential => "no credential is saved",
        RunStop::CredentialRejected => "the saved credential was rejected",
        RunStop::KeystoreUnavailable => "the keystore is unavailable",
        RunStop::AuthRejected => "the saved credential was rejected",
    }
}

/// The named error text of a [`PortError`] the adapter answered instead of a
/// report (a request it could not even attempt) — redacted before it is
/// written to the audit row.
fn port_error_text(error: &PortError) -> String {
    format!("remote delete could not be attempted: {error}")
}
