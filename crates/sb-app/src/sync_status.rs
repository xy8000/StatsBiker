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
    ClusterReplicationStorePort, ClusterTrustStorePort, RideLogPort, SecretPort,
    SyncCredentialsPort, SyncDestination, SyncJob, SyncQueuePort, SyncSwitchKind, SyncSwitches,
    SyncSwitchesPort,
};

use crate::diagnostics::NOT_CONFIGURED_STATE;
use crate::error::AppError;
use crate::link_state::{SyncLinkView, link_view};
use crate::sync_credential::{CredentialView, credential_state, credential_state_for};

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

/// One outbound destination of the sync screen's destination list (UI-48,
/// SYNC-11, SYNC-12; DSN-07 2026-12-12 `DESTINATIONS`): the destination word,
/// its aggregate state word, the last successful upload instant, how many
/// rides wait and — once something reached the destination — the newest
/// uploaded ride's remote id and ride id, which the tile's identity line
/// prints (`upload 2847193642 · ride 8f3c2a1b` on the Strava tile).
///
/// The same facts a destination's own [`sync_status`] read derives, read per
/// destination of [`SyncDestination::ALL`] in the contract's order
/// (Intervals.icu first, then Strava). Every destination is read through the
/// same ports and the same word rule — the list can never disagree with the
/// primary destination's status of the same read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncDestinationView {
    /// The destination word: `intervals` or `strava`.
    pub destination: &'static str,
    /// The destination-level state word (D-V4-9).
    pub state: &'static str,
    /// The newest successful upload of *this* destination, epoch
    /// milliseconds; `None` before the first one.
    pub last_synced_at_epoch_ms: Option<i64>,
    /// How many rides wait in this destination's queue.
    pub queued_count: u32,
    /// The newest uploaded ride's remote id at the destination (Strava: the
    /// upload id, BE-80); `None` before the first upload.
    pub remote_id: Option<String>,
    /// The ride that remote id belongs to; `None` before the first upload.
    pub ride_id: Option<String>,
    /// This destination's own credential record (state, lastFour — never the
    /// key), read from its own keystore reference (#455).
    pub credential: CredentialView,
    /// The cluster link state of this destination (CLU-20, CLU-21, plan §10.3):
    /// the owner device the link record names, whether this device is
    /// connected through the cluster and whether it may connect here.
    pub link: SyncLinkView,
}

/// The read-only ports of the sync surface (BE-62, BE-80; CLU-20/CLU-21 for
/// the link state): the switches, the queue, the credential records, the
/// keystore, the ride log, the replication store that holds the link records
/// and the cluster trust list that says which of them are paired peers of
/// this device. Every field is a port — no adapter type appears.
pub struct SyncStatusPorts<'a> {
    pub switches: &'a dyn SyncSwitchesPort,
    pub queue: &'a dyn SyncQueuePort,
    pub records: &'a dyn SyncCredentialsPort,
    pub secrets: &'a dyn SecretPort,
    pub log: &'a dyn RideLogPort,
    pub links: &'a dyn ClusterReplicationStorePort,
    pub trust: &'a dyn ClusterTrustStorePort,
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
    /// The destination list of the sync screen (UI-48, SYNC-11, SYNC-12):
    /// every outbound destination of [`SyncDestination::ALL`] in the
    /// contract's order, read in the same pass as the primary destination.
    pub destinations: Vec<SyncDestinationView>,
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

/// The newest successful upload instant of ONE destination: the `at_ms` of the
/// newest audit row of `destination` whose outcome is `uploaded` or
/// `alreadySynced`. The audit log is one table for every destination, so the
/// rows are filtered by destination — one destination's upload instant is
/// never read off another destination's row (UI-48, BE-80).
fn last_synced_at(audit: &sb_ports::SyncAuditLog, destination: SyncDestination) -> Option<i64> {
    audit
        .entries
        .iter()
        .rev()
        .filter(|entry| entry.destination == destination)
        .find(|entry| {
            entry.outcome == AUDIT_OUTCOME_UPLOADED || entry.outcome == AUDIT_OUTCOME_ALREADY_SYNCED
        })
        .map(|entry| entry.at_ms)
}

/// The newest uploaded ride of one destination: the ride with the greatest
/// upload instant among the destination's synced rides that carry a remote id
/// (ties broken by the smaller ride id, so the pick is deterministic). `None`
/// before anything reached the destination.
fn newest_upload(
    queue: &dyn SyncQueuePort,
    destination: SyncDestination,
) -> Result<Option<(String, String)>, AppError> {
    let mut synced = queue.synced_rides(destination)?;
    synced.sort_by(|a, b| {
        b.uploaded_at_epoch_ms
            .cmp(&a.uploaded_at_epoch_ms)
            .then_with(|| a.ride_id.as_str().cmp(b.ride_id.as_str()))
    });
    Ok(synced.into_iter().find_map(|row| {
        row.remote_id
            .map(|remote| (remote, row.ride_id.as_str().to_owned()))
    }))
}

/// One destination's row of the sync screen's destination list (UI-48,
/// SYNC-11, SYNC-12): the destination's own credential record, queue rows,
/// conflicts and audit rows, read through the same ports and the same state
/// word rule as [`sync_status`], plus the cluster link state of the
/// destination (CLU-20, CLU-21, plan §10.3).
fn destination_view(
    ports: &SyncStatusPorts<'_>,
    destination: SyncDestination,
    audit: &sb_ports::SyncAuditLog,
) -> Result<SyncDestinationView, AppError> {
    let credential = credential_state_for(destination, ports.records, ports.secrets)?;
    let jobs = ports.queue.queue_rows(destination)?;
    let last_synced_at_epoch_ms = last_synced_at(audit, destination);
    let conflict_count = ports.queue.conflict_count(destination)?;
    let state = destination_state_word(
        &jobs,
        last_synced_at_epoch_ms,
        credential.state,
        conflict_count,
    );
    let queued_count = u32::try_from(jobs.len()).unwrap_or(u32::MAX);
    let upload = newest_upload(ports.queue, destination)?;
    let (remote_id, ride_id) = match upload {
        Some((remote, ride)) => (Some(remote), Some(ride)),
        None => (None, None),
    };
    let link = link_view(destination, ports.links, ports.trust)?;
    Ok(SyncDestinationView {
        destination: destination.word(),
        state,
        last_synced_at_epoch_ms,
        queued_count,
        remote_id,
        ride_id,
        credential,
        link,
    })
}

/// Read the destination's sync status (BE-62, SYNC-07, SYNC-09): switches,
/// credential record checked against the keystore, every queue row with its
/// ride start, workout name and last stored attempt facts, the newest
/// successful upload instant, the earliest wait of the queue and the
/// destination list of the screen (UI-48) — every outbound destination of
/// [`SyncDestination::ALL`] in the contract's order (Intervals.icu first, then
/// Strava), each row from its own stored records.
pub fn sync_status(ports: SyncStatusPorts<'_>) -> Result<SyncStatusView, AppError> {
    let stored_switches = ports.switches.sync_switches(DESTINATION)?;
    let credential = credential_state(ports.records, ports.secrets)?;
    let jobs = ports.queue.queue_rows(DESTINATION)?;
    let audit = ports.queue.audit_read(None)?;
    let last_synced_at_epoch_ms = last_synced_at(&audit, DESTINATION);
    let mut destinations = Vec::with_capacity(SyncDestination::ALL.len());
    for destination in SyncDestination::ALL {
        destinations.push(destination_view(&ports, destination, &audit)?);
    }
    let next_attempt_at_epoch_ms = jobs.iter().filter_map(|job| job.next_attempt_at_ms).min();
    let queued_count = u32::try_from(jobs.len()).unwrap_or(u32::MAX);
    // BE-65: the open conflicts of the destination — a ride in the `conflict`
    // state whose conflict record is unresolved (`ride_sync_state` joined to
    // `ride_sync_conflicts`). A repair that re-uploads ends the conflict
    // without touching the evidence record (BE-64).
    let conflict_count = ports.queue.conflict_count(DESTINATION)?;
    let state = destination_state_word(
        &jobs,
        last_synced_at_epoch_ms,
        credential.state,
        conflict_count,
    );

    let mut rows = Vec::with_capacity(jobs.len());
    for job in &jobs {
        let state_row = queue_state(ports.queue, &job.ride_id)?;
        let workout_name = workout_name(ports.log, &job.ride_id)?;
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
        destinations,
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
    ports: SyncStatusPorts<'_>,
    ride_state: Option<SyncState>,
) -> Result<&'static str, AppError> {
    let status = sync_status(ports)?;
    Ok(ride_summary_sync_state_word(&status, ride_state))
}

/// The ride's summary state word from an already read [`SyncStatusView`]: the
/// destination's `notConfigured` word only while the view reads so, else the
/// ride's own projected word ([`ride_summary_sync_state`]).
///
/// **Q61 (plan §10.10):** a ride that no destination holds reads `localOnly`
/// — and a ride whose destination has a link record (`ownedHere` or
/// `connectedThroughCluster`) with `ride upload` on, whose upload has not
/// happened yet, reads `pending` even on a device without the key: the owner
/// has not uploaded it (or has not been reachable) yet.
pub fn ride_summary_sync_state_word(
    status: &SyncStatusView,
    ride_state: Option<SyncState>,
) -> &'static str {
    let linked = status
        .destinations
        .iter()
        .find(|row| row.destination == DESTINATION_WORD)
        .map(|row| row.link.owned_here || row.link.connected_through_cluster)
        .unwrap_or(false);
    if status.state == NOT_CONFIGURED_STATE && !linked {
        return NOT_CONFIGURED_STATE;
    }
    let upload_on = status.switches.is_on(SyncSwitchKind::RideUpload);
    if upload_on && linked && ride_state.is_none() {
        return "pending";
    }
    projected_ride_sync_word(upload_on, ride_state).word()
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

    fn view_with_link(state: &'static str, link: SyncLinkView, upload_on: bool) -> SyncStatusView {
        SyncStatusView {
            destination: DESTINATION_WORD,
            state,
            last_synced_at_epoch_ms: None,
            queued_count: 0,
            conflict_count: 0,
            next_attempt_at_epoch_ms: None,
            credential: CredentialView::none(),
            switches: SyncSwitches::ALL_OFF.with(SyncSwitchKind::RideUpload, upload_on),
            queue: Vec::new(),
            destinations: vec![SyncDestinationView {
                destination: DESTINATION_WORD,
                state,
                last_synced_at_epoch_ms: None,
                queued_count: 0,
                remote_id: None,
                ride_id: None,
                credential: CredentialView::none(),
                link,
            }],
        }
    }

    #[test]
    fn the_ride_word_reads_pending_for_a_linked_destination_that_has_not_uploaded_yet() {
        let peer = SyncLinkView {
            owner_device_id: Some("a1b2c3d4e5f60718293a4b5c6d8f3e9f".to_string()),
            owner_device_name: Some("Pixel 8".to_string()),
            connected_through_cluster: true,
            owned_here: false,
            can_connect_here: true,
        };
        // No credential on this device (the destination reads notConfigured),
        // but the link names a paired peer and `ride upload` is on: the ride
        // waits `pending`, not `notConfigured` (Q61, plan §10.10).
        let view = view_with_link(NOT_CONFIGURED_STATE, peer.clone(), true);
        assert_eq!(ride_summary_sync_state_word(&view, None), "pending");
        // The converged state row names its own word.
        assert_eq!(
            ride_summary_sync_state_word(&view, Some(SyncState::Synced)),
            "synced"
        );
        // `ride upload` off: local only, link or not.
        let off = view_with_link(NOT_CONFIGURED_STATE, peer, false);
        assert_eq!(ride_summary_sync_state_word(&off, None), "localOnly");
        // No link record at all and nothing configured: not configured.
        let unlinked = view_with_link(NOT_CONFIGURED_STATE, SyncLinkView::unowned(), true);
        assert_eq!(
            ride_summary_sync_state_word(&unlinked, None),
            NOT_CONFIGURED_STATE
        );
        // Owned here: the destination is configured and the same rule holds.
        let owned = view_with_link(
            "synced",
            SyncLinkView {
                owner_device_id: Some("9c1f0b2c3d4e5f60718293a4b5c6d8f3".to_string()),
                owner_device_name: Some("Laptop".to_string()),
                connected_through_cluster: false,
                owned_here: true,
                can_connect_here: false,
            },
            true,
        );
        assert_eq!(ride_summary_sync_state_word(&owned, None), "pending");
        assert_eq!(
            ride_summary_sync_state_word(&owned, Some(SyncState::Queued)),
            "pending"
        );
        assert_eq!(
            ride_summary_sync_state_word(&owned, Some(SyncState::Failed)),
            "failed"
        );
    }
}
