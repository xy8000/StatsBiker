//! The retention and explicit-delete port (BE-42, DATA-09, NFR-15, Q29 = a,
//! Q30 = a).
//!
//! **Reading the policy is a setting; counting is a query; deleting is an
//! explicit, confirmed action.** The durable policy word lives in the settings
//! row behind [`crate::SettingsPort`] (`keepForever` on a fresh store,
//! NFR-15). [`RetentionPort::retention_preview`] counts the eligible rides
//! and never deletes anything. Only [`RetentionPort::delete_ride`] removes a
//! ride — and only when the caller passes `confirmed: true`: without it the
//! call is refused and the store is unchanged.
//!
//! **One call, one transaction (Q30 = a).** A confirmed `delete_ride` writes
//! the insert-only tombstone row (`ride_deletions`: ride id, deletion instant,
//! reason `athlete` / `retention`, content hash over the stored record values)
//! and deletes the ride's rows across every ride table — header, devices,
//! roles, interventions, samples, gaps, connection log, finalisation index,
//! executed plan and its blocks, HR-zone times, and every merge row naming the
//! ride — **and** the ride's working sync rows (`sync_queue`,
//! `ride_sync_state`, the conflict row and its insert-only field evidence,
//! BE-67, SYNC-13, ADR-0023) in **one** transaction. The append-only
//! `sync_audit_log` rows stay as the history of the ride's sync. A failure
//! halfway rolls the tombstone back too; nothing is left half-deleted.
//! ADR-0004 is amended accordingly: "immutable while it exists; deletion only
//! through the explicit confirmed path".
//!
//! **Nothing is deleted automatically (NFR-15).** No clock tick, no policy
//! write and no preview removes a ride; the retention policy is a setting the
//! athlete applies through the explicit confirmation of UI-31.
//!
//! **The use case owns the clock.** `RetentionPreviewQuery` carries the
//! epoch-millisecond `cutoff_epoch_ms` the `sb-app` use case computed from
//! `ClockPort` for `months12` / `months6`, and `delete_ride` takes
//! `deleted_at_ms`; the adapter does no time arithmetic and reads no clock.
//! `keepForever` makes no ride eligible and needs no cutoff.

use sb_domain::RideId;

use crate::error::PortError;
use crate::settings::RetentionPolicy;

/// The wire/storage word of an athlete's own delete (RC-07, `ride_deletions`
/// CHECK): `athlete`.
pub const DELETION_REASON_ATHLETE: &str = "athlete";

/// The wire/storage word of a retention-policy delete: `retention`.
pub const DELETION_REASON_RETENTION: &str = "retention";

/// Why a ride was deleted (DATA-09, Q29 = a): by the athlete's own confirmed
/// delete from History / ride detail, or through the retention policy's
/// explicit confirmation. Both are explicit; neither is automatic (NFR-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeletionReason {
    Athlete,
    Retention,
}

impl DeletionReason {
    /// The stored word: `athlete` or `retention`.
    pub const fn word(self) -> &'static str {
        match self {
            DeletionReason::Athlete => DELETION_REASON_ATHLETE,
            DeletionReason::Retention => DELETION_REASON_RETENTION,
        }
    }

    /// Parse the stored word back; any other value is `None` (a corrupt
    /// tombstone row is a loud [`PortError::Store`]).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            DELETION_REASON_ATHLETE => Some(DeletionReason::Athlete),
            DELETION_REASON_RETENTION => Some(DeletionReason::Retention),
            _ => None,
        }
    }
}

/// One stored tombstone row (`ride_deletions`, migration 18, BE-42): the ride
/// that was deleted, when, why and the content hash of the record that was
/// removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideDeletion {
    /// The ride whose rows were removed.
    pub ride_id: RideId,
    /// When the tombstone row was written, epoch milliseconds (from the use
    /// case's `ClockPort`).
    pub deleted_at_ms: u64,
    /// `athlete` or `retention`.
    pub reason: DeletionReason,
    /// The content hash over the stored record values — the same hash the
    /// finalisation index row carries (`sb_domain::content_hash`, BE-41) —
    /// kept so the future sync/cluster knows which recording was deleted.
    pub content_hash: String,
}

/// One retention preview request (DATA-09, BE-42): the policy the settings
/// route is previewing and the epoch-millisecond `cutoff_epoch_ms` the use
/// case computed from `ClockPort` (`months12` / `months6`), or `None` for
/// `keepForever`. The adapter does no time arithmetic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetentionPreviewQuery {
    /// The policy whose consequence is previewed.
    pub policy: RetentionPolicy,
    /// The epoch-ms bound: a ride is older than the window when its stored
    /// wall-clock end lies strictly before this instant. `None` for
    /// `keepForever`.
    pub cutoff_epoch_ms: Option<u64>,
}

impl RetentionPreviewQuery {
    /// The epoch-ms bound the adapter applies to `ride_finalisations.ended_at_ms`:
    /// `Some(cutoff)` for `months12` / `months6`, `None` for `keepForever`.
    ///
    /// A months policy without a cutoff is refused as a loud store error — the
    /// use case must compute the bound from `ClockPort` (BE-42), exactly as
    /// the 30-day history window does (BE-34).
    pub fn resolved_cutoff(&self) -> Result<Option<u64>, PortError> {
        match (self.policy, self.cutoff_epoch_ms) {
            (RetentionPolicy::KeepForever, _) => Ok(None),
            (_, Some(cutoff)) => Ok(Some(cutoff)),
            (policy, None) => Err(PortError::Store(format!(
                "retention preview: the {} policy needs a cutoff epoch-ms bound",
                policy.word()
            ))),
        }
    }
}

/// The eligible rides of one retention preview (DATA-09, BE-42): the finalised
/// rides whose stored wall-clock end lies strictly before the policy's cutoff,
/// oldest first (`ended_at_ms ASC, ride_id ASC`). Empty for `keepForever`.
///
/// A preview is a **count** to the athlete (the RC-07 DTO carries the count
/// only) and deletes nothing; the ids let the caller name the rides that the
/// explicit confirmation would delete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetentionPreview {
    /// The policy this preview was computed for.
    pub policy: RetentionPolicy,
    /// The eligible ride ids, oldest first.
    pub eligible: Vec<RideId>,
}

impl RetentionPreview {
    /// How many finalised rides are older than the policy's window — UI-31's
    /// consequence line and the count its confirmation dialog names.
    pub fn ride_count(&self) -> usize {
        self.eligible.len()
    }
}

/// The retention preview and explicit delete port (BE-42, DATA-09, NFR-15,
/// Q29 = a, Q30 = a).
pub trait RetentionPort {
    /// Count the finalised rides older than `query`'s policy window: `0` for
    /// `keepForever` (no query at all), the rides whose finalisation row's
    /// wall-clock end lies strictly before the cutoff for `months12` /
    /// `months6`. A months policy without a cutoff is a loud
    /// [`PortError::Store`]. **Read-only: nothing is deleted (NFR-15).**
    fn retention_preview(
        &self,
        query: &RetentionPreviewQuery,
    ) -> Result<RetentionPreview, PortError>;

    /// Delete one stored ride through the explicit confirmed path (Q29 = a,
    /// Q30 = a). Without `confirmed: true` the call is refused with a loud
    /// [`PortError::Store`] and changes nothing.
    ///
    /// With `confirmed: true` **one transaction** writes the insert-only
    /// tombstone row (`deleted_at_ms` from the use case's clock, `reason`,
    /// the content hash over the stored record values) and deletes the ride's
    /// rows across every ride table — header, devices, device roles,
    /// interventions, samples, gaps, connection log, finalisation index,
    /// executed plan and plan blocks, HR-zone times and every merge row
    /// naming the ride on either side — together with the ride's working sync
    /// rows (`sync_queue`, `ride_sync_state`, its conflict row and field
    /// evidence; the append-only sync audit rows remain — BE-67, SYNC-13). A
    /// failure halfway rolls the tombstone back too. An unknown ride and a
    /// ride that already carries a tombstone are refused; a second delete
    /// changes nothing.
    fn delete_ride(
        &mut self,
        ride: &RideId,
        confirmed: bool,
        reason: DeletionReason,
        deleted_at_ms: u64,
    ) -> Result<RideDeletion, PortError>;

    /// The tombstone of `ride`, or `None` when it was never deleted. The
    /// tombstone outlives the rows it describes and is insert-only.
    fn ride_deletion(&self, ride: &RideId) -> Result<Option<RideDeletion>, PortError>;

    /// Prune the cluster replication tombstones older than `cutoff_epoch_ms`
    /// (Q60 answered 2026-12-29, `docs/planning/cluster-sync-plan.md` §10.4):
    /// `None` is the `keepForever` policy and prunes nothing; `Some(cutoff)`
    /// drops the `cluster_replication_tombstones` rows whose `deleted_at_ms`
    /// lies before the cutoff and answers how many went. The policy itself
    /// replicates as an LWW setting, so every paired device prunes the same
    /// window. A store without replication tombstones answers `0`.
    fn prune_replication_tombstones(
        &mut self,
        cutoff_epoch_ms: Option<u64>,
    ) -> Result<u32, PortError>;
}
