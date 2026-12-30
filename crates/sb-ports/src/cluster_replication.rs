//! The cluster replication port (Cluster-Sync replication slice, CLU-20,
//! CLU-21, CLU-22, PLT-06, PLT-13; `docs/planning/cluster-sync-plan.md` §4.2).
//!
//! The replication moves the athlete's own copy — rides with every ride set,
//! the ten `settings` columns, the template files and the planned entries —
//! between two *paired* devices over the existing mutual-TLS trust channel.
//! The rules of convergence are fixed by the plan §4.5 and live here as pure
//! functions so the store adapter and the engine cannot drift apart:
//!
//! * **Hybrid logical clock (HLC)** = `(phys_ms, logical, device_id)`. The
//!   local tick never runs backwards (`phys = max(now, last.phys)`); the
//!   receive rule advances the local clock past both the local and the remote
//!   stamp without re-stamping the stored record.
//! * **Total order**: the larger `phys_ms` wins, then the larger `logical`,
//!   and on a tie the **smaller device id** wins (byte-wise, §8.7.1 rule 3).
//! * **Rides are append-only** (the same `ride_id` is the same ride, never
//!   merged); every other entity is last-writer-wins on the HLC.
//! * **Deletions are tombstones**: a deleted entity does not come back.
//!
//! The port is synchronous, carries no `serde`, no runtime and no socket: the
//! store adapter implements [`ClusterReplicationStorePort`] over SQLite, the
//! engine in `sb-cluster` drives it over the wire.

use std::cmp::Ordering;

use crate::error::PortError;

/// The replication sub-version carried in `RepHello.rep` (plan §4.2). A peer
/// that speaks another value is refused with `protocol version` before a
/// single record is read or written (PLT-13). Version 2 adds the `link` and
/// `upload` entity kinds (plan §10.3): the digest set grows by two.
pub const REP_VERSION: u16 = 2;

/// Raw payload bytes per `RepChunk` (plan §4.2): 1900 bytes are 3800 hex
/// characters, which with the frame header stays under the 4 KiB frame limit
/// (`CLUSTER_MAX_FRAME_BYTES`).
pub const REP_CHUNK_RAW_BYTES: usize = 1900;

/// What one replicated record is (plan §4.2, §4.3, §10.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EntityKind {
    /// A ride with every ride set; `entity_id` is the `ride_id`.
    Ride,
    /// One replicated setting key (a `settings` column or one of the link and
    /// sync-configuration keys of plan §10.3); `entity_id` is the key.
    Setting,
    /// A template file in `<data-dir>/workouts/`; `entity_id` is the file stem.
    Template,
    /// One planned entry; `entity_id` is `<workout_id>@<YYYY-MM-DD>`.
    Planned,
    /// The link record of one destination (plan §10.3); `entity_id` is the
    /// destination word (`intervals`, `strava`, `garmin`). Upsert only: an
    /// unowned link is a payload, never a tombstone.
    Link,
    /// One converged per-ride upload state; `entity_id` is
    /// `<ride_id>@<destination>`. Upsert only: a deleted ride's tombstone
    /// forbids it.
    Upload,
}

impl EntityKind {
    /// Every kind, in the order digests are sent.
    pub const ALL: [EntityKind; 6] = [
        EntityKind::Ride,
        EntityKind::Setting,
        EntityKind::Template,
        EntityKind::Planned,
        EntityKind::Link,
        EntityKind::Upload,
    ];

    /// Whether the kind only ever travels as an `upsert` (plan §10.3): a link
    /// is "unowned" as a payload and an upload state ends with its ride's
    /// tombstone, so neither kind has a delete.
    pub fn upsert_only(self) -> bool {
        matches!(self, EntityKind::Link | EntityKind::Upload)
    }

    /// The contract word (`ride` | `setting` | `template` | `planned` |
    /// `link` | `upload`).
    pub fn word(self) -> &'static str {
        match self {
            EntityKind::Ride => "ride",
            EntityKind::Setting => "setting",
            EntityKind::Template => "template",
            EntityKind::Planned => "planned",
            EntityKind::Link => "link",
            EntityKind::Upload => "upload",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.word() == word)
    }
}

/// What a replicated change does to its entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeOp {
    /// The entity was written; a payload follows in the chunks.
    Upsert,
    /// The entity was deleted; the tombstone is the record, `byte_len = 0`.
    Delete,
}

impl ChangeOp {
    /// The contract word (`upsert` | `delete`).
    pub fn word(self) -> &'static str {
        match self {
            ChangeOp::Upsert => "upsert",
            ChangeOp::Delete => "delete",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "upsert" => Some(ChangeOp::Upsert),
            "delete" => Some(ChangeOp::Delete),
            _ => None,
        }
    }
}

/// The state word of one paired peer's replication (plan §3 PLT-05, §4.6):
/// exactly the four words the DSN-10 REPLICATION table shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplicationState {
    /// Connected, nothing pending, the digests agree.
    Current,
    /// Connected with changes this peer has not confirmed yet, or a running
    /// exchange.
    Pending,
    /// Not connected.
    Stale,
    /// The last exchange ended in an error (the cursor keeps the state).
    Blocked,
}

impl ReplicationState {
    /// Every state, in the order of the DTO words.
    pub const ALL: [ReplicationState; 4] = [
        ReplicationState::Current,
        ReplicationState::Pending,
        ReplicationState::Stale,
        ReplicationState::Blocked,
    ];

    /// The contract word (`current` | `pending` | `stale` | `blocked`).
    pub fn word(self) -> &'static str {
        match self {
            ReplicationState::Current => "current",
            ReplicationState::Pending => "pending",
            ReplicationState::Stale => "stale",
            ReplicationState::Blocked => "blocked",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.word() == word)
    }
}

/// A hybrid logical clock stamp (plan §4.5): wall-clock milliseconds, the
/// logical counter of the same millisecond and the device that produced it
/// (32 lowercase hex characters). The id names the *writer*, so the
/// tie-break is deterministic on both sides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hlc {
    pub phys_ms: u64,
    pub logical: u32,
    pub device_id: String,
}

impl Hlc {
    /// The local tick of a change written at `now_ms` (plan §4.5): the clock
    /// never runs backwards, and a change in the same millisecond bumps the
    /// logical counter.
    pub fn tick(last: Option<&Hlc>, now_ms: u64, device_id: &str) -> Hlc {
        match last {
            Some(last) if now_ms <= last.phys_ms => Hlc {
                phys_ms: last.phys_ms,
                logical: last.logical.saturating_add(1),
                device_id: device_id.to_string(),
            },
            _ => Hlc {
                phys_ms: now_ms,
                logical: 0,
                device_id: device_id.to_string(),
            },
        }
    }

    /// The receive rule: the local clock advances past the local `last` stamp
    /// and the incoming `remote` stamp at `now_ms` — the stored record itself
    /// is never re-stamped (plan §4.5).
    pub fn receive(last: Option<&Hlc>, remote: &Hlc, now_ms: u64, device_id: &str) -> Hlc {
        let local_phys = last.map(|hlc| hlc.phys_ms);
        let local_logical = last.map(|hlc| hlc.logical);
        let phys = now_ms.max(local_phys.unwrap_or(0)).max(remote.phys_ms);
        let logical = if local_phys == Some(phys) && remote.phys_ms == phys {
            local_logical
                .unwrap_or(0)
                .max(remote.logical)
                .saturating_add(1)
        } else if local_phys == Some(phys) {
            local_logical.unwrap_or(0).saturating_add(1)
        } else if remote.phys_ms == phys {
            remote.logical.saturating_add(1)
        } else {
            0
        };
        Hlc {
            phys_ms: phys,
            logical,
            device_id: device_id.to_string(),
        }
    }

    /// The total order of plan §4.5: `Ordering::Greater` means `self` wins —
    /// the larger `phys_ms`, then the larger `logical`, and on a tie the
    /// **smaller device id** (byte-wise).
    pub fn order(&self, other: &Hlc) -> Ordering {
        self.phys_ms
            .cmp(&other.phys_ms)
            .then_with(|| self.logical.cmp(&other.logical))
            .then_with(|| other.device_id.as_bytes().cmp(self.device_id.as_bytes()))
    }

    /// Whether `self` wins over `other` (strictly newer in the total order).
    pub fn beats(&self, other: &Hlc) -> bool {
        self.order(other) == Ordering::Greater
    }
}

/// One log entry as it travels over the wire: the header of a `RepRecord`
/// frame. `local_seq` is the position in the sender's change chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepChange {
    pub local_seq: u64,
    pub kind: EntityKind,
    pub entity_id: String,
    pub hlc: Hlc,
    pub op: ChangeOp,
}

/// The payload of one `upsert`: the record as it is stored (plan §4.3, JSON
/// bytes for a ride/setting/planned entry, the file bytes for a template).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplicatedRecord {
    pub kind: EntityKind,
    pub entity_id: String,
    pub hlc: Hlc,
    pub payload: Vec<u8>,
}

/// An applied foreign value replaced a value this device itself had written
/// — what the later UI message names (plan §3 CLU-21, §4.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacedValue {
    pub kind: EntityKind,
    pub entity_id: String,
    /// The machine word of the value (`ftp`, `maxHrBpm`, … or the template
    /// stem / planned key).
    pub key: String,
    pub old_value: String,
    pub new_value: String,
    pub from_device_id: String,
    pub at_ms: i64,
}

/// One paired peer's replication state inside [`ClusterSnapshot`](crate::ClusterSnapshot).
///
/// [`ClusterSnapshot`]: crate::ClusterSnapshot
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerReplicationState {
    pub device_id: String,
    pub state: ReplicationState,
    pub pending_count: u32,
    pub last_converged_at_ms: Option<i64>,
    pub last_hlc: Option<Hlc>,
    pub last_replaced: Option<ReplacedValue>,
}

/// The persisted cursor of one paired peer (plan §4.3
/// `cluster_replication_cursors`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerCursor {
    /// The peer's device id (`cluster_peers.device_id`, `ON DELETE CASCADE`).
    pub device_id: String,
    /// The highest `local_seq` of the **peer** this device has applied — goes
    /// out as `RepHello.applied_seq`.
    pub peer_applied_seq: u64,
    /// The highest **own** `local_seq` the peer has confirmed (`RepAck`).
    pub peer_acked_local_seq: u64,
    pub last_converged_at_ms: Option<i64>,
    pub state: ReplicationState,
}

/// The digest of one entity kind (plan §4.4 `RepDigest`): how many records
/// the store holds (meta rows **and** tombstones) and their newest HLC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KindDigest {
    pub kind: EntityKind,
    pub count: u64,
    pub newest_hlc: Option<Hlc>,
}

/// What applying one foreign change did to the local store (plan §4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyOutcome {
    /// The foreign change won and was written (meta/tombstone updated).
    Applied,
    /// The local value is newer (or equal): nothing was written.
    RejectedStale,
    /// A tombstone forbids the entity: nothing was written.
    RejectedTombstoned,
    /// A ride with this `ride_id` already exists with a different content:
    /// the local copy stays, the case is logged, nothing was merged.
    KeptLocalConflict,
}

impl ApplyOutcome {
    /// The contract word (`applied` | `rejected_stale` | `rejected_tombstoned`
    /// | `kept_local_conflict`) for logs and diagnostics.
    pub fn word(self) -> &'static str {
        match self {
            ApplyOutcome::Applied => "applied",
            ApplyOutcome::RejectedStale => "rejected_stale",
            ApplyOutcome::RejectedTombstoned => "rejected_tombstoned",
            ApplyOutcome::KeptLocalConflict => "kept_local_conflict",
        }
    }
}

/// The convergence rule (plan §4.5) as a pure decision, shared by the store
/// adapter and the test doubles:
///
/// * a tombstone forbids the entity — for a ride always (append-only, a
///   deleted ride never comes back), for a setting (settings are never
///   deleted, only LWW overwritten) and for an `upload` record (a deleted
///   ride's tombstone forbids its converged upload state, plan §10.3); a
///   template or a planned entry may be re-created after its delete by a
///   strictly newer HLC (delete then add again is a real user action),
///   otherwise the tombstone keeps it;
/// * otherwise the incoming `upsert` wins only if its HLC beats the local
///   meta HLC (strictly newer in the total order).
pub fn decide_apply(
    kind: EntityKind,
    incoming: &Hlc,
    local_meta: Option<&Hlc>,
    local_tombstone: Option<&Hlc>,
) -> ApplyOutcome {
    if let Some(tombstone) = local_tombstone {
        let final_kind = matches!(
            kind,
            EntityKind::Ride | EntityKind::Setting | EntityKind::Upload
        );
        if final_kind || !incoming.beats(tombstone) {
            return ApplyOutcome::RejectedTombstoned;
        }
    }
    match local_meta {
        Some(meta) if !incoming.beats(meta) => ApplyOutcome::RejectedStale,
        _ => ApplyOutcome::Applied,
    }
}

/// The convergence rule for a foreign `delete`: a tombstone that already
/// exists is `RejectedTombstoned`; a local value newer than the delete is
/// `RejectedStale`; otherwise the delete wins.
pub fn decide_delete(
    incoming: &Hlc,
    local_meta: Option<&Hlc>,
    local_tombstone: Option<&Hlc>,
) -> ApplyOutcome {
    if local_tombstone.is_some() {
        return ApplyOutcome::RejectedTombstoned;
    }
    match local_meta {
        Some(meta) if incoming.beats(meta) => ApplyOutcome::Applied,
        Some(_) => ApplyOutcome::RejectedStale,
        None => ApplyOutcome::Applied,
    }
}

/// The link state of one destination (plan §10.3, `cluster_link_state`): who
/// holds the destination's credential. `owner_device_id` and
/// `owner_device_name` are both `None` while the link is **unowned** (a
/// `disconnect` wrote that payload); `taken_at_ms` is the payload's instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRecord {
    pub destination: String,
    pub owner_device_id: Option<String>,
    pub owner_device_name: Option<String>,
    pub taken_at_ms: i64,
}

impl LinkRecord {
    /// Whether this record names `device_id` as the owner.
    pub fn owned_by(&self, device_id: &str) -> bool {
        self.owner_device_id.as_deref() == Some(device_id)
    }
}

/// The store side of the replication (plan §4.2, implementation in
/// `crates/sb-adapter-store/src/cluster_replication.rs`).
///
/// `record_local_change` is called by the store's own write paths (ride
/// insert, settings update, template write, planned update, every delete
/// path) inside the same transaction as the data row; `apply_remote` writes
/// the data row **raw** (never re-stamped) and updates
/// `cluster_replication_meta`.
pub trait ClusterReplicationStorePort {
    /// Stamp every replicated record that has no replication row yet with the
    /// deterministic origin stamp `(0, 0, device_id)` and the next `local_seq`
    /// (a record that existed before migration 0036 must travel on the first
    /// contact). Also reconciles template files with the meta rows. Answers
    /// how many meta rows were written.
    fn seed_missing_meta(&mut self, device_id: &str) -> Result<u32, PortError>;

    /// The meta and tombstone rows with `local_seq > seq`, ascending — the
    /// sender's window from the peer's applied cursor.
    fn changes_after(&self, seq: u64) -> Result<Vec<RepChange>, PortError>;

    /// The payload of one stored record (`None` when the record is not in
    /// the store).
    fn record_for(
        &self,
        kind: EntityKind,
        entity_id: &str,
    ) -> Result<Option<ReplicatedRecord>, PortError>;

    /// The local value of one entity as text (the old value of a replaced
    /// setting / template / planned entry); `None` when absent.
    fn local_value_of(
        &self,
        kind: EntityKind,
        entity_id: &str,
    ) -> Result<Option<String>, PortError>;

    /// Apply one foreign `upsert` after the convergence rule; writes the data
    /// row raw, updates the meta row and records a replaced own value when
    /// the replaced value's `origin_device_id` is `own_device_id`.
    fn apply_remote(
        &mut self,
        record: &ReplicatedRecord,
        own_device_id: &str,
        now_ms: i64,
    ) -> Result<ApplyOutcome, PortError>;

    /// Apply one foreign `delete` as a tombstone and delete the local copy
    /// through the existing delete path.
    fn apply_remote_delete(
        &mut self,
        change: &RepChange,
        own_device_id: &str,
        now_ms: i64,
    ) -> Result<ApplyOutcome, PortError>;

    /// Append one local change to the chain: `local_seq = MAX(local_seq) + 1`,
    /// meta row written (or removed and the tombstone written for a delete).
    fn record_local_change(
        &mut self,
        kind: EntityKind,
        entity_id: &str,
        hlc: &Hlc,
        op: ChangeOp,
    ) -> Result<u64, PortError>;

    /// Every cursor row, ordered by device id.
    fn cursors(&self) -> Result<Vec<PeerCursor>, PortError>;

    /// Insert or update one peer's cursor.
    fn save_cursor(&mut self, cursor: &PeerCursor) -> Result<(), PortError>;

    /// How many own change rows (`meta` + `tombstones`) the peer has not
    /// confirmed yet: rows with `local_seq > peer_acked_local_seq`.
    fn pending_count(&self, peer_acked_local_seq: u64) -> Result<u32, PortError>;

    /// Count and newest HLC of one entity kind (meta rows **and** tombstones).
    fn digest(&self, kind: EntityKind) -> Result<KindDigest, PortError>;

    /// The newest replaced value of one entity key.
    fn last_replaced(
        &self,
        kind: EntityKind,
        entity_id: &str,
    ) -> Result<Option<ReplacedValue>, PortError>;

    /// The newest replaced value of the whole store — what the DTO's single
    /// `lastReplaced` per peer carries (plan §4.6).
    fn latest_replaced(&self) -> Result<Option<ReplacedValue>, PortError>;

    /// The link record of one destination (plan §10.3); `None` while no
    /// record exists for it.
    fn link_record(&self, _destination: &str) -> Result<Option<LinkRecord>, PortError> {
        Ok(None)
    }

    /// Every link record of the store, ordered by destination.
    fn link_records(&self) -> Result<Vec<LinkRecord>, PortError> {
        Ok(Vec::new())
    }

    /// The destinations whose link record does **not** name `own_device_id`
    /// (another device or unowned) while a credential record is still stored
    /// here — what `reconcile_link_ownership` releases, key first
    /// (plan §10.6 point 4).
    fn links_to_release(&self, _own_device_id: &str) -> Result<Vec<String>, PortError> {
        Ok(Vec::new())
    }

    /// Delete the credential record and the queue rows of a released
    /// destination, leaving every ride, `ride_sync_state`, audit and setting
    /// row untouched (plan §10.6 point 4). Idempotent.
    fn release_link_destination(&mut self, _destination: &str) -> Result<(), PortError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hlc(phys_ms: u64, logical: u32, device: &str) -> Hlc {
        Hlc {
            phys_ms,
            logical,
            device_id: device.to_string(),
        }
    }

    #[test]
    fn the_contract_words_round_trip_and_unknown_words_are_none() {
        for kind in EntityKind::ALL {
            assert_eq!(EntityKind::parse(kind.word()), Some(kind));
        }
        assert_eq!(EntityKind::parse("other"), None);
        for op in [ChangeOp::Upsert, ChangeOp::Delete] {
            assert_eq!(ChangeOp::parse(op.word()), Some(op));
        }
        assert_eq!(ChangeOp::parse("merge"), None);
        for state in ReplicationState::ALL {
            assert_eq!(ReplicationState::parse(state.word()), Some(state));
        }
        assert_eq!(ReplicationState::parse("synced"), None);
        assert_eq!(ApplyOutcome::Applied.word(), "applied");
        assert_eq!(ApplyOutcome::RejectedStale.word(), "rejected_stale");
        assert_eq!(
            ApplyOutcome::RejectedTombstoned.word(),
            "rejected_tombstoned"
        );
        assert_eq!(
            ApplyOutcome::KeptLocalConflict.word(),
            "kept_local_conflict"
        );
        assert_eq!(REP_VERSION, 2);
        assert_eq!(REP_CHUNK_RAW_BYTES, 1900);
        // The two link-state kinds travel upsert-only (plan §10.3).
        for kind in EntityKind::ALL {
            let upsert_only = matches!(kind, EntityKind::Link | EntityKind::Upload);
            assert_eq!(kind.upsert_only(), upsert_only, "{}", kind.word());
        }
    }

    #[test]
    fn an_upload_record_of_a_deleted_ride_is_tombstoned_and_link_records_name_their_owner() {
        let newer = hlc(9, 0, "aa");
        let tombstone = hlc(1, 0, "bb");
        assert_eq!(
            decide_apply(EntityKind::Upload, &newer, None, Some(&tombstone)),
            ApplyOutcome::RejectedTombstoned
        );
        assert_eq!(
            decide_apply(EntityKind::Upload, &newer, Some(&hlc(2, 0, "bb")), None),
            ApplyOutcome::Applied
        );
        // A link record is last-writer-wins on its HLC like any other.
        assert_eq!(
            decide_apply(EntityKind::Link, &newer, Some(&hlc(2, 0, "bb")), None),
            ApplyOutcome::Applied
        );
        assert_eq!(
            decide_apply(EntityKind::Link, &tombstone, Some(&newer), None),
            ApplyOutcome::RejectedStale
        );
        let owned = LinkRecord {
            destination: "intervals".to_string(),
            owner_device_id: Some("aa".to_string()),
            owner_device_name: Some("Laptop".to_string()),
            taken_at_ms: 1_798_581_344_000,
        };
        assert!(owned.owned_by("aa"));
        assert!(!owned.owned_by("bb"));
        let unowned = LinkRecord {
            destination: "intervals".to_string(),
            owner_device_id: None,
            owner_device_name: None,
            taken_at_ms: 1,
        };
        assert!(!unowned.owned_by("aa"));
    }

    #[test]
    fn the_local_tick_never_runs_backwards_and_bumps_the_logical_counter() {
        let first = Hlc::tick(None, 1_000, "aa");
        assert_eq!(first, hlc(1_000, 0, "aa"));
        let same_ms = Hlc::tick(Some(&first), 1_000, "aa");
        assert_eq!(same_ms, hlc(1_000, 1, "aa"));
        // The wall clock jumped back (NTP, DST): the HLC stays ahead.
        let backwards = Hlc::tick(Some(&same_ms), 500, "aa");
        assert_eq!(backwards, hlc(1_000, 2, "aa"));
        let later = Hlc::tick(Some(&backwards), 2_000, "aa");
        assert_eq!(later, hlc(2_000, 0, "aa"));
    }

    #[test]
    fn the_receive_rule_advances_past_both_stamps() {
        let local = hlc(1_000, 2, "aa");
        let remote = hlc(1_000, 5, "bb");
        // Same physical ms on both sides: max logical + 1.
        assert_eq!(
            Hlc::receive(Some(&local), &remote, 1_000, "aa"),
            hlc(1_000, 6, "aa")
        );
        // Only the local stamp is at `now`: local logical + 1.
        let remote_old = hlc(900, 7, "bb");
        assert_eq!(
            Hlc::receive(Some(&local), &remote_old, 1_000, "aa"),
            hlc(1_000, 3, "aa")
        );
        // Only the remote stamp is at `now`: remote logical + 1.
        let now_later = Hlc::receive(Some(&local), &hlc(2_000, 4, "bb"), 2_000, "aa");
        assert_eq!(now_later, hlc(2_000, 5, "aa"));
        // `now` wins alone: logical 0.
        let now_alone = Hlc::receive(Some(&local), &hlc(1_500, 4, "bb"), 2_000, "aa");
        assert_eq!(now_alone, hlc(2_000, 0, "aa"));
        // No local stamp at all.
        assert_eq!(
            Hlc::receive(None, &hlc(1_500, 4, "bb"), 1_600, "aa"),
            hlc(1_600, 0, "aa")
        );
    }

    #[test]
    fn the_order_prefers_phys_then_logical_then_the_smaller_device_id() {
        assert!(hlc(2, 0, "zz").beats(&hlc(1, 9, "aa")));
        assert!(hlc(1, 1, "zz").beats(&hlc(1, 0, "aa")));
        // Tie on (phys, logical): the smaller device id wins, on both sides
        // the same way.
        let a = hlc(1, 0, "8f3c");
        let b = hlc(1, 0, "9c1f");
        assert!(a.beats(&b));
        assert!(!b.beats(&a));
        assert_eq!(a.order(&b), Ordering::Greater);
        assert_eq!(b.order(&a), Ordering::Less);
        assert_eq!(a.order(&a.clone()), Ordering::Equal);
        // The winner is the same whichever side compares.
        assert_eq!(a.order(&b), b.order(&a).reverse());
    }

    #[test]
    fn the_apply_decision_is_last_writer_wins_with_tombstones() {
        let newer = hlc(2, 0, "aa");
        let older = hlc(1, 0, "aa");
        assert_eq!(
            decide_apply(EntityKind::Setting, &newer, Some(&older), None),
            ApplyOutcome::Applied
        );
        assert_eq!(
            decide_apply(EntityKind::Setting, &older, Some(&newer), None),
            ApplyOutcome::RejectedStale
        );
        // A tombstone forbids the entity.
        assert_eq!(
            decide_apply(EntityKind::Setting, &newer, None, Some(&older)),
            ApplyOutcome::RejectedTombstoned
        );
        assert_eq!(
            decide_apply(EntityKind::Ride, &hlc(9, 0, "aa"), None, Some(&older)),
            ApplyOutcome::RejectedTombstoned
        );
        // A newer upsert on a planned entry re-creates it after its delete.
        assert_eq!(
            decide_apply(EntityKind::Planned, &newer, None, Some(&hlc(1, 5, "bb"))),
            ApplyOutcome::Applied
        );
        // Deletes: an existing tombstone stays, a newer local value wins.
        assert_eq!(
            decide_delete(&older, None, Some(&older)),
            ApplyOutcome::RejectedTombstoned
        );
        assert_eq!(
            decide_delete(&older, Some(&newer), None),
            ApplyOutcome::RejectedStale
        );
        assert_eq!(
            decide_delete(&newer, Some(&older), None),
            ApplyOutcome::Applied
        );
        assert_eq!(decide_delete(&newer, None, None), ApplyOutcome::Applied);
    }
}
