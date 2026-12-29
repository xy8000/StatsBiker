//! The sync-queue double and the shared `SyncQueuePort` contract (BE-58,
//! SYNC-02, SYNC-07, D-V4-11).
//!
//! [`sync_queue_port_contract`] is the suite every adapter runs against its
//! real store (the SQLite adapter calls it from `tests/sync_queue_sqlite.rs`);
//! the test at the bottom runs the same suite against
//! [`InMemorySyncQueue`], so the double and the adapter cannot drift apart
//! without failing a test. The double mirrors the SQLite adapter's semantics:
//! one queue row per (ride, destination), the per-ride state row, the
//! append-only audit log, the conflict record (`ride_sync_conflicts` and its
//! insert-only field rows, BE-65), the `redact_credentials` scrub on every
//! stored error text and the same loud `PortError::Store` refusals.

use std::collections::HashMap;

use sb_domain::{ConflictResolution, RideId, SyncConflictField, SyncConflictReason, SyncState};
use sb_ports::{
    PortError, RideSyncRecord, SyncActor, SyncAuditEntry, SyncAuditLog, SyncConflictRecord,
    SyncDestination, SyncFailure, SyncJob, SyncQueuePort, redact_credentials,
};

use crate::InMemoryLog;

/// In-memory `SyncQueuePort` double, with no I/O.
#[derive(Debug, Default, Clone)]
pub struct InMemorySyncQueue {
    queue: HashMap<(RideId, SyncDestination), SyncJob>,
    states: HashMap<(RideId, SyncDestination), RideSyncRecord>,
    audit: Vec<SyncAuditEntry>,
    conflicts: HashMap<(RideId, SyncDestination), StoredConflict>,
}

/// The double's one conflict row: reason, detection, resolution and the
/// insert-only field evidence in the order the fields were first recorded.
#[derive(Debug, Clone)]
struct StoredConflict {
    reason: SyncConflictReason,
    detected_at_ms: i64,
    resolved_at_ms: Option<i64>,
    resolution: Option<ConflictResolution>,
    fields: Vec<SyncConflictField>,
}

impl InMemorySyncQueue {
    pub fn new() -> Self {
        Self::default()
    }

    fn key(ride_id: &RideId, destination: SyncDestination) -> (RideId, SyncDestination) {
        (ride_id.clone(), destination)
    }

    /// Drop every working sync row of `ride` across destinations (BE-67,
    /// SYNC-13): the queue rows, the per-ride states and the conflict rows —
    /// used by the in-memory `RetentionPort::delete_ride` so the double
    /// mirrors the SQLite confirmed delete's same-transaction cleanup. The
    /// audit rows stay.
    pub fn clear_ride_rows(&mut self, ride: &RideId) {
        self.queue.retain(|(id, _), _| id != ride);
        self.states.retain(|(id, _), _| id != ride);
        self.conflicts.retain(|(id, _), _| id != ride);
    }

    /// Drop every row of `ride` in the double, the audit rows included: the
    /// SYNC-18 discard leaves no trace, so the double mirrors the SQLite
    /// discard transaction (no queue, state, conflict or audit row stays).
    pub fn discard_ride_rows(&mut self, ride: &RideId) {
        self.clear_ride_rows(ride);
        self.audit
            .retain(|entry| entry.ride_id.as_ref() != Some(ride));
    }
}

impl SyncQueuePort for InMemorySyncQueue {
    fn enqueue(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        queued_at_ms: i64,
        content_hash: &str,
    ) -> Result<(), PortError> {
        let key = Self::key(ride_id, destination);
        if self
            .states
            .get(&key)
            .is_some_and(|record| record.state == SyncState::Synced)
        {
            // A synced ride is never queued again (BE-63): the call changes
            // nothing.
            return Ok(());
        }
        if self.queue.contains_key(&key) {
            return Ok(());
        }
        self.queue.insert(
            key.clone(),
            SyncJob {
                ride_id: ride_id.clone(),
                destination,
                queued_at_ms,
                attempts: 0,
                next_attempt_at_ms: None,
                state: SyncState::Queued,
                content_hash: content_hash.to_string(),
            },
        );
        self.states
            .entry(key)
            .and_modify(|record| {
                if record.state != SyncState::Synced {
                    record.state = SyncState::Queued;
                    record.content_hash = Some(content_hash.to_string());
                    record.updated_at_ms = queued_at_ms;
                }
            })
            .or_insert_with(|| RideSyncRecord {
                ride_id: ride_id.clone(),
                destination,
                state: SyncState::Queued,
                remote_id: None,
                uploaded_at_epoch_ms: None,
                content_hash: Some(content_hash.to_string()),
                http_status: None,
                error_text: None,
                remote_missing: false,
                updated_at_ms: queued_at_ms,
            });
        Ok(())
    }

    fn due(&self, destination: SyncDestination, now_ms: i64) -> Result<Vec<SyncJob>, PortError> {
        let mut jobs: Vec<SyncJob> = self
            .queue
            .values()
            .filter(|job| {
                job.destination == destination
                    && job.state != SyncState::Synced
                    && job.state != SyncState::Conflict
                    && job.next_attempt_at_ms.is_none_or(|next| next <= now_ms)
                    && (job.state != SyncState::Failed || job.next_attempt_at_ms.is_some())
            })
            .cloned()
            .collect();
        jobs.sort_by(|a, b| {
            (a.queued_at_ms, a.ride_id.as_str()).cmp(&(b.queued_at_ms, b.ride_id.as_str()))
        });
        Ok(jobs)
    }

    fn mark_uploading(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        attempt: u32,
        at_ms: i64,
    ) -> Result<(), PortError> {
        let key = Self::key(ride_id, destination);
        let Some(job) = self.queue.get_mut(&key) else {
            return Err(not_queued(ride_id, destination));
        };
        job.attempts = job.attempts.saturating_add(1).max(attempt);
        job.state = SyncState::Uploading;
        match self.states.get_mut(&key) {
            Some(record) => {
                record.state = SyncState::Uploading;
                record.updated_at_ms = at_ms;
            }
            None => {
                self.states.insert(
                    key,
                    RideSyncRecord {
                        ride_id: ride_id.clone(),
                        destination,
                        state: SyncState::Uploading,
                        remote_id: None,
                        uploaded_at_epoch_ms: None,
                        content_hash: None,
                        http_status: None,
                        error_text: None,
                        remote_missing: false,
                        updated_at_ms: at_ms,
                    },
                );
            }
        }
        Ok(())
    }

    fn record_uploaded(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        remote_id: &str,
        at_ms: i64,
    ) -> Result<(), PortError> {
        let key = Self::key(ride_id, destination);
        if let Some(record) = self.states.get(&key)
            && record.state == SyncState::Synced
            && record.remote_id.is_some()
        {
            // The remote id and the upload instant are written once; a stale
            // queue row is still dropped.
            self.queue.remove(&key);
            return Ok(());
        }
        // A manual re-sync whose answer names the same remote activity keeps
        // the upload instant of the first upload; a new remote id (the
        // `remoteMissing` repair, BE-64) is recorded with its own instant.
        let uploaded_at_epoch_ms = match self.states.get(&key) {
            Some(record)
                if record.remote_id.as_deref() == Some(remote_id)
                    && record.uploaded_at_epoch_ms.is_some() =>
            {
                record.uploaded_at_epoch_ms
            }
            _ => Some(at_ms),
        };
        self.queue.remove(&key);
        self.states
            .entry(key)
            .and_modify(|record| {
                record.state = SyncState::Synced;
                record.remote_id = Some(remote_id.to_string());
                record.uploaded_at_epoch_ms = uploaded_at_epoch_ms;
                record.http_status = None;
                record.error_text = None;
                record.remote_missing = false;
                record.updated_at_ms = at_ms;
            })
            .or_insert_with(|| RideSyncRecord {
                ride_id: ride_id.clone(),
                destination,
                state: SyncState::Synced,
                remote_id: Some(remote_id.to_string()),
                uploaded_at_epoch_ms,
                content_hash: None,
                http_status: None,
                error_text: None,
                remote_missing: false,
                updated_at_ms: at_ms,
            });
        Ok(())
    }

    fn record_failure(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        failure: &SyncFailure<'_>,
    ) -> Result<(), PortError> {
        let key = Self::key(ride_id, destination);
        let scrubbed = failure.error_text.map(redact_credentials);
        let Some(job) = self.queue.get_mut(&key) else {
            return Err(not_queued(ride_id, destination));
        };
        job.attempts = failure.attempt;
        job.next_attempt_at_ms = failure.next_attempt_at_ms;
        job.state = SyncState::Failed;
        self.states
            .entry(key)
            .and_modify(|record| {
                record.state = SyncState::Failed;
                record.http_status = failure.http_status;
                record.error_text = scrubbed.clone();
                record.remote_missing = false;
                record.updated_at_ms = failure.at_ms;
            })
            .or_insert_with(|| RideSyncRecord {
                ride_id: ride_id.clone(),
                destination,
                state: SyncState::Failed,
                remote_id: None,
                uploaded_at_epoch_ms: None,
                content_hash: None,
                http_status: failure.http_status,
                error_text: scrubbed,
                remote_missing: false,
                updated_at_ms: failure.at_ms,
            });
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
        let key = Self::key(ride_id, destination);
        let scrubbed = error_text.map(redact_credentials);
        let Some(job) = self.queue.get_mut(&key) else {
            return Err(not_queued(ride_id, destination));
        };
        job.attempts = job.attempts.max(attempt);
        job.next_attempt_at_ms = None;
        job.state = SyncState::Queued;
        self.states
            .entry(key)
            .and_modify(|record| {
                record.state = SyncState::Queued;
                record.http_status = http_status;
                record.error_text = scrubbed.clone();
                record.remote_missing = false;
                record.updated_at_ms = at_ms;
            })
            .or_insert_with(|| RideSyncRecord {
                ride_id: ride_id.clone(),
                destination,
                state: SyncState::Queued,
                remote_id: None,
                uploaded_at_epoch_ms: None,
                content_hash: None,
                http_status,
                error_text: scrubbed,
                remote_missing: false,
                updated_at_ms: at_ms,
            });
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
        let key = Self::key(ride_id, destination);
        if self
            .conflicts
            .get(&key)
            .is_some_and(|existing| existing.resolved_at_ms.is_none())
        {
            // An open conflict stands: the first detection's reason, instant
            // and fields are kept and no field row is duplicated.
            return Ok(());
        }
        // The field rows are insert-only evidence: a field already recorded
        // keeps its first values and the new fields follow in order.
        let stored_fields = match self.conflicts.get(&key) {
            Some(existing) => {
                let mut merged = existing.fields.clone();
                for field in fields {
                    if !merged.iter().any(|known| known.field == field.field) {
                        merged.push(field.clone());
                    }
                }
                merged
            }
            None => fields.to_vec(),
        };
        self.conflicts.insert(
            key.clone(),
            StoredConflict {
                reason,
                detected_at_ms: at_ms,
                resolved_at_ms: None,
                resolution: None,
                fields: stored_fields,
            },
        );
        self.queue.remove(&key);
        let remote_missing = reason == SyncConflictReason::RemoteMissing;
        self.states
            .entry(key)
            .and_modify(|record| {
                record.state = SyncState::Conflict;
                record.remote_missing = remote_missing;
                record.updated_at_ms = at_ms;
            })
            .or_insert_with(|| RideSyncRecord {
                ride_id: ride_id.clone(),
                destination,
                state: SyncState::Conflict,
                remote_id: None,
                uploaded_at_epoch_ms: None,
                content_hash: None,
                http_status: None,
                error_text: None,
                remote_missing,
                updated_at_ms: at_ms,
            });
        Ok(())
    }

    fn conflict(
        &self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<Option<SyncConflictRecord>, PortError> {
        let key = Self::key(ride_id, destination);
        Ok(self.conflicts.get(&key).map(|stored| SyncConflictRecord {
            ride_id: ride_id.clone(),
            destination,
            reason: stored.reason,
            fields: stored.fields.clone(),
            detected_at_ms: stored.detected_at_ms,
            resolved_at_ms: stored.resolved_at_ms,
            resolution: stored.resolution,
        }))
    }

    fn resolve_conflict_row(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        choice: ConflictResolution,
        at_ms: i64,
    ) -> Result<(), PortError> {
        let key = Self::key(ride_id, destination);
        let Some(stored) = self.conflicts.get_mut(&key) else {
            return Err(no_open_conflict(ride_id, destination));
        };
        if stored.resolved_at_ms.is_some() {
            return Err(no_open_conflict(ride_id, destination));
        }
        stored.resolved_at_ms = Some(at_ms);
        stored.resolution = Some(choice);
        Ok(())
    }

    fn apply_conflict_resolution(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        choice: ConflictResolution,
        at_ms: i64,
    ) -> Result<(), PortError> {
        let key = Self::key(ride_id, destination);
        // Validate everything before touching the double, so a refused call
        // changes nothing (the SQLite transaction rolls back the same way).
        let Some(stored) = self.conflicts.get(&key) else {
            return Err(no_open_conflict(ride_id, destination));
        };
        if stored.resolved_at_ms.is_some() {
            return Err(no_open_conflict(ride_id, destination));
        }
        if choice != ConflictResolution::Detach && !self.states.contains_key(&key) {
            return Err(PortError::Store(format!(
                "sync conflicts: ride {ride_id} has no sync state row to settle for {}",
                destination.word()
            )));
        }
        if let Some(stored) = self.conflicts.get_mut(&key) {
            stored.resolved_at_ms = Some(at_ms);
            stored.resolution = Some(choice);
        }
        match choice {
            ConflictResolution::KeepLocal | ConflictResolution::KeepRemoteMetadata => {
                self.queue.remove(&key);
                if let Some(state) = self.states.get_mut(&key) {
                    state.state = SyncState::Synced;
                    state.http_status = None;
                    state.error_text = None;
                    state.updated_at_ms = at_ms;
                }
            }
            ConflictResolution::Detach => {
                self.queue.remove(&key);
                self.states.remove(&key);
            }
        }
        Ok(())
    }

    fn conflict_count(&self, destination: SyncDestination) -> Result<u32, PortError> {
        let count = self
            .conflicts
            .iter()
            .filter(|((ride_id, conflict_destination), stored)| {
                *conflict_destination == destination
                    && stored.resolved_at_ms.is_none()
                    && self
                        .states
                        .get(&Self::key(ride_id, destination))
                        .is_some_and(|state| state.state == SyncState::Conflict)
            })
            .count();
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    fn synced_rides(&self, destination: SyncDestination) -> Result<Vec<RideSyncRecord>, PortError> {
        let mut rides: Vec<RideSyncRecord> = self
            .states
            .values()
            .filter(|record| {
                record.destination == destination
                    && record.state == SyncState::Synced
                    && record.remote_id.is_some()
            })
            .cloned()
            .collect();
        rides.sort_by(|a, b| a.ride_id.as_str().cmp(b.ride_id.as_str()));
        Ok(rides)
    }

    fn queue_row(
        &self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<Option<SyncJob>, PortError> {
        Ok(self.queue.get(&Self::key(ride_id, destination)).cloned())
    }

    fn queue_rows(&self, destination: SyncDestination) -> Result<Vec<SyncJob>, PortError> {
        let mut rows: Vec<SyncJob> = self
            .queue
            .values()
            .filter(|job| job.destination == destination)
            .cloned()
            .collect();
        rows.sort_by(|a, b| {
            a.queued_at_ms
                .cmp(&b.queued_at_ms)
                .then_with(|| a.ride_id.as_str().cmp(b.ride_id.as_str()))
        });
        Ok(rows)
    }

    fn ride_state(
        &self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<Option<RideSyncRecord>, PortError> {
        Ok(self.states.get(&Self::key(ride_id, destination)).cloned())
    }

    fn pending_count(&self, destination: SyncDestination) -> Result<u32, PortError> {
        let count = self
            .queue
            .values()
            .filter(|job| job.destination == destination)
            .count();
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    fn clear_queue_row(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<(), PortError> {
        self.queue.remove(&Self::key(ride_id, destination));
        Ok(())
    }

    fn forget_ride(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<(), PortError> {
        let key = Self::key(ride_id, destination);
        self.queue.remove(&key);
        self.states.remove(&key);
        self.conflicts.remove(&key);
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
        let key = Self::key(ride_id, destination);
        match self.queue.get_mut(&key) {
            Some(job) => {
                job.attempts = 0;
                job.next_attempt_at_ms = None;
                job.state = SyncState::Queued;
                job.content_hash = content_hash.to_string();
            }
            None => {
                self.queue.insert(
                    key.clone(),
                    SyncJob {
                        ride_id: ride_id.clone(),
                        destination,
                        queued_at_ms,
                        attempts: 0,
                        next_attempt_at_ms: None,
                        state: SyncState::Queued,
                        content_hash: content_hash.to_string(),
                    },
                );
            }
        }
        self.states
            .entry(key)
            .and_modify(|record| {
                record.state = SyncState::Queued;
                record.content_hash = Some(content_hash.to_string());
                record.http_status = None;
                record.error_text = None;
                record.remote_missing = false;
                record.updated_at_ms = at_ms;
            })
            .or_insert_with(|| RideSyncRecord {
                ride_id: ride_id.clone(),
                destination,
                state: SyncState::Queued,
                remote_id: None,
                uploaded_at_epoch_ms: None,
                content_hash: Some(content_hash.to_string()),
                http_status: None,
                error_text: None,
                remote_missing: false,
                updated_at_ms: at_ms,
            });
        Ok(())
    }

    fn synced_with_content_hash(
        &self,
        destination: SyncDestination,
        content_hash: &str,
        excluding: &RideId,
    ) -> Result<Option<RideSyncRecord>, PortError> {
        let mut matches: Vec<&RideSyncRecord> = self
            .states
            .values()
            .filter(|record| {
                record.destination == destination
                    && record.state == SyncState::Synced
                    && record.content_hash.as_deref() == Some(content_hash)
                    && &record.ride_id != excluding
                    && record.remote_id.is_some()
            })
            .collect();
        matches.sort_by(|a, b| {
            (a.uploaded_at_epoch_ms, a.ride_id.as_str())
                .cmp(&(b.uploaded_at_epoch_ms, b.ride_id.as_str()))
        });
        Ok(matches.first().map(|record| (*record).clone()))
    }

    fn audit_append(&mut self, entry: &SyncAuditEntry) -> Result<(), PortError> {
        let mut stored = entry.clone();
        stored.error_text = entry.error_text.as_deref().map(redact_credentials);
        self.audit.push(stored);
        Ok(())
    }

    fn audit_read(&self, ride_id: Option<&RideId>) -> Result<SyncAuditLog, PortError> {
        let total_count = u32::try_from(self.audit.len()).unwrap_or(u32::MAX);
        let entries = self
            .audit
            .iter()
            .filter(|entry| match ride_id {
                Some(ride) => entry.ride_id.as_ref() == Some(ride),
                None => true,
            })
            .cloned()
            .collect();
        Ok(SyncAuditLog {
            entries,
            total_count,
        })
    }
}

/// The in-memory store as one `SyncQueuePort` (BE-67): `InMemoryLog` already
/// carries the ride log, history, duplicates and retention ends of the same
/// store, so the retention/sync contract can drive them together as the
/// SQLite store does. Every call forwards to the embedded `sync` double.
impl SyncQueuePort for InMemoryLog {
    fn enqueue(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        queued_at_ms: i64,
        content_hash: &str,
    ) -> Result<(), PortError> {
        self.sync
            .enqueue(ride_id, destination, queued_at_ms, content_hash)
    }

    fn due(&self, destination: SyncDestination, now_ms: i64) -> Result<Vec<SyncJob>, PortError> {
        self.sync.due(destination, now_ms)
    }

    fn mark_uploading(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        attempt: u32,
        at_ms: i64,
    ) -> Result<(), PortError> {
        self.sync
            .mark_uploading(ride_id, destination, attempt, at_ms)
    }

    fn record_uploaded(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        remote_id: &str,
        at_ms: i64,
    ) -> Result<(), PortError> {
        self.sync
            .record_uploaded(ride_id, destination, remote_id, at_ms)
    }

    fn record_failure(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        failure: &SyncFailure<'_>,
    ) -> Result<(), PortError> {
        self.sync.record_failure(ride_id, destination, failure)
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
        self.sync.record_auth_stop(
            ride_id,
            destination,
            attempt,
            http_status,
            error_text,
            at_ms,
        )
    }

    fn record_conflict(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        reason: SyncConflictReason,
        fields: &[SyncConflictField],
        at_ms: i64,
    ) -> Result<(), PortError> {
        self.sync
            .record_conflict(ride_id, destination, reason, fields, at_ms)
    }

    fn conflict(
        &self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<Option<SyncConflictRecord>, PortError> {
        self.sync.conflict(ride_id, destination)
    }

    fn resolve_conflict_row(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        choice: ConflictResolution,
        at_ms: i64,
    ) -> Result<(), PortError> {
        self.sync
            .resolve_conflict_row(ride_id, destination, choice, at_ms)
    }

    fn apply_conflict_resolution(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        choice: ConflictResolution,
        at_ms: i64,
    ) -> Result<(), PortError> {
        self.sync
            .apply_conflict_resolution(ride_id, destination, choice, at_ms)
    }

    fn conflict_count(&self, destination: SyncDestination) -> Result<u32, PortError> {
        self.sync.conflict_count(destination)
    }

    fn synced_rides(&self, destination: SyncDestination) -> Result<Vec<RideSyncRecord>, PortError> {
        self.sync.synced_rides(destination)
    }

    fn queue_row(
        &self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<Option<SyncJob>, PortError> {
        self.sync.queue_row(ride_id, destination)
    }

    fn queue_rows(&self, destination: SyncDestination) -> Result<Vec<SyncJob>, PortError> {
        self.sync.queue_rows(destination)
    }

    fn ride_state(
        &self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<Option<RideSyncRecord>, PortError> {
        self.sync.ride_state(ride_id, destination)
    }

    fn pending_count(&self, destination: SyncDestination) -> Result<u32, PortError> {
        self.sync.pending_count(destination)
    }

    fn clear_queue_row(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<(), PortError> {
        self.sync.clear_queue_row(ride_id, destination)
    }

    fn forget_ride(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<(), PortError> {
        self.sync.forget_ride(ride_id, destination)
    }

    fn reset_for_repair(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        queued_at_ms: i64,
        content_hash: &str,
        at_ms: i64,
    ) -> Result<(), PortError> {
        self.sync
            .reset_for_repair(ride_id, destination, queued_at_ms, content_hash, at_ms)
    }

    fn synced_with_content_hash(
        &self,
        destination: SyncDestination,
        content_hash: &str,
        excluding: &RideId,
    ) -> Result<Option<RideSyncRecord>, PortError> {
        self.sync
            .synced_with_content_hash(destination, content_hash, excluding)
    }

    fn audit_append(&mut self, entry: &SyncAuditEntry) -> Result<(), PortError> {
        self.sync.audit_append(entry)
    }

    fn audit_read(&self, ride_id: Option<&RideId>) -> Result<SyncAuditLog, PortError> {
        self.sync.audit_read(ride_id)
    }
}

/// The loud refusal of a write that needs a queue row which does not exist.
fn not_queued(ride_id: &RideId, destination: SyncDestination) -> PortError {
    PortError::Store(format!(
        "sync queue: ride {ride_id} has no queue row for {}",
        destination.word()
    ))
}

/// The loud refusal of a resolve that names no open conflict (BE-65, BE-66).
fn no_open_conflict(ride_id: &RideId, destination: SyncDestination) -> PortError {
    PortError::Store(format!(
        "sync conflicts: ride {ride_id} has no open conflict for {}",
        destination.word()
    ))
}

/// The `SyncQueuePort` contract (BE-58, SYNC-02, SYNC-07, D-V4-11).
///
/// `fresh` returns a new store in its fresh-install state — for the adapter, a
/// new database file; for the testkit, an empty [`InMemorySyncQueue`].
pub fn sync_queue_port_contract(mut fresh: impl FnMut() -> Box<dyn SyncQueuePort>) {
    let destination = SyncDestination::Intervals;
    let ride_id = |id: &str| RideId::new(id).expect("ride id");
    let ride = |id: &str| RideId::new(id).expect("ride id");

    // 1. A fresh store has no queue row, no state row, no audit row.
    {
        let port = fresh();
        assert_eq!(port.pending_count(destination).unwrap(), 0);
        assert!(port.due(destination, 1_000).unwrap().is_empty());
        let ride = ride("ride-a");
        assert_eq!(port.queue_row(&ride, destination).unwrap(), None);
        assert_eq!(port.ride_state(&ride, destination).unwrap(), None);
        let log = port.audit_read(None).unwrap();
        assert_eq!(log.total_count, 0);
        assert!(log.entries.is_empty());
    }

    // 2. Queue round-trip per (ride, destination): the row reads back with
    // its queued instant, zero attempts, no next attempt, `queued` and the
    // content hash; a repeat enqueue keeps the original queued instant.
    {
        let mut port = fresh();
        let ride = ride("ride-a");
        port.enqueue(&ride, destination, 1_000, "fnv1a64:aaaa")
            .unwrap();
        let row = port
            .queue_row(&ride, destination)
            .unwrap()
            .expect("the queue row reads back");
        assert_eq!(
            row,
            SyncJob {
                ride_id: ride.clone(),
                destination,
                queued_at_ms: 1_000,
                attempts: 0,
                next_attempt_at_ms: None,
                state: SyncState::Queued,
                content_hash: "fnv1a64:aaaa".to_string(),
            }
        );
        assert_eq!(port.pending_count(destination).unwrap(), 1);
        let state = port
            .ride_state(&ride, destination)
            .unwrap()
            .expect("the state row reads back");
        assert_eq!(state.state, SyncState::Queued);
        assert_eq!(state.content_hash.as_deref(), Some("fnv1a64:aaaa"));
        assert_eq!(state.remote_id, None);
        assert_eq!(state.uploaded_at_epoch_ms, None);
        assert!(!state.remote_missing);
        assert_eq!(state.updated_at_ms, 1_000);

        // A repeat enqueue keeps the original queued instant and hash.
        port.enqueue(&ride, destination, 9_000, "fnv1a64:bbbb")
            .unwrap();
        let row = port.queue_row(&ride, destination).unwrap().unwrap();
        assert_eq!(row.queued_at_ms, 1_000);
        assert_eq!(row.content_hash, "fnv1a64:aaaa");
        assert_eq!(port.pending_count(destination).unwrap(), 1);
    }

    // 3. `due` returns only rows with next_attempt_at_ms NULL or <= now_ms,
    // oldest queued_at_ms first; a row waiting on a later instant is skipped
    // until then; a failed row with no next attempt is never due.
    {
        let mut port = fresh();
        let early = ride("ride-early");
        let middle = ride("ride-middle");
        let late = ride("ride-late");
        port.enqueue(&middle, destination, 2_000, "h-middle")
            .unwrap();
        port.enqueue(&early, destination, 1_000, "h-early").unwrap();
        port.enqueue(&late, destination, 3_000, "h-late").unwrap();

        let order: Vec<String> = port
            .due(destination, 3_000)
            .unwrap()
            .into_iter()
            .map(|job| job.ride_id.as_str().to_string())
            .collect();
        assert_eq!(
            order,
            vec!["ride-early", "ride-middle", "ride-late"],
            "oldest queued_at_ms first"
        );

        // A failure with a future wait is not due before its instant.
        port.record_failure(
            &early,
            destination,
            &SyncFailure {
                attempt: 1,
                next_attempt_at_ms: Some(5_000),
                http_status: Some(429),
                error_text: Some("429 Too Many Requests"),
                at_ms: 3_100,
            },
        )
        .unwrap();
        let due_ids = |port: &dyn SyncQueuePort, now_ms: i64| -> Vec<String> {
            port.due(destination, now_ms)
                .unwrap()
                .into_iter()
                .map(|job| job.ride_id.as_str().to_string())
                .collect()
        };
        assert_eq!(due_ids(&*port, 4_999), vec!["ride-middle", "ride-late"]);
        assert_eq!(
            due_ids(&*port, 5_000),
            vec!["ride-early", "ride-middle", "ride-late"]
        );

        // A permanent failure (no next attempt) is never due automatically.
        port.record_failure(
            &middle,
            destination,
            &SyncFailure {
                attempt: 1,
                next_attempt_at_ms: None,
                http_status: Some(422),
                error_text: None,
                at_ms: 3_200,
            },
        )
        .unwrap();
        assert_eq!(due_ids(&*port, 99_999), vec!["ride-early", "ride-late"]);
        assert_eq!(port.pending_count(destination).unwrap(), 3);
    }

    // 4. `mark_uploading` bumps `attempts` and marks both rows `uploading`.
    {
        let mut port = fresh();
        let ride = ride("ride-a");
        port.enqueue(&ride, destination, 1_000, "h").unwrap();
        port.mark_uploading(&ride, destination, 1, 1_100).unwrap();
        let row = port.queue_row(&ride, destination).unwrap().unwrap();
        assert_eq!(row.attempts, 1, "the first attempt is counted");
        assert_eq!(row.state, SyncState::Uploading);
        let state = port.ride_state(&ride, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Uploading);
        assert_eq!(state.updated_at_ms, 1_100);

        port.mark_uploading(&ride, destination, 2, 1_200).unwrap();
        assert_eq!(
            port.queue_row(&ride, destination)
                .unwrap()
                .unwrap()
                .attempts,
            2
        );
        // The counter never goes back, even if an older attempt number is passed.
        port.mark_uploading(&ride, destination, 1, 1_300).unwrap();
        assert_eq!(
            port.queue_row(&ride, destination)
                .unwrap()
                .unwrap()
                .attempts,
            3,
            "mark_uploading bumps the counter, never lowers it"
        );

        // A ride that is not queued is a loud, permanent store error.
        let stray = ride_id("ride-stray");
        let err = port
            .mark_uploading(&stray, destination, 1, 1_400)
            .expect_err("no queue row");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        let err = port
            .record_failure(
                &stray,
                destination,
                &SyncFailure {
                    attempt: 1,
                    next_attempt_at_ms: None,
                    http_status: None,
                    error_text: None,
                    at_ms: 1_400,
                },
            )
            .expect_err("no queue row");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    }

    // 5. `record_uploaded` writes state `synced`, the remote id and the time
    // once and drops the queue row; a second call changes nothing.
    {
        let mut port = fresh();
        let ride = ride("ride-a");
        port.enqueue(&ride, destination, 1_000, "h").unwrap();
        port.mark_uploading(&ride, destination, 1, 1_100).unwrap();
        port.record_uploaded(&ride, destination, "i55751783", 1_200)
            .unwrap();
        assert_eq!(
            port.queue_row(&ride, destination).unwrap(),
            None,
            "the queue row is dropped on success"
        );
        assert_eq!(port.pending_count(destination).unwrap(), 0);
        let state = port.ride_state(&ride, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Synced);
        assert_eq!(state.remote_id.as_deref(), Some("i55751783"));
        assert_eq!(state.uploaded_at_epoch_ms, Some(1_200));
        assert_eq!(state.updated_at_ms, 1_200);
        assert_eq!(state.content_hash.as_deref(), Some("h"));
        assert_eq!(state.error_text, None);
        assert_eq!(state.http_status, None);
        assert!(!state.remote_missing);

        // A second call — even with another remote id — changes nothing.
        port.record_uploaded(&ride, destination, "i-other", 1_300)
            .unwrap();
        let again = port.ride_state(&ride, destination).unwrap().unwrap();
        assert_eq!(again, state, "the remote id and time are written once");

        // A synced ride is not due again, and a repeat enqueue does not
        // reset or re-queue it.
        assert!(port.due(destination, 99_999).unwrap().is_empty());
        port.enqueue(&ride, destination, 9_000, "h2").unwrap();
        assert_eq!(
            port.queue_row(&ride, destination).unwrap(),
            None,
            "a synced ride is not queued again"
        );
        assert!(port.due(destination, 99_999).unwrap().is_empty());
        let after = port.ride_state(&ride, destination).unwrap().unwrap();
        assert_eq!(after.state, SyncState::Synced);
        assert_eq!(after.remote_id.as_deref(), Some("i55751783"));
    }

    // 6. `record_failure` records the attempt, the wait, the status and the
    // redacted error text — never a key.
    {
        let mut port = fresh();
        let ride = ride("ride-a");
        let key = "test-key-not-real";
        port.enqueue(&ride, destination, 1_000, "h").unwrap();
        port.mark_uploading(&ride, destination, 1, 1_100).unwrap();
        port.record_failure(
            &ride,
            destination,
            &SyncFailure {
                attempt: 1,
                next_attempt_at_ms: Some(2_000),
                http_status: Some(429),
                error_text: Some(&format!("429 Too Many Requests: API_KEY:{key}")),
                at_ms: 1_200,
            },
        )
        .unwrap();
        let row = port.queue_row(&ride, destination).unwrap().unwrap();
        assert_eq!(row.attempts, 1);
        assert_eq!(row.next_attempt_at_ms, Some(2_000));
        assert_eq!(row.state, SyncState::Failed);
        let state = port.ride_state(&ride, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Failed);
        assert_eq!(state.http_status, Some(429));
        assert_eq!(state.updated_at_ms, 1_200);
        let stored = state.error_text.expect("the error line is stored");
        assert!(stored.contains("429 Too Many Requests"), "{stored}");
        assert!(
            !stored.contains(key),
            "the key must never reach the stored error text: {stored}"
        );
        assert!(
            !stored.contains("test-key"),
            "no credential material survives the scrub: {stored}"
        );
    }

    // 7. `record_conflict` marks the state `conflict` (with `remote_missing`
    // for a missing remote), drops the queue row and records the conflict row
    // with its differing fields (BE-65, migration 0023).
    {
        let mut port = fresh();
        let edited = ride("ride-edited");
        let missing = ride("ride-missing");
        let name_field = SyncConflictField {
            field: "name".to_string(),
            local_value: "Sweet Spot 60".to_string(),
            remote_value: "Sweet Spot".to_string(),
        };
        port.enqueue(&edited, destination, 1_000, "h1").unwrap();
        port.record_uploaded(&edited, destination, "i-1", 1_100)
            .unwrap();
        port.record_conflict(
            &edited,
            destination,
            SyncConflictReason::RemoteEdited,
            std::slice::from_ref(&name_field),
            1_200,
        )
        .unwrap();
        let state = port.ride_state(&edited, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Conflict);
        assert!(!state.remote_missing);
        assert_eq!(state.remote_id.as_deref(), Some("i-1"));
        assert_eq!(state.updated_at_ms, 1_200);
        let recorded = port
            .conflict(&edited, destination)
            .unwrap()
            .expect("the conflict record is written");
        assert_eq!(recorded.reason, SyncConflictReason::RemoteEdited);
        assert_eq!(recorded.fields, vec![name_field.clone()]);
        assert_eq!(recorded.detected_at_ms, 1_200);
        assert_eq!(recorded.resolved_at_ms, None);
        assert_eq!(recorded.resolution, None);
        assert!(recorded.is_open());

        // A repair re-upload replaces the conflict with the new remote id
        // (BE-64: a repaired ride after `remoteMissing` records a new id).
        port.record_uploaded(&edited, destination, "i-2", 1_400)
            .unwrap();
        let repaired = port.ride_state(&edited, destination).unwrap().unwrap();
        assert_eq!(repaired.state, SyncState::Synced);
        assert_eq!(repaired.remote_id.as_deref(), Some("i-2"));
        assert_eq!(repaired.uploaded_at_epoch_ms, Some(1_400));
        assert_eq!(repaired.updated_at_ms, 1_400);

        port.enqueue(&missing, destination, 1_000, "h2").unwrap();
        port.record_conflict(
            &missing,
            destination,
            SyncConflictReason::RemoteMissing,
            &[],
            1_300,
        )
        .unwrap();
        assert_eq!(
            port.queue_row(&missing, destination).unwrap(),
            None,
            "a conflicted ride leaves the queue"
        );
        let state = port.ride_state(&missing, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Conflict);
        assert!(state.remote_missing, "remoteMissing sets the flag");
        assert_eq!(port.pending_count(destination).unwrap(), 0);
        assert!(port.due(destination, 99_999).unwrap().is_empty());
        let missing_record = port
            .conflict(&missing, destination)
            .unwrap()
            .expect("the remoteMissing conflict record is written");
        assert_eq!(missing_record.reason, SyncConflictReason::RemoteMissing);
        assert!(
            missing_record.fields.is_empty(),
            "a missing remote carries no differing fields"
        );

        // Re-queueing a conflicted ride (the repair path) is allowed: the
        // queue row comes back and the state returns to `queued`, so the ride
        // is no longer counted as a conflict — its recorded row stays as the
        // evidence of the last detection until the repair re-uploads.
        port.enqueue(&missing, destination, 1_500, "h3").unwrap();
        let queued = port.queue_row(&missing, destination).unwrap().unwrap();
        assert_eq!(queued.state, SyncState::Queued);
        assert_eq!(queued.queued_at_ms, 1_500);
        assert_eq!(queued.content_hash, "h3");
        let state = port.ride_state(&missing, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Queued);
        assert_eq!(state.updated_at_ms, 1_500);
        assert_eq!(port.pending_count(destination).unwrap(), 1);
        assert_eq!(
            port.conflict_count(destination).unwrap(),
            0,
            "a repaired and a re-queued ride have both left the conflict state"
        );
    }

    // 7b. `record_uploaded` and `record_conflict` also work for a ride with no
    // queue row and no earlier state row: the state row and the conflict row
    // are created.
    {
        let mut port = fresh();
        let direct = ride("ride-direct");
        port.record_uploaded(&direct, destination, "i-9", 2_000)
            .unwrap();
        let state = port.ride_state(&direct, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Synced);
        assert_eq!(state.remote_id.as_deref(), Some("i-9"));
        assert_eq!(state.uploaded_at_epoch_ms, Some(2_000));
        assert_eq!(state.updated_at_ms, 2_000);
        assert_eq!(state.content_hash, None);

        let missing = ride("ride-never-queued");
        port.record_conflict(
            &missing,
            destination,
            SyncConflictReason::RemoteMissing,
            &[],
            2_100,
        )
        .unwrap();
        let state = port.ride_state(&missing, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Conflict);
        assert!(state.remote_missing);
        assert_eq!(state.updated_at_ms, 2_100);
        assert_eq!(
            port.conflict(&missing, destination)
                .unwrap()
                .expect("the conflict row is created with the state row")
                .detected_at_ms,
            2_100
        );
    }

    // 8. The audit log is append-only, reads in append order, filters by
    // ride, reports the total count across the log and scrubs a key.
    {
        let mut port = fresh();
        let ride_a = ride("ride-a");
        let ride_b = ride("ride-b");
        let key = "test-key-not-real";
        let entries = [
            SyncAuditEntry {
                ride_id: Some(ride_a.clone()),
                at_ms: 1_000,
                destination,
                category: "rideUpload".to_string(),
                event: "upload".to_string(),
                outcome: "uploaded".to_string(),
                http_status: Some(201),
                error_text: None,
                actor: SyncActor::Automatic,
            },
            SyncAuditEntry {
                ride_id: None,
                at_ms: 1_100,
                destination,
                category: "rideUpload".to_string(),
                event: "auth".to_string(),
                outcome: "authRejected".to_string(),
                http_status: Some(401),
                error_text: Some(format!("401 Unauthorized: Authorization: Basic {key}")),
                actor: SyncActor::Manual,
            },
            SyncAuditEntry {
                ride_id: Some(ride_a.clone()),
                at_ms: 1_200,
                destination,
                category: "rideUpload".to_string(),
                event: "repair".to_string(),
                outcome: "repaired".to_string(),
                http_status: Some(200),
                error_text: None,
                actor: SyncActor::Manual,
            },
        ];
        for entry in &entries {
            port.audit_append(entry).unwrap();
        }

        let all = port.audit_read(None).unwrap();
        assert_eq!(all.total_count, 3);
        assert_eq!(all.entries.len(), 3);
        assert_eq!(all.entries[0].at_ms, 1_000);
        assert_eq!(all.entries[1].at_ms, 1_100);
        assert_eq!(all.entries[2].at_ms, 1_200);
        assert_eq!(all.entries[0].actor, SyncActor::Automatic);
        assert_eq!(all.entries[2].actor, SyncActor::Manual);
        let stored = all.entries[1]
            .error_text
            .clone()
            .expect("the error line is stored");
        assert!(stored.contains("401 Unauthorized"), "{stored}");
        assert!(
            !stored.contains(key),
            "the key must never reach the audit log: {stored}"
        );

        let one_ride = port.audit_read(Some(&ride_a)).unwrap();
        assert_eq!(one_ride.total_count, 3, "the total counts the whole log");
        assert_eq!(one_ride.entries.len(), 2);
        assert!(
            one_ride
                .entries
                .iter()
                .all(|e| e.ride_id == Some(ride_a.clone()))
        );

        let other_ride = port.audit_read(Some(&ride_b)).unwrap();
        assert!(other_ride.entries.is_empty());
        assert_eq!(other_ride.total_count, 3);
    }

    // 9. `record_auth_stop` (BE-60, SYNC-09): the queue row stays queued with
    //    no next attempt and its original queued instant, the per-ride state
    //    goes back to `queued` with the status and the redacted error text, and
    //    the row is due again — replacing the key resumes it.
    {
        let mut port = fresh();
        let auth_ride = ride("ride-auth");
        let key = "test-key-not-real";
        port.enqueue(&auth_ride, destination, 1_000, "h-auth")
            .unwrap();
        port.mark_uploading(&auth_ride, destination, 1, 1_100)
            .unwrap();
        port.record_auth_stop(
            &auth_ride,
            destination,
            1,
            Some(401),
            Some(&format!("401 Unauthorized: API_KEY:{key} rejected")),
            1_200,
        )
        .unwrap();

        let row = port
            .queue_row(&auth_ride, destination)
            .unwrap()
            .expect("the queue row stays queued after an auth stop");
        assert_eq!(row.state, SyncState::Queued);
        assert_eq!(row.attempts, 1, "the refused attempt is counted");
        assert_eq!(row.next_attempt_at_ms, None, "no automatic next attempt");
        assert_eq!(row.queued_at_ms, 1_000, "the original queued instant stays");
        assert_eq!(row.content_hash, "h-auth");

        let state = port.ride_state(&auth_ride, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Queued);
        assert_eq!(state.http_status, Some(401));
        assert_eq!(state.updated_at_ms, 1_200);
        assert_eq!(state.remote_id, None);
        let stored = state.error_text.expect("the error line is stored");
        assert!(stored.contains("401 Unauthorized"), "{stored}");
        assert!(
            !stored.contains(key),
            "the key must never reach the stored error text: {stored}"
        );

        // The row is due again: the rejected credential is what stops the
        // attempts, not the queue row (SYNC-09).
        let due = port.due(destination, 1_300).unwrap();
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].ride_id, auth_ride);
        assert_eq!(due[0].attempts, 1);

        // A second auth stop never lowers the attempts count.
        port.mark_uploading(&auth_ride, destination, 2, 1_400)
            .unwrap();
        port.record_auth_stop(&auth_ride, destination, 1, Some(403), None, 1_500)
            .unwrap();
        let row = port.queue_row(&auth_ride, destination).unwrap().unwrap();
        assert_eq!(
            row.attempts, 2,
            "mark_uploading bumped it; the stop kept it"
        );
        assert_eq!(row.state, SyncState::Queued);
        let state = port.ride_state(&auth_ride, destination).unwrap().unwrap();
        assert_eq!(state.http_status, Some(403));
        assert_eq!(state.error_text, None);

        // A ride with no queue row is a loud, permanent store error.
        let stray = ride("ride-never-queued-auth");
        let err = port
            .record_auth_stop(&stray, destination, 1, Some(401), None, 1_600)
            .expect_err("no queue row");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
    }

    // 10. `queue_rows` (BE-62, UI-37): every queue row of the destination in
    // the queue's order — no wait or state filter, so a failed row with no
    // next attempt and an uploading row stay listed — and a synced ride whose
    // queue row was dropped is absent.
    {
        let mut port = fresh();
        let failed = ride("ride-b-failed");
        let queued = ride("ride-a-queued");
        let uploading = ride("ride-c-uploading");
        port.enqueue(&queued, destination, 1_000, "h-q").unwrap();
        port.enqueue(&failed, destination, 2_000, "h-f").unwrap();
        port.enqueue(&uploading, destination, 3_000, "h-u").unwrap();
        port.mark_uploading(&failed, destination, 1, 2_100).unwrap();
        port.record_failure(
            &failed,
            destination,
            &SyncFailure {
                attempt: 1,
                next_attempt_at_ms: None,
                http_status: Some(422),
                error_text: Some("422 Unprocessable Entity"),
                at_ms: 2_200,
            },
        )
        .unwrap();
        port.mark_uploading(&uploading, destination, 1, 3_100)
            .unwrap();
        // A synced ride leaves the queue: it is not a queue row.
        let synced = ride("ride-d-synced");
        port.enqueue(&synced, destination, 4_000, "h-s").unwrap();
        port.record_uploaded(&synced, destination, "i1", 4_100)
            .unwrap();

        let rows = port.queue_rows(destination).unwrap();
        let ids: Vec<&str> = rows.iter().map(|job| job.ride_id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["ride-a-queued", "ride-b-failed", "ride-c-uploading"],
            "queued_at_ms order, the permanent failure and the uploading row kept"
        );
        assert_eq!(rows[0].state, SyncState::Queued);
        assert_eq!(rows[1].state, SyncState::Failed);
        assert_eq!(rows[1].next_attempt_at_ms, None);
        assert_eq!(rows[2].state, SyncState::Uploading);
        assert_eq!(rows[2].attempts, 1);
        assert!(
            port.due(destination, i64::MAX)
                .unwrap()
                .iter()
                .all(|job| job.ride_id != failed),
            "the permanent failure stays out of the automatic due read"
        );
        assert_eq!(port.queue_rows(destination).unwrap().len(), 3);
        assert!(
            port.queue_rows(SyncDestination::Intervals)
                .unwrap()
                .iter()
                .all(|job| job.destination == destination)
        );
    }

    // 11. `clear_queue_row` (BE-63): the queue row is dropped and the
    //     per-ride state row is left exactly as it was; clearing an absent
    //     row is a no-op.
    {
        let mut port = fresh();
        let stale = ride("ride-stale");
        port.enqueue(&stale, destination, 1_000, "h-stale").unwrap();
        let before = port.ride_state(&stale, destination).unwrap().unwrap();
        assert_eq!(port.pending_count(destination).unwrap(), 1);

        port.clear_queue_row(&stale, destination).unwrap();
        assert_eq!(port.queue_row(&stale, destination).unwrap(), None);
        assert_eq!(port.pending_count(destination).unwrap(), 0);
        assert!(port.due(destination, 99_999).unwrap().is_empty());
        assert_eq!(
            port.ride_state(&stale, destination).unwrap(),
            Some(before),
            "the state row is untouched by a queue-row clear"
        );

        // A second clear and a clear of a ride that was never queued are
        // no-ops.
        port.clear_queue_row(&stale, destination).unwrap();
        port.clear_queue_row(&ride("ride-never"), destination)
            .unwrap();
    }

    // 12. `synced_with_content_hash` (BE-63): only a ride already `synced`
    //     with the same content hash matches, the ride being attempted is
    //     never answered, and the earliest upload wins.
    {
        let mut port = fresh();
        let original = ride("ride-original");
        let duplicate = ride("ride-duplicate");
        let other = ride("ride-other");

        // A queued ride with the hash is not a finished upload, and a synced
        // ride of another hash is not a match either.
        port.enqueue(&duplicate, destination, 1_000, "fnv1a64:same")
            .unwrap();
        port.enqueue(&original, destination, 1_000, "fnv1a64:same")
            .unwrap();
        port.enqueue(&other, destination, 2_000, "fnv1a64:other")
            .unwrap();
        port.record_uploaded(&other, destination, "i-other", 1_100)
            .unwrap();
        assert_eq!(
            port.synced_with_content_hash(destination, "fnv1a64:same", &duplicate)
                .unwrap(),
            None,
            "a queued row is not a synced match"
        );

        // The original uploads: it is the match for another ride and never
        // for itself.
        port.record_uploaded(&original, destination, "i-original", 1_200)
            .unwrap();
        let found = port
            .synced_with_content_hash(destination, "fnv1a64:same", &duplicate)
            .unwrap()
            .expect("the synced original matches");
        assert_eq!(found.ride_id, original);
        assert_eq!(found.state, SyncState::Synced);
        assert_eq!(found.remote_id.as_deref(), Some("i-original"));
        assert_eq!(found.content_hash.as_deref(), Some("fnv1a64:same"));
        assert_eq!(
            port.synced_with_content_hash(destination, "fnv1a64:same", &original)
                .unwrap(),
            None,
            "the ride being attempted is never answered"
        );
        assert_eq!(
            port.synced_with_content_hash(destination, "fnv1a64:never", &duplicate)
                .unwrap(),
            None,
            "an unknown hash matches nothing"
        );
        let other_match = port
            .synced_with_content_hash(destination, "fnv1a64:other", &duplicate)
            .unwrap()
            .expect("the other hash has its own synced ride");
        assert_eq!(other_match.ride_id, other);
        assert_eq!(other_match.remote_id.as_deref(), Some("i-other"));

        // A second synced ride with the same hash: the earliest upload wins,
        // regardless of which ride is being attempted.
        let second = ride("ride-second");
        port.enqueue(&second, destination, 3_000, "fnv1a64:same")
            .unwrap();
        port.record_uploaded(&second, destination, "i-second", 1_300)
            .unwrap();
        for excluding in [&duplicate, &second] {
            let winner = port
                .synced_with_content_hash(destination, "fnv1a64:same", excluding)
                .unwrap()
                .expect("a synced ride matches");
            assert_eq!(
                winner.ride_id, original,
                "the earliest upload is the deterministic answer"
            );
            assert_eq!(winner.remote_id.as_deref(), Some("i-original"));
        }
    }

    // 13. `reset_for_repair` (BE-64, SYNC-08): the queue row goes back to
    //     `queued` with zero attempts and no wait (the original start time
    //     kept), the per-ride state is `queued` with the failed facts cleared;
    //     a `synced` ride is re-queued by hand and an all-dups answer naming
    //     the same remote id keeps the first upload instant; a new remote id
    //     (the `remoteMissing` repair) is recorded with its own instant.
    {
        let mut port = fresh();
        let repair_ride = ride("ride-repair");
        port.enqueue(&repair_ride, destination, 1_000, "h-old")
            .unwrap();
        port.mark_uploading(&repair_ride, destination, 3, 1_100)
            .unwrap();
        port.record_failure(
            &repair_ride,
            destination,
            &SyncFailure {
                attempt: 3,
                next_attempt_at_ms: Some(9_000_000),
                http_status: Some(429),
                error_text: Some("429 Too Many Requests"),
                at_ms: 1_200,
            },
        )
        .unwrap();

        port.reset_for_repair(&repair_ride, destination, 7_777, "h-new", 2_000)
            .unwrap();
        let row = port.queue_row(&repair_ride, destination).unwrap().unwrap();
        assert_eq!(row.attempts, 0, "the backoff reset also resets the count");
        assert_eq!(row.next_attempt_at_ms, None, "no wait is scheduled");
        assert_eq!(row.state, SyncState::Queued);
        assert_eq!(
            row.queued_at_ms, 1_000,
            "an existing queue row keeps its original start time"
        );
        assert_eq!(row.content_hash, "h-new");
        let state = port.ride_state(&repair_ride, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Queued);
        assert_eq!(state.http_status, None, "the failed status is cleared");
        assert_eq!(state.error_text, None, "the error line is cleared");
        assert!(!state.remote_missing);
        assert_eq!(state.updated_at_ms, 2_000);
        assert_eq!(
            port.due(destination, 2_000).unwrap().len(),
            1,
            "a repaired row is due at once"
        );

        // The first upload: synced with the remote id and its instant.
        port.record_uploaded(&repair_ride, destination, "i-1", 2_100)
            .unwrap();
        let synced = port.ride_state(&repair_ride, destination).unwrap().unwrap();
        assert_eq!(synced.state, SyncState::Synced);
        assert_eq!(synced.remote_id.as_deref(), Some("i-1"));
        assert_eq!(synced.uploaded_at_epoch_ms, Some(2_100));

        // A manual re-sync of the synced ride: re-queued by hand with the
        // remote id kept for the answer comparison; the all-dups answer naming
        // the same remote id keeps the upload instant of the first upload
        // (D-V4-7) and drops the queue row again.
        port.reset_for_repair(&repair_ride, destination, 7_777, "h-new", 3_000)
            .unwrap();
        let queued = port.ride_state(&repair_ride, destination).unwrap().unwrap();
        assert_eq!(queued.state, SyncState::Queued);
        assert_eq!(
            queued.remote_id.as_deref(),
            Some("i-1"),
            "the remote id is kept until the answer names the new one"
        );
        assert_eq!(queued.uploaded_at_epoch_ms, Some(2_100));
        assert_eq!(port.pending_count(destination).unwrap(), 1);
        port.record_uploaded(&repair_ride, destination, "i-1", 3_100)
            .unwrap();
        let again = port.ride_state(&repair_ride, destination).unwrap().unwrap();
        assert_eq!(again.state, SyncState::Synced);
        assert_eq!(again.remote_id.as_deref(), Some("i-1"));
        assert_eq!(
            again.uploaded_at_epoch_ms,
            Some(2_100),
            "the same remote id keeps the upload instant of the first upload"
        );
        assert_eq!(again.updated_at_ms, 3_100);
        assert_eq!(port.queue_row(&repair_ride, destination).unwrap(), None);

        // A new remote id — the `remoteMissing` repair of BE-64 / SYNC-05 —
        // is recorded with its own upload instant.
        port.record_conflict(
            &repair_ride,
            destination,
            SyncConflictReason::RemoteMissing,
            &[],
            4_000,
        )
        .unwrap();
        assert!(
            port.ride_state(&repair_ride, destination)
                .unwrap()
                .unwrap()
                .remote_missing
        );
        port.reset_for_repair(&repair_ride, destination, 7_777, "h-new", 4_100)
            .unwrap();
        assert!(
            !port
                .ride_state(&repair_ride, destination)
                .unwrap()
                .unwrap()
                .remote_missing,
            "the conflict flag is cleared by the repair reset"
        );
        port.record_uploaded(&repair_ride, destination, "i-2", 4_200)
            .unwrap();
        let reuploaded = port.ride_state(&repair_ride, destination).unwrap().unwrap();
        assert_eq!(reuploaded.state, SyncState::Synced);
        assert_eq!(reuploaded.remote_id.as_deref(), Some("i-2"));
        assert_eq!(reuploaded.uploaded_at_epoch_ms, Some(4_200));
        assert!(!reuploaded.remote_missing);

        // A never-uploaded ride with no rows at all: the reset creates both
        // rows at the ride's own start time.
        let fresh_ride = ride("ride-never-uploaded");
        port.reset_for_repair(&fresh_ride, destination, 5_000, "h-fresh", 6_000)
            .unwrap();
        let row = port.queue_row(&fresh_ride, destination).unwrap().unwrap();
        assert_eq!(row.queued_at_ms, 5_000);
        assert_eq!(row.attempts, 0);
        assert_eq!(row.next_attempt_at_ms, None);
        assert_eq!(row.state, SyncState::Queued);
        assert_eq!(row.content_hash, "h-fresh");
        let state = port.ride_state(&fresh_ride, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Queued);
        assert_eq!(state.content_hash.as_deref(), Some("h-fresh"));
        assert_eq!(state.remote_id, None);
        assert_eq!(state.uploaded_at_epoch_ms, None);
        assert_eq!(state.updated_at_ms, 6_000);
        assert_eq!(port.pending_count(destination).unwrap(), 1);
    }

    // 14. The conflict record (BE-65, SYNC-05, migration 0023): one row per
    //     (ride, destination) with its differing fields in the recorded order;
    //     a second detection while the conflict is open does not duplicate the
    //     fields or move the detection instant; `resolve_conflict_row` closes
    //     it once and a second resolve is a loud refusal; `conflict_count`
    //     counts the open ones; a fresh detection after a resolution replaces
    //     the row while the field evidence stays insert-only; `synced_rides`
    //     lists only the synced rides carrying a remote id.
    {
        let mut port = fresh();
        let first = ride("ride-conflict-1");
        let second = ride("ride-conflict-2");
        let queued = ride("ride-conflict-queued");

        let name = SyncConflictField {
            field: "name".to_string(),
            local_value: "Sweet Spot 60".to_string(),
            remote_value: "Sweet Spot".to_string(),
        };
        let start = SyncConflictField {
            field: "startTime".to_string(),
            local_value: "2026-12-22T15:30:05Z".to_string(),
            remote_value: "2026-12-22T15:31:35Z".to_string(),
        };
        let duration = SyncConflictField {
            field: "duration".to_string(),
            local_value: "00:42:10".to_string(),
            remote_value: "00:45:00".to_string(),
        };

        assert_eq!(port.conflict(&first, destination).unwrap(), None);
        assert_eq!(port.conflict_count(destination).unwrap(), 0);
        assert!(port.synced_rides(destination).unwrap().is_empty());

        port.record_uploaded(&second, destination, "i-2", 900)
            .unwrap();
        port.record_uploaded(&first, destination, "i-1", 1_000)
            .unwrap();
        port.enqueue(&queued, destination, 1_100, "h-q").unwrap();
        let synced = port.synced_rides(destination).unwrap();
        assert_eq!(
            synced
                .iter()
                .map(|record| record.ride_id.clone())
                .collect::<Vec<_>>(),
            vec![first.clone(), second.clone()],
            "only synced rides with a remote id, ordered by ride id"
        );
        assert_eq!(synced[0].remote_id.as_deref(), Some("i-1"));

        // The first detection writes the row and the fields in order.
        port.record_conflict(
            &first,
            destination,
            SyncConflictReason::RemoteEdited,
            &[name.clone(), start.clone()],
            5_000,
        )
        .unwrap();
        let open = port
            .conflict(&first, destination)
            .unwrap()
            .expect("the conflict record is written");
        assert_eq!(open.fields, vec![name.clone(), start.clone()]);
        assert_eq!(open.detected_at_ms, 5_000);
        assert_eq!(open.resolved_at_ms, None);
        assert_eq!(open.resolution, None);
        assert!(open.is_open());
        assert_eq!(port.conflict_count(destination).unwrap(), 1);
        assert_eq!(
            port.synced_rides(destination).unwrap().len(),
            1,
            "a conflicted ride is no longer listed as synced"
        );

        // A second detection while the conflict is open changes nothing: no
        // duplicate field rows, the first instant, reason and fields stand.
        port.record_conflict(
            &first,
            destination,
            SyncConflictReason::RemoteEdited,
            &[name.clone(), name.clone()],
            6_000,
        )
        .unwrap();
        let again = port.conflict(&first, destination).unwrap().unwrap();
        assert_eq!(again, open, "the open conflict stands");
        assert_eq!(
            port.ride_state(&first, destination)
                .unwrap()
                .unwrap()
                .updated_at_ms,
            5_000,
            "the first detection instant stays on the state row too"
        );

        // Resolve once with a choice; a second resolve is a loud refusal.
        port.resolve_conflict_row(&first, destination, ConflictResolution::KeepLocal, 7_000)
            .unwrap();
        let closed = port.conflict(&first, destination).unwrap().unwrap();
        assert_eq!(closed.resolved_at_ms, Some(7_000));
        assert_eq!(closed.resolution, Some(ConflictResolution::KeepLocal));
        assert!(!closed.is_open());
        assert_eq!(
            closed.fields,
            vec![name.clone(), start.clone()],
            "the evidence stays after the decision"
        );
        assert_eq!(port.conflict_count(destination).unwrap(), 0);
        let refused = port
            .resolve_conflict_row(&first, destination, ConflictResolution::Detach, 7_500)
            .expect_err("a closed conflict is resolved once");
        assert!(matches!(refused, PortError::Store(_)), "got {refused:?}");
        assert!(refused.is_permanent());
        assert_eq!(
            port.conflict(&first, destination).unwrap().unwrap(),
            closed,
            "the refused second resolve changes nothing"
        );
        let unknown = port
            .resolve_conflict_row(
                &ride("ride-never-conflicted"),
                destination,
                ConflictResolution::KeepLocal,
                7_600,
            )
            .expect_err("no conflict row, nothing to resolve");
        assert!(matches!(unknown, PortError::Store(_)), "got {unknown:?}");
        assert!(unknown.is_permanent());

        // A fresh detection after the resolution replaces the row: the new
        // reason and detection instant, resolution cleared. The field table is
        // insert-only evidence — the recorded fields keep their first values
        // and a new field is appended after them.
        port.record_conflict(
            &first,
            destination,
            SyncConflictReason::RemoteMissing,
            &[
                SyncConflictField {
                    field: "name".to_string(),
                    local_value: "changed".to_string(),
                    remote_value: "changed".to_string(),
                },
                duration.clone(),
            ],
            8_000,
        )
        .unwrap();
        let reopened = port.conflict(&first, destination).unwrap().unwrap();
        assert_eq!(reopened.reason, SyncConflictReason::RemoteMissing);
        assert_eq!(reopened.detected_at_ms, 8_000);
        assert_eq!(reopened.resolved_at_ms, None);
        assert_eq!(reopened.resolution, None);
        assert_eq!(
            reopened.fields,
            vec![name.clone(), start.clone(), duration.clone()],
            "insert-only evidence: the first values stay, a new field follows"
        );
        assert_eq!(port.conflict_count(destination).unwrap(), 1);
        assert!(
            port.ride_state(&first, destination)
                .unwrap()
                .unwrap()
                .remote_missing,
            "the new remoteMissing reason sets the state flag again"
        );
    }

    // 15. Resolving a conflict and settling the state (BE-66, SYNC-05): one
    //     transaction closes the conflict once and moves the ride for the
    //     choice — `keepLocal` / `keepRemoteMetadata` return it to `synced`
    //     with its remote id and upload instant (a `remoteMissing` keeps its
    //     marker), `detach` drops the state row so the ride is local-only and
    //     no longer tracked; a second resolve on a closed conflict is a loud
    //     permanent refusal and changes nothing.
    {
        let mut port = fresh();
        let local = ride("ride-resolve-local");
        let remote = ride("ride-resolve-remote");
        let detached = ride("ride-resolve-detach");
        let missing = ride("ride-resolve-missing");

        let name = SyncConflictField {
            field: "name".to_string(),
            local_value: "Sweet Spot 60".to_string(),
            remote_value: "Sweet Spot (edited)".to_string(),
        };
        for (ride_id, remote_id) in [
            (&local, "i-local"),
            (&remote, "i-remote"),
            (&detached, "i-detach"),
            (&missing, "i-missing"),
        ] {
            port.enqueue(ride_id, destination, 1_000, "h").unwrap();
            port.record_uploaded(ride_id, destination, remote_id, 1_100)
                .unwrap();
        }
        for ride_id in [&local, &remote, &detached] {
            port.record_conflict(
                ride_id,
                destination,
                SyncConflictReason::RemoteEdited,
                std::slice::from_ref(&name),
                2_000,
            )
            .unwrap();
        }
        port.record_conflict(
            &missing,
            destination,
            SyncConflictReason::RemoteMissing,
            &[],
            2_000,
        )
        .unwrap();

        // keepLocal: closed once, ride back to synced with the same remote id
        // and upload instant, the remote untouched (the store is local only).
        port.apply_conflict_resolution(&local, destination, ConflictResolution::KeepLocal, 3_000)
            .unwrap();
        let closed = port.conflict(&local, destination).unwrap().unwrap();
        assert_eq!(closed.resolved_at_ms, Some(3_000));
        assert_eq!(closed.resolution, Some(ConflictResolution::KeepLocal));
        assert_eq!(closed.fields, vec![name.clone()]);
        let state = port.ride_state(&local, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Synced);
        assert_eq!(state.remote_id.as_deref(), Some("i-local"));
        assert_eq!(state.uploaded_at_epoch_ms, Some(1_100));
        assert!(!state.remote_missing);
        assert_eq!(state.updated_at_ms, 3_000);
        assert_eq!(port.conflict_count(destination).unwrap(), 3);
        assert!(
            port.synced_rides(destination)
                .unwrap()
                .iter()
                .any(|record| record.ride_id == local),
            "the kept ride is synced again"
        );

        // A second resolve on the closed conflict is refused permanently and
        // changes nothing in either record.
        let refused = port
            .apply_conflict_resolution(&local, destination, ConflictResolution::Detach, 3_500)
            .expect_err("a closed conflict is resolved once");
        assert!(matches!(refused, PortError::Store(_)), "got {refused:?}");
        assert!(refused.is_permanent());
        assert_eq!(
            port.conflict(&local, destination).unwrap().unwrap(),
            closed,
            "the refused second resolve leaves the decision alone"
        );
        assert_eq!(
            port.ride_state(&local, destination).unwrap().unwrap(),
            state
        );

        // A conflict that was never recorded is the same loud refusal.
        let unknown = port
            .apply_conflict_resolution(
                &ride("ride-no-conflict"),
                destination,
                ConflictResolution::KeepLocal,
                3_600,
            )
            .expect_err("no conflict row, nothing to resolve");
        assert!(matches!(unknown, PortError::Store(_)), "got {unknown:?}");
        assert!(unknown.is_permanent());

        // keepRemoteMetadata: the ride stays synced with its remote id while
        // the recorded evidence keeps the remote value beside the state.
        port.apply_conflict_resolution(
            &remote,
            destination,
            ConflictResolution::KeepRemoteMetadata,
            4_000,
        )
        .unwrap();
        let kept = port.conflict(&remote, destination).unwrap().unwrap();
        assert_eq!(
            kept.resolution,
            Some(ConflictResolution::KeepRemoteMetadata)
        );
        assert_eq!(kept.resolved_at_ms, Some(4_000));
        assert_eq!(
            kept.fields,
            vec![name.clone()],
            "the remote metadata stays recorded beside the state"
        );
        let state = port.ride_state(&remote, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Synced);
        assert_eq!(state.remote_id.as_deref(), Some("i-remote"));
        assert_eq!(state.uploaded_at_epoch_ms, Some(1_100));
        assert_eq!(state.updated_at_ms, 4_000);

        // detach: the link is dropped — the state row (remote id and upload
        // instant) and any queue row are gone, the ride is no longer tracked
        // as synced and only a manual repair can queue it again.
        port.apply_conflict_resolution(&detached, destination, ConflictResolution::Detach, 5_000)
            .unwrap();
        let unlinked = port.conflict(&detached, destination).unwrap().unwrap();
        assert_eq!(unlinked.resolution, Some(ConflictResolution::Detach));
        assert_eq!(unlinked.resolved_at_ms, Some(5_000));
        assert_eq!(unlinked.fields, vec![name.clone()]);
        assert_eq!(port.ride_state(&detached, destination).unwrap(), None);
        assert_eq!(port.queue_row(&detached, destination).unwrap(), None);
        assert!(
            !port
                .synced_rides(destination)
                .unwrap()
                .iter()
                .any(|record| record.ride_id == detached),
            "a detached ride is no longer tracked as synced"
        );
        // The manual repair re-queues and re-uploads it under the same
        // external id and can record a new remote id.
        port.reset_for_repair(&detached, destination, 1_000, "h", 5_100)
            .unwrap();
        assert_eq!(
            port.ride_state(&detached, destination)
                .unwrap()
                .unwrap()
                .state,
            SyncState::Queued
        );
        port.record_uploaded(&detached, destination, "i-detach-new", 5_200)
            .unwrap();
        let reuploaded = port.ride_state(&detached, destination).unwrap().unwrap();
        assert_eq!(reuploaded.state, SyncState::Synced);
        assert_eq!(reuploaded.remote_id.as_deref(), Some("i-detach-new"));

        // keepLocal on a remoteMissing conflict closes it and keeps the
        // remote-missing marker: the remote is still gone, local stands, and
        // only a repair re-uploads it.
        port.apply_conflict_resolution(&missing, destination, ConflictResolution::KeepLocal, 6_000)
            .unwrap();
        let closed = port.conflict(&missing, destination).unwrap().unwrap();
        assert_eq!(closed.resolution, Some(ConflictResolution::KeepLocal));
        assert_eq!(closed.reason, SyncConflictReason::RemoteMissing);
        let state = port.ride_state(&missing, destination).unwrap().unwrap();
        assert_eq!(state.state, SyncState::Synced);
        assert!(
            state.remote_missing,
            "the remote-missing marker stays marked after keepLocal"
        );
        assert_eq!(state.remote_id.as_deref(), Some("i-missing"));
        assert_eq!(port.conflict_count(destination).unwrap(), 0);
    }

    // 14. `forget_ride` drops a tombstoned ride's working rows — queue row,
    // state row and any conflict record — in one call (BE-67, SYNC-13) and
    // leaves the append-only audit rows.
    {
        let mut port = fresh();
        let ride = ride("ride-forget");
        port.enqueue(&ride, destination, 1_000, "fnv1a64:forget")
            .unwrap();
        port.audit_append(&SyncAuditEntry {
            ride_id: Some(ride.clone()),
            at_ms: 1_000,
            destination,
            category: "rideUpload".to_string(),
            event: "queue".to_string(),
            outcome: "queued".to_string(),
            http_status: None,
            error_text: None,
            actor: SyncActor::Automatic,
        })
        .unwrap();
        assert!(port.queue_row(&ride, destination).unwrap().is_some());
        assert!(port.ride_state(&ride, destination).unwrap().is_some());
        port.forget_ride(&ride, destination).unwrap();
        assert_eq!(port.queue_row(&ride, destination).unwrap(), None);
        assert_eq!(port.ride_state(&ride, destination).unwrap(), None);
        assert_eq!(port.pending_count(destination).unwrap(), 0);
        assert!(port.due(destination, 9_000).unwrap().is_empty());
        let audit = port.audit_read(Some(&ride)).unwrap();
        assert_eq!(audit.total_count, 1);
        assert_eq!(audit.entries.len(), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_sync_queue_passes_the_port_contract() {
        sync_queue_port_contract(|| Box::new(InMemorySyncQueue::new()));
    }

    #[test]
    fn in_memory_log_passes_the_sync_queue_port_contract_too() {
        // The combined double (ride log + retention + the embedded sync state,
        // BE-67) satisfies the same contract, so every forwarding method and
        // its delete-ride cleanup are exercised.
        sync_queue_port_contract(|| Box::new(InMemoryLog::default()));
    }
}
