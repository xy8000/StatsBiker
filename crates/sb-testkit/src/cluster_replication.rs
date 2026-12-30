//! The in-memory replication store double (Cluster-Sync replication slice,
//! CLU-20, CLU-21, CLU-22; `docs/planning/cluster-sync-plan.md` §4.2).
//!
//! One [`InMemoryClusterReplication`] is one device's replication state: the
//! stored payloads, the meta rows, the tombstones, the per-peer cursors and
//! the replaced-value rows. It applies the same pure rules as the SQLite
//! adapter (`sb_ports::decide_apply` / `decide_delete`), so the engine tests
//! in `sb-cluster` run over loopback without a database and without a socket
//! to the outside — and the store adapter has its own SQLite tests beside the
//! real database.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use sb_ports::{
    ApplyOutcome, ChangeOp, ClusterReplicationStorePort, EntityKind, Hlc, KindDigest, LinkRecord,
    PeerCursor, PortError, RepChange, ReplacedValue, ReplicatedRecord, decide_apply, decide_delete,
};

#[derive(Debug, Clone)]
struct MetaRow {
    hlc: Hlc,
    origin_device_id: String,
    local_seq: u64,
}

#[derive(Debug, Clone)]
struct TombRow {
    hlc: Hlc,
    local_seq: u64,
    deleted_at_ms: i64,
}

#[derive(Debug, Default)]
struct RepData {
    values: BTreeMap<(EntityKind, String), Vec<u8>>,
    meta: BTreeMap<(EntityKind, String), MetaRow>,
    tombstones: BTreeMap<(EntityKind, String), TombRow>,
    cursors: BTreeMap<String, PeerCursor>,
    replaced: Vec<ReplacedValue>,
    /// The `cluster_link_state` rows, one per destination (plan §10.3).
    links: BTreeMap<String, LinkRecord>,
    /// Destinations with a stored `sync_credentials` row (the credential row
    /// the displacement clears) and with a `sync_queue` row.
    credential_rows: BTreeSet<String>,
    queue_rows: BTreeSet<String>,
}

/// One place for the poisoned-lock error of the fake (the tests never poison
/// it, so the arm is written once and not at every call site).
fn lock_fake(data: &Arc<Mutex<RepData>>) -> Result<std::sync::MutexGuard<'_, RepData>, PortError> {
    data.lock()
        .map_err(|_| PortError::Store("replication fake lock".to_string()))
}

impl RepData {
    fn next_seq(&self) -> u64 {
        let meta_max = self.meta.values().map(|row| row.local_seq).max();
        let tomb_max = self.tombstones.values().map(|row| row.local_seq).max();
        meta_max.max(tomb_max).unwrap_or(0) + 1
    }
}

/// The in-memory `ClusterReplicationStorePort`; cloneable, so a "restarted"
/// service and the test share the same rows.
#[derive(Debug, Clone, Default)]
pub struct InMemoryClusterReplication {
    data: Arc<Mutex<RepData>>,
}

impl InMemoryClusterReplication {
    pub fn new() -> Self {
        Self::default()
    }

    /// Simulate one local write: store the payload and record the local change
    /// at `hlc` (what the store's own write paths do inside their
    /// transaction).
    pub fn write_local(&self, kind: EntityKind, entity_id: &str, payload: &[u8], hlc: &Hlc) -> u64 {
        let Ok(mut data) = self.data.lock() else {
            return 0;
        };
        data.values
            .insert((kind, entity_id.to_string()), payload.to_vec());
        let seq = data.next_seq();
        data.meta.insert(
            (kind, entity_id.to_string()),
            MetaRow {
                hlc: hlc.clone(),
                origin_device_id: hlc.device_id.clone(),
                local_seq: seq,
            },
        );
        seq
    }

    /// Simulate one local delete at `hlc`.
    pub fn delete_local(&self, kind: EntityKind, entity_id: &str, hlc: &Hlc, now_ms: i64) -> u64 {
        let Ok(mut data) = self.data.lock() else {
            return 0;
        };
        // The sequence is taken before the meta row leaves: the chain must
        // never hand out a number it already used (the peer's cursor may
        // already sit on it).
        let seq = data.next_seq();
        data.values.remove(&(kind, entity_id.to_string()));
        data.meta.remove(&(kind, entity_id.to_string()));
        data.tombstones.insert(
            (kind, entity_id.to_string()),
            TombRow {
                hlc: hlc.clone(),
                local_seq: seq,
                deleted_at_ms: now_ms,
            },
        );
        seq
    }

    /// The stored payload of one entity, as the tests compare two nodes.
    pub fn payload(&self, kind: EntityKind, entity_id: &str) -> Option<Vec<u8>> {
        self.data
            .lock()
            .ok()
            .and_then(|data| data.values.get(&(kind, entity_id.to_string())).cloned())
    }

    /// Every stored entity id of one kind (sorted).
    pub fn ids(&self, kind: EntityKind) -> Vec<String> {
        self.data
            .lock()
            .map(|data| {
                data.values
                    .keys()
                    .filter(|(k, _)| *k == kind)
                    .map(|(_, id)| id.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Whether a tombstone exists for the entity.
    pub fn is_tombstoned(&self, kind: EntityKind, entity_id: &str) -> bool {
        self.data
            .lock()
            .map(|data| data.tombstones.contains_key(&(kind, entity_id.to_string())))
            .unwrap_or(false)
    }

    /// The deletion instant of the tombstone of one entity, if any.
    pub fn tombstone_deleted_at(&self, kind: EntityKind, entity_id: &str) -> Option<i64> {
        self.data.lock().ok().and_then(|data| {
            data.tombstones
                .get(&(kind, entity_id.to_string()))
                .map(|row| row.deleted_at_ms)
        })
    }

    /// The meta HLC of one entity.
    pub fn meta_hlc(&self, kind: EntityKind, entity_id: &str) -> Option<Hlc> {
        self.data.lock().ok().and_then(|data| {
            data.meta
                .get(&(kind, entity_id.to_string()))
                .map(|row| row.hlc.clone())
        })
    }

    /// Every replaced-value row recorded so far.
    pub fn replaced(&self) -> Vec<ReplacedValue> {
        self.data
            .lock()
            .map(|data| data.replaced.clone())
            .unwrap_or_default()
    }

    /// The cursor of one peer, if any.
    pub fn cursor_of(&self, device_id: &str) -> Option<PeerCursor> {
        self.data
            .lock()
            .ok()
            .and_then(|data| data.cursors.get(device_id).cloned())
    }

    /// Write one destination's link record — what `set_credential`,
    /// `disconnect` and a seeded pre-cluster credential leave in
    /// `cluster_link_state` (plan §10.3).
    pub fn put_link_record(&self, record: &LinkRecord) {
        if let Ok(mut data) = self.data.lock() {
            data.links
                .insert(record.destination.clone(), record.clone());
        }
    }

    /// Note a stored `sync_credentials` row of `destination` (the row the
    /// displacement clears in the same transaction, plan §10.6 point 1).
    pub fn set_credential_row(&self, destination: &str) {
        if let Ok(mut data) = self.data.lock() {
            data.credential_rows.insert(destination.to_string());
        }
    }

    /// Whether a credential row of `destination` is still stored here.
    pub fn has_credential_row(&self, destination: &str) -> bool {
        self.data
            .lock()
            .map(|data| data.credential_rows.contains(destination))
            .unwrap_or(false)
    }

    /// Note a `sync_queue` row of `destination` (cleared with the credential
    /// row by the displacement).
    pub fn set_queue_row(&self, destination: &str) {
        if let Ok(mut data) = self.data.lock() {
            data.queue_rows.insert(destination.to_string());
        }
    }

    /// Whether a queue row of `destination` is still stored here.
    pub fn has_queue_row(&self, destination: &str) -> bool {
        self.data
            .lock()
            .map(|data| data.queue_rows.contains(destination))
            .unwrap_or(false)
    }
}

impl ClusterReplicationStorePort for InMemoryClusterReplication {
    fn seed_missing_meta(&mut self, device_id: &str) -> Result<u32, PortError> {
        let mut data = lock_fake(&self.data)?;
        let missing: Vec<(EntityKind, String)> = data
            .values
            .keys()
            .filter(|key| !data.meta.contains_key(*key))
            .cloned()
            .collect();
        let mut written = 0;
        for key in missing {
            let seq = data.next_seq();
            data.meta.insert(
                key,
                MetaRow {
                    hlc: Hlc {
                        phys_ms: 0,
                        logical: 0,
                        device_id: device_id.to_string(),
                    },
                    origin_device_id: device_id.to_string(),
                    local_seq: seq,
                },
            );
            written += 1;
        }
        // One `link` record for every stored `saved` credential without one
        // (plan §10.4): the pre-cluster uploader is the first owner, stamped
        // with the origin HLC.
        let to_seed: Vec<String> = data
            .credential_rows
            .iter()
            .filter(|destination| !data.links.contains_key(*destination))
            .cloned()
            .collect();
        for destination in to_seed {
            let record = LinkRecord {
                destination: destination.clone(),
                owner_device_id: Some(device_id.to_string()),
                owner_device_name: Some(device_id.to_string()),
                taken_at_ms: 0,
            };
            data.links.insert(destination, record);
            written += 1;
        }
        Ok(written)
    }

    fn changes_after(&self, seq: u64) -> Result<Vec<RepChange>, PortError> {
        let data = lock_fake(&self.data)?;
        let mut changes: Vec<RepChange> = Vec::new();
        for ((kind, entity_id), row) in &data.meta {
            if row.local_seq > seq {
                changes.push(RepChange {
                    local_seq: row.local_seq,
                    kind: *kind,
                    entity_id: entity_id.clone(),
                    hlc: row.hlc.clone(),
                    op: ChangeOp::Upsert,
                });
            }
        }
        for ((kind, entity_id), row) in &data.tombstones {
            if row.local_seq > seq {
                changes.push(RepChange {
                    local_seq: row.local_seq,
                    kind: *kind,
                    entity_id: entity_id.clone(),
                    hlc: row.hlc.clone(),
                    op: ChangeOp::Delete,
                });
            }
        }
        changes.sort_by_key(|change| change.local_seq);
        Ok(changes)
    }

    fn record_for(
        &self,
        kind: EntityKind,
        entity_id: &str,
    ) -> Result<Option<ReplicatedRecord>, PortError> {
        let data = lock_fake(&self.data)?;
        let key = (kind, entity_id.to_string());
        let (Some(payload), Some(meta)) = (data.values.get(&key), data.meta.get(&key)) else {
            return Ok(None);
        };
        Ok(Some(ReplicatedRecord {
            kind,
            entity_id: entity_id.to_string(),
            hlc: meta.hlc.clone(),
            payload: payload.clone(),
        }))
    }

    fn local_value_of(
        &self,
        kind: EntityKind,
        entity_id: &str,
    ) -> Result<Option<String>, PortError> {
        let data = lock_fake(&self.data)?;
        Ok(data
            .values
            .get(&(kind, entity_id.to_string()))
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned()))
    }

    fn apply_remote(
        &mut self,
        record: &ReplicatedRecord,
        own_device_id: &str,
        now_ms: i64,
    ) -> Result<ApplyOutcome, PortError> {
        let mut data = lock_fake(&self.data)?;
        let key = (record.kind, record.entity_id.clone());
        let outcome = decide_apply(
            record.kind,
            &record.hlc,
            data.meta.get(&key).map(|row| &row.hlc),
            data.tombstones.get(&key).map(|row| &row.hlc),
        );
        if outcome != ApplyOutcome::Applied {
            return Ok(outcome);
        }
        let old = data.meta.get(&key).cloned();
        let old_value = data
            .values
            .get(&key)
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned());
        if record.kind == EntityKind::Ride
            && let Some(existing) = data.values.get(&key)
            && existing != &record.payload
        {
            // Rides are append-only: the same ride id is the same ride.
            return Ok(ApplyOutcome::KeptLocalConflict);
        }
        // One sequence for this apply, taken before any row moves: the chain
        // never reuses a number.
        let seq = data.next_seq();
        if record.kind == EntityKind::Ride && data.values.contains_key(&key) {
            data.meta.insert(
                key,
                MetaRow {
                    hlc: record.hlc.clone(),
                    origin_device_id: record.hlc.device_id.clone(),
                    local_seq: seq,
                },
            );
            return Ok(ApplyOutcome::Applied);
        }
        let new_value = String::from_utf8_lossy(&record.payload).into_owned();
        if let Some(previous) = old.as_ref()
            && previous.origin_device_id == own_device_id
            && record.kind != EntityKind::Ride
            && old_value.as_deref() != Some(new_value.as_str())
        {
            data.replaced.push(ReplacedValue {
                kind: record.kind,
                entity_id: record.entity_id.clone(),
                key: record.entity_id.clone(),
                old_value: old_value.unwrap_or_default(),
                new_value,
                from_device_id: record.hlc.device_id.clone(),
                at_ms: now_ms,
            });
        }
        data.values.insert(key.clone(), record.payload.clone());
        data.tombstones.remove(&key);
        data.meta.insert(
            key,
            MetaRow {
                hlc: record.hlc.clone(),
                origin_device_id: record.hlc.device_id.clone(),
                local_seq: seq,
            },
        );
        Ok(ApplyOutcome::Applied)
    }

    fn apply_remote_delete(
        &mut self,
        change: &RepChange,
        _own_device_id: &str,
        now_ms: i64,
    ) -> Result<ApplyOutcome, PortError> {
        let mut data = lock_fake(&self.data)?;
        let key = (change.kind, change.entity_id.clone());
        let outcome = decide_delete(
            &change.hlc,
            data.meta.get(&key).map(|row| &row.hlc),
            data.tombstones.get(&key).map(|row| &row.hlc),
        );
        if outcome != ApplyOutcome::Applied {
            return Ok(outcome);
        }
        // Taken before the rows move: the chain never reuses a number.
        let seq = data.next_seq();
        data.values.remove(&key);
        data.meta.remove(&key);
        data.tombstones.insert(
            key,
            TombRow {
                hlc: change.hlc.clone(),
                local_seq: seq,
                deleted_at_ms: now_ms,
            },
        );
        Ok(ApplyOutcome::Applied)
    }

    fn record_local_change(
        &mut self,
        kind: EntityKind,
        entity_id: &str,
        hlc: &Hlc,
        op: ChangeOp,
    ) -> Result<u64, PortError> {
        let mut data = lock_fake(&self.data)?;
        let key = (kind, entity_id.to_string());
        let seq = data.next_seq();
        match op {
            ChangeOp::Upsert => {
                data.tombstones.remove(&key);
                data.meta.insert(
                    key,
                    MetaRow {
                        hlc: hlc.clone(),
                        origin_device_id: hlc.device_id.clone(),
                        local_seq: seq,
                    },
                );
            }
            ChangeOp::Delete => {
                data.meta.remove(&key);
                data.tombstones.insert(
                    key,
                    TombRow {
                        hlc: hlc.clone(),
                        local_seq: seq,
                        deleted_at_ms: hlc.phys_ms as i64,
                    },
                );
            }
        }
        Ok(seq)
    }

    fn cursors(&self) -> Result<Vec<PeerCursor>, PortError> {
        let data = lock_fake(&self.data)?;
        Ok(data.cursors.values().cloned().collect())
    }

    fn save_cursor(&mut self, cursor: &PeerCursor) -> Result<(), PortError> {
        let mut data = lock_fake(&self.data)?;
        data.cursors
            .insert(cursor.device_id.clone(), cursor.clone());
        Ok(())
    }

    fn pending_count(&self, peer_acked_local_seq: u64) -> Result<u32, PortError> {
        let data = lock_fake(&self.data)?;
        let pending = data
            .meta
            .values()
            .map(|row| row.local_seq)
            .chain(data.tombstones.values().map(|row| row.local_seq))
            .filter(|seq| *seq > peer_acked_local_seq)
            .count();
        Ok(pending as u32)
    }

    fn digest(&self, kind: EntityKind) -> Result<KindDigest, PortError> {
        let data = lock_fake(&self.data)?;
        let hlcs: Vec<&Hlc> = data
            .meta
            .iter()
            .filter(|((k, _), _)| *k == kind)
            .map(|(_, row)| &row.hlc)
            .chain(
                data.tombstones
                    .iter()
                    .filter(|((k, _), _)| *k == kind)
                    .map(|(_, row)| &row.hlc),
            )
            .collect();
        let newest = hlcs.iter().copied().max_by(|a, b| a.order(b)).cloned();
        Ok(KindDigest {
            kind,
            count: hlcs.len() as u64,
            newest_hlc: newest,
        })
    }

    fn last_replaced(
        &self,
        kind: EntityKind,
        entity_id: &str,
    ) -> Result<Option<ReplacedValue>, PortError> {
        let data = lock_fake(&self.data)?;
        Ok(data
            .replaced
            .iter()
            .rev()
            .find(|row| row.kind == kind && row.entity_id == entity_id)
            .cloned())
    }

    fn latest_replaced(&self) -> Result<Option<ReplacedValue>, PortError> {
        let data = lock_fake(&self.data)?;
        Ok(data.replaced.last().cloned())
    }

    fn link_record(&self, destination: &str) -> Result<Option<LinkRecord>, PortError> {
        let data = lock_fake(&self.data)?;
        Ok(data.links.get(destination).cloned())
    }

    fn link_records(&self) -> Result<Vec<LinkRecord>, PortError> {
        let data = lock_fake(&self.data)?;
        Ok(data.links.values().cloned().collect())
    }

    fn links_to_release(&self, own_device_id: &str) -> Result<Vec<String>, PortError> {
        let data = lock_fake(&self.data)?;
        Ok(data
            .credential_rows
            .iter()
            .filter(|destination| {
                !data
                    .links
                    .get(*destination)
                    .is_some_and(|record| record.owned_by(own_device_id))
            })
            .cloned()
            .collect())
    }

    fn release_link_destination(&mut self, destination: &str) -> Result<(), PortError> {
        let mut data = lock_fake(&self.data)?;
        data.credential_rows.remove(destination);
        data.queue_rows.remove(destination);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::ReplicationState;

    fn hlc(phys: u64, logical: u32, device: &str) -> Hlc {
        Hlc {
            phys_ms: phys,
            logical,
            device_id: device.to_string(),
        }
    }

    #[test]
    fn local_writes_stamp_the_chain_and_a_foreign_win_records_the_replaced_own_value() {
        let mut store = InMemoryClusterReplication::new();
        let own = hlc(100, 0, "aa");
        store.write_local(EntityKind::Setting, "ftp_w", b"285", &own);
        assert_eq!(store.pending_count(0).unwrap(), 1);
        assert_eq!(store.changes_after(0).unwrap().len(), 1);
        // A newer foreign value wins and names the replaced own value.
        let foreign = ReplicatedRecord {
            kind: EntityKind::Setting,
            entity_id: "ftp_w".to_string(),
            hlc: hlc(200, 0, "bb"),
            payload: b"292".to_vec(),
        };
        let outcome = store.apply_remote(&foreign, "aa", 250).unwrap();
        assert_eq!(outcome, ApplyOutcome::Applied);
        assert_eq!(
            store.local_value_of(EntityKind::Setting, "ftp_w").unwrap(),
            Some("292".to_string())
        );
        let replaced = store
            .latest_replaced()
            .unwrap()
            .expect("own value replaced");
        assert_eq!(replaced.old_value, "285");
        assert_eq!(replaced.new_value, "292");
        assert_eq!(replaced.from_device_id, "bb");
        // The foreign value is raw: it did not take the own device id.
        assert_eq!(
            store
                .meta_hlc(EntityKind::Setting, "ftp_w")
                .unwrap()
                .device_id,
            "bb"
        );
        // An older foreign value is stale and changes nothing.
        let older = ReplicatedRecord {
            kind: EntityKind::Setting,
            entity_id: "ftp_w".to_string(),
            hlc: hlc(150, 0, "cc"),
            payload: b"300".to_vec(),
        };
        assert_eq!(
            store.apply_remote(&older, "aa", 260).unwrap(),
            ApplyOutcome::RejectedStale
        );
        assert_eq!(
            store.local_value_of(EntityKind::Setting, "ftp_w").unwrap(),
            Some("292".to_string())
        );
    }

    #[test]
    fn a_tombstone_forbids_the_ride_and_the_digest_counts_meta_and_tombstones() {
        let mut store = InMemoryClusterReplication::new();
        let ride = hlc(10, 0, "aa");
        store.write_local(EntityKind::Ride, "r1", b"{}", &ride);
        store.delete_local(EntityKind::Ride, "r1", &hlc(20, 0, "aa"), 20);
        assert!(store.is_tombstoned(EntityKind::Ride, "r1"));
        let resurrect = ReplicatedRecord {
            kind: EntityKind::Ride,
            entity_id: "r1".to_string(),
            hlc: hlc(999, 0, "bb"),
            payload: b"{}".to_vec(),
        };
        assert_eq!(
            store.apply_remote(&resurrect, "aa", 1_000).unwrap(),
            ApplyOutcome::RejectedTombstoned
        );
        let digest = store.digest(EntityKind::Ride).unwrap();
        assert_eq!(digest.count, 1);
        assert_eq!(digest.newest_hlc.unwrap().phys_ms, 20);
        // A foreign delete removes the local copy and leaves the tombstone.
        store.write_local(
            EntityKind::Planned,
            "w@2026-12-27",
            b"{}",
            &hlc(30, 0, "aa"),
        );
        let delete = RepChange {
            local_seq: 9,
            kind: EntityKind::Planned,
            entity_id: "w@2026-12-27".to_string(),
            hlc: hlc(40, 0, "bb"),
            op: ChangeOp::Delete,
        };
        assert_eq!(
            store.apply_remote_delete(&delete, "aa", 40).unwrap(),
            ApplyOutcome::Applied
        );
        assert!(store.is_tombstoned(EntityKind::Planned, "w@2026-12-27"));
        assert_eq!(store.payload(EntityKind::Planned, "w@2026-12-27"), None);
    }

    #[test]
    fn seeding_stamps_records_without_meta_with_the_origin_stamp_once() {
        let mut seeded = InMemoryClusterReplication::new();
        seeded
            .data
            .lock()
            .unwrap()
            .values
            .insert((EntityKind::Setting, "ftp_w".to_string()), b"285".to_vec());
        assert_eq!(seeded.seed_missing_meta("aa").unwrap(), 1);
        // Idempotent: a second seed writes nothing.
        assert_eq!(seeded.seed_missing_meta("aa").unwrap(), 0);
        let meta = seeded.meta_hlc(EntityKind::Setting, "ftp_w").unwrap();
        assert_eq!((meta.phys_ms, meta.logical), (0, 0));
        assert_eq!(meta.device_id, "aa");
        let changes = seeded.changes_after(0).unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].op, ChangeOp::Upsert);
    }

    #[test]
    fn the_fake_reads_back_its_rows_cursors_and_helpers() {
        let mut store = InMemoryClusterReplication::new();
        store.write_local(EntityKind::Setting, "ftp_w", b"285", &hlc(1_000, 0, "aa"));
        store.write_local(EntityKind::Ride, "r-1", b"{}", &hlc(1_100, 0, "aa"));
        store.delete_local(EntityKind::Ride, "r-2", &hlc(1_200, 0, "aa"), 1_250);
        assert_eq!(store.ids(EntityKind::Setting), vec!["ftp_w".to_string()]);
        assert_eq!(store.ids(EntityKind::Ride), vec!["r-1".to_string()]);
        assert_eq!(
            store.meta_hlc(EntityKind::Setting, "ftp_w"),
            Some(hlc(1_000, 0, "aa"))
        );
        assert!(store.is_tombstoned(EntityKind::Ride, "r-2"));
        assert_eq!(
            store.tombstone_deleted_at(EntityKind::Ride, "r-2"),
            Some(1_250)
        );
        assert_eq!(store.tombstone_deleted_at(EntityKind::Ride, "nope"), None);
        assert_eq!(
            store.local_value_of(EntityKind::Setting, "ftp_w").unwrap(),
            Some("285".to_string())
        );
        assert_eq!(
            store.local_value_of(EntityKind::Setting, "nope").unwrap(),
            None
        );
        assert_eq!(store.record_for(EntityKind::Ride, "nope").unwrap(), None);

        // The seed stamps only the records without a meta row.
        let seeded = store.seed_missing_meta("aa").unwrap();
        assert_eq!(seeded, 0, "both rows carry their meta already");
        let mut fresh = InMemoryClusterReplication::new();
        fresh
            .data
            .lock()
            .unwrap()
            .values
            .insert((EntityKind::Setting, "ftp_w".to_string()), b"285".to_vec());
        assert_eq!(fresh.seed_missing_meta("aa").unwrap(), 1);
        assert_eq!(fresh.seed_missing_meta("aa").unwrap(), 0);

        // record_local_change appends to the same chain.
        let seq = store
            .record_local_change(
                EntityKind::Setting,
                "max_hr_bpm",
                &hlc(2_000, 0, "aa"),
                ChangeOp::Upsert,
            )
            .unwrap();
        assert!(seq >= 3);
        let seq = store
            .record_local_change(
                EntityKind::Setting,
                "max_hr_bpm",
                &hlc(2_100, 0, "aa"),
                ChangeOp::Delete,
            )
            .unwrap();
        assert!(store.is_tombstoned(EntityKind::Setting, "max_hr_bpm"));
        assert!(seq >= 4);
        assert_eq!(
            store.pending_count(0).unwrap(),
            store.changes_after(0).unwrap().len() as u32
        );
        assert_eq!(store.pending_count(seq).unwrap(), 0);

        // Cursors and the digest.
        store
            .save_cursor(&PeerCursor {
                device_id: "bb".to_string(),
                peer_applied_seq: 2,
                peer_acked_local_seq: 3,
                last_converged_at_ms: Some(2_000),
                state: ReplicationState::Current,
            })
            .unwrap();
        assert_eq!(store.cursors().unwrap().len(), 1);
        assert!(store.cursor_of("bb").is_some());
        assert!(store.cursor_of("cc").is_none());
        let digest = store.digest(EntityKind::Ride).unwrap();
        assert_eq!(digest.count, 2, "one record and one tombstone");
        assert!(digest.newest_hlc.is_some());
        assert_eq!(store.digest(EntityKind::Planned).unwrap().newest_hlc, None);
    }

    #[test]
    fn the_fake_applies_and_records_replaced_values_like_the_store() {
        let mut store = InMemoryClusterReplication::new();
        store.write_local(EntityKind::Setting, "ftp_w", b"285", &hlc(1_000, 0, "aa"));
        store.write_local(EntityKind::Ride, "r-1", b"{\"a\":1}", &hlc(1_000, 0, "aa"));
        // The same ride payload under a newer HLC only advances its meta.
        let same = ReplicatedRecord {
            kind: EntityKind::Ride,
            entity_id: "r-1".to_string(),
            hlc: hlc(2_000, 0, "bb"),
            payload: b"{\"a\":1}".to_vec(),
        };
        assert_eq!(
            store.apply_remote(&same, "aa", 2_100).unwrap(),
            ApplyOutcome::Applied
        );
        assert_eq!(
            store.meta_hlc(EntityKind::Ride, "r-1"),
            Some(hlc(2_000, 0, "bb"))
        );
        // An older setting record is stale.
        let stale = ReplicatedRecord {
            kind: EntityKind::Setting,
            entity_id: "ftp_w".to_string(),
            hlc: hlc(500, 0, "bb"),
            payload: b"292".to_vec(),
        };
        assert_eq!(
            store.apply_remote(&stale, "aa", 2_200).unwrap(),
            ApplyOutcome::RejectedStale
        );
        // A newer one wins and records the replaced own value.
        let newer = ReplicatedRecord {
            kind: EntityKind::Setting,
            entity_id: "ftp_w".to_string(),
            hlc: hlc(3_000, 0, "bb"),
            payload: b"292".to_vec(),
        };
        assert_eq!(
            store.apply_remote(&newer, "aa", 3_100).unwrap(),
            ApplyOutcome::Applied
        );
        let replaced = store.latest_replaced().unwrap().expect("replaced row");
        assert_eq!(replaced.old_value, "285");
        assert_eq!(
            store
                .last_replaced(EntityKind::Setting, "ftp_w")
                .unwrap()
                .unwrap(),
            replaced
        );
        assert_eq!(
            store.last_replaced(EntityKind::Setting, "nope").unwrap(),
            None
        );
        assert_eq!(store.replaced().len(), 1);
        // A delete of a ride keeps it deleted; a second one is rejected.
        let delete = RepChange {
            local_seq: 9,
            kind: EntityKind::Ride,
            entity_id: "r-1".to_string(),
            hlc: hlc(4_000, 0, "bb"),
            op: ChangeOp::Delete,
        };
        assert_eq!(
            store.apply_remote_delete(&delete, "aa", 4_100).unwrap(),
            ApplyOutcome::Applied
        );
        assert!(store.is_tombstoned(EntityKind::Ride, "r-1"));
        assert_eq!(
            store.apply_remote_delete(&delete, "aa", 4_200).unwrap(),
            ApplyOutcome::RejectedTombstoned
        );
    }

    #[test]
    fn the_link_rows_seed_release_and_read_back_like_the_store() {
        let mut store = InMemoryClusterReplication::new();
        store.set_credential_row("intervals");
        store.set_queue_row("intervals");
        assert!(store.has_credential_row("intervals"));
        assert!(store.has_queue_row("intervals"));
        // No link record yet: the seed writes this device's own record.
        assert_eq!(store.seed_missing_meta("aa").unwrap(), 1);
        assert_eq!(store.seed_missing_meta("aa").unwrap(), 0, "idempotent");
        let record = store.link_record("intervals").unwrap().expect("seeded");
        assert_eq!(record.owner_device_id.as_deref(), Some("aa"));
        assert_eq!(store.link_records().unwrap().len(), 1);
        assert!(store.links_to_release("aa").unwrap().is_empty());

        // A record naming another device puts the credential row on the
        // release list; releasing clears the credential and queue rows.
        store.put_link_record(&LinkRecord {
            destination: "intervals".to_string(),
            owner_device_id: Some("bb".to_string()),
            owner_device_name: Some("bb".to_string()),
            taken_at_ms: 5,
        });
        assert_eq!(store.links_to_release("aa").unwrap(), vec!["intervals"]);
        assert!(store.link_record("nope").unwrap().is_none());
        store.release_link_destination("intervals").unwrap();
        assert!(!store.has_credential_row("intervals"));
        assert!(!store.has_queue_row("intervals"));
    }
}
