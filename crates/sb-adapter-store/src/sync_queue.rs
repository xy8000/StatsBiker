//! The SQLite sync-queue, per-ride sync-state and audit-log adapter (BE-58,
//! SYNC-02, SYNC-07, D-V4-11, ADR-0023).
//!
//! Reads and writes the three typed tables created by migration 21:
//!
//! * `sync_queue` — the work waiting for one ride at one destination. Mutable
//!   working state: `enqueue` inserts the row (and the `queued` state row) in
//!   one transaction; `mark_uploading` bumps `attempts` and marks the row
//!   `uploading`; `record_failure` records the failed attempt and its next
//!   attempt instant; `record_uploaded` and `record_conflict` drop the row.
//!   The query `due` returns only the rows with `next_attempt_at_ms IS NULL
//!   OR <= now_ms`, oldest `queued_at_ms` first.
//! * `ride_sync_state` — one row per (ride, destination) with the stored state
//!   word (`queued` / `uploading` / `synced` / `conflict` / `failed`), the
//!   remote id and upload instant (written once — a second `record_uploaded`
//!   changes nothing), the last HTTP status and the redacted error text, the
//!   `remote_missing` flag and the content hash.
//! * `sync_audit_log` — append-only. The migration's triggers refuse every
//!   UPDATE and DELETE; this adapter only ever inserts and selects.
//! * `ride_sync_conflicts` and `ride_sync_conflict_fields` (migration 23,
//!   BE-65, SYNC-05, D-V4-11) — the remote check's conflict record: one row
//!   per (ride, destination) with the reason, the detection instant and the
//!   athlete's resolution once closed, plus the insert-only field evidence
//!   (`field`, `local_value`, `remote_value`). The field table's UPDATE
//!   trigger aborts unconditionally and its DELETE trigger aborts while the
//!   ride carries no tombstone (migration 24, BE-67); the conflict row is
//!   written once per open conflict and resolved once.
//!
//! The confirmed delete (`RetentionPort::delete_ride`, BE-67, SYNC-13) clears
//! the ride's rows of all four working tables in its own transaction with the
//! tombstone; `forget_ride` is the runner's per-destination guard for a stale
//! queue row of a tombstoned ride.
//!
//! Every write is one SQLite transaction and answers only after commit
//! (ADR-0007, NFR-32/NFR-33). Every `error_text` is stored after
//! [`sb_ports::redact_credentials`] scrubbed credential material out of it
//! (D-V4-12). A corrupt stored word — an unknown state, actor, reason,
//! resolution, ride id or HTTP status out of range — is a loud, permanent
//! [`PortError::Store`], never a silent default (PLT-09).

use rusqlite::{OptionalExtension, Row, params};
use sb_domain::{ConflictResolution, RideId, SyncConflictField, SyncConflictReason, SyncState};
use sb_ports::{
    PortError, RideSyncRecord, SyncActor, SyncAuditEntry, SyncAuditLog, SyncConflictRecord,
    SyncDestination, SyncFailure, SyncJob, SyncQueuePort, redact_credentials,
};

use crate::db::{SqliteStore, db_error};

const SELECT_DUE: &str = "SELECT ride_id, destination, queued_at_ms, attempts, \
     next_attempt_at_ms, state, content_hash \
     FROM sync_queue WHERE destination = ?1 \
     AND state NOT IN ('synced', 'conflict') \
     AND (next_attempt_at_ms IS NULL OR next_attempt_at_ms <= ?2) \
     AND (state <> 'failed' OR next_attempt_at_ms IS NOT NULL) \
     ORDER BY queued_at_ms ASC, ride_id ASC";

const SELECT_QUEUE_ROW: &str = "SELECT ride_id, destination, queued_at_ms, attempts, \
     next_attempt_at_ms, state, content_hash \
     FROM sync_queue WHERE ride_id = ?1 AND destination = ?2";

const SELECT_QUEUE_ROWS: &str = "SELECT ride_id, destination, queued_at_ms, attempts, \
     next_attempt_at_ms, state, content_hash \
     FROM sync_queue WHERE destination = ?1 \
     ORDER BY queued_at_ms ASC, ride_id ASC";

const INSERT_QUEUE_ROW: &str = "INSERT OR IGNORE INTO sync_queue \
     (ride_id, destination, queued_at_ms, attempts, next_attempt_at_ms, state, content_hash) \
     VALUES (?1, ?2, ?3, 0, NULL, 'queued', ?4)";

const INSERT_STATE_ROW: &str = "INSERT INTO ride_sync_state \
     (ride_id, destination, state, content_hash, updated_at_ms) \
     VALUES (?1, ?2, 'queued', ?3, ?4) \
     ON CONFLICT (ride_id, destination) DO UPDATE SET \
     state = excluded.state, content_hash = excluded.content_hash, \
     updated_at_ms = excluded.updated_at_ms \
     WHERE ride_sync_state.state <> 'synced'";

const SELECT_STATE_ROW: &str = "SELECT ride_id, destination, state, remote_id, \
     uploaded_at_epoch_ms, content_hash, http_status, error_text, remote_missing, updated_at_ms \
     FROM ride_sync_state WHERE ride_id = ?1 AND destination = ?2";

const SELECT_SYNCED_BY_HASH: &str = "SELECT ride_id, destination, state, remote_id, \
     uploaded_at_epoch_ms, content_hash, http_status, error_text, remote_missing, updated_at_ms \
     FROM ride_sync_state WHERE destination = ?1 AND content_hash = ?2 AND state = 'synced' \
     AND ride_id <> ?3 AND remote_id IS NOT NULL \
     ORDER BY uploaded_at_epoch_ms ASC, ride_id ASC LIMIT 1";

const SELECT_AUDIT_ALL: &str = "SELECT ride_id, at_ms, destination, category, event, outcome, \
     http_status, error_text, actor FROM sync_audit_log ORDER BY id ASC";

const SELECT_AUDIT_BY_RIDE: &str = "SELECT ride_id, at_ms, destination, category, event, outcome, \
     http_status, error_text, actor FROM sync_audit_log WHERE ride_id = ?1 ORDER BY id ASC";

const INSERT_AUDIT_ROW: &str = "INSERT INTO sync_audit_log \
     (ride_id, at_ms, destination, category, event, outcome, http_status, error_text, actor) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";

const SELECT_SYNCED: &str = "SELECT ride_id, destination, state, remote_id, \
     uploaded_at_epoch_ms, content_hash, http_status, error_text, remote_missing, updated_at_ms \
     FROM ride_sync_state WHERE destination = ?1 AND state = 'synced' \
     AND remote_id IS NOT NULL ORDER BY ride_id ASC";

const SELECT_CONFLICT: &str = "SELECT ride_id, destination, reason, detected_at_ms, \
     resolved_at_ms, resolution FROM ride_sync_conflicts \
     WHERE ride_id = ?1 AND destination = ?2";

const SELECT_CONFLICT_FIELDS: &str = "SELECT field, local_value, remote_value \
     FROM ride_sync_conflict_fields WHERE ride_id = ?1 AND destination = ?2 \
     ORDER BY rowid ASC";

impl SyncQueuePort for SqliteStore {
    fn enqueue(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        queued_at_ms: i64,
        content_hash: &str,
    ) -> Result<(), PortError> {
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        let existing_state = tx
            .query_row(
                "SELECT state FROM ride_sync_state WHERE ride_id = ?1 AND destination = ?2",
                params![ride_id.as_str(), destination.word()],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        if existing_state.as_deref() == Some(SyncState::Synced.word()) {
            // A synced ride is never queued again (BE-63): the call changes
            // nothing.
            tx.commit().map_err(db_error)?;
            return Ok(());
        }
        let inserted = tx
            .execute(
                INSERT_QUEUE_ROW,
                params![
                    ride_id.as_str(),
                    destination.word(),
                    queued_at_ms,
                    content_hash
                ],
            )
            .map_err(db_error)?;
        if inserted == 0 {
            // Already queued: the original queued instant, attempts and wait
            // stay as they are, and the state row is not reset.
            tx.commit().map_err(db_error)?;
            return Ok(());
        }
        tx.execute(
            INSERT_STATE_ROW,
            params![
                ride_id.as_str(),
                destination.word(),
                content_hash,
                queued_at_ms
            ],
        )
        .map_err(db_error)?;
        stamp_upload(&tx, ride_id, destination, stamp.as_ref())?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn due(&self, destination: SyncDestination, now_ms: i64) -> Result<Vec<SyncJob>, PortError> {
        let mut stmt = self.conn().prepare(SELECT_DUE).map_err(db_error)?;
        let rows = stmt
            .query_map(params![destination.word(), now_ms], read_queue_row)
            .map_err(db_error)?;
        let mut jobs = Vec::new();
        for row in rows {
            jobs.push(queue_row_to_job(row.map_err(db_error)?)?);
        }
        Ok(jobs)
    }

    fn queue_rows(&self, destination: SyncDestination) -> Result<Vec<SyncJob>, PortError> {
        let mut stmt = self.conn().prepare(SELECT_QUEUE_ROWS).map_err(db_error)?;
        let rows = stmt
            .query_map(params![destination.word()], read_queue_row)
            .map_err(db_error)?;
        let mut jobs = Vec::new();
        for row in rows {
            jobs.push(queue_row_to_job(row.map_err(db_error)?)?);
        }
        Ok(jobs)
    }

    fn mark_uploading(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        attempt: u32,
        at_ms: i64,
    ) -> Result<(), PortError> {
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        let changed = tx
            .execute(
                "UPDATE sync_queue SET attempts = MAX(attempts + 1, ?3), state = 'uploading' \
                 WHERE ride_id = ?1 AND destination = ?2",
                params![ride_id.as_str(), destination.word(), i64::from(attempt)],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err(not_queued(ride_id, destination));
        }
        tx.execute(
            "INSERT INTO ride_sync_state (ride_id, destination, state, updated_at_ms) \
             VALUES (?1, ?2, 'uploading', ?3) \
             ON CONFLICT (ride_id, destination) DO UPDATE SET \
             state = 'uploading', updated_at_ms = excluded.updated_at_ms",
            params![ride_id.as_str(), destination.word(), at_ms],
        )
        .map_err(db_error)?;
        stamp_upload(&tx, ride_id, destination, stamp.as_ref())?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn record_uploaded(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        remote_id: &str,
        at_ms: i64,
    ) -> Result<(), PortError> {
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        let existing = tx
            .query_row(
                "SELECT state, remote_id, uploaded_at_epoch_ms FROM ride_sync_state \
                 WHERE ride_id = ?1 AND destination = ?2",
                params![ride_id.as_str(), destination.word()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, Option<i64>>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(db_error)?;
        if let Some((state, Some(_), _)) = &existing
            && state == SyncState::Synced.word()
        {
            // The remote id and the upload instant are written once
            // (D-V4-7): a repeat call changes nothing but drops a stale queue
            // row.
            tx.execute(
                "DELETE FROM sync_queue WHERE ride_id = ?1 AND destination = ?2",
                params![ride_id.as_str(), destination.word()],
            )
            .map_err(db_error)?;
            tx.commit().map_err(db_error)?;
            return Ok(());
        }
        // A manual re-sync whose answer names the same remote activity (the
        // all-dups answer of SYNC-08) keeps the upload instant of the first
        // upload; a new remote id (the `remoteMissing` repair, BE-64) is
        // recorded with its own instant (D-V4-7).
        let uploaded_at_epoch_ms = match &existing {
            Some((_, Some(existing_id), Some(existing_at))) if existing_id == remote_id => {
                *existing_at
            }
            _ => at_ms,
        };
        tx.execute(
            "DELETE FROM sync_queue WHERE ride_id = ?1 AND destination = ?2",
            params![ride_id.as_str(), destination.word()],
        )
        .map_err(db_error)?;
        tx.execute(
            "INSERT INTO ride_sync_state \
             (ride_id, destination, state, remote_id, uploaded_at_epoch_ms, error_text, \
              http_status, remote_missing, updated_at_ms) \
             VALUES (?1, ?2, 'synced', ?3, ?4, NULL, NULL, 0, ?5) \
             ON CONFLICT (ride_id, destination) DO UPDATE SET \
             state = 'synced', remote_id = excluded.remote_id, \
             uploaded_at_epoch_ms = excluded.uploaded_at_epoch_ms, error_text = NULL, \
             http_status = NULL, remote_missing = 0, \
             updated_at_ms = excluded.updated_at_ms",
            params![
                ride_id.as_str(),
                destination.word(),
                remote_id,
                uploaded_at_epoch_ms,
                at_ms
            ],
        )
        .map_err(db_error)?;
        stamp_upload(&tx, ride_id, destination, stamp.as_ref())?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn record_failure(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        failure: &SyncFailure<'_>,
    ) -> Result<(), PortError> {
        let scrubbed = failure.error_text.map(redact_credentials);
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        let changed = tx
            .execute(
                "UPDATE sync_queue SET attempts = ?3, next_attempt_at_ms = ?4, state = 'failed' \
                 WHERE ride_id = ?1 AND destination = ?2",
                params![
                    ride_id.as_str(),
                    destination.word(),
                    i64::from(failure.attempt),
                    failure.next_attempt_at_ms
                ],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err(not_queued(ride_id, destination));
        }
        tx.execute(
            "INSERT INTO ride_sync_state \
             (ride_id, destination, state, http_status, error_text, remote_missing, updated_at_ms) \
             VALUES (?1, ?2, 'failed', ?3, ?4, 0, ?5) \
             ON CONFLICT (ride_id, destination) DO UPDATE SET \
             state = 'failed', http_status = excluded.http_status, \
             error_text = excluded.error_text, remote_missing = 0, \
             updated_at_ms = excluded.updated_at_ms",
            params![
                ride_id.as_str(),
                destination.word(),
                failure.http_status.map(i64::from),
                scrubbed,
                failure.at_ms
            ],
        )
        .map_err(db_error)?;
        stamp_upload(&tx, ride_id, destination, stamp.as_ref())?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn record_auth_stop(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        attempt: u32,
        http_status: Option<u16>,
        error_text: Option<&str>,
        at_ms: i64,
    ) -> Result<(), PortError> {
        let scrubbed = error_text.map(redact_credentials);
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        // The queue row stays queued with no next attempt: the destination's
        // `rejected` credential stops the attempts, and replacing the key
        // resumes the same row (SYNC-09).
        let changed = tx
            .execute(
                "UPDATE sync_queue SET attempts = MAX(attempts, ?3), \
                 next_attempt_at_ms = NULL, state = 'queued' \
                 WHERE ride_id = ?1 AND destination = ?2",
                params![ride_id.as_str(), destination.word(), i64::from(attempt)],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err(not_queued(ride_id, destination));
        }
        tx.execute(
            "INSERT INTO ride_sync_state \
             (ride_id, destination, state, http_status, error_text, remote_missing, updated_at_ms) \
             VALUES (?1, ?2, 'queued', ?3, ?4, 0, ?5) \
             ON CONFLICT (ride_id, destination) DO UPDATE SET \
             state = 'queued', http_status = excluded.http_status, \
             error_text = excluded.error_text, remote_missing = 0, \
             updated_at_ms = excluded.updated_at_ms",
            params![
                ride_id.as_str(),
                destination.word(),
                http_status.map(i64::from),
                scrubbed,
                at_ms
            ],
        )
        .map_err(db_error)?;
        stamp_upload(&tx, ride_id, destination, stamp.as_ref())?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn record_conflict(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        reason: SyncConflictReason,
        fields: &[SyncConflictField],
        at_ms: i64,
    ) -> Result<(), PortError> {
        let remote_missing = i64::from(reason == SyncConflictReason::RemoteMissing);
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        let existing: Option<Option<i64>> = tx
            .query_row(
                "SELECT resolved_at_ms FROM ride_sync_conflicts \
                 WHERE ride_id = ?1 AND destination = ?2",
                params![ride_id.as_str(), destination.word()],
                |row| row.get::<_, Option<i64>>(0),
            )
            .optional()
            .map_err(db_error)?;
        if let Some(None) = existing {
            // An open conflict stands: it is written once per detection — the
            // first `detected_at_ms`, reason and field rows are kept and no
            // field row is duplicated.
            tx.commit().map_err(db_error)?;
            return Ok(());
        }
        tx.execute(
            "DELETE FROM sync_queue WHERE ride_id = ?1 AND destination = ?2",
            params![ride_id.as_str(), destination.word()],
        )
        .map_err(db_error)?;
        // No conflict row yet, or a resolved one replaced by a fresh detection.
        tx.execute(
            "INSERT INTO ride_sync_conflicts \
             (ride_id, destination, reason, detected_at_ms, resolved_at_ms, resolution) \
             VALUES (?1, ?2, ?3, ?4, NULL, NULL) \
             ON CONFLICT (ride_id, destination) DO UPDATE SET \
             reason = excluded.reason, detected_at_ms = excluded.detected_at_ms, \
             resolved_at_ms = NULL, resolution = NULL",
            params![ride_id.as_str(), destination.word(), reason.word(), at_ms],
        )
        .map_err(db_error)?;
        // The field rows are insert-only evidence (D-V4-11): a field already
        // recorded keeps its first values.
        for field in fields {
            tx.execute(
                "INSERT OR IGNORE INTO ride_sync_conflict_fields \
                 (ride_id, destination, field, local_value, remote_value) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    ride_id.as_str(),
                    destination.word(),
                    field.field,
                    field.local_value,
                    field.remote_value
                ],
            )
            .map_err(db_error)?;
        }
        tx.execute(
            "INSERT INTO ride_sync_state \
             (ride_id, destination, state, remote_missing, updated_at_ms) \
             VALUES (?1, ?2, 'conflict', ?3, ?4) \
             ON CONFLICT (ride_id, destination) DO UPDATE SET \
             state = 'conflict', remote_missing = excluded.remote_missing, \
             updated_at_ms = excluded.updated_at_ms",
            params![ride_id.as_str(), destination.word(), remote_missing, at_ms],
        )
        .map_err(db_error)?;
        stamp_upload(&tx, ride_id, destination, stamp.as_ref())?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn conflict(
        &self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<Option<SyncConflictRecord>, PortError> {
        let raw = self
            .conn()
            .query_row(
                SELECT_CONFLICT,
                params![ride_id.as_str(), destination.word()],
                read_conflict_row,
            )
            .optional()
            .map_err(db_error)?;
        let Some(raw) = raw else {
            return Ok(None);
        };
        let ride =
            RideId::new(raw.ride_id.as_str()).map_err(|_| corrupt("ride_id", &raw.ride_id))?;
        let destination = SyncDestination::from_word(&raw.destination)?;
        let reason =
            SyncConflictReason::parse(&raw.reason).ok_or_else(|| corrupt("reason", &raw.reason))?;
        let resolution = raw
            .resolution
            .as_deref()
            .map(|word| ConflictResolution::parse(word).ok_or_else(|| corrupt("resolution", word)))
            .transpose()?;
        if raw.resolved_at_ms.is_none() != resolution.is_none() {
            return Err(corrupt(
                "resolution",
                format!(
                    "resolved_at_ms {:?} with resolution {:?}",
                    raw.resolved_at_ms, resolution
                ),
            ));
        }
        let mut stmt = self
            .conn()
            .prepare(SELECT_CONFLICT_FIELDS)
            .map_err(db_error)?;
        let rows = stmt
            .query_map(params![ride_id.as_str(), destination.word()], |row| {
                Ok(SyncConflictField {
                    field: row.get(0)?,
                    local_value: row.get(1)?,
                    remote_value: row.get(2)?,
                })
            })
            .map_err(db_error)?;
        let mut fields = Vec::new();
        for row in rows {
            fields.push(row.map_err(db_error)?);
        }
        Ok(Some(SyncConflictRecord {
            ride_id: ride,
            destination,
            reason,
            fields,
            detected_at_ms: raw.detected_at_ms,
            resolved_at_ms: raw.resolved_at_ms,
            resolution,
        }))
    }

    fn resolve_conflict_row(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        choice: ConflictResolution,
        at_ms: i64,
    ) -> Result<(), PortError> {
        let tx = self.write_tx().map_err(db_error)?;
        let changed = tx
            .execute(
                "UPDATE ride_sync_conflicts SET resolved_at_ms = ?3, resolution = ?4 \
                 WHERE ride_id = ?1 AND destination = ?2 AND resolved_at_ms IS NULL",
                params![ride_id.as_str(), destination.word(), at_ms, choice.word()],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err(PortError::Store(format!(
                "sync conflicts: ride {ride_id} has no open conflict for {}",
                destination.word()
            )));
        }
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn apply_conflict_resolution(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        choice: ConflictResolution,
        at_ms: i64,
    ) -> Result<(), PortError> {
        let tx = self.write_tx().map_err(db_error)?;
        // One transaction for the decision and the state it settles: a
        // refused or failed state move rolls the conflict resolution back.
        let changed = tx
            .execute(
                "UPDATE ride_sync_conflicts SET resolved_at_ms = ?3, resolution = ?4 \
                 WHERE ride_id = ?1 AND destination = ?2 AND resolved_at_ms IS NULL",
                params![ride_id.as_str(), destination.word(), at_ms, choice.word()],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err(PortError::Store(format!(
                "sync conflicts: ride {ride_id} has no open conflict for {}",
                destination.word()
            )));
        }
        match choice {
            ConflictResolution::KeepLocal | ConflictResolution::KeepRemoteMetadata => {
                // Local stays authoritative and the ride returns to `synced`
                // with its existing remote id and upload instant (D-V4-7);
                // `remote_missing` stays as stored so a `remoteMissing`
                // conflict keeps the marker while local stands (BE-66).
                let changed = tx
                    .execute(
                        "UPDATE ride_sync_state SET state = 'synced', http_status = NULL, \
                         error_text = NULL, updated_at_ms = ?3 \
                         WHERE ride_id = ?1 AND destination = ?2",
                        params![ride_id.as_str(), destination.word(), at_ms],
                    )
                    .map_err(db_error)?;
                if changed == 0 {
                    return Err(PortError::Store(format!(
                        "sync conflicts: ride {ride_id} has no sync state row to settle for {}",
                        destination.word()
                    )));
                }
                tx.execute(
                    "DELETE FROM sync_queue WHERE ride_id = ?1 AND destination = ?2",
                    params![ride_id.as_str(), destination.word()],
                )
                .map_err(db_error)?;
            }
            ConflictResolution::Detach => {
                // Drop the link to the remote copy: the state row (and with it
                // the remote id and upload instant) and any queue row go, so
                // the ride reads `localOnly` and only a manual repair queues
                // it again.
                tx.execute(
                    "DELETE FROM sync_queue WHERE ride_id = ?1 AND destination = ?2",
                    params![ride_id.as_str(), destination.word()],
                )
                .map_err(db_error)?;
                tx.execute(
                    "DELETE FROM ride_sync_state WHERE ride_id = ?1 AND destination = ?2",
                    params![ride_id.as_str(), destination.word()],
                )
                .map_err(db_error)?;
            }
        }
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn conflict_count(&self, destination: SyncDestination) -> Result<u32, PortError> {
        let count: i64 = self
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM ride_sync_state s \
                 JOIN ride_sync_conflicts c \
                 ON c.ride_id = s.ride_id AND c.destination = s.destination \
                 WHERE s.destination = ?1 AND s.state = 'conflict' \
                 AND c.resolved_at_ms IS NULL",
                params![destination.word()],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        u32::try_from(count).map_err(|_| corrupt("ride_sync_conflicts count", count))
    }

    fn synced_rides(&self, destination: SyncDestination) -> Result<Vec<RideSyncRecord>, PortError> {
        let mut stmt = self.conn().prepare(SELECT_SYNCED).map_err(db_error)?;
        let rows = stmt
            .query_map(params![destination.word()], read_state_row)
            .map_err(db_error)?;
        let mut rides = Vec::new();
        for row in rows {
            rides.push(state_row_to_record(row.map_err(db_error)?)?);
        }
        Ok(rides)
    }

    fn queue_row(
        &self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<Option<SyncJob>, PortError> {
        let raw = self
            .conn()
            .query_row(
                SELECT_QUEUE_ROW,
                params![ride_id.as_str(), destination.word()],
                read_queue_row,
            )
            .optional()
            .map_err(db_error)?;
        raw.map(queue_row_to_job).transpose()
    }

    fn ride_state(
        &self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<Option<RideSyncRecord>, PortError> {
        let raw = self
            .conn()
            .query_row(
                SELECT_STATE_ROW,
                params![ride_id.as_str(), destination.word()],
                read_state_row,
            )
            .optional()
            .map_err(db_error)?;
        raw.map(state_row_to_record).transpose()
    }

    fn pending_count(&self, destination: SyncDestination) -> Result<u32, PortError> {
        let count: i64 = self
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM sync_queue WHERE destination = ?1",
                params![destination.word()],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        u32::try_from(count).map_err(|_| corrupt("sync_queue count", count))
    }

    fn clear_queue_row(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<(), PortError> {
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "DELETE FROM sync_queue WHERE ride_id = ?1 AND destination = ?2",
            params![ride_id.as_str(), destination.word()],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn forget_ride(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<(), PortError> {
        let tx = self.write_tx().map_err(db_error)?;
        for statement in [
            "DELETE FROM sync_queue WHERE ride_id = ?1 AND destination = ?2",
            "DELETE FROM ride_sync_state WHERE ride_id = ?1 AND destination = ?2",
            "DELETE FROM ride_sync_conflicts WHERE ride_id = ?1 AND destination = ?2",
            "DELETE FROM ride_sync_conflict_fields WHERE ride_id = ?1 AND destination = ?2",
        ] {
            tx.execute(statement, params![ride_id.as_str(), destination.word()])
                .map_err(db_error)?;
        }
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn reset_for_repair(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        queued_at_ms: i64,
        content_hash: &str,
        at_ms: i64,
    ) -> Result<(), PortError> {
        let tx = self.write_tx().map_err(db_error)?;
        // The queue row goes back to `queued` with zero attempts and no wait
        // (D-V4-10); an existing row keeps its original `queued_at_ms`.
        tx.execute(
            "INSERT INTO sync_queue \
             (ride_id, destination, queued_at_ms, attempts, next_attempt_at_ms, state, content_hash) \
             VALUES (?1, ?2, ?3, 0, NULL, 'queued', ?4) \
             ON CONFLICT (ride_id, destination) DO UPDATE SET \
             attempts = 0, next_attempt_at_ms = NULL, state = 'queued', \
             content_hash = excluded.content_hash",
            params![
                ride_id.as_str(),
                destination.word(),
                queued_at_ms,
                content_hash
            ],
        )
        .map_err(db_error)?;
        // The per-ride state row is `queued` with the last attempt's facts
        // cleared; the remote id and the upload instant stay so a re-sync of
        // the same remote activity keeps its first upload instant (D-V4-7).
        tx.execute(
            "INSERT INTO ride_sync_state \
             (ride_id, destination, state, content_hash, http_status, error_text, \
              remote_missing, updated_at_ms) \
             VALUES (?1, ?2, 'queued', ?3, NULL, NULL, 0, ?4) \
             ON CONFLICT (ride_id, destination) DO UPDATE SET \
             state = 'queued', content_hash = excluded.content_hash, \
             http_status = NULL, error_text = NULL, remote_missing = 0, \
             updated_at_ms = excluded.updated_at_ms",
            params![ride_id.as_str(), destination.word(), content_hash, at_ms],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn synced_with_content_hash(
        &self,
        destination: SyncDestination,
        content_hash: &str,
        excluding: &RideId,
    ) -> Result<Option<RideSyncRecord>, PortError> {
        let raw = self
            .conn()
            .query_row(
                SELECT_SYNCED_BY_HASH,
                params![destination.word(), content_hash, excluding.as_str()],
                read_state_row,
            )
            .optional()
            .map_err(db_error)?;
        raw.map(state_row_to_record).transpose()
    }

    fn audit_append(&mut self, entry: &SyncAuditEntry) -> Result<(), PortError> {
        let scrubbed = entry.error_text.as_deref().map(redact_credentials);
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            INSERT_AUDIT_ROW,
            params![
                entry.ride_id.as_ref().map(RideId::as_str),
                entry.at_ms,
                entry.destination.word(),
                entry.category,
                entry.event,
                entry.outcome,
                entry.http_status.map(i64::from),
                scrubbed,
                entry.actor.word()
            ],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn audit_read(&self, ride_id: Option<&RideId>) -> Result<SyncAuditLog, PortError> {
        let total: i64 = self
            .conn()
            .query_row("SELECT COUNT(*) FROM sync_audit_log", [], |row| row.get(0))
            .map_err(db_error)?;
        let total_count =
            u32::try_from(total).map_err(|_| corrupt("sync_audit_log count", total))?;
        let mut entries = Vec::new();
        match ride_id {
            Some(ride) => {
                let mut stmt = self
                    .conn()
                    .prepare(SELECT_AUDIT_BY_RIDE)
                    .map_err(db_error)?;
                let rows = stmt
                    .query_map(params![ride.as_str()], read_audit_row)
                    .map_err(db_error)?;
                for row in rows {
                    entries.push(audit_row_to_entry(row.map_err(db_error)?)?);
                }
            }
            None => {
                let mut stmt = self.conn().prepare(SELECT_AUDIT_ALL).map_err(db_error)?;
                let rows = stmt.query_map([], read_audit_row).map_err(db_error)?;
                for row in rows {
                    entries.push(audit_row_to_entry(row.map_err(db_error)?)?);
                }
            }
        }
        Ok(SyncAuditLog {
            entries,
            total_count,
        })
    }
}

/// One raw queue row read from SQLite, before the words are validated.
struct RawQueueRow {
    ride_id: String,
    destination: String,
    queued_at_ms: i64,
    attempts: i64,
    next_attempt_at_ms: Option<i64>,
    state: String,
    content_hash: String,
}

fn read_queue_row(row: &Row<'_>) -> rusqlite::Result<RawQueueRow> {
    Ok(RawQueueRow {
        ride_id: row.get(0)?,
        destination: row.get(1)?,
        queued_at_ms: row.get(2)?,
        attempts: row.get(3)?,
        next_attempt_at_ms: row.get(4)?,
        state: row.get(5)?,
        content_hash: row.get(6)?,
    })
}

fn queue_row_to_job(raw: RawQueueRow) -> Result<SyncJob, PortError> {
    let ride_id = ride_id(&raw.ride_id)?;
    let destination = SyncDestination::from_word(&raw.destination)?;
    let state = SyncState::parse(&raw.state).ok_or_else(|| corrupt("state", &raw.state))?;
    let attempts = u32::try_from(raw.attempts).map_err(|_| corrupt("attempts", raw.attempts))?;
    Ok(SyncJob {
        ride_id,
        destination,
        queued_at_ms: raw.queued_at_ms,
        attempts,
        next_attempt_at_ms: raw.next_attempt_at_ms,
        state,
        content_hash: raw.content_hash,
    })
}

/// One raw per-ride state row read from SQLite, before the words are validated.
struct RawStateRow {
    ride_id: String,
    destination: String,
    state: String,
    remote_id: Option<String>,
    uploaded_at_epoch_ms: Option<i64>,
    content_hash: Option<String>,
    http_status: Option<i64>,
    error_text: Option<String>,
    remote_missing: i64,
    updated_at_ms: i64,
}

fn read_state_row(row: &Row<'_>) -> rusqlite::Result<RawStateRow> {
    Ok(RawStateRow {
        ride_id: row.get(0)?,
        destination: row.get(1)?,
        state: row.get(2)?,
        remote_id: row.get(3)?,
        uploaded_at_epoch_ms: row.get(4)?,
        content_hash: row.get(5)?,
        http_status: row.get(6)?,
        error_text: row.get(7)?,
        remote_missing: row.get(8)?,
        updated_at_ms: row.get(9)?,
    })
}

fn state_row_to_record(raw: RawStateRow) -> Result<RideSyncRecord, PortError> {
    let ride = ride_id(&raw.ride_id)?;
    let destination = SyncDestination::from_word(&raw.destination)?;
    let state = SyncState::parse(&raw.state).ok_or_else(|| corrupt("state", &raw.state))?;
    let http_status = http_status(raw.http_status)?;
    let remote_missing = match raw.remote_missing {
        0 => false,
        1 => true,
        other => return Err(corrupt("remote_missing", other)),
    };
    Ok(RideSyncRecord {
        ride_id: ride,
        destination,
        state,
        remote_id: raw.remote_id,
        uploaded_at_epoch_ms: raw.uploaded_at_epoch_ms,
        content_hash: raw.content_hash,
        http_status,
        error_text: raw.error_text,
        remote_missing,
        updated_at_ms: raw.updated_at_ms,
    })
}

/// One raw conflict row read from SQLite, before the words are validated.
struct RawConflictRow {
    ride_id: String,
    destination: String,
    reason: String,
    detected_at_ms: i64,
    resolved_at_ms: Option<i64>,
    resolution: Option<String>,
}

fn read_conflict_row(row: &Row<'_>) -> rusqlite::Result<RawConflictRow> {
    Ok(RawConflictRow {
        ride_id: row.get(0)?,
        destination: row.get(1)?,
        reason: row.get(2)?,
        detected_at_ms: row.get(3)?,
        resolved_at_ms: row.get(4)?,
        resolution: row.get(5)?,
    })
}

/// One raw audit row read from SQLite, before the words are validated.
struct RawAuditRow {
    ride_id: Option<String>,
    at_ms: i64,
    destination: String,
    category: String,
    event: String,
    outcome: String,
    http_status: Option<i64>,
    error_text: Option<String>,
    actor: String,
}

fn read_audit_row(row: &Row<'_>) -> rusqlite::Result<RawAuditRow> {
    Ok(RawAuditRow {
        ride_id: row.get(0)?,
        at_ms: row.get(1)?,
        destination: row.get(2)?,
        category: row.get(3)?,
        event: row.get(4)?,
        outcome: row.get(5)?,
        http_status: row.get(6)?,
        error_text: row.get(7)?,
        actor: row.get(8)?,
    })
}

fn audit_row_to_entry(raw: RawAuditRow) -> Result<SyncAuditEntry, PortError> {
    let ride_id = raw.ride_id.as_deref().map(ride_id).transpose()?;
    let destination = SyncDestination::from_word(&raw.destination)?;
    let actor = SyncActor::from_word(&raw.actor)?;
    Ok(SyncAuditEntry {
        ride_id,
        at_ms: raw.at_ms,
        destination,
        category: raw.category,
        event: raw.event,
        outcome: raw.outcome,
        http_status: http_status(raw.http_status)?,
        error_text: raw.error_text,
        actor,
    })
}

/// Read one stored ride id; an empty stored id is corrupt.
fn ride_id(raw: &str) -> Result<RideId, PortError> {
    RideId::new(raw).map_err(|_| corrupt("ride_id", raw))
}

/// Read one stored HTTP status; out of the 100–599 range is corrupt.
fn http_status(raw: Option<i64>) -> Result<Option<u16>, PortError> {
    raw.map(|code| {
        u16::try_from(code)
            .ok()
            .filter(|code| (100..=599).contains(code))
            .ok_or_else(|| corrupt("http_status", code))
    })
    .transpose()
}

/// Stamp the converged upload state of one `(ride, destination)` inside the
/// open transaction — only when this device owns the destination (plan §10.7:
/// a non-owner never stamps an `upload` record).
fn stamp_upload(
    tx: &rusqlite::Transaction<'_>,
    ride_id: &RideId,
    destination: SyncDestination,
    hlc: Option<&sb_ports::Hlc>,
) -> Result<(), PortError> {
    if let Some(hlc) = hlc {
        crate::link_state::stamp_upload_in(tx, ride_id.as_str(), destination.word(), hlc)?;
    }
    Ok(())
}

/// The loud refusal of a write that needs a queue row which does not exist.
fn not_queued(ride_id: &RideId, destination: SyncDestination) -> PortError {
    PortError::Store(format!(
        "sync queue: ride {ride_id} has no queue row for {}",
        destination.word()
    ))
}

/// A corrupt stored value is a loud, permanent store error (PLT-09).
fn corrupt(column: &str, value: impl std::fmt::Display) -> PortError {
    PortError::Store(format!("corrupt sync row: {column} {value}"))
}
