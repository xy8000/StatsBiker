//! The replication engine (Cluster-Sync replication slice, CLU-20, CLU-21,
//! CLU-22, PLT-06, PLT-13; `docs/planning/cluster-sync-plan.md` §4.1, §4.4,
//! §4.5).
//!
//! One [`ReplicationEngine`] runs per open trust channel (only after
//! `Accepted` flowed — never before trust). It drives the five `Rep*` frames
//! against the [`ClusterReplicationStorePort`] of this device:
//!
//! 1. `RepHello` carries the replication sub-version and the highest peer
//!    `local_seq` this device has applied. A mismatching `rep` answers
//!    `Refuse { reason: "protocol version" }` and closes the channel before a
//!    single record is read or written.
//! 2. Every meta/tombstone row of the own chain above the peer's applied
//!    cursor travels as `RepRecord` + `RepChunk`s (a payload larger than
//!    [`REP_CHUNK_RAW_BYTES`] is split, hex-encoded, so every frame stays
//!    under the 4 KiB limit).
//! 3. The receiver applies each entry under the convergence rule of the port
//!    (`decide_apply` / `decide_delete`), commits, advances the cursor and
//!    answers `RepAck { applied_seq }` — a rejected entry is acknowledged too
//!    (the peer must not repeat it forever).
//! 4. When nothing is left to send each side sends one `RepDigest` per entity
//!    kind; matching digests mark the peer `current` with `lastConvergedAtMs`,
//!    a mismatch keeps it `pending` and the next change re-triggers.
//!
//! The clock is the injected [`ClockPort`] of the service — the engine never
//! reads the wall clock itself (deterministic tests).

use std::collections::BTreeMap;

use sb_ports::{
    ChangeOp, ClusterReplicationStorePort, DeletionReason, EntityKind, Hlc, KindDigest, PeerCursor,
    REP_CHUNK_RAW_BYTES, REP_VERSION, RefusalReason, RepChange, ReplicatedRecord, ReplicationState,
};

use crate::protocol::{Frame, RepHlc};
use crate::trust::{hex_decode, hex_encode, sha256_hex};

/// The frames one `push_changes` step may produce (issue 669). A first-contact
/// catch-up of a large pending set is sent in bounded batches between the
/// link loop's reads and its 1 s `Ping` (plan §4.4 step 3: a `Ping` may stand
/// between two entries), never as one unbounded write burst that starves
/// both. One record with its chunks is never split across steps.
pub const PUSH_BATCH_FRAMES: usize = 32;

/// One engine step's answer: the frames to put on the wire right now, and
/// whether the channel has to be refused / closed.
#[derive(Debug, Default)]
pub struct EngineOutput {
    pub frames: Vec<Frame>,
    pub refuse: Option<RefusalReason>,
    pub close: bool,
    /// Destinations whose OS-keystore credential has to be deleted right now:
    /// a `link` record naming another device was applied (plan §10.6 point 2).
    /// The service deletes the key before it sends anything else of this step.
    pub key_releases: Vec<String>,
    /// The entity kinds of the remote records this step applied to the store
    /// (issue 692). Filled only when the store answered `Applied` — a kept
    /// local conflict or a rejected record is not a change.
    pub applied: Vec<EntityKind>,
    /// Short payload-free cause when the lane stopped in an error: the step
    /// word plus the store's short error word when a store call failed
    /// (`"seed: store"`, `"chunk"`, `"version"`). Never an error text or a
    /// payload (#764).
    pub failure: Option<String>,
}

/// The step a lane stops in (#764): a closed vocabulary shared with the
/// diagnostics export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FailStep {
    Seed,
    Changes,
    Record,
    Apply,
    Chunk,
    Digest,
    Version,
    KeyRelease,
}

impl FailStep {
    fn word(self) -> &'static str {
        match self {
            FailStep::Seed => "seed",
            FailStep::Changes => "changes",
            FailStep::Record => "record",
            FailStep::Apply => "apply",
            FailStep::Chunk => "chunk",
            FailStep::Digest => "digest",
            FailStep::Version => "version",
            FailStep::KeyRelease => "key release",
        }
    }
}

/// The header fields of one `RepRecord` frame of the peer.
struct RecordHeader<'a> {
    seq: u64,
    kind: &'a str,
    entity_id: &'a str,
    hlc: &'a RepHlc,
    op: &'a str,
    byte_len: u32,
    reason: Option<&'a str>,
}

/// The fields of one `RepChunk` frame of the peer.
struct ChunkHeader<'a> {
    seq: u64,
    index: u32,
    total: u32,
    hex: &'a str,
}

/// A partly received `upsert` (header seen, chunks still arriving).
struct IncomingRecord {
    change: RepChange,
    byte_len: u32,
    total: Option<u32>,
    chunks: BTreeMap<u32, Vec<u8>>,
}

/// The replication lane of one open channel with one paired peer.
pub struct ReplicationEngine {
    own_device_id: String,
    peer_device_id: String,
    hello_sent: bool,
    peer_hello: bool,
    /// Next own `local_seq` to send: everything above the peer's applied
    /// cursor travels on this channel.
    send_cursor: u64,
    /// The highest own `local_seq` the peer confirmed (`RepHello.applied_seq`
    /// / `RepAck.applied_seq`).
    peer_acked_local_seq: u64,
    /// The highest *peer* `local_seq` this device has applied (our
    /// `RepHello.applied_seq`).
    peer_applied_seq: u64,
    cursor_state: ReplicationState,
    last_converged_at_ms: Option<i64>,
    incoming: BTreeMap<u64, IncomingRecord>,
    peer_digests: BTreeMap<EntityKind, KindDigest>,
    sent_digests: BTreeMap<EntityKind, KindDigest>,
    /// Issue 801: the kinds whose digest still differed from the peer's after
    /// the last settle — the blocking vocabulary the `syncState` reason names.
    diverging: Vec<EntityKind>,
    failed: bool,
    /// The short payload-free cause when the lane stopped in an error (#764).
    failure: Option<String>,
    /// Payload-free notes for the diagnostics log (outcomes, conflicts).
    notes: Vec<String>,
}

impl ReplicationEngine {
    /// A new lane for the peer `peer_device_id` of the device `own_device_id`.
    pub fn new(own_device_id: &str, peer_device_id: &str) -> Self {
        Self {
            own_device_id: own_device_id.to_string(),
            peer_device_id: peer_device_id.to_string(),
            hello_sent: false,
            peer_hello: false,
            send_cursor: 0,
            peer_acked_local_seq: 0,
            peer_applied_seq: 0,
            cursor_state: ReplicationState::Pending,
            last_converged_at_ms: None,
            incoming: BTreeMap::new(),
            peer_digests: BTreeMap::new(),
            sent_digests: BTreeMap::new(),
            diverging: Vec::new(),
            failed: false,
            failure: None,
            notes: Vec::new(),
        }
    }

    /// Whether the lane ended in an error (the cursor keeps `blocked`).
    pub fn is_failed(&self) -> bool {
        self.failed
    }

    /// The short payload-free cause of a failed lane, or `None` while it
    /// runs (`"seed: store"`, `"chunk"`, `"version"`, `"key release"`, #764).
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// The payload-free notes of this lane (diagnostics; never carries a
    /// payload or a secret). Published into the service state after every
    /// step (#766) so they outlive the worker and reach the diagnostics
    /// export.
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// The persisted/current replication state of this lane's peer cursor.
    pub fn cursor_state(&self) -> ReplicationState {
        self.cursor_state
    }

    /// Issue 801: the entity kinds whose peer digest still differs from the
    /// local one after the last settle, in the closed `EntityKind::word()`
    /// vocabulary (`ride`, `setting`, …); empty when converged or before the
    /// first settle.
    pub fn diverging_kinds(&self) -> Vec<&'static str> {
        self.diverging.iter().map(|kind| kind.word()).collect()
    }

    /// Reopen a lane that stopped in an error on the same channel (#782):
    /// keep the loaded cursor progress, reset `blocked` back to `pending`,
    /// resume the send window from the peer's confirmation, re-arm pending
    /// key releases and send a fresh `RepHello` so the peer re-exchanges its
    /// records and digests. A failing seed fails the lane again.
    pub fn resume(
        &mut self,
        store: &mut dyn ClusterReplicationStorePort,
        _now_ms: i64,
        attempt: u32,
    ) -> EngineOutput {
        let previous = self
            .failure
            .clone()
            .unwrap_or_else(|| "unknown".to_string());
        let mut out = EngineOutput::default();
        self.failed = false;
        self.failure = None;
        self.incoming.clear();
        self.peer_digests.clear();
        self.sent_digests.clear();
        self.diverging.clear();
        // Reload the persisted cursor exactly like `begin`: the store is the
        // contract state, a failed lane never leaves its progress in memory.
        if let Ok(cursors) = store.cursors()
            && let Some(cursor) = cursors
                .into_iter()
                .find(|cursor| cursor.device_id == self.peer_device_id)
        {
            self.peer_applied_seq = cursor.peer_applied_seq;
            self.peer_acked_local_seq = cursor.peer_acked_local_seq;
            self.cursor_state = cursor.state;
            self.last_converged_at_ms = cursor.last_converged_at_ms;
        }
        if self.cursor_state == ReplicationState::Blocked {
            self.cursor_state = ReplicationState::Pending;
            self.save_cursor(store);
        }
        // The peer sends no second hello for this channel: resume the send
        // window from its confirmed cursor and skip the handshake wait.
        self.send_cursor = self.peer_acked_local_seq;
        self.hello_sent = true;
        self.peer_hello = true;
        self.note(format!(
            "replication lane reopened (attempt {attempt}) after: {previous}"
        ));
        if let Ok(destinations) = store.links_to_release(&self.own_device_id) {
            out.key_releases.extend(destinations);
        }
        if let Err(error) = store.seed_missing_meta(&self.own_device_id) {
            return self.fail(store, out, FailStep::Seed, Some(&error));
        }
        out.frames.push(Frame::RepHello {
            rep: REP_VERSION,
            applied_seq: self.peer_applied_seq,
        });
        out
    }

    /// First step of the channel: load the peer's cursor, stamp records that
    /// have no meta row yet and send `RepHello`.
    pub fn begin(
        &mut self,
        store: &mut dyn ClusterReplicationStorePort,
        _now_ms: i64,
    ) -> EngineOutput {
        if self.hello_sent {
            return EngineOutput::default();
        }
        let mut out = EngineOutput::default();
        // The cursor is loaded before anything can fail: a failing seed must
        // never overwrite the peer's confirmed progress with zeros (#764).
        if let Ok(cursors) = store.cursors()
            && let Some(cursor) = cursors
                .into_iter()
                .find(|cursor| cursor.device_id == self.peer_device_id)
        {
            self.peer_applied_seq = cursor.peer_applied_seq;
            self.peer_acked_local_seq = cursor.peer_acked_local_seq;
            self.cursor_state = cursor.state;
            self.last_converged_at_ms = cursor.last_converged_at_ms;
        }
        if let Err(error) = store.seed_missing_meta(&self.own_device_id) {
            return self.fail(store, out, FailStep::Seed, Some(&error));
        }
        self.hello_sent = true;
        out.frames.push(Frame::RepHello {
            rep: REP_VERSION,
            applied_seq: self.peer_applied_seq,
        });
        out
    }

    /// Handle one replication frame of the peer.
    pub fn on_frame(
        &mut self,
        frame: &Frame,
        store: &mut dyn ClusterReplicationStorePort,
        now_ms: i64,
    ) -> EngineOutput {
        if self.failed {
            return EngineOutput {
                close: true,
                ..EngineOutput::default()
            };
        }
        let out = EngineOutput::default();
        match frame {
            Frame::RepHello { rep, applied_seq } => self.on_hello(*rep, *applied_seq, store, out),
            Frame::RepRecord {
                seq,
                kind,
                entity_id,
                hlc,
                op,
                byte_len,
                reason,
            } => {
                let header = RecordHeader {
                    seq: *seq,
                    kind,
                    entity_id,
                    hlc,
                    op,
                    byte_len: *byte_len,
                    reason: reason.as_deref(),
                };
                self.on_record(&header, store, now_ms, out)
            }
            Frame::RepChunk {
                seq,
                index,
                total,
                hex,
            } => {
                let chunk = ChunkHeader {
                    seq: *seq,
                    index: *index,
                    total: *total,
                    hex,
                };
                self.on_chunk(&chunk, store, now_ms, out)
            }
            Frame::RepAck { applied_seq } => self.on_ack(*applied_seq, store, out),
            Frame::RepDigest {
                kind,
                count,
                newest_hlc,
            } => self.on_digest(kind, *count, newest_hlc.as_ref(), store, now_ms, out),
            _ => out,
        }
    }

    /// Handle a `RepHello`: a foreign replication sub-version is refused
    /// before a record is read or written, otherwise the peer's applied
    /// cursor sets the send window and the own changes above it go out.
    fn on_hello(
        &mut self,
        rep: u16,
        applied_seq: u64,
        store: &mut dyn ClusterReplicationStorePort,
        mut out: EngineOutput,
    ) -> EngineOutput {
        if rep != REP_VERSION {
            // PLT-13: a replication sub-version this build does not
            // speak is refused before a record is read or written.
            self.cursor_state = ReplicationState::Blocked;
            self.save_cursor(store);
            let failure = FailStep::Version.word().to_string();
            self.failure = Some(failure.clone());
            self.note(format!("replication lane stopped in an error: {failure}"));
            out.failure = Some(failure);
            out.refuse = Some(RefusalReason::ProtocolVersion);
            out.close = true;
            return out;
        }
        // Issue 782: a second `RepHello` on this channel means the peer
        // reopened its lane — re-send every digest so both sides compare
        // fresh counts instead of the pre-failure ones.
        if self.peer_hello {
            self.sent_digests.clear();
        }
        self.peer_hello = true;
        // The peer's applied_seq is the highest own local_seq it has
        // applied: the send window starts there.
        self.send_cursor = applied_seq;
        self.peer_acked_local_seq = applied_seq;
        self.save_cursor(store);
        self.push_changes(store, &mut out);
        out
    }

    /// Handle a `RepRecord` header: a delete applies at once, an upsert only
    /// opens the transfer whose chunks follow.
    fn on_record(
        &mut self,
        header: &RecordHeader<'_>,
        store: &mut dyn ClusterReplicationStorePort,
        now_ms: i64,
        mut out: EngineOutput,
    ) -> EngineOutput {
        let Some(kind) = EntityKind::parse(header.kind) else {
            return self.fail(store, out, FailStep::Record, None);
        };
        let Some(op) = ChangeOp::parse(header.op) else {
            return self.fail(store, out, FailStep::Record, None);
        };
        // Only a delete carries a reason; an unknown word or a reason on an
        // upsert is a malformed record (issue 784).
        let reason = match (op, header.reason) {
            (ChangeOp::Delete, None) => Some(DeletionReason::Athlete),
            (ChangeOp::Delete, Some(word)) => match DeletionReason::parse(word) {
                Some(reason) => Some(reason),
                None => return self.fail(store, out, FailStep::Record, None),
            },
            (ChangeOp::Upsert, None) => None,
            (ChangeOp::Upsert, Some(_)) => return self.fail(store, out, FailStep::Record, None),
        };
        let change = RepChange {
            local_seq: header.seq,
            kind,
            entity_id: header.entity_id.to_owned(),
            hlc: Hlc {
                phys_ms: header.hlc.phys_ms,
                logical: header.hlc.logical,
                device_id: header.hlc.device_id.clone(),
            },
            op,
            reason,
        };
        match op {
            ChangeOp::Delete => {
                let outcome = store.apply_remote_delete(&change, &self.own_device_id, now_ms);
                match outcome {
                    Ok(outcome) => {
                        self.note(format!(
                            "delete {} {}: {}",
                            kind.word(),
                            header.entity_id,
                            outcome.word()
                        ));
                        if outcome == sb_ports::ApplyOutcome::Applied {
                            out.applied.push(kind);
                        }
                        self.advance_applied(header.seq, store, &mut out);
                    }
                    Err(error) => {
                        return self.fail_record(
                            store,
                            out,
                            FailStep::Apply,
                            &FailedRecord::of(&change),
                            &error,
                        );
                    }
                }
                out
            }
            ChangeOp::Upsert => {
                if header.byte_len == 0 {
                    return self.fail(store, out, FailStep::Record, None);
                }
                self.incoming.insert(
                    header.seq,
                    IncomingRecord {
                        change,
                        byte_len: header.byte_len,
                        total: None,
                        chunks: BTreeMap::new(),
                    },
                );
                out
            }
        }
    }

    /// Handle one `RepChunk` of an open upsert transfer; the last chunk
    /// reassembles and applies the record.
    fn on_chunk(
        &mut self,
        chunk: &ChunkHeader<'_>,
        store: &mut dyn ClusterReplicationStorePort,
        now_ms: i64,
        out: EngineOutput,
    ) -> EngineOutput {
        let Some(record) = self.incoming.get_mut(&chunk.seq) else {
            return self.fail(store, out, FailStep::Chunk, None);
        };
        if chunk.total == 0 || chunk.index >= chunk.total {
            return self.fail(store, out, FailStep::Chunk, None);
        }
        if let Some(known) = record.total
            && known != chunk.total
        {
            return self.fail(store, out, FailStep::Chunk, None);
        }
        record.total = Some(chunk.total);
        let Some(bytes) = hex_decode(chunk.hex) else {
            return self.fail(store, out, FailStep::Chunk, None);
        };
        if bytes.len() > REP_CHUNK_RAW_BYTES {
            return self.fail(store, out, FailStep::Chunk, None);
        }
        record.chunks.insert(chunk.index, bytes);
        if record.chunks.len() as u32 == chunk.total {
            return self.complete_chunk(chunk.seq, store, now_ms, out);
        }
        out
    }

    /// Every chunk of `seq` arrived: reassemble the payload, apply it and
    /// advance the applied cursor.
    fn complete_chunk(
        &mut self,
        seq: u64,
        store: &mut dyn ClusterReplicationStorePort,
        now_ms: i64,
        mut out: EngineOutput,
    ) -> EngineOutput {
        let record = match self.incoming.remove(&seq) {
            Some(record) => record,
            None => return self.fail(store, out, FailStep::Chunk, None),
        };
        let Some(payload) = reassemble(&record.chunks, record.total.unwrap_or(0)) else {
            return self.fail(store, out, FailStep::Chunk, None);
        };
        if payload.len() as u32 != record.byte_len {
            return self.fail(store, out, FailStep::Chunk, None);
        }
        let kind = record.change.kind;
        let entity_id = record.change.entity_id.clone();
        let replicated = ReplicatedRecord {
            kind,
            entity_id: entity_id.clone(),
            hlc: record.change.hlc.clone(),
            payload,
        };
        match store.apply_remote(&replicated, &self.own_device_id, now_ms) {
            Ok(outcome) => {
                self.note_applied(kind, &entity_id, &replicated.payload, outcome);
                if outcome == sb_ports::ApplyOutcome::Applied {
                    out.applied.push(kind);
                }
                // A link record that stopped naming this device releases this
                // device's keystore key — the service deletes it before it
                // sends or applies anything else (plan §10.6 point 2).
                if outcome == sb_ports::ApplyOutcome::Applied
                    && let Some(destination) =
                        link_key_release(kind, &entity_id, &replicated.payload, &self.own_device_id)
                {
                    out.key_releases.push(destination);
                }
            }
            Err(error) => {
                return self.fail_record(
                    store,
                    out,
                    FailStep::Apply,
                    &FailedRecord::of(&record.change),
                    &error,
                );
            }
        }
        self.advance_applied(seq, store, &mut out);
        out
    }

    /// Log one applied remote record: a kept local conflict names the
    /// incoming digest, any other outcome names the payload digest.
    fn note_applied(
        &mut self,
        kind: EntityKind,
        entity_id: &str,
        payload: &[u8],
        outcome: sb_ports::ApplyOutcome,
    ) {
        if outcome == sb_ports::ApplyOutcome::KeptLocalConflict {
            // Rides are append-only: the same ride id with
            // other content keeps the local copy and the
            // log names the incoming digest (plan §6.2).
            // The store settles its meta row on the incoming
            // HLC, so the digest converges (issue 801).
            self.note(conflict_note(kind, entity_id, payload));
        } else {
            let digest = sha256_hex(payload);
            self.note(format!(
                "upsert {} {}: {} (digest {})",
                kind.word(),
                entity_id,
                outcome.word(),
                &digest[..8]
            ));
        }
    }

    /// Handle a `RepAck`: the peer committed everything up to `applied_seq`.
    fn on_ack(
        &mut self,
        applied_seq: u64,
        store: &mut dyn ClusterReplicationStorePort,
        out: EngineOutput,
    ) -> EngineOutput {
        if applied_seq > self.peer_acked_local_seq {
            self.peer_acked_local_seq = applied_seq;
        }
        self.save_cursor(store);
        out
    }

    /// Handle one `RepDigest` of the peer: remember it and re-decide
    /// `current` / `pending`.
    fn on_digest(
        &mut self,
        kind: &str,
        count: u64,
        newest_hlc: Option<&RepHlc>,
        store: &mut dyn ClusterReplicationStorePort,
        now_ms: i64,
        mut out: EngineOutput,
    ) -> EngineOutput {
        let Some(kind) = EntityKind::parse(kind) else {
            return self.fail(store, out, FailStep::Digest, None);
        };
        let digest = KindDigest {
            kind,
            count,
            newest_hlc: newest_hlc.map(hlc_from_wire),
        };
        self.peer_digests.insert(kind, digest);
        self.settle(store, now_ms, &mut out);
        out
    }

    /// Periodic step of the lane: send what is new, and once quiescent send
    /// the digests and decide `current` / `pending`.
    pub fn tick(
        &mut self,
        store: &mut dyn ClusterReplicationStorePort,
        now_ms: i64,
    ) -> EngineOutput {
        let mut out = EngineOutput::default();
        if self.failed || !self.hello_sent || !self.peer_hello {
            return out;
        }
        if self.push_changes(store, &mut out) {
            // A send failure already marked the lane failed.
            return out;
        }
        if !out.frames.is_empty() || !self.incoming.is_empty() {
            return out;
        }
        // Quiescent: records without a meta row (a template file written, a
        // row created before migration 0036) get their origin stamp now.
        match store.seed_missing_meta(&self.own_device_id) {
            Ok(0) => {}
            Ok(_) => {
                if self.push_changes(store, &mut out) {
                    return out;
                }
                if !out.frames.is_empty() {
                    return out;
                }
            }
            Err(error) => return self.fail(store, out, FailStep::Seed, Some(&error)),
        }
        self.settle(store, now_ms, &mut out);
        out
    }

    /// Send the digests that changed and compare them with the peer's.
    fn settle(
        &mut self,
        store: &mut dyn ClusterReplicationStorePort,
        now_ms: i64,
        out: &mut EngineOutput,
    ) {
        let mut local: BTreeMap<EntityKind, KindDigest> = BTreeMap::new();
        for kind in EntityKind::ALL {
            let digest = match store.digest(kind) {
                Ok(digest) => digest,
                Err(error) => {
                    self.fail_into(store, out, FailStep::Digest, Some(&error), None);
                    return;
                }
            };
            local.insert(kind, digest);
        }
        for kind in EntityKind::ALL {
            let digest = &local[&kind];
            if self.sent_digests.get(&kind) != Some(digest) {
                out.frames.push(Frame::RepDigest {
                    kind: kind.word().to_string(),
                    count: digest.count,
                    newest_hlc: digest.newest_hlc.as_ref().map(hlc_to_wire),
                });
                self.sent_digests.insert(kind, digest.clone());
            }
        }
        if local.is_empty() {
            return;
        }
        // Issue 801: name the kinds that block convergence (closed vocabulary).
        self.diverging = EntityKind::ALL
            .iter()
            .copied()
            .filter(|kind| self.peer_digests.get(kind) != Some(&local[kind]))
            .collect();
        let converged = self.diverging.is_empty();
        if converged {
            if self.cursor_state != ReplicationState::Current || self.last_converged_at_ms.is_none()
            {
                self.cursor_state = ReplicationState::Current;
                self.last_converged_at_ms = Some(now_ms);
                self.save_cursor(store);
            }
        } else if self.cursor_state == ReplicationState::Current {
            self.cursor_state = ReplicationState::Pending;
            self.save_cursor(store);
        }
    }

    /// Send own changes above the send cursor, at most
    /// [`PUSH_BATCH_FRAMES`] frames per step (issue 669): the next step
    /// continues from the cursor, so the link loop reads and sends its
    /// keepalive between the batches (plan §4.4 step 3). Answers whether the
    /// lane failed (the caller stops sending then).
    fn push_changes(
        &mut self,
        store: &mut dyn ClusterReplicationStorePort,
        out: &mut EngineOutput,
    ) -> bool {
        let budget_start = out.frames.len();
        let changes = match store.changes_after(self.send_cursor) {
            Ok(changes) => changes,
            Err(error) => {
                self.fail_into(store, out, FailStep::Changes, Some(&error), None);
                return true;
            }
        };
        for change in changes {
            if out.frames.len() - budget_start >= PUSH_BATCH_FRAMES {
                break;
            }
            if change.local_seq <= self.send_cursor {
                continue;
            }
            match change.op {
                ChangeOp::Delete => {
                    out.frames.push(Frame::RepRecord {
                        seq: change.local_seq,
                        kind: change.kind.word().to_string(),
                        entity_id: change.entity_id.clone(),
                        hlc: hlc_to_wire(&change.hlc),
                        op: change.op.word().to_string(),
                        byte_len: 0,
                        reason: change.reason.map(|r| r.word().to_string()),
                    });
                }
                ChangeOp::Upsert => {
                    let stored = match store.record_for(change.kind, &change.entity_id) {
                        Ok(stored) => stored,
                        Err(error) => {
                            self.fail_record_into(
                                store,
                                out,
                                FailStep::Record,
                                &FailedRecord::of(&change),
                                &error,
                            );
                            return true;
                        }
                    };
                    if let Some(stored) = stored {
                        let chunks = chunk_payload(&stored.payload);
                        let total = chunks.len() as u32;
                        out.frames.push(Frame::RepRecord {
                            seq: change.local_seq,
                            kind: change.kind.word().to_string(),
                            entity_id: change.entity_id.clone(),
                            hlc: hlc_to_wire(&change.hlc),
                            op: change.op.word().to_string(),
                            byte_len: stored.payload.len() as u32,
                            reason: None,
                        });
                        for (index, hex) in chunks.into_iter().enumerate() {
                            out.frames.push(Frame::RepChunk {
                                seq: change.local_seq,
                                index: index as u32,
                                total,
                                hex,
                            });
                        }
                    }
                }
            }
            self.send_cursor = change.local_seq;
        }
        false
    }

    /// One applied entry: advance the peer-applied cursor, persist it and
    /// acknowledge (only after the store commit — the apply call returned).
    fn advance_applied(
        &mut self,
        seq: u64,
        store: &mut dyn ClusterReplicationStorePort,
        out: &mut EngineOutput,
    ) {
        if seq > self.peer_applied_seq {
            self.peer_applied_seq = seq;
        }
        self.save_cursor(store);
        out.frames.push(Frame::RepAck {
            applied_seq: self.peer_applied_seq,
        });
    }

    fn save_cursor(&mut self, store: &mut dyn ClusterReplicationStorePort) {
        let cursor = PeerCursor {
            device_id: self.peer_device_id.clone(),
            peer_applied_seq: self.peer_applied_seq,
            peer_acked_local_seq: self.peer_acked_local_seq,
            last_converged_at_ms: self.last_converged_at_ms,
            state: self.cursor_state,
        };
        let _ = store.save_cursor(&cursor);
    }

    fn fail(
        &mut self,
        store: &mut dyn ClusterReplicationStorePort,
        mut out: EngineOutput,
        step: FailStep,
        cause: Option<&sb_ports::PortError>,
    ) -> EngineOutput {
        self.fail_into(store, &mut out, step, cause, None);
        out
    }

    /// Mark the lane failed in `out` after noting the record the step was
    /// working on (#779): the record note first, then the closed failure word
    /// of [`Self::fail_into`].
    fn fail_record(
        &mut self,
        store: &mut dyn ClusterReplicationStorePort,
        mut out: EngineOutput,
        step: FailStep,
        record: &FailedRecord<'_>,
        cause: &sb_ports::PortError,
    ) -> EngineOutput {
        self.fail_record_into(store, &mut out, step, record, cause);
        out
    }

    /// The record-note-then-fail variant of [`Self::fail_into`] for the steps
    /// that were working on one record (#779).
    fn fail_record_into(
        &mut self,
        store: &mut dyn ClusterReplicationStorePort,
        out: &mut EngineOutput,
        step: FailStep,
        record: &FailedRecord<'_>,
        cause: &sb_ports::PortError,
    ) {
        self.note(record_failure_note(step, record, cause));
        self.fail_into(store, out, step, Some(cause), Some(record));
    }

    /// Record one structured entry of the generic failure ring (issue 781)
    /// for a step that failed: the scope is the cluster, the operation follows
    /// the step, the class is the cause's short word (or `replication` when
    /// the step failed without a port error) and the entity comes from the
    /// failing record when one was known.
    fn record_failure_context(
        &self,
        step: FailStep,
        cause: Option<&sb_ports::PortError>,
        record: Option<&FailedRecord<'_>>,
    ) {
        let operation = match step {
            FailStep::Apply => sb_ports::FailureOperation::Apply,
            FailStep::Record => sb_ports::FailureOperation::Record,
            _ => sb_ports::FailureOperation::Run,
        };
        let error_class = cause
            .map(sb_ports::PortError::short_word)
            .unwrap_or(sb_ports::ERROR_CLASS_REPLICATION);
        let detail = match cause {
            Some(sb_ports::PortError::Store(message)) => message.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        };
        let mut entry =
            sb_ports::FailureRecord::new(sb_ports::FailureScope::Cluster, operation, error_class)
                .detail(&detail);
        if let Some(record) = record {
            entry = entry
                .entity(record.kind.word(), record.entity_id)
                .seq(record.seq)
                .hlc(&format!(
                    "{}.{}.{}",
                    record.hlc.phys_ms, record.hlc.logical, record.hlc.device_id
                ));
        }
        sb_ports::record_failure(entry);
    }

    /// Mark the lane failed in `out` and in the persisted cursor: only the
    /// cursor `state` becomes `blocked` — the loaded peer cursors and
    /// `last_converged_at_ms` stay untouched (#764).
    fn fail_into(
        &mut self,
        store: &mut dyn ClusterReplicationStorePort,
        out: &mut EngineOutput,
        step: FailStep,
        cause: Option<&sb_ports::PortError>,
        record: Option<&FailedRecord<'_>>,
    ) {
        self.record_failure_context(step, cause, record);
        self.failed = true;
        self.cursor_state = ReplicationState::Blocked;
        self.save_cursor(store);
        let cause_word = cause.map(sb_ports::PortError::short_word);
        let failure = match cause_word {
            Some(word) => format!("{}: {word}", step.word()),
            None => step.word().to_string(),
        };
        self.note(format!("replication lane stopped in an error: {failure}"));
        self.failure = Some(failure.clone());
        out.failure = Some(failure);
        out.close = true;
    }

    /// The lane stops in an error after a refused keystore deletion (plan
    /// §10.6 point 2): the cursor keeps `blocked` and the next run repeats the
    /// apply — never a silent "carry on". The blocked state is persisted so a
    /// restart cannot clear it and the loaded cursor progress is kept.
    pub fn mark_key_release_failed(&mut self, store: &mut dyn ClusterReplicationStorePort) {
        self.failed = true;
        self.cursor_state = ReplicationState::Blocked;
        self.save_cursor(store);
        let failure = FailStep::KeyRelease.word().to_string();
        self.note(format!(
            "replication lane stopped in an error: {failure} (the released credential was not deleted)"
        ));
        self.failure = Some(failure);
    }

    fn note(&mut self, note: String) {
        if self.notes.len() >= 64 {
            self.notes.remove(0);
        }
        self.notes.push(clamp_note(note));
    }
}

/// Clamp one lane note to at most 256 chars (#766): a store error text can
/// never bloat the diagnostics export. Cuts at a char boundary and appends
/// `…` when truncated.
fn clamp_note(note: String) -> String {
    const NOTE_MAX_CHARS: usize = 256;
    if note.chars().count() <= NOTE_MAX_CHARS {
        return note;
    }
    let mut clamped: String = note.chars().take(NOTE_MAX_CHARS - 1).collect();
    clamped.push('…');
    clamped
}

/// Per-field bounds of the failing-record lane note (#779).
const ENTITY_ID_MAX_CHARS: usize = 80;
const HLC_DEVICE_MAX_CHARS: usize = 32;
const STORE_TEXT_MAX_CHARS: usize = 120;

/// The record a failing lane step was working on (#779) — identity only,
/// never a payload.
struct FailedRecord<'a> {
    op: ChangeOp,
    kind: EntityKind,
    entity_id: &'a str,
    seq: u64,
    hlc: &'a Hlc,
}

impl<'a> FailedRecord<'a> {
    fn of(change: &'a RepChange) -> Self {
        Self {
            op: change.op,
            kind: change.kind,
            entity_id: &change.entity_id,
            seq: change.local_seq,
            hlc: &change.hlc,
        }
    }
}

/// The lane note naming the record a failing step was working on (#779):
/// `{step} failed: {op} {kind} {entity_id} seq {seq} hlc {phys}.{logical}.{dev}: {detail}`.
/// For `PortError::Store` the detail is the store's own message through
/// [`note_text`]; any other cause contributes its short word. The composed
/// note is still clamped to 256 chars by `note()`.
fn record_failure_note(
    step: FailStep,
    record: &FailedRecord<'_>,
    cause: &sb_ports::PortError,
) -> String {
    let detail = match cause {
        sb_ports::PortError::Store(message) => sb_ports::clean_text(message, STORE_TEXT_MAX_CHARS),
        other => other.short_word().to_string(),
    };
    format!(
        "{} failed: {} {} {} seq {} hlc {}.{}.{}: {detail}",
        step.word(),
        record.op.word(),
        record.kind.word(),
        sb_ports::clean_text(record.entity_id, ENTITY_ID_MAX_CHARS),
        record.seq,
        record.hlc.phys_ms,
        record.hlc.logical,
        sb_ports::clean_text(&record.hlc.device_id, HLC_DEVICE_MAX_CHARS),
    )
}

/// The destination whose OS-keystore credential a just-applied `link` record
/// releases (plan §10.6 point 2): a link payload that names another device —
/// or nobody, the unowned release — while `own_device_id` is the one that
/// applied it. Any other kind and a record that names this device answer
/// `None`.
pub fn link_key_release(
    kind: EntityKind,
    entity_id: &str,
    payload: &[u8],
    own_device_id: &str,
) -> Option<String> {
    if kind != EntityKind::Link {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(payload).ok()?;
    let owner = value
        .get("ownerDeviceId")
        .and_then(serde_json::Value::as_str);
    if owner == Some(own_device_id) {
        return None;
    }
    Some(entity_id.to_string())
}

/// Convert a port HLC to the wire shape.
pub fn hlc_to_wire(hlc: &Hlc) -> RepHlc {
    RepHlc {
        phys_ms: hlc.phys_ms,
        logical: hlc.logical,
        device_id: hlc.device_id.clone(),
    }
}

/// Convert a wire HLC to the port type.
pub fn hlc_from_wire(hlc: &RepHlc) -> Hlc {
    Hlc {
        phys_ms: hlc.phys_ms,
        logical: hlc.logical,
        device_id: hlc.device_id.clone(),
    }
}

/// Split one payload into hex chunks of at most [`REP_CHUNK_RAW_BYTES`] raw
/// bytes (3800 hex characters, safely under the 4 KiB frame limit). An empty
/// payload is one empty chunk, so `total` is never 0.
pub fn chunk_payload(payload: &[u8]) -> Vec<String> {
    if payload.is_empty() {
        return vec![String::new()];
    }
    payload
        .chunks(REP_CHUNK_RAW_BYTES)
        .map(hex_encode)
        .collect()
}

/// Reassemble `total` chunks in index order; `None` when a chunk is missing or
/// does not decode.
pub fn reassemble(chunks: &BTreeMap<u32, Vec<u8>>, total: u32) -> Option<Vec<u8>> {
    if chunks.len() as u32 != total {
        return None;
    }
    let mut out = Vec::new();
    for index in 0..total {
        out.extend_from_slice(chunks.get(&index)?);
    }
    Some(out)
}

/// The content digest of a replicated payload (SHA-256, lowercase hex) — the
/// identity of a ride's content for the conflict note of plan §6 point 2.
pub fn payload_digest(payload: &[u8]) -> String {
    sha256_hex(payload)
}

/// The note of a ride conflict (plan §6 point 2): the same `ride_id` with
/// other content keeps the local copy, and the diagnostics log names the
/// incoming content digest.
pub fn conflict_note(kind: EntityKind, entity_id: &str, payload: &[u8]) -> String {
    format!(
        "{} conflict on {entity_id} kept local, incoming digest {}",
        kind.word(),
        payload_digest(payload)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::{ApplyOutcome, PortError};
    use sb_testkit::InMemoryClusterReplication;

    fn hlc(phys: u64, logical: u32, device: &str) -> Hlc {
        Hlc {
            phys_ms: phys,
            logical,
            device_id: device.to_string(),
        }
    }

    #[test]
    fn chunking_splits_a_payload_and_reassembly_round_trips_it() {
        let payload: Vec<u8> = (0..(REP_CHUNK_RAW_BYTES * 2 + 17))
            .map(|index| (index % 251) as u8)
            .collect();
        let chunks = chunk_payload(&payload);
        assert_eq!(chunks.len(), 3);
        assert!(chunks[0].len() == REP_CHUNK_RAW_BYTES * 2);
        assert!(chunks[2].len() == 17 * 2);
        let mut map = BTreeMap::new();
        for (index, hex) in chunks.iter().enumerate() {
            map.insert(index as u32, hex_decode(hex).unwrap());
        }
        assert_eq!(reassemble(&map, 3).unwrap(), payload);
        assert!(reassemble(&map, 4).is_none());
        assert!(reassemble(&map, 2).is_none());
        assert_eq!(chunk_payload(&[]), vec![String::new()]);
    }

    #[test]
    fn a_payload_digest_is_stable_and_a_conflict_note_names_the_ride() {
        let digest = payload_digest(b"{\"a\":1}");
        assert_eq!(digest.len(), 64);
        assert_eq!(digest, payload_digest(b"{\"a\":1}"));
        assert_ne!(digest, payload_digest(b"{\"a\":2}"));
        let note = conflict_note(EntityKind::Ride, "r-1", b"{}");
        assert!(note.contains("r-1"));
        assert!(note.contains(&payload_digest(b"{}")));
    }

    #[test]
    fn a_rep_hello_with_another_sub_version_is_refused_before_anything_is_written() {
        let mut store = InMemoryClusterReplication::new();
        store.write_local(EntityKind::Setting, "ftp_w", b"285", &hlc(10, 0, "aa"));
        let mut engine = ReplicationEngine::new("aa", "bb");
        let out = engine.begin(&mut store, 100);
        assert_eq!(
            out.frames,
            vec![Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 0
            }]
        );
        let out = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION + 1,
                applied_seq: 0,
            },
            &mut store,
            100,
        );
        assert_eq!(out.refuse, Some(RefusalReason::ProtocolVersion));
        assert!(out.close);
        assert!(out.frames.is_empty(), "nothing is sent back but the Refuse");
        assert_eq!(
            store.cursor_of("bb").unwrap().state,
            ReplicationState::Blocked
        );
        // The store still holds nothing from the peer and its own row is intact.
        assert_eq!(
            store.local_value_of(EntityKind::Setting, "ftp_w").unwrap(),
            Some("285".to_string())
        );
    }

    #[test]
    fn two_engines_converge_over_the_frame_sequence_without_a_socket() {
        let mut a_store = InMemoryClusterReplication::new();
        let mut b_store = InMemoryClusterReplication::new();
        a_store.write_local(EntityKind::Setting, "ftp_w", b"292", &hlc(2_000, 0, "aa"));
        b_store.write_local(EntityKind::Setting, "ftp_w", b"285", &hlc(1_000, 0, "bb"));
        b_store.write_local(
            EntityKind::Ride,
            "r-1",
            b"{\"ride\":1}",
            &hlc(1_500, 0, "bb"),
        );

        let mut a = ReplicationEngine::new("aa", "bb");
        let mut b = ReplicationEngine::new("bb", "aa");
        let mut to_b = a.begin(&mut a_store, 3_000).frames;
        let mut to_a = b.begin(&mut b_store, 3_000).frames;
        for _ in 0..8 {
            let mut next_to_a = Vec::new();
            for frame in to_b.drain(..) {
                let out = b.on_frame(&frame, &mut b_store, 3_000);
                assert!(out.refuse.is_none());
                next_to_a.extend(out.frames);
            }
            next_to_a.extend(b.tick(&mut b_store, 3_000).frames);
            let mut next_to_b = Vec::new();
            for frame in to_a.drain(..) {
                let out = a.on_frame(&frame, &mut a_store, 3_000);
                assert!(out.refuse.is_none());
                next_to_b.extend(out.frames);
            }
            next_to_b.extend(a.tick(&mut a_store, 3_000).frames);
            to_a = next_to_a;
            to_b = next_to_b;
        }
        assert_eq!(
            a_store
                .local_value_of(EntityKind::Setting, "ftp_w")
                .unwrap(),
            Some("292".to_string()),
            "the newer HLC (A) wins"
        );
        assert_eq!(
            b_store
                .local_value_of(EntityKind::Setting, "ftp_w")
                .unwrap(),
            Some("292".to_string())
        );
        assert_eq!(
            a_store.payload(EntityKind::Ride, "r-1"),
            Some(b"{\"ride\":1}".to_vec())
        );
        assert_eq!(
            b_store.payload(EntityKind::Ride, "r-1").unwrap(),
            b"{\"ride\":1}".to_vec()
        );
        assert_eq!(
            a_store.cursor_of("bb").unwrap().state,
            ReplicationState::Current
        );
        assert_eq!(
            b_store.cursor_of("aa").unwrap().state,
            ReplicationState::Current
        );
        assert_eq!(
            a_store
                .pending_count(a_store.cursor_of("bb").unwrap().peer_acked_local_seq)
                .unwrap(),
            0
        );
        assert_eq!(
            b_store
                .pending_count(b_store.cursor_of("aa").unwrap().peer_acked_local_seq)
                .unwrap(),
            0
        );
    }

    #[test]
    fn a_malformed_chunk_sequence_fails_the_lane_and_keeps_the_cursor_blocked() {
        let mut store = InMemoryClusterReplication::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        let out = engine.begin(&mut store, 100);
        assert!(!out.frames.is_empty());
        let _ = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 0,
            },
            &mut store,
            100,
        );
        let out = engine.on_frame(
            &Frame::RepChunk {
                seq: 5,
                index: 0,
                total: 1,
                hex: "00".to_string(),
            },
            &mut store,
            100,
        );
        assert!(out.close, "a chunk without its record closes the lane");
        assert!(engine.is_failed());
        assert_eq!(
            store.cursor_of("bb").unwrap().state,
            ReplicationState::Blocked
        );
        assert!(
            engine
                .notes()
                .iter()
                .any(|note| note.contains("stopped in an error"))
        );
        // A failed lane sends nothing more.
        let tick = engine.tick(&mut store, 200);
        assert!(tick.frames.is_empty());
    }

    /// The entity kinds of the remote record being driven into the engine's
    /// applied list (issue 692): an applied setting reports `Setting`, a
    /// kept local conflict reports nothing.
    #[test]
    fn an_applied_remote_setting_is_reported_in_the_engine_output() {
        let mut store = InMemoryClusterReplication::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        let _ = engine.begin(&mut store, 2_000);
        let _ = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 0,
            },
            &mut store,
            2_000,
        );
        let out = engine.on_frame(
            &Frame::RepRecord {
                seq: 1,
                kind: "setting".to_string(),
                entity_id: "ftp_w".to_string(),
                hlc: hlc_to_wire(&hlc(3_000, 0, "bb")),
                op: "upsert".to_string(),
                byte_len: 3,
                reason: None,
            },
            &mut store,
            2_000,
        );
        assert!(out.applied.is_empty(), "a header applies nothing yet");
        let out = engine.on_frame(
            &Frame::RepChunk {
                seq: 1,
                index: 0,
                total: 1,
                hex: hex_encode(b"280"),
            },
            &mut store,
            2_000,
        );
        assert_eq!(out.applied, vec![EntityKind::Setting]);
    }

    #[test]
    fn a_kept_local_conflict_is_not_reported_as_applied() {
        let mut store = InMemoryClusterReplication::new();
        store.write_local(EntityKind::Ride, "r-1", b"local", &hlc(1_000, 0, "aa"));
        let mut engine = ReplicationEngine::new("aa", "bb");
        let _ = engine.begin(&mut store, 2_000);
        let _ = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 0,
            },
            &mut store,
            2_000,
        );
        let _ = engine.on_frame(
            &Frame::RepRecord {
                seq: 1,
                kind: "ride".to_string(),
                entity_id: "r-1".to_string(),
                hlc: hlc_to_wire(&hlc(9_000, 0, "bb")),
                op: "upsert".to_string(),
                byte_len: 5,
                reason: None,
            },
            &mut store,
            2_000,
        );
        let out = engine.on_frame(
            &Frame::RepChunk {
                seq: 1,
                index: 0,
                total: 1,
                hex: hex_encode(b"other"),
            },
            &mut store,
            2_000,
        );
        assert!(
            out.applied.is_empty(),
            "a kept local conflict is not an applied change"
        );
    }

    #[test]
    fn a_ride_with_the_same_id_and_other_content_keeps_the_local_copy_and_is_acked() {
        let mut store = InMemoryClusterReplication::new();
        store.write_local(EntityKind::Ride, "r-1", b"local", &hlc(1_000, 0, "aa"));
        let mut engine = ReplicationEngine::new("aa", "bb");
        let _ = engine.begin(&mut store, 2_000);
        let _ = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 0,
            },
            &mut store,
            2_000,
        );
        let out = engine.on_frame(
            &Frame::RepRecord {
                seq: 3,
                kind: "ride".to_string(),
                entity_id: "r-1".to_string(),
                hlc: hlc_to_wire(&hlc(9_000, 0, "bb")),
                op: "upsert".to_string(),
                byte_len: 5,
                reason: None,
            },
            &mut store,
            2_000,
        );
        assert!(out.frames.is_empty());
        let out = engine.on_frame(
            &Frame::RepChunk {
                seq: 3,
                index: 0,
                total: 1,
                hex: hex_encode(b"other"),
            },
            &mut store,
            2_000,
        );
        assert_eq!(out.frames, vec![Frame::RepAck { applied_seq: 3 }]);
        assert_eq!(
            store.payload(EntityKind::Ride, "r-1"),
            Some(b"local".to_vec()),
            "the local ride stays"
        );
        assert!(
            engine.notes().iter().any(|note| note.contains("r-1")),
            "the conflict is named in the lane notes: {:?}",
            engine.notes()
        );
    }

    struct FlakyStore {
        inner: InMemoryClusterReplication,
        fail: std::cell::Cell<&'static str>,
        fail_text: std::cell::RefCell<Option<String>>,
    }

    impl FlakyStore {
        fn new() -> Self {
            Self {
                inner: InMemoryClusterReplication::new(),
                fail: std::cell::Cell::new(""),
                fail_text: std::cell::RefCell::new(None),
            }
        }

        fn boom() -> PortError {
            PortError::Store("boom".to_string())
        }

        fn error(&self) -> PortError {
            match self.fail_text.borrow().clone() {
                Some(text) => PortError::Store(text),
                None => Self::boom(),
            }
        }
    }

    impl ClusterReplicationStorePort for FlakyStore {
        fn seed_missing_meta(&mut self, device_id: &str) -> Result<u32, PortError> {
            if self.fail.get() == "seed" {
                Err(self.error())
            } else if self.fail.get() == "seed-add" {
                // A record appears between two ticks (the seed stamps it).
                self.inner.write_local(
                    EntityKind::Setting,
                    "athlete_name",
                    b"\"Ada\"",
                    &hlc(9_000, 0, "aa"),
                );
                Ok(1)
            } else {
                self.inner.seed_missing_meta(device_id)
            }
        }

        fn changes_after(&self, seq: u64) -> Result<Vec<RepChange>, PortError> {
            if self.fail.get() == "changes" {
                Err(self.error())
            } else if self.fail.get() == "all-changes" {
                // A store that hands back its whole chain whatever the cursor.
                self.inner.changes_after(0)
            } else {
                self.inner.changes_after(seq)
            }
        }

        fn record_for(
            &self,
            kind: EntityKind,
            entity_id: &str,
        ) -> Result<Option<ReplicatedRecord>, PortError> {
            if self.fail.get() == "record" {
                Err(self.error())
            } else {
                self.inner.record_for(kind, entity_id)
            }
        }

        fn local_value_of(
            &self,
            kind: EntityKind,
            entity_id: &str,
        ) -> Result<Option<String>, PortError> {
            self.inner.local_value_of(kind, entity_id)
        }

        fn apply_remote(
            &mut self,
            record: &ReplicatedRecord,
            own_device_id: &str,
            now_ms: i64,
        ) -> Result<ApplyOutcome, PortError> {
            if self.fail.get() == "apply" {
                Err(self.error())
            } else {
                self.inner.apply_remote(record, own_device_id, now_ms)
            }
        }

        fn apply_remote_delete(
            &mut self,
            change: &RepChange,
            own_device_id: &str,
            now_ms: i64,
        ) -> Result<ApplyOutcome, PortError> {
            if self.fail.get() == "delete" {
                Err(self.error())
            } else {
                self.inner
                    .apply_remote_delete(change, own_device_id, now_ms)
            }
        }

        fn record_local_change(
            &mut self,
            kind: EntityKind,
            entity_id: &str,
            hlc: &Hlc,
            op: ChangeOp,
        ) -> Result<u64, PortError> {
            self.inner.record_local_change(kind, entity_id, hlc, op)
        }

        fn cursors(&self) -> Result<Vec<PeerCursor>, PortError> {
            self.inner.cursors()
        }

        fn save_cursor(&mut self, cursor: &PeerCursor) -> Result<(), PortError> {
            self.inner.save_cursor(cursor)
        }

        fn pending_count(&self, peer_acked_local_seq: u64) -> Result<u32, PortError> {
            self.inner.pending_count(peer_acked_local_seq)
        }

        fn digest(&self, kind: EntityKind) -> Result<KindDigest, PortError> {
            if self.fail.get() == "digest" {
                Err(self.error())
            } else {
                self.inner.digest(kind)
            }
        }
    }

    fn handshake(engine: &mut ReplicationEngine, store: &mut dyn ClusterReplicationStorePort) {
        let _ = engine.begin(store, 100);
        let _ = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 0,
            },
            store,
            100,
        );
    }

    #[test]
    fn a_second_begin_and_a_foreign_frame_and_a_tick_before_the_hello_do_nothing() {
        let mut store = InMemoryClusterReplication::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        let first = engine.begin(&mut store, 100);
        assert_eq!(first.frames.len(), 1);
        let second = engine.begin(&mut store, 100);
        assert!(second.frames.is_empty(), "begin is a once-only step");
        // No peer hello yet: the tick sends nothing.
        let tick = engine.tick(&mut store, 200);
        assert!(tick.frames.is_empty());
        // A frame of another lane is not ours.
        handshake(&mut engine, &mut store);
        let out = engine.on_frame(&Frame::Ping, &mut store, 300);
        assert!(out.frames.is_empty() && !out.close && out.refuse.is_none());
        // A quiescent store sends its six digests once.
        let out = engine.tick(&mut store, 400);
        assert_eq!(out.frames.len(), 6);
        let again = engine.tick(&mut store, 500);
        assert!(again.frames.is_empty(), "the digests are not repeated");
    }

    #[test]
    fn the_notes_cap_keeps_the_newest_entries() {
        let mut engine = ReplicationEngine::new("aa", "bb");
        for index in 0..70 {
            engine.note(format!("note {index}"));
        }
        let notes = engine.notes();
        assert_eq!(notes.len(), 64);
        assert_eq!(notes.last().map(String::as_str), Some("note 69"));
        assert_eq!(notes.first().map(String::as_str), Some("note 6"));
    }

    #[test]
    fn malformed_rep_records_chunks_and_digests_fail_the_lane() {
        let malformed = |build: &dyn Fn() -> Vec<Frame>| {
            let mut store = InMemoryClusterReplication::new();
            let mut engine = ReplicationEngine::new("aa", "bb");
            handshake(&mut engine, &mut store);
            let mut closed = false;
            for frame in build() {
                let out = engine.on_frame(&frame, &mut store, 200);
                closed |= out.close;
            }
            assert!(closed && engine.is_failed(), "the lane stops in an error");
            // A failed lane answers every further frame with a close.
            let again = engine.on_frame(
                &Frame::RepHello {
                    rep: REP_VERSION,
                    applied_seq: 0,
                },
                &mut store,
                300,
            );
            assert!(again.close && again.frames.is_empty());
        };

        // An unknown kind word or op word.
        malformed(&|| {
            vec![Frame::RepRecord {
                seq: 1,
                kind: "nope".to_string(),
                entity_id: "x".to_string(),
                hlc: hlc_to_wire(&hlc(1, 0, "bb")),
                op: "upsert".to_string(),
                byte_len: 1,
                reason: None,
            }]
        });
        malformed(&|| {
            vec![Frame::RepRecord {
                seq: 1,
                kind: "setting".to_string(),
                entity_id: "ftp_w".to_string(),
                hlc: hlc_to_wire(&hlc(1, 0, "bb")),
                op: "zap".to_string(),
                byte_len: 4,
                reason: None,
            }]
        });
        // An upsert of zero bytes.
        malformed(&|| {
            vec![Frame::RepRecord {
                seq: 1,
                kind: "setting".to_string(),
                entity_id: "ftp_w".to_string(),
                hlc: hlc_to_wire(&hlc(1, 0, "bb")),
                op: "upsert".to_string(),
                byte_len: 0,
                reason: None,
            }]
        });
        // An unknown digest kind.
        malformed(&|| {
            vec![Frame::RepDigest {
                kind: "nope".to_string(),
                count: 0,
                newest_hlc: None,
            }]
        });
        let record = |byte_len: u32| Frame::RepRecord {
            seq: 7,
            kind: "setting".to_string(),
            entity_id: "ftp_w".to_string(),
            hlc: hlc_to_wire(&hlc(1, 0, "bb")),
            op: "upsert".to_string(),
            byte_len,
            reason: None,
        };
        // A chunk with total 0, an index past the total, a changed total.
        malformed(&|| {
            vec![
                record(4),
                Frame::RepChunk {
                    seq: 7,
                    index: 0,
                    total: 0,
                    hex: hex_encode(b"292!"),
                },
            ]
        });
        malformed(&|| {
            vec![
                record(4),
                Frame::RepChunk {
                    seq: 7,
                    index: 1,
                    total: 1,
                    hex: hex_encode(b"292!"),
                },
            ]
        });
        malformed(&|| {
            vec![
                record(4),
                Frame::RepChunk {
                    seq: 7,
                    index: 0,
                    total: 2,
                    hex: hex_encode(b"29"),
                },
                Frame::RepChunk {
                    seq: 7,
                    index: 1,
                    total: 3,
                    hex: hex_encode(b"2!"),
                },
            ]
        });
        // A chunk that is not hex, and one longer than a chunk may be.
        malformed(&|| {
            vec![
                record(4),
                Frame::RepChunk {
                    seq: 7,
                    index: 0,
                    total: 1,
                    hex: "zz".to_string(),
                },
            ]
        });
        malformed(&|| {
            let big = vec![b'a'; REP_CHUNK_RAW_BYTES + 1];
            vec![
                record(big.len() as u32),
                Frame::RepChunk {
                    seq: 7,
                    index: 0,
                    total: 1,
                    hex: hex_encode(&big),
                },
            ]
        });
        // A chunk shorter than the announced length.
        malformed(&|| {
            vec![
                record(4),
                Frame::RepChunk {
                    seq: 7,
                    index: 0,
                    total: 1,
                    hex: hex_encode(b"29"),
                },
            ]
        });
    }

    #[test]
    fn a_failing_store_ends_the_lane_in_every_step() {
        // begin: the seed fails.
        let mut store = FlakyStore::new();
        store.fail.set("seed");
        let mut engine = ReplicationEngine::new("aa", "bb");
        let out = engine.begin(&mut store, 100);
        assert!(out.close && engine.is_failed());

        // on_frame(RepHello): the window read fails.
        let mut store = FlakyStore::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        handshake(&mut engine, &mut store);
        store.fail.set("changes");
        let out = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 0,
            },
            &mut store,
            200,
        );
        assert!(out.close && engine.is_failed());

        // on_frame(RepRecord delete): the delete apply fails.
        let mut store = FlakyStore::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        handshake(&mut engine, &mut store);
        store.fail.set("delete");
        let out = engine.on_frame(
            &Frame::RepRecord {
                seq: 2,
                kind: "template".to_string(),
                entity_id: "own-1".to_string(),
                hlc: hlc_to_wire(&hlc(5_000, 0, "bb")),
                op: "delete".to_string(),
                byte_len: 0,
                reason: None,
            },
            &mut store,
            200,
        );
        assert!(out.close && engine.is_failed());

        // on_frame(RepChunk): the upsert apply fails.
        let mut store = FlakyStore::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        handshake(&mut engine, &mut store);
        store.fail.set("apply");
        let _ = engine.on_frame(
            &Frame::RepRecord {
                seq: 3,
                kind: "setting".to_string(),
                entity_id: "ftp_w".to_string(),
                hlc: hlc_to_wire(&hlc(5_000, 0, "bb")),
                op: "upsert".to_string(),
                byte_len: 3,
                reason: None,
            },
            &mut store,
            200,
        );
        let out = engine.on_frame(
            &Frame::RepChunk {
                seq: 3,
                index: 0,
                total: 1,
                hex: hex_encode(b"292"),
            },
            &mut store,
            200,
        );
        assert!(out.close && engine.is_failed());

        // tick: the payload read, the seed, the window and the digest fail.
        let mut store = FlakyStore::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        handshake(&mut engine, &mut store);
        store
            .inner
            .write_local(EntityKind::Setting, "ftp_w", b"292", &hlc(1_000, 0, "aa"));
        store.fail.set("record");
        let out = engine.tick(&mut store, 200);
        assert!(out.close && engine.is_failed());

        let mut store = FlakyStore::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        handshake(&mut engine, &mut store);
        store.fail.set("changes");
        let out = engine.tick(&mut store, 200);
        assert!(out.close && engine.is_failed());

        let mut store = FlakyStore::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        handshake(&mut engine, &mut store);
        store.fail.set("seed");
        let out = engine.tick(&mut store, 200);
        assert!(out.close && engine.is_failed());

        let mut store = FlakyStore::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        handshake(&mut engine, &mut store);
        store.fail.set("digest");
        let out = engine.tick(&mut store, 200);
        assert!(out.close && engine.is_failed());
    }

    #[test]
    fn a_record_that_appears_after_the_handshake_travels_on_the_next_tick_and_a_cursor_past_it_skips_it()
     {
        // A record that appears between two ticks is stamped by the seed and
        // sent at once.
        let mut store = FlakyStore::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        handshake(&mut engine, &mut store);
        let quiet = engine.tick(&mut store, 200);
        assert_eq!(quiet.frames.len(), 6, "only the digests of the empty store");
        store.fail.set("seed-add");
        let out = engine.tick(&mut store, 300);
        assert!(
            out.frames
                .iter()
                .any(|frame| matches!(frame, Frame::RepRecord { .. })),
            "the newly stamped record is sent: {:?}",
            out.frames
        );
        assert!(
            out.frames
                .iter()
                .any(|frame| matches!(frame, Frame::RepChunk { .. }))
        );
        // The fake reports the same chain whatever the cursor asks for: the
        // rows at or below the send cursor are skipped, not re-sent.
        store.fail.set("all-changes");
        let again = engine.tick(&mut store, 400);
        assert!(
            !again
                .frames
                .iter()
                .any(|frame| matches!(frame, Frame::RepRecord { .. })),
            "nothing is sent twice: {:?}",
            again.frames
        );
    }

    #[test]
    fn a_chunk_gap_inside_a_total_fails_the_lane() {
        let mut store = InMemoryClusterReplication::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        handshake(&mut engine, &mut store);
        let record = Frame::RepRecord {
            seq: 7,
            kind: "setting".to_string(),
            entity_id: "ftp_w".to_string(),
            hlc: hlc_to_wire(&hlc(1, 0, "bb")),
            op: "upsert".to_string(),
            byte_len: 4,
            reason: None,
        };
        let _ = engine.on_frame(&record, &mut store, 200);
        // Two chunks announced for a total of two, but with the indices 0 and
        // 2: the set of chunks is complete in count only.
        let _ = engine.on_frame(
            &Frame::RepChunk {
                seq: 7,
                index: 0,
                total: 2,
                hex: hex_encode(b"29"),
            },
            &mut store,
            200,
        );
        let out = engine.on_frame(
            &Frame::RepChunk {
                seq: 7,
                index: 2,
                total: 2,
                hex: hex_encode(b"2!"),
            },
            &mut store,
            200,
        );
        assert!(out.close && engine.is_failed());
        assert_eq!(
            store.cursor_of("bb").unwrap().state,
            ReplicationState::Blocked
        );
    }

    #[test]
    fn issue669_a_large_pending_set_is_pushed_in_bounded_batches_until_the_cursor_catches_up() {
        let mut store = InMemoryClusterReplication::new();
        let records = 200u64;
        for index in 0..records {
            store.write_local(
                EntityKind::Ride,
                &format!("ride-{index:04}"),
                &[b'x'; 64],
                &hlc(1_000 + index, 0, "aa"),
            );
        }
        assert!(
            store.pending_count(0).unwrap() > PUSH_BATCH_FRAMES as u32,
            "the test needs more than one batch of pending changes"
        );
        let mut engine = ReplicationEngine::new("aa", "bb");
        let began = engine.begin(&mut store, 2_000);
        assert_eq!(began.frames.len(), 1, "the lane opens with RepHello");
        let first = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 0,
            },
            &mut store,
            2_000,
        );
        assert!(
            first.frames.len() <= PUSH_BATCH_FRAMES + 2,
            "one step sends a bounded batch, not the whole set: {} frames of {} records",
            first.frames.len(),
            records
        );
        let mut sent_records = 0usize;
        let mut steps = 1usize;
        let mut batch = first.frames;
        loop {
            sent_records += batch
                .iter()
                .filter(|frame| matches!(frame, Frame::RepRecord { .. }))
                .count();
            let next = engine.tick(&mut store, 2_000);
            steps += 1;
            if next.frames.is_empty() {
                break;
            }
            assert!(
                next.frames.len() <= PUSH_BATCH_FRAMES + 2,
                "every step stays bounded: {} frames",
                next.frames.len()
            );
            assert!(steps < 100, "the catch-up must finish in bounded steps");
            batch = next.frames;
        }
        assert!(steps >= 2, "the set took more than one step");
        assert_eq!(
            sent_records, records as usize,
            "every record arrived exactly once across the batches"
        );
    }

    fn cursor_store() -> FlakyStore {
        let mut store = FlakyStore::new();
        store
            .inner
            .save_cursor(&PeerCursor {
                device_id: "bb".to_string(),
                peer_applied_seq: 5,
                peer_acked_local_seq: 22,
                last_converged_at_ms: Some(1_000),
                state: ReplicationState::Current,
            })
            .unwrap();
        store
    }

    fn assert_cursor_kept(
        store: &FlakyStore,
        engine: &ReplicationEngine,
        step: &str,
        expected_failure: &str,
    ) {
        let cursor = store.inner.cursor_of("bb").expect("the cursor row stays");
        assert_eq!(cursor.peer_applied_seq, 5, "{step}: applied cursor kept");
        assert_eq!(cursor.peer_acked_local_seq, 22, "{step}: acked cursor kept");
        assert_eq!(
            cursor.last_converged_at_ms,
            Some(1_000),
            "{step}: convergence instant kept"
        );
        assert_eq!(cursor.state, ReplicationState::Blocked, "{step}: blocked");
        assert!(engine.is_failed(), "{step}: the lane failed");
        assert_eq!(engine.failure(), Some(expected_failure));
        assert!(
            engine
                .notes()
                .iter()
                .any(|note| note.contains("stopped in an error:") && note.contains(step)),
            "{step}: a note names the step: {:?}",
            engine.notes()
        );
    }

    #[test]
    fn a_seed_failing_begin_keeps_the_loaded_cursor_and_names_the_step() {
        let mut store = cursor_store();
        store.fail.set("seed");
        let mut engine = ReplicationEngine::new("aa", "bb");
        let out = engine.begin(&mut store, 100);
        assert!(out.close);
        assert_eq!(out.failure.as_deref(), Some("seed: store"));
        assert_cursor_kept(&store, &engine, "seed", "seed: store");
    }

    #[test]
    fn a_failing_changes_read_keeps_the_loaded_cursor_and_names_the_step() {
        let mut store = cursor_store();
        let mut engine = ReplicationEngine::new("aa", "bb");
        assert!(!engine.begin(&mut store, 100).close);
        store.fail.set("changes");
        let out = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 22,
            },
            &mut store,
            200,
        );
        assert!(out.close);
        assert_eq!(out.failure.as_deref(), Some("changes: store"));
        assert_cursor_kept(&store, &engine, "changes", "changes: store");
    }

    #[test]
    fn a_failing_payload_read_keeps_the_loaded_cursor_and_names_the_step() {
        let mut store = cursor_store();
        for index in 0..23u64 {
            store.inner.write_local(
                EntityKind::Setting,
                &format!("k{index}"),
                b"1",
                &hlc(100 + index, 0, "aa"),
            );
        }
        let mut engine = ReplicationEngine::new("aa", "bb");
        assert!(!engine.begin(&mut store, 100).close);
        store.fail.set("record");
        let out = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 22,
            },
            &mut store,
            200,
        );
        assert!(out.close);
        assert_eq!(out.failure.as_deref(), Some("record: store"));
        assert_cursor_kept(&store, &engine, "record", "record: store");
        // Issue 781: the structured failure ring names the same record.
        let recorded = sb_ports::failure_snapshot();
        assert!(
            recorded.iter().any(|entry| {
                entry.scope == sb_ports::FailureScope::Cluster
                    && entry.operation == sb_ports::FailureOperation::Record
                    && entry.error_class == "store"
                    && entry.detail == "boom"
                    && entry.entity_kind == "setting"
                    && entry.entity_id == "k22"
                    && entry.seq == Some(23)
                    && entry.hlc.as_deref() == Some("122.0.aa")
            }),
            "the record step failure is in the ring: {recorded:?}"
        );
        let notes = engine.notes();
        assert_eq!(
            &notes[notes.len() - 2..],
            &[
                "record failed: upsert setting k22 seq 23 hlc 122.0.aa: boom".to_string(),
                "replication lane stopped in an error: record: store".to_string(),
            ],
            "the record that could not be read is named (#779)"
        );
    }

    #[test]
    fn a_failing_apply_keeps_the_loaded_cursor_and_names_the_step() {
        let mut store = cursor_store();
        let mut engine = ReplicationEngine::new("aa", "bb");
        assert!(!engine.begin(&mut store, 100).close);
        let _ = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 22,
            },
            &mut store,
            200,
        );
        store.fail.set("apply");
        let _ = engine.on_frame(
            &Frame::RepRecord {
                seq: 6,
                kind: "setting".to_string(),
                entity_id: "ftp_w".to_string(),
                hlc: hlc_to_wire(&hlc(5_000, 0, "bb")),
                op: "upsert".to_string(),
                byte_len: 3,
                reason: None,
            },
            &mut store,
            200,
        );
        let out = engine.on_frame(
            &Frame::RepChunk {
                seq: 6,
                index: 0,
                total: 1,
                hex: hex_encode(b"292"),
            },
            &mut store,
            200,
        );
        assert!(out.close);
        assert_eq!(out.failure.as_deref(), Some("apply: store"));
        assert_cursor_kept(&store, &engine, "apply", "apply: store");
        // Issue 781: the structured failure ring names the failing record.
        let recorded = sb_ports::failure_snapshot();
        assert!(
            recorded.iter().any(|entry| {
                entry.scope == sb_ports::FailureScope::Cluster
                    && entry.operation == sb_ports::FailureOperation::Apply
                    && entry.error_class == "store"
                    && entry.detail == "boom"
                    && entry.entity_kind == "setting"
                    && entry.entity_id == "ftp_w"
                    && entry.seq == Some(6)
                    && entry.hlc.as_deref() == Some("5000.0.bb")
            }),
            "the apply failure is in the ring: {recorded:?}"
        );
        let notes = engine.notes();
        assert_eq!(
            &notes[notes.len() - 2..],
            &[
                "apply failed: upsert setting ftp_w seq 6 hlc 5000.0.bb: boom".to_string(),
                "replication lane stopped in an error: apply: store".to_string(),
            ],
            "the record note precedes the closed failure note (#779)"
        );
    }

    #[test]
    fn a_malformed_chunk_keeps_the_loaded_cursor_and_names_the_step() {
        let mut store = cursor_store();
        let mut engine = ReplicationEngine::new("aa", "bb");
        assert!(!engine.begin(&mut store, 100).close);
        let _ = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 22,
            },
            &mut store,
            200,
        );
        let out = engine.on_frame(
            &Frame::RepChunk {
                seq: 6,
                index: 0,
                total: 1,
                hex: "00".to_string(),
            },
            &mut store,
            200,
        );
        assert!(out.close);
        assert_eq!(out.failure.as_deref(), Some("chunk"));
        assert_cursor_kept(&store, &engine, "chunk", "chunk");
        // Issue 781: a step failure without a port error records class
        // `replication`, operation `run`, an empty detail and no entity.
        let recorded = sb_ports::failure_snapshot();
        assert!(
            recorded.iter().any(|entry| {
                entry.scope == sb_ports::FailureScope::Cluster
                    && entry.operation == sb_ports::FailureOperation::Run
                    && entry.error_class == sb_ports::ERROR_CLASS_REPLICATION
                    && entry.detail.is_empty()
                    && entry.entity_id.is_empty()
                    && entry.seq.is_none()
            }),
            "the chunk failure is in the ring: {recorded:?}"
        );
    }

    #[test]
    fn a_failing_digest_keeps_the_loaded_cursor_and_names_the_step() {
        let mut store = cursor_store();
        let mut engine = ReplicationEngine::new("aa", "bb");
        assert!(!engine.begin(&mut store, 100).close);
        let _ = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 22,
            },
            &mut store,
            200,
        );
        store.fail.set("digest");
        let out = engine.tick(&mut store, 300);
        assert!(out.close);
        assert_eq!(out.failure.as_deref(), Some("digest: store"));
        assert_cursor_kept(&store, &engine, "digest", "digest: store");
    }

    #[test]
    fn a_refused_protocol_version_keeps_the_cursor_and_names_the_step() {
        let mut store = cursor_store();
        let mut engine = ReplicationEngine::new("aa", "bb");
        assert!(!engine.begin(&mut store, 100).close);
        let out = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION + 1,
                applied_seq: 0,
            },
            &mut store,
            200,
        );
        assert!(out.close && out.refuse.is_some());
        assert_eq!(out.failure.as_deref(), Some("version"));
        let cursor = store.inner.cursor_of("bb").unwrap();
        assert_eq!(cursor.peer_applied_seq, 5);
        assert_eq!(cursor.peer_acked_local_seq, 22);
        assert_eq!(cursor.last_converged_at_ms, Some(1_000));
        assert_eq!(cursor.state, ReplicationState::Blocked);
    }

    #[test]
    fn a_failed_key_release_persists_blocked_and_keeps_the_cursor() {
        let mut store = cursor_store();
        let mut engine = ReplicationEngine::new("aa", "bb");
        assert!(!engine.begin(&mut store, 100).close);
        let _ = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 22,
            },
            &mut store,
            200,
        );
        engine.mark_key_release_failed(&mut store);
        let cursor = store.inner.cursor_of("bb").unwrap();
        assert_eq!(cursor.state, ReplicationState::Blocked);
        assert_eq!(cursor.peer_applied_seq, 5);
        assert_eq!(cursor.peer_acked_local_seq, 22);
        assert_eq!(cursor.last_converged_at_ms, Some(1_000));
        assert_eq!(engine.failure(), Some("key release"));
        assert!(
            engine
                .notes()
                .iter()
                .any(|note| note.contains("key release"))
        );
    }

    #[test]
    fn issue766_a_long_lane_note_is_clamped_to_256_chars() {
        let mut engine = ReplicationEngine::new("aa", "bb");
        let long = format!("{}payload", "ä".repeat(300));
        engine.note(long);
        let clamped = &engine.notes()[0];
        assert_eq!(clamped.chars().count(), 256);
        assert!(clamped.ends_with('…'));
        let exact = "x".repeat(256);
        engine.note(exact.clone());
        assert_eq!(engine.notes()[1], exact, "256 chars stay unchanged");
    }

    /// Issue 784: a delete frame carries the tombstone's reason to the store;
    /// an unknown word and a reason on an upsert are malformed records that
    /// stop the lane in the `record` step.
    #[test]
    fn issue784_a_delete_reason_reaches_the_store_and_a_bad_reason_fails_the_record_step() {
        let mut store = InMemoryClusterReplication::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        let _ = engine.begin(&mut store, 2_000);
        let _ = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 0,
            },
            &mut store,
            2_000,
        );
        let out = engine.on_frame(
            &Frame::RepRecord {
                seq: 1,
                kind: "ride".to_string(),
                entity_id: "ride-x".to_string(),
                hlc: hlc_to_wire(&hlc(3_000, 0, "bb")),
                op: "delete".to_string(),
                byte_len: 0,
                reason: Some("retention".to_string()),
            },
            &mut store,
            2_100,
        );
        assert_eq!(out.applied, vec![EntityKind::Ride]);
        assert_eq!(
            store.tombstone_reason(EntityKind::Ride, "ride-x"),
            Some(DeletionReason::Retention)
        );
        // A reason word outside the two known ones fails the lane.
        let out = engine.on_frame(
            &Frame::RepRecord {
                seq: 2,
                kind: "ride".to_string(),
                entity_id: "ride-y".to_string(),
                hlc: hlc_to_wire(&hlc(3_100, 0, "bb")),
                op: "delete".to_string(),
                byte_len: 0,
                reason: Some("bogus".to_string()),
            },
            &mut store,
            2_200,
        );
        assert!(out.close);
        assert_eq!(out.failure.as_deref(), Some("record"));
        assert!(!store.is_tombstoned(EntityKind::Ride, "ride-y"));

        // A reason on an upsert is malformed too.
        let mut store = InMemoryClusterReplication::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        let _ = engine.begin(&mut store, 2_000);
        let _ = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 0,
            },
            &mut store,
            2_000,
        );
        let out = engine.on_frame(
            &Frame::RepRecord {
                seq: 1,
                kind: "setting".to_string(),
                entity_id: "ftp_w".to_string(),
                hlc: hlc_to_wire(&hlc(3_200, 0, "bb")),
                op: "upsert".to_string(),
                byte_len: 3,
                reason: Some("athlete".to_string()),
            },
            &mut store,
            2_300,
        );
        assert!(out.close);
        assert_eq!(out.failure.as_deref(), Some("record"));
    }

    /// Issue 779: a failing upsert apply names the record and the store's
    /// error text in a lane note before the closed failure note.
    #[test]
    fn issue779_a_failing_apply_names_the_record_and_the_store_message() {
        let mut store = FlakyStore::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        handshake(&mut engine, &mut store);
        *store.fail_text.borrow_mut() =
            Some("sqlite: UNIQUE constraint failed: ride_headers.ride_id".to_string());
        store.fail.set("apply");
        let payload = b"{\"id\":\"ride-1792596000000\"}";
        let _ = engine.on_frame(
            &Frame::RepRecord {
                seq: 14,
                kind: "ride".to_string(),
                entity_id: "ride-1792596000000".to_string(),
                hlc: hlc_to_wire(&hlc(1_767_293_350_123, 2, "bb")),
                op: "upsert".to_string(),
                byte_len: payload.len() as u32,
                reason: None,
            },
            &mut store,
            200,
        );
        let out = engine.on_frame(
            &Frame::RepChunk {
                seq: 14,
                index: 0,
                total: 1,
                hex: hex_encode(payload),
            },
            &mut store,
            200,
        );
        assert!(out.close);
        assert_eq!(out.failure.as_deref(), Some("apply: store"));
        let notes = engine.notes();
        assert_eq!(
            &notes[notes.len() - 2..],
            &[
                "apply failed: upsert ride ride-1792596000000 seq 14 hlc 1767293350123.2.bb: sqlite: UNIQUE constraint failed: ride_headers.ride_id".to_string(),
                "replication lane stopped in an error: apply: store".to_string(),
            ]
        );
    }

    /// Issue 779: a failing remote delete names the record too and keeps the
    /// loaded cursor.
    #[test]
    fn issue779_a_failing_delete_names_the_record_and_keeps_the_cursor() {
        let mut store = cursor_store();
        store.fail.set("delete");
        let mut engine = ReplicationEngine::new("aa", "bb");
        assert!(!engine.begin(&mut store, 100).close);
        let out = engine.on_frame(
            &Frame::RepRecord {
                seq: 7,
                kind: "ride".to_string(),
                entity_id: "ride-1792596000007".to_string(),
                hlc: hlc_to_wire(&hlc(7_000, 1, "bb")),
                op: "delete".to_string(),
                byte_len: 0,
                reason: None,
            },
            &mut store,
            200,
        );
        assert!(out.close);
        assert_eq!(out.failure.as_deref(), Some("apply: store"));
        let notes = engine.notes();
        assert_eq!(
            notes[notes.len() - 2],
            "apply failed: delete ride ride-1792596000007 seq 7 hlc 7000.1.bb: boom"
        );
        assert_cursor_kept(&store, &engine, "apply", "apply: store");
    }

    /// Issue 779/781: the note field sanitiser moved to
    /// `sb_ports::failures::clean_text` — it still redacts quoted spans, folds
    /// to one line of printable ASCII and clamps at a char boundary.
    #[test]
    fn issue779_note_text_redacts_quotes_and_folds_to_one_line() {
        let note_text = |raw: &str, max_chars: usize| sb_ports::clean_text(raw, max_chars);
        assert_eq!(note_text("a\tb\nc\rd\u{7}e\u{1F600}f", 80), "a b c d e f");
        assert_eq!(note_text("  a   b  ", 80), "a b");
        assert_eq!(
            note_text(
                "invalid type: string \"Vanessa\", expected u32 at line 1 column 7",
                120
            ),
            "invalid type: string \"…\", expected u32 at line 1 column 7"
        );
        assert_eq!(note_text("abc \"def", 80), "abc \"…");
        let exact = "x".repeat(10);
        assert_eq!(note_text(&exact, 10), exact);
        let longer = "x".repeat(11);
        let clamped = note_text(&longer, 10);
        assert_eq!(clamped.chars().count(), 10);
        assert!(clamped.ends_with('…'));
    }

    /// Issue 779: a pathological record identity and store text stay bounded
    /// by the 256-char note clamp while the identity is kept.
    #[test]
    fn issue779_the_record_note_stays_bounded_and_keeps_the_identity() {
        let long_id = "e".repeat(300);
        let long_text = format!("sqlite: {}\n\"quoted\"", "z".repeat(500));
        let mut store = FlakyStore::new();
        let mut engine = ReplicationEngine::new("aa", "bb");
        handshake(&mut engine, &mut store);
        *store.fail_text.borrow_mut() = Some(long_text);
        store.fail.set("apply");
        let payload = b"{}";
        let _ = engine.on_frame(
            &Frame::RepRecord {
                seq: 14,
                kind: "ride".to_string(),
                entity_id: long_id.clone(),
                hlc: hlc_to_wire(&hlc(1_767_293_350_123, 2, "bb")),
                op: "upsert".to_string(),
                byte_len: payload.len() as u32,
                reason: None,
            },
            &mut store,
            200,
        );
        let out = engine.on_frame(
            &Frame::RepChunk {
                seq: 14,
                index: 0,
                total: 1,
                hex: hex_encode(payload),
            },
            &mut store,
            200,
        );
        assert!(out.close);
        let notes = engine.notes();
        let note = &notes[notes.len() - 2];
        assert!(
            note.chars().count() <= 256,
            "{} chars: {note}",
            note.chars().count()
        );
        assert!(note.starts_with("apply failed: upsert ride "), "{note}");
        assert!(note.contains(" seq 14 hlc "), "{note}");
        assert!(note.ends_with('…'), "{note}");
    }

    fn blocked_cursor(
        peer_applied_seq: u64,
        peer_acked_local_seq: u64,
        last_converged_at_ms: Option<i64>,
    ) -> PeerCursor {
        PeerCursor {
            device_id: "bb".to_string(),
            peer_applied_seq,
            peer_acked_local_seq,
            last_converged_at_ms,
            state: ReplicationState::Blocked,
        }
    }

    #[test]
    fn resume_keeps_progress_and_resets_blocked_to_pending() {
        let mut store = InMemoryClusterReplication::new();
        store
            .save_cursor(&blocked_cursor(5, 22, Some(1_000)))
            .unwrap();
        let mut engine = ReplicationEngine::new("aa", "bb");
        let out = engine.resume(&mut store, 2_000, 3);
        assert!(!engine.is_failed());
        assert_eq!(engine.failure(), None);
        assert!(!out.close);
        assert!(
            out.frames.contains(&Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 5,
            }),
            "the reopen sends a fresh RepHello with the applied cursor: {:?}",
            out.frames
        );
        let cursor = store.cursor_of("bb").unwrap();
        assert_eq!(cursor.state, ReplicationState::Pending);
        assert_eq!(cursor.peer_applied_seq, 5);
        assert_eq!(cursor.peer_acked_local_seq, 22);
        assert_eq!(cursor.last_converged_at_ms, Some(1_000));
        assert!(
            engine
                .notes()
                .iter()
                .any(|note| note.contains("reopened (attempt 3)")),
            "the reopen note names the attempt: {:?}",
            engine.notes()
        );
    }

    #[test]
    fn resume_starts_the_send_window_at_the_peer_ack() {
        let mut store = InMemoryClusterReplication::new();
        for index in 0..23 {
            store.write_local(
                EntityKind::Setting,
                &format!("setting_{index}"),
                b"1",
                &hlc(1_000 + index as u64, 0, "aa"),
            );
        }
        store.save_cursor(&blocked_cursor(0, 22, None)).unwrap();
        let mut engine = ReplicationEngine::new("aa", "bb");
        let reopened = engine.resume(&mut store, 2_000, 1);
        assert!(
            reopened
                .frames
                .iter()
                .all(|frame| !matches!(frame, Frame::RepRecord { .. })),
            "resume itself sends no record before the tick"
        );
        let out = engine.tick(&mut store, 2_000);
        let seqs: Vec<u64> = out
            .frames
            .iter()
            .filter_map(|frame| match frame {
                Frame::RepRecord { seq, .. } => Some(*seq),
                _ => None,
            })
            .collect();
        assert_eq!(
            seqs,
            vec![23],
            "only the seq above the acked cursor is sent"
        );
    }

    #[test]
    fn resume_re_arms_pending_key_releases() {
        let mut store = InMemoryClusterReplication::new();
        store.set_credential_row("intervals");
        store.put_link_record(&sb_ports::LinkRecord {
            destination: "intervals".to_string(),
            owner_device_id: Some("bb".to_string()),
            owner_device_name: Some("bb".to_string()),
            taken_at_ms: 5,
        });
        let mut engine = ReplicationEngine::new("aa", "bb");
        let out = engine.resume(&mut store, 2_000, 1);
        assert_eq!(out.key_releases, vec!["intervals".to_string()]);
    }

    #[test]
    fn resume_with_a_failing_seed_fails_again_with_the_step_word() {
        let mut store = FlakyStore::new();
        store
            .inner
            .save_cursor(&blocked_cursor(5, 22, Some(1_000)))
            .unwrap();
        store.fail.set("seed");
        let mut engine = ReplicationEngine::new("aa", "bb");
        let out = engine.resume(&mut store, 2_000, 2);
        assert!(engine.is_failed());
        assert_eq!(engine.failure(), Some("seed: store"));
        assert!(out.close);
        assert_eq!(
            store.inner.cursor_of("bb").unwrap().state,
            ReplicationState::Blocked
        );
        assert!(
            engine
                .notes()
                .iter()
                .any(|note| note.contains("reopened (attempt 2)")),
            "the note names the attempt even when the seed fails: {:?}",
            engine.notes()
        );
    }

    #[test]
    fn a_repeat_hello_restarts_the_digest_exchange() {
        let mut store = InMemoryClusterReplication::new();
        store.write_local(EntityKind::Setting, "ftp_w", b"285", &hlc(1_000, 0, "aa"));
        store.write_local(EntityKind::Setting, "ftp_max", b"300", &hlc(1_100, 0, "aa"));
        let mut engine = ReplicationEngine::new("aa", "bb");
        let _ = engine.begin(&mut store, 2_000);
        let first = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 0,
            },
            &mut store,
            2_000,
        );
        let mut backend: Vec<Frame> = first.frames;
        // Drain the pushed changes, then settle: the first full digest set.
        for _ in 0..4 {
            let out = engine.tick(&mut store, 2_000);
            backend.extend(out.frames);
        }
        let digests = backend
            .iter()
            .filter(|frame| matches!(frame, Frame::RepDigest { .. }))
            .count();
        assert_eq!(
            digests,
            EntityKind::ALL.len(),
            "the first settle sends every digest"
        );
        let quiet = engine.tick(&mut store, 2_000);
        assert!(quiet.frames.is_empty(), "the digests are not repeated");

        // The peer reopened its lane: a second RepHello re-sends our changes
        // above its applied_seq and restarts the digest exchange.
        let second = engine.on_frame(
            &Frame::RepHello {
                rep: REP_VERSION,
                applied_seq: 1,
            },
            &mut store,
            2_000,
        );
        let seqs: Vec<u64> = second
            .frames
            .iter()
            .filter_map(|frame| match frame {
                Frame::RepRecord { seq, .. } => Some(*seq),
                _ => None,
            })
            .collect();
        assert_eq!(seqs, vec![2], "only changes above the new applied_seq");
        let mut next: Vec<Frame> = Vec::new();
        for _ in 0..4 {
            let out = engine.tick(&mut store, 2_000);
            next.extend(out.frames);
        }
        let resent = next
            .iter()
            .filter(|frame| matches!(frame, Frame::RepDigest { .. }))
            .count();
        assert_eq!(
            resent,
            EntityKind::ALL.len(),
            "a repeat hello clears sent_digests so every digest is sent again"
        );
    }

    #[test]
    fn resumed_engine_and_live_peer_converge() {
        let mut a_store = InMemoryClusterReplication::new();
        let mut b_store = InMemoryClusterReplication::new();
        a_store.write_local(EntityKind::Setting, "ftp_w", b"292", &hlc(2_000, 0, "aa"));
        b_store.write_local(EntityKind::Setting, "ftp_w", b"285", &hlc(1_000, 0, "bb"));
        b_store.write_local(
            EntityKind::Ride,
            "r-1",
            b"{\"ride\":1}",
            &hlc(1_500, 0, "bb"),
        );
        a_store.save_cursor(&blocked_cursor(0, 0, None)).unwrap();

        let mut a = ReplicationEngine::new("aa", "bb");
        let mut b = ReplicationEngine::new("bb", "aa");
        let mut to_b = a.resume(&mut a_store, 3_000, 1).frames;
        let mut to_a = b.begin(&mut b_store, 3_000).frames;
        for _ in 0..8 {
            let mut next_to_a = Vec::new();
            for frame in to_b.drain(..) {
                let out = b.on_frame(&frame, &mut b_store, 3_000);
                assert!(out.refuse.is_none());
                next_to_a.extend(out.frames);
            }
            next_to_a.extend(b.tick(&mut b_store, 3_000).frames);
            let mut next_to_b = Vec::new();
            for frame in to_a.drain(..) {
                let out = a.on_frame(&frame, &mut a_store, 3_000);
                assert!(out.refuse.is_none());
                next_to_b.extend(out.frames);
            }
            next_to_b.extend(a.tick(&mut a_store, 3_000).frames);
            to_a = next_to_a;
            to_b = next_to_b;
        }
        assert_eq!(
            a_store
                .local_value_of(EntityKind::Setting, "ftp_w")
                .unwrap(),
            Some("292".to_string())
        );
        assert_eq!(
            b_store
                .local_value_of(EntityKind::Setting, "ftp_w")
                .unwrap(),
            Some("292".to_string())
        );
        assert_eq!(
            b_store.payload(EntityKind::Ride, "r-1"),
            Some(b"{\"ride\":1}".to_vec())
        );
        let a_cursor = a_store.cursor_of("bb").unwrap();
        assert_eq!(a_cursor.state, ReplicationState::Current);
        assert!(a_cursor.last_converged_at_ms.is_some());
        assert_eq!(
            b_store.cursor_of("aa").unwrap().state,
            ReplicationState::Current
        );
    }
}
