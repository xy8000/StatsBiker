//! The sync status view (BE-62, SYNC-07, SYNC-09, D-V4-9, D-V4-12).
//!
//! One read over the ports that answers everything `sync_status {}` renders:
//! the destination's aggregate state word, the credential record (state, last
//! four — never the key), the four switches, the queue rows oldest first and
//! the last successful upload instant taken from the append-only audit log.
//! The screen does no arithmetic and no joining; the core derives every field
//! from the stored rows:
//!
//! * **Queue rows** come from [`SyncQueuePort::queue_rows`] — every row of the
//!   destination, including a permanently failed row with no next attempt.
//!   `startedAtEpochMs` is the ride's own start (the queue row's
//!   `queued_at_ms`), `workoutName` the executed plan's name (`None` on a free
//!   or plan-less ride), `httpStatus` and `errorText` the stored redacted
//!   facts of the last attempt ([`RideSyncRecord`]).
//! * **`lastSyncedAtEpochMs`** is the `at_ms` of the newest audit row whose
//!   outcome is `uploaded` or `alreadySynced` (`None` before the first upload).
//! * **`nextAttemptAtEpochMs`** is the earliest scheduled wait across the
//!   queue (`None` when nothing waits).
//! * **`state`** is the destination-level word of D-V4-9, derived from those
//!   facts: `uploading` while an attempt is in flight; `failed` when the
//!   credential was refused or a queue row failed; `queued` while rows wait;
//!   `synced` once something reached the destination (or a credential is saved
//!   and nothing is waiting); otherwise `notConfigured`. `conflict` joins the
//!   precedence with the conflict rows of BE-65.
//!
//! No adapter type appears here: switches, queue, credential record, keystore
//! and ride log are ports.

use sb_domain::{
    AUDIT_OUTCOME_ALREADY_SYNCED, AUDIT_OUTCOME_UPLOADED, RideId, SyncCredentialState, SyncState,
    projected_ride_sync_word,
};
use sb_ports::{
    RideLogPort, SecretPort, SyncCredentialsPort, SyncDestination, SyncJob, SyncQueuePort,
    SyncSwitchKind, SyncSwitches, SyncSwitchesPort,
};

use crate::diagnostics::NOT_CONFIGURED_STATE;
use crate::error::AppError;
use crate::sync_credential::{CredentialView, credential_state};

/// The one destination of the slice (D-V4-2, Q43 = a): Intervals.icu.
const DESTINATION: SyncDestination = SyncDestination::Intervals;

/// The destination's contract word (`SyncStatusDto.destination`, RC-11).
pub const DESTINATION_WORD: &str = "intervals";

/// One queue row of the status view (BE-62, UI-37): the ride, its start, its
/// workout name and the last attempt's stored outcome facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncQueueRowView {
    pub ride_id: String,
    pub started_at_epoch_ms: i64,
    pub workout_name: Option<String>,
    pub destination: &'static str,
    pub state: &'static str,
    pub attempts: u32,
    pub next_attempt_at_epoch_ms: Option<i64>,
    pub http_status: Option<u16>,
    pub error_text: Option<String>,
}

/// The sync status view of the destination (BE-62, RC-11): what
/// `SyncStatusDto` carries, with the credential record and never the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncStatusView {
    pub destination: &'static str,
    pub state: &'static str,
    pub last_synced_at_epoch_ms: Option<i64>,
    pub queued_count: u32,
    pub conflict_count: u32,
    pub next_attempt_at_epoch_ms: Option<i64>,
    pub credential: CredentialView,
    pub switches: SyncSwitches,
    pub queue: Vec<SyncQueueRowView>,
}

/// The destination-level state word from the stored facts (D-V4-9).
///
/// Precedence: an open conflict (`conflict` — BE-65's conflict rows take the
/// first place), an in-flight attempt (`uploading`), a refused credential
/// (`failed` — the destination is paused until the key is replaced), waiting
/// rows (`queued`), failed rows (`failed`), anything synced or a saved
/// credential with an empty queue (`synced`), else `notConfigured` (never
/// configured).
fn destination_state_word(
    rows: &[SyncJob],
    last_synced_at_epoch_ms: Option<i64>,
    credential: SyncCredentialState,
    conflict_count: u32,
) -> &'static str {
    if conflict_count > 0 {
        return "conflict";
    }
    if rows.iter().any(|row| row.state == SyncState::Uploading) {
        return "uploading";
    }
    if credential == SyncCredentialState::Rejected {
        return "failed";
    }
    if rows.iter().any(|row| row.state == SyncState::Queued) {
        return "queued";
    }
    if rows.iter().any(|row| row.state == SyncState::Failed) {
        return "failed";
    }
    if last_synced_at_epoch_ms.is_some() || credential == SyncCredentialState::Saved {
        return "synced";
    }
    NOT_CONFIGURED_STATE
}

/// Read the destination's sync status (BE-62, SYNC-07, SYNC-09): switches,
/// credential record checked against the keystore, every queue row with its
/// ride start, workout name and last stored attempt facts, the newest
/// successful upload instant and the earliest wait of the queue.
pub fn sync_status(
    switches: &dyn SyncSwitchesPort,
    queue: &dyn SyncQueuePort,
    records: &dyn SyncCredentialsPort,
    secrets: &dyn SecretPort,
    log: &dyn RideLogPort,
) -> Result<SyncStatusView, AppError> {
    let stored_switches = switches.sync_switches(DESTINATION)?;
    let credential = credential_state(records, secrets)?;
    let jobs = queue.queue_rows(DESTINATION)?;
    let audit = queue.audit_read(None)?;
    let last_synced_at_epoch_ms = audit
        .entries
        .iter()
        .rev()
        .find(|entry| {
            entry.outcome == AUDIT_OUTCOME_UPLOADED || entry.outcome == AUDIT_OUTCOME_ALREADY_SYNCED
        })
        .map(|entry| entry.at_ms);
    let next_attempt_at_epoch_ms = jobs.iter().filter_map(|job| job.next_attempt_at_ms).min();
    let queued_count = u32::try_from(jobs.len()).unwrap_or(u32::MAX);
    // BE-65: the open conflicts of the destination — a ride in the `conflict`
    // state whose conflict record is unresolved (`ride_sync_state` joined to
    // `ride_sync_conflicts`). A repair that re-uploads ends the conflict
    // without touching the evidence record (BE-64).
    let conflict_count = queue.conflict_count(DESTINATION)?;
    let state = destination_state_word(
        &jobs,
        last_synced_at_epoch_ms,
        credential.state,
        conflict_count,
    );

    let mut rows = Vec::with_capacity(jobs.len());
    for job in &jobs {
        let state_row = queue_state(queue, &job.ride_id)?;
        let workout_name = workout_name(log, &job.ride_id)?;
        rows.push(SyncQueueRowView {
            ride_id: job.ride_id.as_str().to_owned(),
            started_at_epoch_ms: job.queued_at_ms,
            workout_name,
            destination: DESTINATION_WORD,
            state: job.state.word(),
            attempts: job.attempts,
            next_attempt_at_epoch_ms: job.next_attempt_at_ms,
            http_status: state_row.as_ref().and_then(|row| row.http_status),
            error_text: state_row.as_ref().and_then(|row| row.error_text.clone()),
        });
    }

    Ok(SyncStatusView {
        destination: DESTINATION_WORD,
        state,
        last_synced_at_epoch_ms,
        queued_count,
        conflict_count,
        next_attempt_at_epoch_ms,
        credential,
        switches: stored_switches,
        queue: rows,
    })
}

/// The state word of one ride's sync row on its summary and ride detail
/// (WKT-23, SYNC-07, SYNC-01, BE-62; Operator finding V17-5, 2026-12-25).
///
/// The row names the destination, so an unconfigured destination keeps its
/// destination-level word `notConfigured` — but only while the destination's
/// own status reads so ([`sync_status`]: no credential saved and nothing
/// synced, waiting or failed). `Not configured` is the destination's word,
/// never a ride's: once the destination is configured the row carries the
/// ride's own word, derived by the one rule the History list already uses
/// for the same ride ([`projected_ride_sync_word`]). A ride without a stored
/// upload state has never been queued and reads `localOnly`, `queued` and
/// `uploading` read `pending`, and `synced`, `conflict` and `failed` keep
/// their word; with the `ride upload` switch off the ride reads `localOnly`
/// even when a queue row is kept (Q51 = a). Summary and History therefore
/// never disagree about the same ride.
pub fn ride_summary_sync_state(
    switches: &dyn SyncSwitchesPort,
    queue: &dyn SyncQueuePort,
    records: &dyn SyncCredentialsPort,
    secrets: &dyn SecretPort,
    log: &dyn RideLogPort,
    ride_state: Option<SyncState>,
) -> Result<&'static str, AppError> {
    let status = sync_status(switches, queue, records, secrets, log)?;
    Ok(ride_summary_sync_state_word(&status, ride_state))
}

/// The ride's summary state word from an already read [`SyncStatusView`]:
/// the destination's `notConfigured` word only while the view reads so, else
/// the ride's own projected word ([`ride_summary_sync_state`]).
pub fn ride_summary_sync_state_word(
    status: &SyncStatusView,
    ride_state: Option<SyncState>,
) -> &'static str {
    if status.state == NOT_CONFIGURED_STATE {
        return NOT_CONFIGURED_STATE;
    }
    projected_ride_sync_word(
        status.switches.is_on(SyncSwitchKind::RideUpload),
        ride_state,
    )
    .word()
}

/// The stored per-ride state row of one queued ride (its last attempt status
/// and redacted error line).
fn queue_state(
    queue: &dyn SyncQueuePort,
    ride_id: &RideId,
) -> Result<Option<sb_ports::RideSyncRecord>, AppError> {
    Ok(queue.ride_state(ride_id, DESTINATION)?)
}

/// The executed plan's workout name of the queued ride: `None` on a free ride
/// or a plan-less ride (the screen prints `—`), never an invented name.
fn workout_name(log: &dyn RideLogPort, ride_id: &RideId) -> Result<Option<String>, AppError> {
    let Some(record) = log.read_record(ride_id)? else {
        return Ok(None);
    };
    if record.header.free_ride {
        return Ok(None);
    }
    Ok(record.plan.map(|plan| plan.workout_name))
}

/// One audit row of the audit view (BE-62, RC-11): timestamp, destination
/// word, category, event, outcome, HTTP status, redacted error text and the
/// actor word — never a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncAuditEntryView {
    pub at_epoch_ms: i64,
    pub destination: &'static str,
    pub category: String,
    pub event: String,
    pub outcome: String,
    pub http_status: Option<u16>,
    pub error_text: Option<String>,
    pub actor: &'static str,
}

/// The audit log read of `sync_audit { rideId }` (BE-62, SYNC-07): the rows in
/// append order (every row, or only one ride's when `ride_id` is given) and
/// the total row count across the whole log.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncAuditView {
    pub entries: Vec<SyncAuditEntryView>,
    pub total_count: u32,
}

/// Read the append-only sync audit log (BE-62, SYNC-07): all rows, or only
/// `ride_id`'s. An unknown ride id is the domain's loud refusal; a ride with
/// no audit row answers an empty list, never an error.
pub fn sync_audit(
    queue: &dyn SyncQueuePort,
    ride_id: Option<&str>,
) -> Result<SyncAuditView, AppError> {
    let ride = ride_id.map(RideId::new).transpose()?;
    let log = queue.audit_read(ride.as_ref())?;
    Ok(SyncAuditView {
        entries: log
            .entries
            .into_iter()
            .map(|entry| SyncAuditEntryView {
                at_epoch_ms: entry.at_ms,
                destination: entry.destination.word(),
                category: entry.category,
                event: entry.event,
                outcome: entry.outcome,
                http_status: entry.http_status,
                error_text: entry.error_text,
                actor: entry.actor.word(),
            })
            .collect(),
        total_count: log.total_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(ride: &str, state: SyncState, next: Option<i64>) -> SyncJob {
        SyncJob {
            ride_id: RideId::new(ride).unwrap(),
            destination: DESTINATION,
            queued_at_ms: 1_000,
            attempts: 1,
            next_attempt_at_ms: next,
            state,
            content_hash: "fnv1a64:aaaa".to_string(),
        }
    }

    #[test]
    fn the_destination_word_follows_the_stored_facts() {
        use SyncCredentialState::{None as CredNone, Rejected, Saved};
        assert_eq!(
            destination_state_word(&[], None, CredNone, 0),
            "notConfigured"
        );
        assert_eq!(destination_state_word(&[], None, Saved, 0), "synced");
        assert_eq!(
            destination_state_word(&[], None, Rejected, 0),
            "failed",
            "a refused key pauses the destination"
        );
        assert_eq!(
            destination_state_word(&[], Some(5_000), CredNone, 0),
            "synced"
        );
        assert_eq!(
            destination_state_word(&[job("r1", SyncState::Queued, None)], None, Saved, 0),
            "queued"
        );
        assert_eq!(
            destination_state_word(
                &[
                    job("r1", SyncState::Queued, None),
                    job("r2", SyncState::Uploading, None),
                ],
                None,
                Saved,
                0
            ),
            "uploading"
        );
        assert_eq!(
            destination_state_word(&[job("r1", SyncState::Failed, Some(2_000))], None, Saved, 0),
            "failed"
        );
        assert_eq!(
            destination_state_word(&[job("r1", SyncState::Queued, None)], None, Rejected, 0),
            "failed",
            "the rejected credential outranks waiting rows"
        );
        // BE-65: an open conflict takes the first place (D-V4-9).
        assert_eq!(
            destination_state_word(
                &[
                    job("r1", SyncState::Queued, None),
                    job("r2", SyncState::Uploading, None),
                ],
                Some(5_000),
                Rejected,
                1
            ),
            "conflict",
            "an open conflict outranks an attempt, a pause and a sync"
        );
    }
}
