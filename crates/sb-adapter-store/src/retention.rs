//! The SQLite retention preview and explicit-delete adapter (BE-42, DATA-09,
//! NFR-15, Q29 = a, Q30 = a).
//!
//! * `retention_preview` counts the finalised rides whose stored wall-clock end
//!   (`ride_finalisations.ended_at_ms`) lies strictly before the epoch-ms bound
//!   the use case computed from `ClockPort`; `keepForever` makes no ride
//!   eligible and runs no query. Nothing is read from `ride_samples` and
//!   nothing is deleted (NFR-15).
//! * `delete_ride` is the one path that removes a ride: `confirmed: false` is
//!   refused before any statement runs; `confirmed: true` writes the
//!   insert-only `ride_deletions` tombstone row and deletes the ride's rows
//!   across every ride table in **one** transaction (migration 18's
//!   `no_delete` triggers abort a DELETE while no tombstone names the ride, so
//!   the tombstone is what makes the deletion legal). The same transaction
//!   clears the ride's working sync rows — `sync_queue`, `ride_sync_state`,
//!   `ride_sync_conflicts` and its insert-only field evidence (BE-67, SYNC-13,
//!   ADR-0023) — while the append-only `sync_audit_log` rows remain. A
//!   failure halfway — any refused trigger, a constraint, a foreign key —
//!   rolls the tombstone back with the rest: the ride is either wholly there
//!   or wholly gone.
//! * Tombstoned rides are excluded from history, duplicate candidates and the
//!   retention preview even if a row were somehow left behind, and the record
//!   reader ([`RideLogPort`](sb_ports::RideLogPort) — the detail and export
//!   path) treats a tombstoned id as not stored. In practice the rows are gone
//!   with the tombstone, so the exclusion is structural.

use rusqlite::{OptionalExtension, params};
use sb_domain::RideId;
use sb_ports::{
    DeletionReason, PortError, RetentionPort, RetentionPreview, RetentionPreviewQuery,
    RideDeletion, RideLogPort,
};

use crate::db::{SqliteStore, db_error};

/// The eligible rides (BE-42): finalised rides whose stored wall-clock end lies
/// strictly before the use case's cutoff, oldest first. The tombstone guard
/// keeps a deleted ride out even if a row survived.
const SELECT_ELIGIBLE_RIDES: &str = "SELECT f.ride_id FROM ride_finalisations f \
     JOIN ride_headers h ON h.ride_id = f.ride_id \
     WHERE f.ended_at_ms < ?1 \
     AND NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = f.ride_id) \
     ORDER BY f.ended_at_ms ASC, f.ride_id ASC";

const SELECT_DELETION: &str = "SELECT deleted_at_ms, reason, content_hash \
     FROM ride_deletions WHERE ride_id = ?1";

pub(crate) const INSERT_DELETION: &str = "INSERT INTO ride_deletions (ride_id, deleted_at_ms, reason, \
     content_hash) VALUES (?1, ?2, ?3, ?4)";

/// The `ride_deletions.content_hash` sentinel of a ride deleted on a peer this
/// device never stored (issue 784): the tombstone has no record to hash, and
/// the column CHECK (`length(trim(content_hash)) > 0`, migration 18) needs a
/// non-empty value. `absent` can never collide with a real `fnv1a64:` hash.
pub(crate) const ABSENT_RIDE_CONTENT_HASH: &str = "absent";

/// The ride's rows, deleted in foreign-key order (children before the header)
/// inside the transaction that wrote the tombstone, plus the ride's working
/// sync rows (`sync_queue`, `ride_sync_state`, the conflict row and its field
/// evidence — BE-67, migration 24 makes that DELETE legal once the tombstone
/// exists). Every table of the ride record is named here: plans and their
/// blocks, the merge rows naming the ride on either side, HR-zone times,
/// device roles and devices, samples, gap marks, the connection log,
/// interventions, the finalisation index row and finally the header. A ride
/// table left out would fail the header's foreign key and roll the whole
/// transaction back, never leave a half-deleted ride.
pub(crate) const DELETE_RIDE_STATEMENTS: &[&str] = &[
    // The ride's working sync rows go with it in the same transaction
    // (BE-67, SYNC-13, ADR-0023): the queue row, the per-ride state, the
    // conflict row and its insert-only field evidence (legal because the
    // tombstone inserted above now names the ride — migration 24). The
    // append-only sync audit log stays as the ride's history.
    "DELETE FROM sync_queue WHERE ride_id = ?1",
    "DELETE FROM ride_sync_state WHERE ride_id = ?1",
    "DELETE FROM ride_sync_conflicts WHERE ride_id = ?1",
    "DELETE FROM ride_sync_conflict_fields WHERE ride_id = ?1",
    "DELETE FROM ride_merges WHERE ride_id = ?1 OR merged_into = ?1",
    "DELETE FROM ride_hr_zone_times WHERE ride_id = ?1",
    "DELETE FROM ride_plan_blocks WHERE ride_id = ?1",
    "DELETE FROM ride_plans WHERE ride_id = ?1",
    "DELETE FROM ride_device_roles WHERE ride_id = ?1",
    "DELETE FROM ride_devices WHERE ride_id = ?1",
    "DELETE FROM ride_samples WHERE ride_id = ?1",
    "DELETE FROM ride_gaps WHERE ride_id = ?1",
    "DELETE FROM ride_connection_log WHERE ride_id = ?1",
    "DELETE FROM ride_interventions WHERE ride_id = ?1",
    "DELETE FROM ride_finalisations WHERE ride_id = ?1",
    "DELETE FROM ride_headers WHERE ride_id = ?1",
];

fn corrupt(column: &str, value: impl std::fmt::Display) -> PortError {
    PortError::Store(format!("corrupt ride deletion {column}: {value}"))
}

fn u64_to_i64(value: u64, column: &str) -> Result<i64, PortError> {
    i64::try_from(value).map_err(|_| corrupt(column, value))
}

fn parse_deletion_row(
    ride: &RideId,
    deleted_at_ms: i64,
    reason: String,
    content_hash: String,
) -> Result<RideDeletion, PortError> {
    let deleted_at_ms = u64::try_from(deleted_at_ms)
        .map_err(|_| corrupt("ride_deletions.deleted_at_ms", deleted_at_ms))?;
    let reason = DeletionReason::parse(&reason).ok_or_else(|| {
        corrupt(
            "ride_deletions.reason",
            format!("{reason:?} (expected \"athlete\" or \"retention\")"),
        )
    })?;
    Ok(RideDeletion {
        ride_id: ride.clone(),
        deleted_at_ms,
        reason,
        content_hash,
    })
}

impl SqliteStore {
    /// Whether `ride` carries a `ride_deletions` tombstone (migration 18,
    /// BE-42). `false` while the migrations still run: the migration 15/16
    /// backfills read ride records before the tombstone table exists.
    pub(crate) fn ride_is_deleted(&self, ride: &RideId) -> Result<bool, PortError> {
        if !self.has_ride_deletions() {
            return Ok(false);
        }
        Ok(self
            .conn()
            .query_row(
                "SELECT 1 FROM ride_deletions WHERE ride_id = ?1",
                [ride.as_str()],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(db_error)?
            .is_some())
    }
}

impl RetentionPort for SqliteStore {
    fn retention_preview(
        &self,
        query: &RetentionPreviewQuery,
    ) -> Result<RetentionPreview, PortError> {
        let Some(cutoff) = query.resolved_cutoff()? else {
            // keepForever: nothing is eligible and nothing is queried.
            return Ok(RetentionPreview {
                policy: query.policy,
                eligible: Vec::new(),
            });
        };
        let cutoff = i64::try_from(cutoff).map_err(|_| corrupt("cutoff_epoch_ms", cutoff))?;
        let mut stmt = self
            .conn()
            .prepare(SELECT_ELIGIBLE_RIDES)
            .map_err(db_error)?;
        let rows = stmt
            .query_map([cutoff], |row| row.get::<_, String>(0))
            .map_err(db_error)?;
        let mut eligible = Vec::new();
        for row in rows {
            let raw = row.map_err(db_error)?;
            let ride = RideId::new(raw.clone())
                .map_err(|_| corrupt("ride_finalisations.ride_id", &raw))?;
            eligible.push(ride);
        }
        Ok(RetentionPreview {
            policy: query.policy,
            eligible,
        })
    }

    fn delete_ride(
        &mut self,
        ride: &RideId,
        confirmed: bool,
        reason: DeletionReason,
        deleted_at_ms: u64,
    ) -> Result<RideDeletion, PortError> {
        // Q29 = a, NFR-15: without the explicit confirmation nothing runs.
        if !confirmed {
            return Err(PortError::Store(format!(
                "delete_ride refused: ride '{ride}' is deleted only after the explicit confirmation"
            )));
        }
        let deleted_at = u64_to_i64(deleted_at_ms, "ride_deletions.deleted_at_ms")?;
        let stamp = self.next_local_hlc()?;
        let tx = self.conn().unchecked_transaction().map_err(db_error)?;
        let already_deleted: Option<i64> = tx
            .query_row(SELECT_DELETION, [ride.as_str()], |row| row.get(0))
            .optional()
            .map_err(db_error)?;
        if let Some(at) = already_deleted {
            return Err(PortError::Store(format!(
                "ride '{ride}' was already deleted at {at} and cannot be deleted twice"
            )));
        }
        let Some(record) = self.read_record(ride)? else {
            return Err(PortError::Store(format!(
                "ride '{ride}' is not stored and cannot be deleted"
            )));
        };
        // The tombstone keeps the content hash over the stored record values —
        // the same `fnv1a64:` hash the finalisation index row carries (BE-41).
        let content_hash = sb_domain::content_hash(&record);
        tx.execute(
            INSERT_DELETION,
            params![ride.as_str(), deleted_at, reason.word(), content_hash],
        )
        .map_err(db_error)?;
        for statement in DELETE_RIDE_STATEMENTS {
            tx.execute(statement, [ride.as_str()]).map_err(db_error)?;
        }
        // Belt and braces: the header must be gone now, or the transaction is
        // rolled back with the error (the tombstone goes with it).
        let remaining: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM ride_headers WHERE ride_id = ?1",
                [ride.as_str()],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if remaining != 0 {
            return Err(PortError::Store(format!(
                "delete_ride: ride '{ride}' still has {remaining} header row(s) after the delete"
            )));
        }
        // The deletion travels as the cluster tombstone of the same
        // transaction (replication plan §4.3, CLU-21).
        if let Some(hlc) = &stamp {
            crate::cluster_replication::record_local_delete_in(
                &tx,
                sb_ports::EntityKind::Ride,
                ride.as_str(),
                hlc,
                reason,
            )?;
        }
        tx.commit().map_err(db_error)?;
        Ok(RideDeletion {
            ride_id: ride.clone(),
            deleted_at_ms,
            reason,
            content_hash,
        })
    }

    fn ride_deletion(&self, ride: &RideId) -> Result<Option<RideDeletion>, PortError> {
        let raw = self
            .conn()
            .query_row(SELECT_DELETION, [ride.as_str()], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .optional()
            .map_err(db_error)?;
        raw.map(|(deleted_at, reason, content_hash)| {
            parse_deletion_row(ride, deleted_at, reason, content_hash)
        })
        .transpose()
    }

    fn prune_replication_tombstones(
        &mut self,
        cutoff_epoch_ms: Option<u64>,
    ) -> Result<u32, PortError> {
        // keepForever: never prune (Q60).
        let Some(cutoff) = cutoff_epoch_ms else {
            return Ok(0);
        };
        let cutoff = i64::try_from(cutoff).map_err(|_| corrupt("cutoff_epoch_ms", cutoff))?;
        let tx = self.write_tx().map_err(db_error)?;
        let removed = tx
            .execute(
                "DELETE FROM cluster_replication_tombstones WHERE deleted_at_ms < ?1",
                params![cutoff],
            )
            .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(u32::try_from(removed).unwrap_or(u32::MAX))
    }
}
