//! Data actions: duplicates, retention and delete (RC-07, DATA-07, DATA-09)

use sb_app::{
    DuplicateCandidate, RemoteDeleteRecord, RetentionPolicy, RetentionPreview, RideDeletion,
    RideMerge,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One detected duplicate pair of finalised rides (DATA-07, Q36 = b): the
/// evidence BE-41's `duplicate_candidates()` answers with, so the v0.4
/// duplicate dialog (DSN-06, deferred with import/sync) can name the start,
/// the device set, the content hash and both sample counts without
/// recomputing anything itself.
///
/// **Q36 = b: v0.2 has no duplicate dialog and no UI surface for a merge.**
/// No screen in UI-25, UI-26, UI-27 or UI-31 renders this type; the fields
/// are carried because RC-07's card lists them and BE-41's detection tests
/// assert them — kept in the v0.2 contract as the BE-41 command interface
/// (operator decision, 2026-12-19, option a).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DuplicateCandidateDto {
    /// The ride kept visible in history — the primary of the pair.
    pub primary_ride_id: String,
    /// The duplicate ride hidden from default history by the merge; it stays
    /// addressable and exportable by id (BE-41).
    pub duplicate_ride_id: String,
    /// Why the pair is a candidate: `sameStartAndDevices` (equal start and
    /// equal device-id set) or `sameContentHash` (equal content hash over the
    /// stored record) — camelCase string literals like `setpoint`, never an
    /// enum object. Q36 = b: no v0.2 screen reads the word; the v0.4 dialog
    /// prints the evidence line.
    pub reason: &'static str,
    /// Wall-clock start of the primary ride, epoch milliseconds — the shared
    /// start of the `sameStartAndDevices` evidence (equal on both rides for
    /// that reason; the primary's start for `sameContentHash`).
    pub started_at_epoch_ms: i64,
    /// The primary ride's recorded device ids, sorted ascending — the device
    /// set both rides share in `sameStartAndDevices`, the primary's set for
    /// `sameContentHash`.
    pub device_ids: Vec<String>,
    /// The primary ride's raw sample row count — the `both sample counts`
    /// evidence of DATA-07, never the resolved export series count.
    pub primary_sample_count: usize,
    /// The duplicate ride's raw sample row count.
    pub duplicate_sample_count: usize,
    /// The primary ride's content hash over the stored record (BE-41): the
    /// evidence for `sameContentHash` and what the delete tombstone records.
    pub content_hash: String,
}

/// The request of `merge_rides` (DATA-07, Q36 = b, BE-41): the primary ride to
/// keep visible and the duplicate ride to fold under it. The core writes one
/// insert-only `ride_merges` row without deleting, copying or resampling
/// either raw log; both records stay readable byte-identical.
///
/// **Q36 = b: no v0.2 screen sends this request** — the merge command has no
/// shell surface until the v0.4 import/sync dialog; BE-41's tests drive it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct MergeRidesDto {
    /// The ride that stays listed in history and names the duplicate in
    /// `HistoryRideDto.mergedFrom`.
    pub primary_ride_id: String,
    /// The ride hidden from default history but still addressable/exportable
    /// by id.
    pub duplicate_ride_id: String,
}

/// The answer of `merge_rides` (DATA-07, Q36 = b): the stored `ride_merges`
/// row as the caller named it plus the merge instant — the command's
/// confirmation that the pair is now one history row.
///
/// **Q36 = b: no v0.2 screen reads this answer**; the v0.4 dialog and
/// BE-41's tests do.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct MergeResultDto {
    /// The primary ride the merge kept visible.
    pub primary_ride_id: String,
    /// The duplicate ride the merge hid from default history.
    pub duplicate_ride_id: String,
    /// When the merge row was written, epoch milliseconds (the stored
    /// `merged_at_ms`).
    pub merged_at_epoch_ms: i64,
}

/// The retention policy of DATA-09 (Q29 = a): the words `keepForever` (the
/// default — nothing is ever deleted, NFR-15), `months12` and `months6`,
/// serialised as the camelCase string literals the settings table stores and
/// UI-31's policy rows offer. No other value is in the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum RetentionPolicyDto {
    KeepForever,
    Months12,
    Months6,
}

/// The wire word back to the port's policy enum: [`RetentionPolicyDto`] is the
/// exact three-literal mirror of `sb_ports::RetentionPolicy` (RC-07, BE-42), so
/// the shell's forwarders take the contract word and hand the core its type
/// without a second parse table.
impl From<RetentionPolicyDto> for RetentionPolicy {
    fn from(policy: RetentionPolicyDto) -> Self {
        match policy {
            RetentionPolicyDto::KeepForever => Self::KeepForever,
            RetentionPolicyDto::Months12 => Self::Months12,
            RetentionPolicyDto::Months6 => Self::Months6,
        }
    }
}

/// The consequence of a retention policy for the stored store (DATA-09,
/// Q29 = a): UI-31's consequence line (`N rides older than 12 months`) and
/// the number its `Delete old rides…` dialog names — **a count only**, never
/// bytes (the store has no per-ride byte measure, §6.6, design gap 6).
///
/// Counting never deletes anything: NFR-15 keeps `keepForever` the default
/// and every deletion behind the explicit confirmation.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RetentionPreviewDto {
    /// The policy this count was computed for (UI-31's selected policy row).
    pub policy: RetentionPolicyDto,
    /// How many finalised rides are older than the policy's window: 0 for
    /// `keepForever`, the rides older than 12 or 6 months for `months12` /
    /// `months6`. UI-31 prints the count in its consequence line and in the
    /// `Delete old rides…` confirmation dialog.
    pub ride_count: usize,
}

/// The stored retention settings as the settings route reads them (DATA-09,
/// Q29 = a): the durable policy and its preview for the stored policy, so
/// UI-31's `PRIVACY & DATA` block renders both without a second call.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RetentionStateDto {
    /// The durable policy the settings table stores (UI-31's three policy
    /// rows, `Keep raw forever` selected on a fresh store).
    pub policy: RetentionPolicyDto,
    /// The consequence preview for `policy` (UI-31's consequence line).
    pub preview: RetentionPreviewDto,
}

/// The answer of the confirmed `delete_ride` (DATA-09, Q29 = a, Q30 = a):
/// the tombstone the core wrote in the same transaction that removed the
/// ride's rows. UI-25 (phone History) and UI-27 (laptop ride detail) drop
/// the row and refresh on it.
///
/// The answer **never carries an export file** (Q29 = a): the delete path
/// offers no export, zip or file — the export lives in the ride detail only
/// and the confirmation states the consequence on this device instead (issue
/// 418).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeleteRideResultDto {
    /// The ride that was tombstoned and deleted (UI-25 removes this row,
    /// UI-27 closes this ride's detail).
    pub ride_id: String,
    /// When the tombstone row was written, epoch milliseconds (the stored
    /// `deleted_at_ms`) — UI-25/UI-27 use it as the confirmation of the
    /// deletion and drop the row from their list.
    pub deleted_at_epoch_ms: i64,
    /// The remote deletes the confirmed delete performed, in request order
    /// (SYNC-13, Q48 = c): empty for the default local delete, one entry per
    /// destination the caller asked for (`intervals`) on a succeeded remote
    /// delete.
    pub remote: Vec<RemoteDeleteDto>,
}

/// One remote delete of a confirmed ride delete (SYNC-13, Q48 = c, issue 417):
/// the destination the delete was sent to, the destination's answer word and
/// the HTTP status when one reached it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RemoteDeleteDto {
    /// The destination word the delete was sent to (`intervals`).
    pub destination: String,
    /// The destination's answer word: `deleted` (2xx), `alreadyGone` (404),
    /// `authRejected`, `rateLimited` or `failed`.
    pub outcome: String,
    /// The HTTP status of the answer, `null` when no HTTP answer arrived.
    pub http_status: Option<u16>,
}

/// One ride of a batch delete that did not go through (DATA-09, SYNC-13, issue
/// 419): the requested ride id and the core's error text. The UI keeps such a
/// row selected and shows the reason over the list; the ride itself is
/// untouched.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BatchItemFailureDto {
    /// The ride the caller asked to delete.
    pub ride_id: String,
    /// The named core error of that ride — for a refused remote delete the
    /// destination and reason, for a failed one `remote delete failed for …`.
    pub message: String,
}

/// The answer of the confirmed `delete_rides` (DATA-09, SYNC-13, issue 419):
/// one [`DeleteRideResultDto`] per deleted ride and one
/// [`BatchItemFailureDto`] per ride that was refused or failed, both in
/// request order — a ride is in exactly one of the two lists, and one failing
/// ride never aborts the others. The answer never carries an export file
/// (Q29 = a).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BatchDeleteResultDto {
    /// Every ride that was deleted (its remote copy first when the caller
    /// asked in `remote`, then the local tombstone), in request order. UI-26
    /// drops these rows from the list.
    pub deleted: Vec<DeleteRideResultDto>,
    /// Every ride whose delete was refused or failed, in request order. The UI
    /// keeps these rows selected and prints the reason.
    pub failed: Vec<BatchItemFailureDto>,
}

/// One ride a batch manual sync did not queue (SYNC-08 §6, issue 419): the
/// ride id and the named skip word.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncItemSkipDto {
    /// The ride the caller named in `rideIds`.
    pub ride_id: String,
    /// `alreadySynced` (the destination holds the ride), `conflict` (the
    /// remote copy differs or is gone), `merged` (a duplicate merged into a
    /// primary) or `notFound` (no finalised ride with this id — unknown,
    /// unfinished or tombstoned).
    pub reason: &'static str,
}

/// The answer of `sync_rides { rideIds }` (SYNC-08 §6, issue 419): how many
/// rides of the selection are queued after the command, which rides were
/// skipped and why, and whether the batch stopped before evaluating any ride.
///
/// The command queues and resets the backoff only — nothing is uploaded in
/// the call; the runner wakes and uploads the due rows. The invariant of a
/// batch that ran (`stop` is `null`) is
/// `queued + skipped.length == distinct requested ids`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncRidesResultDto {
    /// How many requested rides are queued after the command — newly queued,
    /// repaired or already pending — counted once per ride.
    pub queued: u32,
    /// One entry per ride that is queued at no active destination.
    pub skipped: Vec<SyncItemSkipDto>,
    /// Why the batch stopped instead of queueing: `switchOff` (no outbound
    /// destination has `ride upload` on) or `authRejected` (no usable
    /// credential); `null` when the batch ran. A stopped batch has
    /// `queued: 0` and an empty `skipped`.
    pub stop: Option<&'static str>,
}

/// One duplicate candidate as the RC-07 wire type (BE-41, DATA-07, Q36 = b):
/// the evidence BE-41's `duplicate_candidates()` produces for the v0.4
/// duplicate dialog. No v0.2 screen renders it and no v0.2 command is bound
/// to it.
pub fn duplicate_candidate_dto(candidate: &DuplicateCandidate) -> DuplicateCandidateDto {
    DuplicateCandidateDto {
        primary_ride_id: candidate.primary_ride_id.as_str().to_owned(),
        duplicate_ride_id: candidate.duplicate_ride_id.as_str().to_owned(),
        reason: candidate.reason.word(),
        started_at_epoch_ms: i64::try_from(candidate.started_at_epoch_ms).unwrap_or(i64::MAX),
        device_ids: candidate.device_ids.clone(),
        primary_sample_count: candidate.primary_sample_count,
        duplicate_sample_count: candidate.duplicate_sample_count,
        content_hash: candidate.content_hash.clone(),
    }
}

/// The candidate list of `duplicate_candidates()` mapped to the RC-07 wire
/// types (BE-41, Q36 = b).
pub fn duplicate_candidates_dto(candidates: &[DuplicateCandidate]) -> Vec<DuplicateCandidateDto> {
    candidates.iter().map(duplicate_candidate_dto).collect()
}

/// The answer of `merge_rides` as the RC-07 wire type (BE-41, DATA-07,
/// Q36 = b): the stored `ride_merges` row as the caller named it plus the
/// merge instant.
pub fn merge_result_dto(merge: &RideMerge) -> MergeResultDto {
    MergeResultDto {
        primary_ride_id: merge.merged_into.as_str().to_owned(),
        duplicate_ride_id: merge.ride_id.as_str().to_owned(),
        merged_at_epoch_ms: i64::try_from(merge.merged_at_ms).unwrap_or(i64::MAX),
    }
}

/// The retention policy setting as the RC-07 wire word (BE-42, DATA-09,
/// Q29 = a): `keepForever`, `months12` or `months6` — the same literal the
/// settings table stores and `RetentionPolicyDto` serialises.
pub fn retention_policy_dto(policy: RetentionPolicy) -> RetentionPolicyDto {
    match policy {
        RetentionPolicy::KeepForever => RetentionPolicyDto::KeepForever,
        RetentionPolicy::Months12 => RetentionPolicyDto::Months12,
        RetentionPolicy::Months6 => RetentionPolicyDto::Months6,
    }
}

/// The consequence preview of `retention_preview(policy)` as the RC-07 wire
/// type (BE-42, DATA-09): the policy plus the **count only** — never bytes
/// (§6.6, design gap 6).
pub fn retention_preview_dto(preview: &RetentionPreview) -> RetentionPreviewDto {
    RetentionPreviewDto {
        policy: retention_policy_dto(preview.policy),
        ride_count: preview.ride_count(),
    }
}

/// The stored retention state as the RC-07 wire type (BE-42, DATA-09,
/// Q29 = a): the durable policy word (`Settings::load().retention_policy`)
/// and the preview computed for it, so UI-31 renders both from one answer.
pub fn retention_state_dto(
    policy: RetentionPolicy,
    preview: &RetentionPreview,
) -> RetentionStateDto {
    RetentionStateDto {
        policy: retention_policy_dto(policy),
        preview: retention_preview_dto(preview),
    }
}

/// The answer of the confirmed `delete_ride` as the RC-07 wire type (BE-42,
/// DATA-09, Q29 = a, Q30 = a): the ride id and the tombstone's
/// `deleted_at_epoch_ms`. It never carries an export file — the delete path
/// offers no export, zip or file.
pub fn delete_ride_result_dto(deletion: &RideDeletion) -> DeleteRideResultDto {
    delete_ride_with_remote_result_dto(deletion, &[])
}

/// The answer of the confirmed `delete_ride` with the remote deletes it
/// performed (SYNC-13, Q48 = c, issue 417): the tombstone and one
/// [`RemoteDeleteDto`] per requested destination, in request order. The
/// default local delete ([`delete_ride_result_dto`]) answers the same shape
/// with an empty `remote` list. It never carries an export file.
pub fn delete_ride_with_remote_result_dto(
    deletion: &RideDeletion,
    remote: &[RemoteDeleteRecord],
) -> DeleteRideResultDto {
    DeleteRideResultDto {
        ride_id: deletion.ride_id.as_str().to_owned(),
        deleted_at_epoch_ms: i64::try_from(deletion.deleted_at_ms).unwrap_or(i64::MAX),
        remote: remote
            .iter()
            .map(|record| RemoteDeleteDto {
                destination: record.destination.word().to_owned(),
                outcome: record.outcome.word().to_owned(),
                http_status: record.http_status,
            })
            .collect(),
    }
}

/// The answer of `delete_rides` as the RC-07 wire type (DATA-09, SYNC-13,
/// issue 419): every deleted ride with its remote deletes, in request order,
/// and every failed ride with the core's error text. Never an export file.
pub fn batch_delete_result_dto(outcome: &sb_app::BatchDeleteOutcome) -> BatchDeleteResultDto {
    BatchDeleteResultDto {
        deleted: outcome
            .deleted
            .iter()
            .map(|deleted| delete_ride_with_remote_result_dto(&deleted.deletion, &deleted.remote))
            .collect(),
        failed: outcome
            .failed
            .iter()
            .map(|failure| BatchItemFailureDto {
                ride_id: failure.ride_id.clone(),
                message: failure.message.clone(),
            })
            .collect(),
    }
}

/// The answer of `sync_rides` as the wire type (SYNC-08 §6, issue 419): the
/// queued count, the skipped rides with their skip word and the optional stop
/// word (`switchOff` / `authRejected`).
pub fn sync_rides_result_dto(outcome: &sb_app::SyncRidesOutcome) -> SyncRidesResultDto {
    SyncRidesResultDto {
        queued: outcome.queued,
        skipped: outcome
            .skipped
            .iter()
            .map(|skip| SyncItemSkipDto {
                ride_id: skip.ride_id.clone(),
                reason: skip.reason.word(),
            })
            .collect(),
        stop: outcome.stop.map(|stop| stop.word()),
    }
}

// --- Devices and pairing contract (RC-08: DEV-01, DEV-02, DEV-04, DEV-05) --
