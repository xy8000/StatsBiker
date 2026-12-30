//! The openraft node of the session group (CS-04, Cluster-Session plan
//! §4.1/§4.2/§4.4).
//!
//! What lives here:
//!
//! * the [`SessionTypeConfig`] — `openraft` 0.10 with the in-memory log store
//!   and state machine below and `openraft_rt_tokio::TokioRuntime` as its
//!   executor (openraft's own `tokio-rt` and `clap` features stay off);
//! * [`SessionLogStore`] and [`SessionStateMachine`] — in-memory Raft plumbing:
//!   the session itself is in memory (a session does not survive the restart
//!   of its last member, plan §4.5), so the log and the applied state are
//!   memory structures until CS-09 replaces the state machine's `data` with
//!   the `loro` document;
//! * [`SessionRpc`] — the JSON envelope a Raft message travels in, carried in
//!   `SessMsg { kind: "raft" }` chunks over the peer's trust link
//!   ([`crate::protocol::session_chunks`]);
//! * [`SessionOutbound`] / [`SessionClient`] — the `RaftNetworkV2` over that
//!   link: one outbox per peer (`std::sync::mpsc::Sender<Frame>` the link lane
//!   drains) and a reply table correlated by RPC id.
//!
//! `full_snapshot` is deliberately unimplemented: the joiner snapshot travels
//! as `SessMsg { kind: "sync" }` chunks in the join handshake of CS-09, never
//! through openraft's own snapshot stream.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::StreamExt;
use openraft::error::{RPCError, StreamingError, Unreachable};
use openraft::network::{RPCOption, RaftNetworkV2};
use openraft::raft::{AppendEntriesRequest, AppendError, AppendResult, VoteRequest, VoteResponse};
use openraft::storage::{
    EntryResponder, LogState, RaftLogReader, RaftLogStorage, RaftSnapshotBuilder, RaftStateMachine,
    Snapshot,
};
use openraft::type_config::alias::{
    EntryOf, LogIdOf, SnapshotMetaOf, SnapshotOf, StoredMembershipOf, VoteOf,
};
use openraft::{BasicNode, Config, EntryPayload, Raft, RaftNetworkFactory, StoredMembership};
use serde::{Deserialize, Serialize};

use crate::protocol::{Frame, SessKind, session_chunks};
use crate::session::membership::{MembershipTable, SessionRequest};

/// The cluster name openraft carries in its configuration.
pub const SESSION_CLUSTER_NAME: &str = "statsbiker-session";
/// How long one Raft RPC waits for its reply over the trust link (openraft
/// retries; a dead link answers nothing).
pub const SESSION_RPC_TIMEOUT_MS: u64 = 2_000;

// `SessionRequest` (the `D` of the type config) is the session log entry of
// `session::membership`: the membership rows, the clean leave, the owner
// column of the inventory, the committed leader change that is the session
// fence, the reach a member publishes and the ride id.

/// The client response of the session group (the `R` of the type config).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionResponse {
    pub applied: bool,
}

openraft::declare_raft_types!(
    pub SessionTypeConfig:
        D = SessionRequest,
        R = SessionResponse,
        AsyncRuntime = openraft_rt_tokio::TokioRuntime,
);

/// The raft handle of one member: the in-memory store and state machine of
/// this file typed against [`SessionTypeConfig`].
pub type SessionRaftNode = Raft<SessionTypeConfig, SessionStateMachine>;

/// The openraft configuration of the session group: the plan's heartbeat of
/// 500 ms (session plan §4.7) with an election window of two to four beats, so
/// a Raft message that waits one 200 ms link poll still lands inside the
/// window.
pub fn session_config() -> Config {
    let beat = u64::try_from(sb_domain::cluster_session::SESSION_HEARTBEAT_MS).unwrap_or(500);
    Config {
        cluster_name: SESSION_CLUSTER_NAME.to_string(),
        // The 500 ms beat of CLU-11, with the election window inside the three
        // missed beats (≈ 1.5 s): `election_timeout_max` is also openraft's
        // leader lease, so a follower accepts the preferred candidate's
        // election as soon as the leader's heartbeat missed three beats.
        heartbeat_interval: beat,
        election_timeout_min: beat * 2,
        election_timeout_max: beat * 3,
        // Issue 676: the session log lives in memory only, so a member that
        // reopens comes back with an empty log while the surviving leader
        // still tracks it at the last index it matched — a log reversion,
        // which openraft 0.10 aborts by `debug_assert!` unless it is allowed
        // (`follower log reversion is not allowed without
        // allow_log_reversion`, `progress/entry/update.rs`). The openraft docs
        // (FAQ "How to restore a cluster from a snapshot backup?") name this
        // setting to bring a pristine node into a running cluster: the leader
        // resets the follower's progress and replicates the log from the
        // start. It adds no quorum-safety check, which is safe here only
        // because no session data outlives the process: every member's log
        // and state are in memory and a reopened member has lost them anyway
        // (plan §4.5), so the reversion gives the leader back a follower that
        // holds nothing committed. The one-shot `Trigger::allow_next_revert`
        // was rejected because a rejoin gives the leader no reliable "this
        // peer restarted" signal apart from the very link flaps that must not
        // be read as a restart.
        allow_log_reversion: Some(true),
        ..Config::default()
    }
}

/// The answer of one `append_entries` RPC on the wire: openraft's
/// [`AppendError`] itself is not serializable, and its conflict hint is a
/// round-trip optimisation only — the receiver learns the conflict index from
/// the next request it refuses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AppendReply {
    /// The follower matched the log up to this entry.
    Matched(Option<LogIdOf<SessionTypeConfig>>),
    /// The follower's log conflicts at this entry.
    Conflict(LogIdOf<SessionTypeConfig>),
    /// The follower knows a higher vote.
    HigherVote(VoteOf<SessionTypeConfig>),
}

impl AppendReply {
    /// Build the wire form from openraft's answer.
    pub fn from_result(result: AppendResult<SessionTypeConfig>) -> Self {
        match result {
            Ok(log_id) => AppendReply::Matched(log_id),
            Err(AppendError::Conflict { log_id, .. }) => AppendReply::Conflict(log_id),
            Err(AppendError::HigherVote(vote)) => AppendReply::HigherVote(vote),
        }
    }

    /// Turn the wire form back into openraft's answer.
    pub fn into_result(self) -> AppendResult<SessionTypeConfig> {
        match self {
            AppendReply::Matched(log_id) => Ok(log_id),
            AppendReply::Conflict(log_id) => Err(AppendError::Conflict { log_id, hint: None }),
            AppendReply::HigherVote(vote) => Err(AppendError::HigherVote(vote)),
        }
    }
}

/// One message between two members of the session group, JSON-encoded into
/// `SessMsg { kind: "raft" }` chunks. Every RPC carries an `id` so the reply
/// finds its waiter (replies travel as `SessMsg` too — no separate frame).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SessionRpc {
    /// A vote request (openraft's `vote` RPC).
    Vote {
        id: u64,
        request: VoteRequest<SessionTypeConfig>,
    },
    /// A pre-vote request (openraft's pre-vote RPC).
    PreVote {
        id: u64,
        request: VoteRequest<SessionTypeConfig>,
    },
    /// The answer to a `Vote` or `PreVote`.
    VoteReply {
        id: u64,
        response: VoteResponse<SessionTypeConfig>,
    },
    /// An append request (heartbeat or entries).
    Append {
        id: u64,
        request: AppendEntriesRequest<SessionTypeConfig>,
    },
    /// The answer to an `Append`.
    AppendReply { id: u64, reply: AppendReply },
    /// One entry a member could not propose itself because it is not the Raft
    /// leader (CS-05): the leader commits it and answers the outcome. The
    /// membership entries (join, clean leave, reach, ride id, the owner-loss
    /// designation) travel this way from a non-leader member to the leader.
    Propose { id: u64, request: SessionRequest },
    /// The answer to a `Propose`.
    ProposeReply {
        id: u64,
        result: Result<SessionResponse, String>,
    },
    /// One session-RPC probe of this device's own link to the mesh (CS-07,
    /// CLU-04): the round trip of a probe is one measurement of the reach
    /// table, a probe without a reply is one lost message. Answered at once
    /// by the peer, no Raft state involved.
    Probe { id: u64 },
    /// The answer to a `Probe`.
    ProbeReply { id: u64 },
    /// The peer could not answer (a fatal raft error or a malformed request).
    Failed { id: u64, message: String },
}

impl SessionRpc {
    /// The correlation id of the message.
    pub fn id(&self) -> u64 {
        match self {
            SessionRpc::Vote { id, .. }
            | SessionRpc::PreVote { id, .. }
            | SessionRpc::VoteReply { id, .. }
            | SessionRpc::Append { id, .. }
            | SessionRpc::AppendReply { id, .. }
            | SessionRpc::Propose { id, .. }
            | SessionRpc::ProposeReply { id, .. }
            | SessionRpc::Probe { id }
            | SessionRpc::ProbeReply { id }
            | SessionRpc::Failed { id, .. } => *id,
        }
    }
}

// --- the in-memory log store ----------------------------------------------

/// The in-memory Raft log of one member; a session does not survive the
/// restart of its last member (plan §4.5), so nothing is persisted.
#[derive(Clone, Default)]
pub struct SessionLogStore {
    inner: Arc<Mutex<LogInner>>,
}

#[derive(Default)]
struct LogInner {
    entries: BTreeMap<u64, EntryOf<SessionTypeConfig>>,
    vote: Option<VoteOf<SessionTypeConfig>>,
    committed: Option<LogIdOf<SessionTypeConfig>>,
    last_purged: Option<LogIdOf<SessionTypeConfig>>,
}

/// The log reader handed out by [`SessionLogStore::get_log_reader`].
pub struct SessionLogReader {
    inner: Arc<Mutex<LogInner>>,
}

fn lock_error<T>(_: std::sync::PoisonError<T>) -> io::Error {
    io::Error::other("session store lock")
}

impl RaftLogReader<SessionTypeConfig> for SessionLogReader {
    async fn try_get_log_entries<RB>(
        &mut self,
        range: RB,
    ) -> Result<Vec<EntryOf<SessionTypeConfig>>, io::Error>
    where
        RB: std::ops::RangeBounds<u64> + Clone + fmt::Debug + openraft::OptionalSend,
    {
        let inner = self.inner.lock().map_err(lock_error)?;
        let start = match range.start_bound() {
            std::ops::Bound::Included(index) => *index,
            std::ops::Bound::Excluded(index) => index.saturating_add(1),
            std::ops::Bound::Unbounded => 0,
        };
        let entries = inner
            .entries
            .range(start..)
            .take_while(|(index, _)| match range.end_bound() {
                std::ops::Bound::Included(end) => *index <= end,
                std::ops::Bound::Excluded(end) => *index < end,
                std::ops::Bound::Unbounded => true,
            })
            .map(|(_, entry)| entry.clone())
            .collect();
        Ok(entries)
    }

    async fn read_vote(&mut self) -> Result<Option<VoteOf<SessionTypeConfig>>, io::Error> {
        let inner = self.inner.lock().map_err(lock_error)?;
        Ok(inner.vote)
    }
}

impl SessionLogStore {
    /// Drop a poisoned log lock after a dead lane (issue 676): the supervisor
    /// restarts the node on this store, whose one owner it is again.
    pub fn clear_poison(&self) {
        self.inner.clear_poison();
    }
}

impl RaftLogStorage<SessionTypeConfig> for SessionLogStore {
    type LogReader = SessionLogReader;

    async fn get_log_state(&mut self) -> Result<LogState<SessionTypeConfig>, io::Error> {
        let inner = self.inner.lock().map_err(lock_error)?;
        let last_log_id = inner.entries.values().next_back().map(|entry| entry.log_id);
        Ok(LogState {
            last_purged_log_id: inner.last_purged,
            last_log_id: last_log_id.or(inner.last_purged),
        })
    }

    async fn get_log_reader(&mut self) -> Self::LogReader {
        SessionLogReader {
            inner: self.inner.clone(),
        }
    }

    async fn save_vote(&mut self, vote: &VoteOf<SessionTypeConfig>) -> Result<(), io::Error> {
        let mut inner = self.inner.lock().map_err(lock_error)?;
        inner.vote = Some(*vote);
        Ok(())
    }

    async fn save_committed(
        &mut self,
        committed: Option<LogIdOf<SessionTypeConfig>>,
    ) -> Result<(), io::Error> {
        let mut inner = self.inner.lock().map_err(lock_error)?;
        inner.committed = committed;
        Ok(())
    }

    async fn read_committed(&mut self) -> Result<Option<LogIdOf<SessionTypeConfig>>, io::Error> {
        let inner = self.inner.lock().map_err(lock_error)?;
        Ok(inner.committed)
    }

    async fn append<I>(
        &mut self,
        entries: I,
        callback: openraft::storage::IOFlushed<SessionTypeConfig>,
    ) -> Result<(), io::Error>
    where
        I: IntoIterator<Item = EntryOf<SessionTypeConfig>> + openraft::OptionalSend,
        I::IntoIter: openraft::OptionalSend,
    {
        let appended: Result<(), io::Error> = (|| {
            let mut inner = self.inner.lock().map_err(lock_error)?;
            for entry in entries {
                inner.entries.insert(entry.log_id.index, entry);
            }
            Ok(())
        })();
        match &appended {
            Ok(()) => callback.io_completed(Ok(())),
            Err(error) => callback.io_completed(Err(io::Error::other(error.to_string()))),
        }
        appended
    }

    async fn truncate_after(
        &mut self,
        last_log_id: Option<LogIdOf<SessionTypeConfig>>,
    ) -> Result<(), io::Error> {
        let mut inner = self.inner.lock().map_err(lock_error)?;
        match last_log_id {
            Some(last) => inner.entries.retain(|index, _| *index <= last.index),
            None => inner.entries.clear(),
        }
        Ok(())
    }

    async fn purge(&mut self, log_id: LogIdOf<SessionTypeConfig>) -> Result<(), io::Error> {
        let mut inner = self.inner.lock().map_err(lock_error)?;
        inner.entries.retain(|index, _| *index > log_id.index);
        let newer = inner
            .last_purged
            .as_ref()
            .is_none_or(|purged| purged.index <= log_id.index);
        if newer {
            inner.last_purged = Some(log_id);
        }
        Ok(())
    }
}

// --- the in-memory state machine ------------------------------------------

/// The in-memory state machine of one member: the last applied log id, the
/// stored membership and the applied key/value pairs (the plumbing proof until
/// CS-09 replaces `data` with the `loro` session document).
#[derive(Clone, Default)]
pub struct SessionStateMachine {
    inner: Arc<Mutex<StateInner>>,
}

#[derive(Default)]
struct StateInner {
    last_applied: Option<LogIdOf<SessionTypeConfig>>,
    membership: StoredMembershipOf<SessionTypeConfig>,
    data: BTreeMap<String, String>,
    /// The replicated membership table of CS-05: members, the clean leaves,
    /// the peripheral rows with owner and active permit, the ride id and the
    /// session fence (applied from the committed entries at their log index).
    table: MembershipTable,
}

impl SessionStateMachine {
    /// Drop a poisoned state lock after a dead lane (issue 676): the restarted
    /// lane applies into this state machine again.
    pub fn clear_poison(&self) {
        self.inner.clear_poison();
    }

    /// The applied value of one key, `None` while nothing was applied for it.
    pub fn value(&self, key: &str) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|inner| inner.data.get(key).cloned())
    }

    /// Every applied key/value pair.
    pub fn data(&self) -> BTreeMap<String, String> {
        self.inner
            .lock()
            .map(|inner| inner.data.clone())
            .unwrap_or_default()
    }

    /// The last applied log id, `None` before the first entry.
    pub fn last_applied(&self) -> Option<LogIdOf<SessionTypeConfig>> {
        self.inner.lock().ok().and_then(|inner| inner.last_applied)
    }

    /// The replicated membership table of the applied entries (CLU-03).
    pub fn membership(&self) -> MembershipTable {
        self.inner
            .lock()
            .map(|inner| inner.table.clone())
            .unwrap_or_default()
    }

    /// Apply one entry at `index` to the in-memory state; the unit tests and
    /// the lane's probes read the table back through [`Self::membership`].
    pub fn apply_entry(&self, index: u64, request: &SessionRequest) {
        if let Ok(mut inner) = self.inner.lock() {
            if let SessionRequest::Set { key, value } = request {
                inner.data.insert(key.clone(), value.clone());
            }
            inner.table.apply(index, request);
        }
    }
}

impl RaftStateMachine<SessionTypeConfig> for SessionStateMachine {
    type SnapshotData = Vec<u8>;
    type SnapshotBuilder = SessionSnapshotBuilder;

    async fn applied_state(
        &mut self,
    ) -> Result<
        (
            Option<LogIdOf<SessionTypeConfig>>,
            StoredMembershipOf<SessionTypeConfig>,
        ),
        io::Error,
    > {
        let inner = self.inner.lock().map_err(lock_error)?;
        Ok((inner.last_applied, inner.membership.clone()))
    }

    async fn apply<Strm>(&mut self, mut entries: Strm) -> Result<(), io::Error>
    where
        Strm: futures_util::Stream<Item = Result<EntryResponder<SessionTypeConfig>, io::Error>>
            + Unpin
            + openraft::OptionalSend,
    {
        while let Some(item) = entries.next().await {
            let (entry, responder) = item?;
            let log_id = entry.log_id;
            {
                let mut inner = self.inner.lock().map_err(lock_error)?;
                match entry.payload {
                    EntryPayload::Blank => {}
                    EntryPayload::Normal(request) => {
                        if let SessionRequest::Set { key, value } = &request {
                            inner.data.insert(key.clone(), value.clone());
                        }
                        inner.table.apply(log_id.index, &request);
                    }
                    EntryPayload::Membership(membership) => {
                        inner.membership = StoredMembership::new(Some(log_id), membership);
                    }
                }
                inner.last_applied = Some(log_id);
            }
            if let Some(responder) = responder {
                responder.send(SessionResponse { applied: true });
            }
        }
        Ok(())
    }

    async fn try_create_snapshot_builder(&mut self, _force: bool) -> Option<Self::SnapshotBuilder> {
        Some(self.get_snapshot_builder().await)
    }

    async fn get_snapshot_builder(&mut self) -> Self::SnapshotBuilder {
        SessionSnapshotBuilder {
            inner: self.inner.clone(),
        }
    }

    async fn install_snapshot(
        &mut self,
        meta: &SnapshotMetaOf<SessionTypeConfig>,
        snapshot: Self::SnapshotData,
    ) -> Result<(), io::Error> {
        let payload: SessionSnapshotData = serde_json::from_slice(&snapshot)
            .map_err(|error| io::Error::other(format!("session snapshot: {error}")))?;
        let mut inner = self.inner.lock().map_err(lock_error)?;
        inner.data = payload.data;
        inner.table = payload.table;
        inner.last_applied = meta.last_log_id;
        inner.membership = meta.last_membership.clone();
        Ok(())
    }

    async fn get_current_snapshot(
        &mut self,
    ) -> Result<Option<SnapshotOf<SessionTypeConfig, Self::SnapshotData>>, io::Error> {
        // The joiner snapshot of the session is the `sync` kind of CS-09, not
        // an openraft snapshot; nothing is kept here.
        Ok(None)
    }
}

/// The payload of one session snapshot: the applied key/value data and the
/// replicated membership table — the member rows, the peripheral inventory
/// with its **owner and active permit** columns (CLU-07, §8.7.3), the session
/// fence and the one ride id. The permit table of the session snapshot is the
/// active-permit column of the inventory rows, so a snapshot carries it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct SessionSnapshotData {
    #[serde(default)]
    data: BTreeMap<String, String>,
    #[serde(default)]
    table: MembershipTable,
}

/// The snapshot builder of [`SessionStateMachine`]: JSON of the applied data
/// and the membership table, with the meta openraft asks for.
pub struct SessionSnapshotBuilder {
    inner: Arc<Mutex<StateInner>>,
}

impl RaftSnapshotBuilder<SessionTypeConfig> for SessionSnapshotBuilder {
    type SnapshotData = Vec<u8>;

    async fn build_snapshot(
        &mut self,
    ) -> Result<SnapshotOf<SessionTypeConfig, Vec<u8>>, io::Error> {
        let inner = self.inner.lock().map_err(lock_error)?;
        let payload = SessionSnapshotData {
            data: inner.data.clone(),
            table: inner.table.clone(),
        };
        let bytes = serde_json::to_vec(&payload)
            .map_err(|error| io::Error::other(format!("session snapshot: {error}")))?;
        Ok(Snapshot {
            meta: openraft::storage::SnapshotMeta {
                last_log_id: inner.last_applied,
                last_membership: inner.membership.clone(),
            },
            snapshot: bytes,
        })
    }
}

// --- the network over the trust link -------------------------------------

/// The outbox and reply table of one lane: the links a peer's `SessMsg`
/// frames travel on and the waiters a reply wakes. Everything here is
/// synchronous and never blocks: the link lane drains the outbox, the lane's
/// own runtime awaits the reply.
#[derive(Default)]
pub struct SessionOutbound {
    links: Mutex<HashMap<String, std::sync::mpsc::Sender<Frame>>>,
    pending: Mutex<HashMap<u64, tokio::sync::oneshot::Sender<SessionRpc>>>,
    next_id: AtomicU64,
}

impl SessionOutbound {
    /// An empty outbox.
    pub fn new() -> Self {
        Self::default()
    }

    /// A link to `device_id` came up: its frames go into `outbox`.
    pub fn link_up(&self, device_id: &str, outbox: std::sync::mpsc::Sender<Frame>) {
        if let Ok(mut links) = self.links.lock() {
            links.insert(device_id.to_string(), outbox);
        }
    }

    /// The link to `device_id` went down: its outbox goes, its waiters stay
    /// pending until their timeout.
    pub fn link_down(&self, device_id: &str) {
        if let Ok(mut links) = self.links.lock() {
            links.remove(device_id);
        }
    }

    /// The peers a session outbox can reach right now (the heartbeat of the
    /// 500 ms beat goes to all of them).
    pub fn link_ids(&self) -> Vec<String> {
        self.links
            .lock()
            .map(|links| links.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// Whether a link to `device_id` is up.
    pub fn has_link(&self, device_id: &str) -> bool {
        self.links
            .lock()
            .map(|links| links.contains_key(device_id))
            .unwrap_or(false)
    }

    /// Send one raw frame to `device_id`; `Err` names why nothing left.
    pub fn send_frame(&self, device_id: &str, frame: &Frame) -> Result<(), String> {
        let sender = self
            .links
            .lock()
            .ok()
            .and_then(|links| links.get(device_id).cloned())
            .ok_or_else(|| format!("no session link to {device_id}"))?;
        sender
            .send(frame.clone())
            .map_err(|_| format!("session link to {device_id} closed"))
    }

    /// Send one serialized session message as `SessMsg` chunks: every chunk of
    /// one message is written to the outbox back to back (the reassembly
    /// buffer of the receiver relies on it).
    pub fn send_message(
        &self,
        device_id: &str,
        kind: SessKind,
        payload: &[u8],
    ) -> Result<(), String> {
        let frames = session_chunks(kind, payload).map_err(|error| error.to_string())?;
        let sender = self
            .links
            .lock()
            .ok()
            .and_then(|links| links.get(device_id).cloned())
            .ok_or_else(|| format!("no session link to {device_id}"))?;
        for frame in frames {
            sender
                .send(frame)
                .map_err(|_| format!("session link to {device_id} closed"))?;
        }
        Ok(())
    }

    /// The id of the next RPC.
    pub fn next_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::SeqCst)
    }

    /// Register a waiter for reply `id`.
    pub fn register(&self, id: u64) -> Option<tokio::sync::oneshot::Receiver<SessionRpc>> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let inserted = self
            .pending
            .lock()
            .map(|mut pending| pending.insert(id, tx).is_none())
            .unwrap_or(false);
        if inserted { Some(rx) } else { None }
    }

    /// Drop the waiter of a timed-out RPC.
    pub fn forget(&self, id: u64) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.remove(&id);
        }
    }

    /// Deliver a reply to its waiter; answers whether one was waiting.
    pub fn deliver(&self, reply: SessionRpc) -> bool {
        let waiter = self
            .pending
            .lock()
            .ok()
            .and_then(|mut pending| pending.remove(&reply.id()));
        match waiter {
            Some(tx) => tx.send(reply).is_ok(),
            None => false,
        }
    }
}

/// The `RaftNetworkFactory` of the lane: one [`SessionClient`] per voter, its
/// target the peer's device id (the `BasicNode.addr` of the membership).
#[derive(Clone)]
pub struct SessionNetworkFactory {
    outbound: Arc<SessionOutbound>,
}

impl SessionNetworkFactory {
    /// The factory of one lane's outbound side.
    pub fn new(outbound: Arc<SessionOutbound>) -> Self {
        Self { outbound }
    }
}

impl RaftNetworkFactory<SessionTypeConfig> for SessionNetworkFactory {
    type Network = SessionClient;

    async fn new_client(&mut self, _target: u64, node: &BasicNode) -> Self::Network {
        SessionClient {
            peer: node.addr.clone(),
            outbound: self.outbound.clone(),
        }
    }
}

/// The `RaftNetworkV2` of one peer: every RPC is one [`SessionRpc`] as JSON in
/// `SessMsg { kind: "raft" }` chunks on the peer's trust link, its reply the
/// message with the same id.
pub struct SessionClient {
    peer: String,
    outbound: Arc<SessionOutbound>,
}

impl SessionClient {
    /// Send one request and await the reply with the same id.
    async fn round_trip(
        &mut self,
        request: impl FnOnce(u64) -> SessionRpc,
        ttl: Duration,
    ) -> Result<SessionRpc, RPCError<SessionTypeConfig>> {
        let id = self.outbound.next_id();
        let waiter = self.outbound.register(id).ok_or_else(|| {
            RPCError::Unreachable(Unreachable::from_string(format!(
                "duplicate session rpc id {id}"
            )))
        })?;
        let message = request(id);
        let payload = serde_json::to_vec(&message).map_err(|error| {
            RPCError::Unreachable(Unreachable::from_string(format!(
                "session rpc could not be encoded: {error}"
            )))
        })?;
        if let Err(reason) = self
            .outbound
            .send_message(&self.peer, SessKind::Raft, &payload)
        {
            self.outbound.forget(id);
            return Err(RPCError::Unreachable(Unreachable::from_string(reason)));
        }
        match tokio::time::timeout(ttl, waiter).await {
            Ok(Ok(reply)) => Ok(reply),
            Ok(Err(_)) => {
                self.outbound.forget(id);
                Err(RPCError::Unreachable(Unreachable::from_string(format!(
                    "session reply from {} dropped",
                    self.peer
                ))))
            }
            Err(_) => {
                self.outbound.forget(id);
                Err(RPCError::Unreachable(Unreachable::from_string(format!(
                    "no session reply from {} within {} ms",
                    self.peer,
                    ttl.as_millis()
                ))))
            }
        }
    }
}

impl RaftNetworkV2<SessionTypeConfig> for SessionClient {
    type SnapshotData = Vec<u8>;

    async fn append_entries(
        &mut self,
        rpc: AppendEntriesRequest<SessionTypeConfig>,
        option: RPCOption,
    ) -> Result<AppendResult<SessionTypeConfig>, RPCError<SessionTypeConfig>> {
        let ttl = option
            .hard_ttl()
            .min(Duration::from_millis(SESSION_RPC_TIMEOUT_MS));
        let reply = self
            .round_trip(|id| SessionRpc::Append { id, request: rpc }, ttl)
            .await?;
        match reply {
            SessionRpc::AppendReply { reply, .. } => Ok(reply.into_result()),
            SessionRpc::Failed { message, .. } => {
                Err(RPCError::Unreachable(Unreachable::from_string(message)))
            }
            other => Err(RPCError::Unreachable(Unreachable::from_string(format!(
                "unexpected session reply {}",
                other.id()
            )))),
        }
    }

    async fn vote(
        &mut self,
        rpc: VoteRequest<SessionTypeConfig>,
        option: RPCOption,
    ) -> Result<VoteResponse<SessionTypeConfig>, RPCError<SessionTypeConfig>> {
        let ttl = option
            .hard_ttl()
            .min(Duration::from_millis(SESSION_RPC_TIMEOUT_MS));
        let reply = self
            .round_trip(|id| SessionRpc::Vote { id, request: rpc }, ttl)
            .await?;
        match reply {
            SessionRpc::VoteReply { response, .. } => Ok(response),
            SessionRpc::Failed { message, .. } => {
                Err(RPCError::Unreachable(Unreachable::from_string(message)))
            }
            other => Err(RPCError::Unreachable(Unreachable::from_string(format!(
                "unexpected session reply {}",
                other.id()
            )))),
        }
    }

    async fn pre_vote(
        &mut self,
        rpc: VoteRequest<SessionTypeConfig>,
        option: RPCOption,
    ) -> Result<VoteResponse<SessionTypeConfig>, RPCError<SessionTypeConfig>> {
        let ttl = option
            .hard_ttl()
            .min(Duration::from_millis(SESSION_RPC_TIMEOUT_MS));
        let reply = self
            .round_trip(|id| SessionRpc::PreVote { id, request: rpc }, ttl)
            .await?;
        match reply {
            SessionRpc::VoteReply { response, .. } => Ok(response),
            SessionRpc::Failed { message, .. } => {
                Err(RPCError::Unreachable(Unreachable::from_string(message)))
            }
            other => Err(RPCError::Unreachable(Unreachable::from_string(format!(
                "unexpected session reply {}",
                other.id()
            )))),
        }
    }

    async fn full_snapshot(
        &mut self,
        _vote: VoteOf<SessionTypeConfig>,
        _snapshot: SnapshotOf<SessionTypeConfig, Self::SnapshotData>,
        _cancel: impl std::future::Future<Output = openraft::error::ReplicationClosed>
        + openraft::OptionalSend
        + 'static,
        _option: RPCOption,
    ) -> Result<SnapshotResponse, StreamingError<SessionTypeConfig>> {
        Err(StreamingError::Unreachable(Unreachable::from_string(
            "the session snapshot travels as SessMsg{kind:sync} (CS-09)",
        )))
    }
}

type SnapshotResponse = openraft::raft::SnapshotResponse<SessionTypeConfig>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::session_runtime;
    use openraft::raft::{VoteRequest, VoteResponse};
    use openraft::storage::{IOFlushed, SnapshotMeta};
    use sb_domain::cluster_session::{SESSION_CHUNK_RAW_BYTES, SESSION_MAX_MESSAGE_BYTES};

    /// Issue 676: a lock poisoned by a dead lane is usable again after
    /// `clear_poison`, so the restarted lane writes into the same log and state
    /// machine the handle still reads.
    #[test]
    fn issue676_clear_poison_hands_the_store_and_the_state_machine_back_to_the_lane() {
        let machine = SessionStateMachine::default();
        let poisoned = machine.clone();
        let _ = std::thread::spawn(move || {
            let _guard = poisoned.inner.lock().expect("the fresh lock");
            panic!("poison the state machine lock");
        })
        .join();
        assert!(machine.inner.lock().is_err(), "the state lock is poisoned");
        machine.clear_poison();
        machine.apply_entry(
            1,
            &crate::session::SessionRequest::Set {
                key: "k".to_string(),
                value: "v".to_string(),
            },
        );
        assert_eq!(machine.value("k").as_deref(), Some("v"));

        let store = SessionLogStore::default();
        let poisoned = store.clone();
        let _ = std::thread::spawn(move || {
            let _guard = poisoned.inner.lock().expect("the fresh lock");
            panic!("poison the log store lock");
        })
        .join();
        assert!(store.inner.lock().is_err(), "the log lock is poisoned");
        store.clear_poison();
        assert!(
            store.inner.lock().is_ok(),
            "the restarted lane owns the log"
        );
    }

    fn lid(index: u64) -> LogIdOf<SessionTypeConfig> {
        openraft::LogId::new(
            openraft::impls::leader_id_adv::LeaderId {
                term: 1,
                node_id: 1,
            },
            index,
        )
    }

    fn vote(term: u64, node: u64) -> VoteOf<SessionTypeConfig> {
        openraft::Vote::new(term, node)
    }

    fn blank_entry(index: u64) -> EntryOf<SessionTypeConfig> {
        openraft::Entry {
            log_id: lid(index),
            payload: EntryPayload::Blank,
        }
    }

    fn vote_request(term: u64, node: u64) -> VoteRequest<SessionTypeConfig> {
        VoteRequest {
            vote: vote(term, node),
            last_log_id: Some(lid(1)),
            leadership_transfer_from: None,
        }
    }

    fn vote_response(term: u64, node: u64) -> VoteResponse<SessionTypeConfig> {
        VoteResponse {
            vote: vote(term, node),
            vote_granted: true,
            last_log_id: Some(lid(1)),
        }
    }

    #[test]
    fn the_log_store_keeps_entries_vote_and_committed_in_memory() {
        let runtime = session_runtime().expect("the session runtime builds");
        runtime.block_on(async {
            let mut store = SessionLogStore::default();
            let state = store.get_log_state().await.unwrap();
            assert_eq!(state.last_log_id, None);
            assert_eq!(state.last_purged_log_id, None);
            assert_eq!(store.read_committed().await.unwrap(), None);
            let mut reader = store.get_log_reader().await;
            assert_eq!(reader.read_vote().await.unwrap(), None);

            store.save_vote(&vote(2, 1)).await.unwrap();
            assert_eq!(reader.read_vote().await.unwrap(), Some(vote(2, 1)));
            store.save_committed(Some(lid(2))).await.unwrap();
            assert_eq!(store.read_committed().await.unwrap(), Some(lid(2)));

            store
                .append(
                    vec![blank_entry(1), blank_entry(2), blank_entry(3)],
                    IOFlushed::noop(),
                )
                .await
                .unwrap();
            assert_eq!(
                store.get_log_state().await.unwrap().last_log_id,
                Some(lid(3))
            );

            let all = reader.try_get_log_entries(..).await.unwrap();
            assert_eq!(all.len(), 3);
            let included = reader.try_get_log_entries(1..=2).await.unwrap();
            assert_eq!(
                included.iter().map(|e| e.log_id.index).collect::<Vec<_>>(),
                vec![1, 2]
            );
            let excluded = reader
                .try_get_log_entries((std::ops::Bound::Excluded(1), std::ops::Bound::Excluded(3)))
                .await
                .unwrap();
            assert_eq!(
                excluded.iter().map(|e| e.log_id.index).collect::<Vec<_>>(),
                vec![2]
            );

            store.truncate_after(Some(lid(2))).await.unwrap();
            assert_eq!(reader.try_get_log_entries(..).await.unwrap().len(), 2);
            store.truncate_after(None).await.unwrap();
            assert!(reader.try_get_log_entries(..).await.unwrap().is_empty());

            store
                .append(vec![blank_entry(1), blank_entry(2)], IOFlushed::noop())
                .await
                .unwrap();
            store.purge(lid(1)).await.unwrap();
            let state = store.get_log_state().await.unwrap();
            assert_eq!(state.last_purged_log_id, Some(lid(1)));
            assert_eq!(reader.try_get_log_entries(..).await.unwrap().len(), 1);
            // A purge id older than the recorded one does not move it back.
            store.purge(lid(0)).await.unwrap();
            let state = store.get_log_state().await.unwrap();
            assert_eq!(state.last_purged_log_id, Some(lid(1)));
        });
    }

    #[test]
    fn the_state_machine_applies_membership_entries_to_the_table() {
        use crate::session::membership::{LeaderBasis, MemberRow};
        let machine = SessionStateMachine::default();
        machine.apply_entry(
            1,
            &SessionRequest::Join {
                session_id: "b41c".to_string(),
                member: MemberRow {
                    device_id: "dev-a".to_string(),
                    name: "LP-XPS 15".to_string(),
                    platform: "laptop".to_string(),
                    display_only: false,
                    reach_points: 4,
                    joined_at_ms: 1,
                },
            },
        );
        machine.apply_entry(
            2,
            &SessionRequest::Set {
                key: "plan".to_string(),
                value: "ride".to_string(),
            },
        );
        machine.apply_entry(
            3,
            &SessionRequest::Leader {
                device_id: "dev-a".to_string(),
                basis: LeaderBasis::WeightElection,
                at_ms: 5,
            },
        );
        let table = machine.membership();
        assert_eq!(table.session_id, "b41c");
        assert_eq!(table.member_count(), 1);
        assert_eq!(table.main_device_id.as_deref(), Some("dev-a"));
        assert_eq!(
            table.fence, 3,
            "the fence is the log index of the leader entry"
        );
        assert_eq!(machine.value("plan").as_deref(), Some("ride"));
        assert_eq!(machine.last_applied().map(|log_id| log_id.index), None);
    }

    #[test]
    fn the_state_machine_snapshots_and_installs_the_applied_data() {
        let runtime = session_runtime().expect("the session runtime builds");
        runtime.block_on(async {
            let mut machine = SessionStateMachine::default();
            assert_eq!(machine.applied_state().await.unwrap().0, None);
            assert!(machine.value("plan").is_none());
            assert!(machine.data().is_empty());
            assert!(machine.last_applied().is_none());
            assert!(machine.get_current_snapshot().await.unwrap().is_none());
            assert!(machine.try_create_snapshot_builder(true).await.is_some());

            let mut builder = machine.get_snapshot_builder().await;
            let empty = builder.build_snapshot().await.unwrap();
            let payload: SessionSnapshotData = serde_json::from_slice(&empty.snapshot).unwrap();
            assert!(payload.data.is_empty());
            assert!(payload.table.peripherals.is_empty());

            // A snapshot carries the applied data and the membership table with
            // the owner and the active permit of every peripheral (CLU-07).
            let mut source = SessionStateMachine::default();
            source.apply_entry(
                1,
                &SessionRequest::Join {
                    session_id: "b41c".to_string(),
                    member: crate::session::membership::MemberRow {
                        device_id: "dev-a".to_string(),
                        name: "LP-XPS 15".to_string(),
                        platform: "laptop".to_string(),
                        display_only: false,
                        reach_points: 4,
                        joined_at_ms: 1,
                    },
                },
            );
            source.apply_entry(
                2,
                &SessionRequest::Leader {
                    device_id: "dev-a".to_string(),
                    basis: crate::session::membership::LeaderBasis::WeightElection,
                    at_ms: 5,
                },
            );
            source.apply_entry(
                3,
                &SessionRequest::Peripheral(crate::session::membership::PeripheralRow {
                    peripheral_id: "t1".to_string(),
                    name: "Tacx NEO 2T".to_string(),
                    kind: "trainer".to_string(),
                    protocol: "ble".to_string(),
                    capability: "control".to_string(),
                    owner_device_id: "dev-a".to_string(),
                    score: 3,
                    rssi_dbm: Some(-52),
                    rtt_p95_ms: Some(18),
                    loss_permille: Some(2),
                    active_permit: None,
                }),
            );
            source.apply_entry(
                4,
                &SessionRequest::PermitRequest {
                    peripheral_id: "t1".to_string(),
                    owner_device_id: "dev-a".to_string(),
                    requested_at_ms: 900,
                },
            );
            source.apply_entry(
                5,
                &SessionRequest::PermitGrant {
                    peripheral_id: "t1".to_string(),
                    owner_device_id: "dev-a".to_string(),
                    issued_at_ms: 1_000,
                },
            );
            source.apply_entry(
                6,
                &SessionRequest::Set {
                    key: "plan".to_string(),
                    value: "ride".to_string(),
                },
            );
            let mut builder = source.get_snapshot_builder().await;
            let snapshot = builder.build_snapshot().await.unwrap();

            let meta = SnapshotMeta {
                last_log_id: Some(lid(6)),
                last_membership: StoredMembership::default(),
            };
            machine
                .install_snapshot(&meta, snapshot.snapshot.clone())
                .await
                .unwrap();
            assert_eq!(machine.value("plan").as_deref(), Some("ride"));
            assert_eq!(machine.last_applied(), Some(lid(6)));
            let table = machine.membership();
            assert_eq!(table.session_id, "b41c");
            assert_eq!(table.member_count(), 1);
            assert_eq!(table.peripherals["t1"].owner_device_id, "dev-a");
            let permit = table
                .active_permit("t1")
                .expect("the snapshot carries the active permit");
            assert_eq!(permit.holder_device_id, "dev-a");
            assert_eq!(permit.fence, 5, "the fence is the grant entry's log index");
            assert_eq!(permit.issued_at_ms, 1_000);
            assert_eq!(permit.expires_at_ms, 4_000);
            let mut builder = machine.get_snapshot_builder().await;
            let snapshot = builder.build_snapshot().await.unwrap();
            let payload: SessionSnapshotData = serde_json::from_slice(&snapshot.snapshot).unwrap();
            assert_eq!(payload.data.get("plan").map(String::as_str), Some("ride"));
            assert_eq!(
                payload.table.active_permit("t1").map(|permit| permit.fence),
                Some(5)
            );
            assert_eq!(snapshot.meta.last_log_id, Some(lid(6)));

            let failed = machine.install_snapshot(&meta, b"not json".to_vec()).await;
            assert!(failed.is_err());
        });
    }

    #[test]
    fn append_replies_and_the_rpc_envelope_round_trip() {
        assert!(matches!(
            AppendReply::from_result(Ok(None)),
            AppendReply::Matched(None)
        ));
        match AppendReply::from_result(Ok(Some(lid(2)))) {
            AppendReply::Matched(id) => assert_eq!(id, Some(lid(2))),
            other => panic!("expected Matched, got {other:?}"),
        }
        let conflict = AppendReply::from_result(Err(AppendError::Conflict {
            log_id: lid(3),
            hint: None,
        }));
        match &conflict {
            AppendReply::Conflict(id) => assert_eq!(*id, lid(3)),
            other => panic!("expected Conflict, got {other:?}"),
        }
        match conflict.into_result().unwrap_err() {
            AppendError::Conflict { log_id, hint } => {
                assert_eq!(log_id, lid(3));
                assert!(hint.is_none());
            }
            other => panic!("expected Conflict, got {other:?}"),
        }
        let higher = AppendReply::from_result(Err(AppendError::HigherVote(vote(3, 2))));
        match &higher {
            AppendReply::HigherVote(found) => assert_eq!(*found, vote(3, 2)),
            other => panic!("expected HigherVote, got {other:?}"),
        }
        match higher.into_result().unwrap_err() {
            AppendError::HigherVote(found) => assert_eq!(found, vote(3, 2)),
            other => panic!("expected HigherVote, got {other:?}"),
        }

        let rpcs = [
            SessionRpc::Vote {
                id: 1,
                request: vote_request(2, 1),
            },
            SessionRpc::PreVote {
                id: 2,
                request: vote_request(3, 1),
            },
            SessionRpc::VoteReply {
                id: 3,
                response: vote_response(2, 1),
            },
            SessionRpc::Append {
                id: 4,
                request: AppendEntriesRequest {
                    vote: vote(2, 1),
                    prev_log_id: Some(lid(1)),
                    entries: vec![blank_entry(2)],
                    leader_commit: Some(lid(1)),
                },
            },
            SessionRpc::AppendReply {
                id: 5,
                reply: AppendReply::Matched(Some(lid(2))),
            },
            SessionRpc::Failed {
                id: 6,
                message: "boom".to_string(),
            },
        ];
        for (index, rpc) in rpcs.iter().enumerate() {
            assert_eq!(rpc.id(), index as u64 + 1);
            let json = serde_json::to_vec(rpc).unwrap();
            let back: SessionRpc = serde_json::from_slice(&json).unwrap();
            assert_eq!(back.id(), rpc.id());
        }
    }

    #[test]
    fn the_outbound_routes_frames_and_waiters() {
        let outbound = SessionOutbound::new();
        assert!(!outbound.has_link("peer"));
        assert!(
            outbound
                .send_frame("peer", &Frame::Ping)
                .unwrap_err()
                .contains("no session link")
        );
        assert!(
            outbound
                .send_message("peer", SessKind::Raft, b"x")
                .unwrap_err()
                .contains("no session link")
        );

        let (tx, rx) = std::sync::mpsc::channel::<Frame>();
        outbound.link_up("peer", tx);
        assert!(outbound.has_link("peer"));
        outbound.send_frame("peer", &Frame::Ping).unwrap();
        let payload = vec![7u8; SESSION_CHUNK_RAW_BYTES + 1];
        outbound
            .send_message("peer", SessKind::Raft, &payload)
            .unwrap();
        assert_eq!(rx.try_recv().unwrap(), Frame::Ping);
        match rx.try_recv().unwrap() {
            Frame::SessMsg {
                kind, index, total, ..
            } => {
                assert_eq!(kind, SessKind::Raft);
                assert_eq!(index, 0);
                assert_eq!(total, 2);
            }
            other => panic!("expected SessMsg, got {other:?}"),
        }
        assert!(matches!(
            rx.try_recv().unwrap(),
            Frame::SessMsg {
                index: 1,
                total: 2,
                ..
            }
        ));
        // A message over the cap is refused before a frame is built.
        assert!(
            outbound
                .send_message(
                    "peer",
                    SessKind::Raft,
                    &vec![0u8; SESSION_MAX_MESSAGE_BYTES + 1]
                )
                .is_err()
        );
        outbound.link_down("peer");
        assert!(!outbound.has_link("peer"));

        // A closed outbox answers a link error.
        let (tx, rx) = std::sync::mpsc::channel::<Frame>();
        outbound.link_up("gone", tx);
        drop(rx);
        assert!(
            outbound
                .send_frame("gone", &Frame::Ping)
                .unwrap_err()
                .contains("closed")
        );

        // The waiter table correlates replies by id.
        let rx = outbound.register(7).expect("the first registration");
        assert!(!outbound.deliver(SessionRpc::Failed {
            id: 99,
            message: "nobody".to_string(),
        }));
        assert!(outbound.deliver(SessionRpc::Failed {
            id: 7,
            message: "x".to_string(),
        }));
        assert_eq!(rx.blocking_recv().unwrap().id(), 7);
        outbound.forget(7);
        outbound.forget(1234);
        let rx = outbound.register(8).unwrap();
        assert!(outbound.register(8).is_none(), "a duplicate id is refused");
        outbound.forget(8);
        assert!(
            rx.blocking_recv().is_err(),
            "a forgotten waiter sees its sender dropped"
        );
        assert_eq!(outbound.next_id(), 0);
        assert_eq!(outbound.next_id(), 1);
    }

    #[test]
    fn the_client_answers_unreachable_timeout_dropped_and_unexpected_replies() {
        let runtime = session_runtime().expect("the session runtime builds");
        runtime.block_on(async {
            // No link: the request never leaves.
            let outbound = Arc::new(SessionOutbound::new());
            let mut client = SessionClient {
                peer: "peer".to_string(),
                outbound: outbound.clone(),
            };
            let error = client
                .vote(
                    vote_request(2, 1),
                    RPCOption::new(Duration::from_millis(100)),
                )
                .await
                .unwrap_err();
            assert!(format!("{error:?}").contains("no session link"));

            // Linked, no answer: the timeout names the peer.
            let (tx, _rx) = std::sync::mpsc::channel::<Frame>();
            outbound.link_up("peer", tx);
            let error = client
                .vote(
                    vote_request(2, 1),
                    RPCOption::new(Duration::from_millis(50)),
                )
                .await
                .unwrap_err();
            assert!(format!("{error:?}").contains("no session reply"));

            // A duplicate correlation id is refused before anything is sent.
            let outbound = Arc::new(SessionOutbound::new());
            let (tx, _rx) = std::sync::mpsc::channel::<Frame>();
            outbound.link_up("peer", tx);
            assert!(outbound.register(0).is_some());
            let mut client = SessionClient {
                peer: "peer".to_string(),
                outbound: outbound.clone(),
            };
            let error = client
                .vote(
                    vote_request(2, 1),
                    RPCOption::new(Duration::from_millis(100)),
                )
                .await
                .unwrap_err();
            assert!(format!("{error:?}").contains("duplicate session rpc id"));

            // A delivered reply wakes the matching waiter.
            let outbound = Arc::new(SessionOutbound::new());
            let (tx, _rx) = std::sync::mpsc::channel::<Frame>();
            outbound.link_up("peer", tx);
            let mut client = SessionClient {
                peer: "peer".to_string(),
                outbound: outbound.clone(),
            };
            let deliver = outbound.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(10)).await;
                deliver.deliver(SessionRpc::VoteReply {
                    id: 0,
                    response: vote_response(2, 1),
                });
            });
            let answer = client
                .vote(vote_request(2, 1), RPCOption::new(Duration::from_secs(2)))
                .await
                .unwrap();
            assert_eq!(answer.vote, vote(2, 1));

            // A `Failed` reply becomes an unreachable error on vote, pre-vote
            // and append.
            for call in 0..3 {
                let outbound = Arc::new(SessionOutbound::new());
                let (tx, _rx) = std::sync::mpsc::channel::<Frame>();
                outbound.link_up("peer", tx);
                let mut client = SessionClient {
                    peer: "peer".to_string(),
                    outbound: outbound.clone(),
                };
                let deliver = outbound.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                    deliver.deliver(SessionRpc::Failed {
                        id: 0,
                        message: "boom".to_string(),
                    });
                });
                let option = RPCOption::new(Duration::from_secs(2));
                let error = match call {
                    0 => client.vote(vote_request(2, 1), option).await.unwrap_err(),
                    1 => client
                        .pre_vote(vote_request(2, 1), option)
                        .await
                        .unwrap_err(),
                    _ => client
                        .append_entries(
                            AppendEntriesRequest {
                                vote: vote(2, 1),
                                prev_log_id: None,
                                entries: Vec::new(),
                                leader_commit: None,
                            },
                            option,
                        )
                        .await
                        .unwrap_err(),
                };
                assert!(format!("{error:?}").contains("boom"));
            }

            // A reply of the wrong shape is an unexpected reply.
            // Pre-vote and append answer Ok on a matching reply.
            let outbound = Arc::new(SessionOutbound::new());
            let (tx, _rx) = std::sync::mpsc::channel::<Frame>();
            outbound.link_up("peer", tx);
            let mut client = SessionClient {
                peer: "peer".to_string(),
                outbound: outbound.clone(),
            };
            let deliver = outbound.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(10)).await;
                deliver.deliver(SessionRpc::VoteReply {
                    id: 0,
                    response: vote_response(3, 1),
                });
            });
            let answer = client
                .pre_vote(vote_request(3, 1), RPCOption::new(Duration::from_secs(2)))
                .await
                .unwrap();
            assert!(answer.vote_granted);

            let deliver = outbound.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(10)).await;
                deliver.deliver(SessionRpc::AppendReply {
                    id: 1,
                    reply: AppendReply::Matched(Some(lid(3))),
                });
            });
            let result = client
                .append_entries(
                    AppendEntriesRequest {
                        vote: vote(3, 1),
                        prev_log_id: None,
                        entries: Vec::new(),
                        leader_commit: None,
                    },
                    RPCOption::new(Duration::from_secs(2)),
                )
                .await
                .unwrap();
            assert_eq!(result, Ok(Some(lid(3))));

            let deliver = outbound.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(10)).await;
                deliver.deliver(SessionRpc::AppendReply {
                    id: 2,
                    reply: AppendReply::Matched(None),
                });
            });
            let error = client
                .vote(vote_request(4, 1), RPCOption::new(Duration::from_secs(2)))
                .await
                .unwrap_err();
            assert!(format!("{error:?}").contains("unexpected session reply"));

            let deliver = outbound.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(10)).await;
                deliver.deliver(SessionRpc::VoteReply {
                    id: 3,
                    response: vote_response(4, 1),
                });
            });
            let error = client
                .append_entries(
                    AppendEntriesRequest {
                        vote: vote(4, 1),
                        prev_log_id: None,
                        entries: Vec::new(),
                        leader_commit: None,
                    },
                    RPCOption::new(Duration::from_secs(2)),
                )
                .await
                .unwrap_err();
            assert!(format!("{error:?}").contains("unexpected session reply"));

            let deliver = outbound.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(10)).await;
                deliver.deliver(SessionRpc::AppendReply {
                    id: 4,
                    reply: AppendReply::Matched(None),
                });
            });

            // A waiter dropped without a reply answers the dropped arm.
            let outbound = Arc::new(SessionOutbound::new());
            let (tx, _rx) = std::sync::mpsc::channel::<Frame>();
            outbound.link_up("peer", tx);
            let mut client = SessionClient {
                peer: "peer".to_string(),
                outbound: outbound.clone(),
            };
            let dropped = outbound.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(10)).await;
                dropped.forget(0);
            });
            let error = client
                .vote(vote_request(2, 1), RPCOption::new(Duration::from_secs(2)))
                .await
                .unwrap_err();
            assert!(format!("{error:?}").contains("dropped"));

            // The snapshots of the session travel as `SessMsg{kind:sync}`
            // (CS-09); openraft's own snapshot stream is refused.
            let outbound = Arc::new(SessionOutbound::new());
            let mut client = SessionClient {
                peer: "peer".to_string(),
                outbound,
            };
            let snapshot = Snapshot {
                meta: SnapshotMeta {
                    last_log_id: None,
                    last_membership: StoredMembership::default(),
                },
                snapshot: Vec::new(),
            };
            let error = client
                .full_snapshot(
                    vote(1, 2),
                    snapshot,
                    std::future::pending::<openraft::error::ReplicationClosed>(),
                    RPCOption::new(Duration::from_secs(1)),
                )
                .await
                .unwrap_err();
            assert!(format!("{error:?}").contains("SessMsg{kind:sync}"));

            // The factory builds one client per peer address.
            let factory = SessionNetworkFactory::new(Arc::new(SessionOutbound::new()));
            let mut factory = factory;
            let _client = factory
                .new_client(
                    9,
                    &BasicNode {
                        addr: "peer".to_string(),
                    },
                )
                .await;
        });
    }
}
