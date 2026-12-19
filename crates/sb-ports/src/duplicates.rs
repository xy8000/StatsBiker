//! The duplicate detection and merge port (BE-41, DATA-07, Q36 = b).
//!
//! DATA-07 asks to detect and merge duplicate rides without discarding either
//! raw log. Q36 = b: v0.2 ships the **detection rule, the merge command and
//! their tests only** — no duplicate dialog, no `Keep both` action and no
//! shell surface for a merge; the `DSN-06` dialog waits for import/sync in
//! v0.4.
//!
//! **The detection rule** (DATA-07, plan §2.4) compares finalised rides and
//! reports a pair as a candidate when
//! * `started_at_epoch_ms` is equal **and** the device-id set is equal
//!   (`sameStartAndDevices`), **or**
//! * the content hash over the stored record is equal (`sameContentHash`).
//!
//! The content hash is [`sb_domain::content_hash`]: it covers the recorded
//! content and deliberately not the ride id or the start time, so the same
//! recording stored twice under different ids or starts hashes equal.
//!
//! **The merge keeps both raw logs.** `merge_rides` writes one insert-only
//! `ride_merges` row (`ride_id` of the duplicate → `merged_into` the primary,
//! plus `merged_at_ms`); no record is deleted, copied or resampled, and both
//! rides stay readable, addressable and exportable by id. History lists the
//! primary with the duplicate ids in `mergedFrom` and hides the duplicate row.
//!
//! **The use case owns the clock.** `merge_rides` takes the merge instant as
//! an epoch-millisecond value the `sb-app` use case computed from
//! `ClockPort`; the adapter never reads a clock.
//!
//! **A second merge is refused, not silent.** The table is insert-only and
//! keyed by the duplicate's ride id: merging a ride that already carries a
//! `ride_merges` row — into the same primary or another one — is a loud
//! [`PortError::Store`], as is merging into itself, naming an unknown or
//! unfinalised ride, or folding a ride that is itself the primary of a merge.
//! Both raw logs stay untouched; the caller inspects the stored records to
//! decide.

use sb_domain::RideId;

use crate::error::PortError;

/// The wire word of the `sameContentHash` candidate reason (RC-07).
pub const DUPLICATE_REASON_SAME_CONTENT_HASH: &str = "sameContentHash";

/// The wire word of the `sameStartAndDevices` candidate reason (RC-07).
pub const DUPLICATE_REASON_SAME_START_AND_DEVICES: &str = "sameStartAndDevices";

/// Why a pair of finalised rides is a duplicate candidate (DATA-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateReason {
    /// Equal `started_at_epoch_ms` and an equal device-id set.
    SameStartAndDevices,
    /// Equal content hash over the stored record.
    SameContentHash,
}

impl DuplicateReason {
    /// The wire word the IPC contract carries (RC-07): `sameStartAndDevices`
    /// or `sameContentHash`.
    pub const fn word(self) -> &'static str {
        match self {
            DuplicateReason::SameStartAndDevices => DUPLICATE_REASON_SAME_START_AND_DEVICES,
            DuplicateReason::SameContentHash => DUPLICATE_REASON_SAME_CONTENT_HASH,
        }
    }
}

/// The stored evidence of one finalised ride the detection rule compares
/// (BE-41, DATA-07): what the store query loads, nothing derived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateEvidence {
    /// The ride's id.
    pub ride_id: RideId,
    /// Wall-clock start, epoch milliseconds (from the ride header).
    pub started_at_epoch_ms: u64,
    /// The content hash over the stored record (`sb_domain::content_hash`).
    pub content_hash: String,
    /// The device ids of the ride's recorded devices, sorted ascending.
    pub device_ids: Vec<String>,
    /// The ride's raw sample row count (never the resolved export series).
    pub sample_count: usize,
}

/// One detected duplicate pair of finalised rides (DATA-07, Q36 = b).
///
/// The primary is the earlier recorded ride of the pair (smaller
/// `started_at_epoch_ms`, then smaller ride id); the duplicate is the other
/// one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateCandidate {
    /// The ride kept visible in history — the primary of the pair.
    pub primary_ride_id: RideId,
    /// The duplicate rode hidden from default history by a merge.
    pub duplicate_ride_id: RideId,
    /// Why the pair is a candidate.
    pub reason: DuplicateReason,
    /// Wall-clock start of the primary ride, epoch milliseconds (equal on both
    /// rides for `sameStartAndDevices`).
    pub started_at_epoch_ms: u64,
    /// The primary ride's recorded device ids, sorted ascending (equal on both
    /// rides for `sameStartAndDevices`).
    pub device_ids: Vec<String>,
    /// The primary ride's raw sample row count.
    pub primary_sample_count: usize,
    /// The duplicate ride's raw sample row count.
    pub duplicate_sample_count: usize,
    /// The primary ride's content hash over the stored record.
    pub content_hash: String,
}

/// One stored merge row (BE-41, DATA-07): the duplicate ride, the primary it
/// was folded into and the merge instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideMerge {
    /// The duplicate ride hidden from default history.
    pub ride_id: RideId,
    /// The primary ride that stays listed and names the duplicate.
    pub merged_into: RideId,
    /// When the merge row was written, epoch milliseconds.
    pub merged_at_ms: u64,
}

/// The merge rows naming one ride (BE-41, DATA-07): the duplicates merged into
/// it and, when it is itself a duplicate, the primary it was merged into.
/// Both sides of a merge therefore name the other source.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MergedSources {
    /// Duplicate ride ids merged into this ride, in merge order (then ride
    /// id) — empty when the ride is not a primary.
    pub merged_from: Vec<RideId>,
    /// The primary ride this ride was merged into — `None` when it is not a
    /// duplicate.
    pub merged_into: Option<RideId>,
}

/// The DATA-07 detection rule over stored evidence (BE-41).
///
/// Reports every unordered pair of finalised rides that is a duplicate
/// candidate, in a deterministic order: equal start **and** equal device-id
/// set wins over equal content hash when both hold. The primary of a pair is
/// the earlier recorded ride (smaller start, then smaller ride id). The
/// candidate list is sorted by `(started_at_epoch_ms, primary_ride_id,
/// duplicate_ride_id)`.
///
/// Pure: no I/O, no clock. The SQLite adapter and the in-memory double both
/// call this one function so the rule cannot drift between them.
pub fn detect_duplicate_candidates(evidence: &[DuplicateEvidence]) -> Vec<DuplicateCandidate> {
    let mut candidates = Vec::new();
    for (index, first) in evidence.iter().enumerate() {
        for second in evidence.iter().skip(index + 1) {
            let same_start = first.started_at_epoch_ms == second.started_at_epoch_ms;
            let same_devices = first.device_ids == second.device_ids;
            let reason = if same_start && same_devices {
                DuplicateReason::SameStartAndDevices
            } else if first.content_hash == second.content_hash {
                DuplicateReason::SameContentHash
            } else {
                continue;
            };
            let (primary, duplicate) = if pair_order(first) <= pair_order(second) {
                (first, second)
            } else {
                (second, first)
            };
            candidates.push(DuplicateCandidate {
                primary_ride_id: primary.ride_id.clone(),
                duplicate_ride_id: duplicate.ride_id.clone(),
                reason,
                started_at_epoch_ms: primary.started_at_epoch_ms,
                device_ids: primary.device_ids.clone(),
                primary_sample_count: primary.sample_count,
                duplicate_sample_count: duplicate.sample_count,
                content_hash: primary.content_hash.clone(),
            });
        }
    }
    candidates.sort_by(|a, b| {
        a.started_at_epoch_ms
            .cmp(&b.started_at_epoch_ms)
            .then_with(|| a.primary_ride_id.as_str().cmp(b.primary_ride_id.as_str()))
            .then_with(|| {
                a.duplicate_ride_id
                    .as_str()
                    .cmp(b.duplicate_ride_id.as_str())
            })
    });
    candidates
}

fn pair_order(evidence: &DuplicateEvidence) -> (u64, &str) {
    (evidence.started_at_epoch_ms, evidence.ride_id.as_str())
}

/// The duplicate detection and merge port (BE-41, DATA-07).
///
/// Read side: the candidates over the finalised rides (already-merged
/// duplicates are not candidates again). Write side: the one insert-only
/// `ride_merges` row. The adapter owns the pair query and the row; the rule
/// is [`detect_duplicate_candidates`].
pub trait DuplicatesPort {
    /// Every duplicate candidate pair over the finalised, not-yet-merged
    /// rides, in the order [`detect_duplicate_candidates`] returns.
    fn duplicate_candidates(&self) -> Result<Vec<DuplicateCandidate>, PortError>;

    /// Merge `duplicate` into `primary` at `merged_at_ms` (computed by the
    /// use case from `ClockPort`): write one insert-only `ride_merges` row
    /// without deleting, copying or resampling either raw log. Both rides
    /// must exist and be finalised; the duplicate must not already be merged
    /// and must not itself be a primary; a ride cannot be merged into itself.
    /// A refused merge writes nothing and is a loud [`PortError::Store`].
    fn merge_rides(
        &mut self,
        primary: &RideId,
        duplicate: &RideId,
        merged_at_ms: u64,
    ) -> Result<RideMerge, PortError>;
}
