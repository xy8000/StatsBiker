//! The cluster session lane (Cluster-Session plan §4.1/§4.2/§4.3/§4.8; CS-01,
//! CS-04).
//!
//! The lane is the `sb-cluster` side of the session: one [`SessionLane`] per
//! `ClusterService`, its own thread with a private current-thread `tokio`
//! runtime that drives the openraft node of [`raft`]. Nothing async crosses
//! the crate boundary — the ports stay synchronous (ADR-0005 §2), and the lane
//! is reached through [`SessionLaneHandle`], whose every method is a
//! non-blocking send: a `ClusterService` link lane hands incoming `SessHello` /
//! `SessMsg` frames over and drains the peer's outbox, and the ride lane never
//! waits for any of it (PLT-05).
//!
//! Group formation (plan §4.8): a session forms by itself as soon as two
//! paired devices hold an `Accepted` trust channel. Both sides send
//! `SessHello { sess: SESSION_PROTO, session_id }` when the link comes up; the
//! **smaller device id** is the creator — it keeps its own `session_id`,
//! initialises the Raft group with itself and adds every peer that said hello
//! as a learner, then changes the membership to itself plus its peers. The
//! larger device id adopts the creator's `session_id` and waits for the
//! creator's entries. A peer whose `SessHello.sess` is not `SESSION_PROTO` is
//! refused with `Refuse { reason: "protocol version" }` before the lane sees
//! it (see `protocol::check_session_version` and the link lane in `service`).
//!
//! CS-04 fills in the transport and the Raft plumbing: the frames of protocol
//! 4, the openraft node with its in-memory log store and state machine
//! ([`raft`]) and the JSON messages in `SessMsg { kind: "raft" }` chunks. The
//! replicated session document (`session/state.rs`, `kind: "crdt"`) and the
//! other kinds land with CS-09/CS-10; until then an inbound message of another
//! kind is ignored.

pub mod raft;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use openraft::async_runtime::WatchReceiver;
use sb_domain::cluster_session::SESSION_PROTO;
use tokio::sync::mpsc as tokio_mpsc;

use crate::protocol::{Frame, SessKind, SessionAssembly};
use crate::session::raft::{
    AppendReply, SessionLogStore, SessionNetworkFactory, SessionOutbound, SessionRaftNode,
    SessionRequest, SessionResponse, SessionRpc, SessionStateMachine,
};
use crate::trust::{hex_encode, sha256_hex};

/// How often the lane copies openraft's metrics into the published status and
/// looks at its stop flag while no event arrives.
pub const SESSION_LANE_TICK_MS: u64 = 25;

/// The deterministic node id of a device in the session group: the first 64
/// bits of the SHA-256 of its device id (never 0), so every member derives the
/// same id from the same device id and the membership needs no mapping table.
pub fn session_node_id(device_id: &str) -> u64 {
    let digest = sha256_hex(device_id.as_bytes());
    let value = u64::from_str_radix(digest.get(..16).unwrap_or("0"), 16).unwrap_or(1);
    if value == 0 { 1 } else { value }
}

/// The 32-hex session id a member creates when it opens a session.
pub fn fresh_session_id() -> String {
    let mut bytes = [0u8; 16];
    let _ = getrandom::fill(&mut bytes);
    hex_encode(&bytes)
}

/// What the lane publishes for its service: identity, the peers that said
/// hello and what openraft reports (leader, voters). Read by CS-05 for the
/// `ClusterSnapshot.session` block.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionLaneStatus {
    /// This member's device id.
    pub device_id: String,
    /// This member's node id in the session group.
    pub node_id: u64,
    /// The 32-hex session id (the smaller device id's keeps it).
    pub session_id: String,
    /// The peers whose `SessHello` arrived: device id → their `session_id`.
    pub peers: BTreeMap<String, String>,
    /// The leader openraft reports, `None` before the first election.
    pub leader: Option<u64>,
    /// The voters of the committed membership.
    pub members: Vec<u64>,
    /// The last error of the lane (a failed formation, a failed start).
    pub error: Option<String>,
}

/// The outcome of one proposed entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposeOutcome {
    /// The entry committed and was applied.
    Committed(SessionResponse),
    /// The entry did not commit (no leader, no quorum, a fatal error).
    Failed(String),
}

/// One thing that wakes the lane's loop.
enum LaneEvent {
    /// The link to a peer went down: its reassembly buffer goes.
    LinkDown { device_id: String },
    /// A frame arrived from a peer on its trust link.
    Frame { from: String, frame: Frame },
    /// A synchronous caller proposed an entry.
    Propose {
        key: String,
        value: String,
        reply: Sender<ProposeOutcome>,
    },
}

/// The synchronous side of the lane: every method returns at once (a channel
/// send, a mutex read) — the lane's thread, never the caller, does the work.
#[derive(Clone)]
pub struct SessionLaneHandle {
    events: tokio_mpsc::UnboundedSender<LaneEvent>,
    outbound: Arc<SessionOutbound>,
    status: Arc<Mutex<SessionLaneStatus>>,
    state: SessionStateMachine,
    stop: Arc<AtomicBool>,
}

impl SessionLaneHandle {
    /// A link to `device_id` came up: register its outbox and send our
    /// `SessHello` (the first session frame of the channel).
    pub fn link_up(&self, device_id: &str, outbox: std::sync::mpsc::Sender<Frame>) {
        self.outbound.link_up(device_id, outbox);
        let session_id = self
            .status
            .lock()
            .map(|status| status.session_id.clone())
            .unwrap_or_default();
        let hello = Frame::SessHello {
            sess: SESSION_PROTO,
            session_id,
        };
        let _ = self.outbound.send_frame(device_id, &hello);
    }

    /// The link to `device_id` went down.
    pub fn link_down(&self, device_id: &str) {
        self.outbound.link_down(device_id);
        let _ = self.events.send(LaneEvent::LinkDown {
            device_id: device_id.to_string(),
        });
    }

    /// One session frame (`SessHello` or `SessMsg`) arrived from `from` on its
    /// trust link. Synchronous and non-blocking: the frame is queued for the
    /// lane.
    pub fn inbound_frame(&self, from: &str, frame: Frame) {
        let _ = self.events.send(LaneEvent::Frame {
            from: from.to_string(),
            frame,
        });
    }

    /// Propose one key/value entry to the session group. The receiver answers
    /// once the entry committed (or failed); a dropped channel means the lane
    /// is gone.
    pub fn propose(&self, key: &str, value: &str) -> Receiver<ProposeOutcome> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = self.events.send(LaneEvent::Propose {
            key: key.to_string(),
            value: value.to_string(),
            reply: tx,
        });
        rx
    }

    /// What the lane published last: identity, peers, leader, voters.
    pub fn status(&self) -> SessionLaneStatus {
        self.status
            .lock()
            .map(|status| status.clone())
            .unwrap_or_default()
    }

    /// The applied value of one key, `None` while nothing was applied for it.
    pub fn applied_value(&self, key: &str) -> Option<String> {
        self.state.value(key)
    }

    /// The last applied log index (`None` before the first entry).
    pub fn last_applied(&self) -> Option<u64> {
        self.state.last_applied().map(|log_id| log_id.index)
    }

    /// Whether a link to `device_id` is registered.
    pub fn has_link(&self, device_id: &str) -> bool {
        self.outbound.has_link(device_id)
    }

    /// Ask the lane to stop (the [`SessionLane`] drop does this and joins).
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// The session lane of one member: the private current-thread runtime on its
/// own thread, driving the openraft node. Dropping the lane stops the loop and
/// joins the thread.
pub struct SessionLane {
    handle: SessionLaneHandle,
    thread: Option<JoinHandle<()>>,
}

impl SessionLane {
    /// Start the lane of `device_id` with the node id derived from it.
    pub fn start(device_id: &str) -> Self {
        Self::start_with(device_id, session_node_id(device_id))
    }

    /// Start the lane with an explicit node id (tests and the cluster tests
    /// that want readable ids).
    pub fn start_with(device_id: &str, node_id: u64) -> Self {
        let (events_tx, events_rx) = tokio_mpsc::unbounded_channel::<LaneEvent>();
        let outbound = Arc::new(SessionOutbound::new());
        let status = Arc::new(Mutex::new(SessionLaneStatus {
            device_id: device_id.to_string(),
            node_id,
            session_id: fresh_session_id(),
            ..SessionLaneStatus::default()
        }));
        let log_store = SessionLogStore::default();
        let state = SessionStateMachine::default();
        let stop = Arc::new(AtomicBool::new(false));
        let handle = SessionLaneHandle {
            events: events_tx,
            outbound: outbound.clone(),
            status: status.clone(),
            state: state.clone(),
            stop: stop.clone(),
        };
        let own_device = device_id.to_string();
        let thread = std::thread::Builder::new()
            .name(format!("sb-session-{device_id}"))
            .spawn(move || {
                let runtime = match session_runtime() {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        set_error(&status, format!("session runtime: {error}"));
                        return;
                    }
                };
                runtime.block_on(async move {
                    let factory = SessionNetworkFactory::new(outbound.clone());
                    let raft = match SessionRaftNode::new(
                        node_id,
                        Arc::new(raft::session_config()),
                        factory,
                        log_store,
                        state,
                    )
                    .await
                    {
                        Ok(raft) => Arc::new(raft),
                        Err(error) => {
                            set_error(&status, format!("raft node: {error}"));
                            return;
                        }
                    };
                    lane_loop(raft, events_rx, outbound, status, stop, own_device, node_id).await;
                });
            })
            .ok();
        Self { handle, thread }
    }

    /// The synchronous side of this lane.
    pub fn handle(&self) -> SessionLaneHandle {
        self.handle.clone()
    }
}

impl Drop for SessionLane {
    fn drop(&mut self) {
        self.handle.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn set_error(status: &Arc<Mutex<SessionLaneStatus>>, message: String) {
    if let Ok(mut status) = status.lock() {
        status.error = Some(message);
    }
}

/// The lane's own executor (ADR-0005 §2): one private current-thread `tokio`
/// runtime on the lane's thread, driving openraft's timers and tasks. Nothing
/// above the port awaits.
pub fn session_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
}

/// The replicated session document (CLU-08, CLU-09): one `loro` document per
/// session, snapshotted for a late joiner with `ExportMode::Snapshot`. The
/// schema and the merge loop land with CS-09.
pub fn session_document() -> loro::LoroDoc {
    loro::LoroDoc::new()
}

/// The body of the lane thread: receive events, apply them, copy the metrics.
async fn lane_loop(
    raft: Arc<SessionRaftNode>,
    mut events: tokio_mpsc::UnboundedReceiver<LaneEvent>,
    outbound: Arc<SessionOutbound>,
    status: Arc<Mutex<SessionLaneStatus>>,
    stop: Arc<AtomicBool>,
    own_device: String,
    own_node: u64,
) {
    let mut assemblies: BTreeMap<String, SessionAssembly> = BTreeMap::new();
    let joined: Arc<Mutex<BTreeMap<String, u64>>> = Arc::new(Mutex::new(BTreeMap::new()));
    let formation = Arc::new(tokio::sync::Mutex::new(()));
    let mut tick = tokio::time::interval(Duration::from_millis(SESSION_LANE_TICK_MS));
    loop {
        let event = tokio::select! {
            event = events.recv() => match event {
                Some(event) => event,
                // Every sender is gone: the lane is over.
                None => break,
            },
            _ = tick.tick() => {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                publish_metrics(&raft, &status);
                continue;
            }
        };
        match event {
            LaneEvent::LinkDown { device_id } => {
                assemblies.remove(&device_id);
                if let Ok(mut joined) = joined.lock() {
                    joined.remove(&device_id);
                }
            }
            LaneEvent::Propose { key, value, reply } => {
                let raft = raft.clone();
                tokio::spawn(async move {
                    let outcome = match raft.client_write(SessionRequest { key, value }).await {
                        Ok(response) => ProposeOutcome::Committed(response.data),
                        Err(error) => ProposeOutcome::Failed(error.to_string()),
                    };
                    let _ = reply.send(outcome);
                });
            }
            LaneEvent::Frame { from, frame } => match frame {
                Frame::SessHello { session_id, .. } => {
                    on_peer_hello(
                        &raft,
                        &status,
                        &joined,
                        &formation,
                        &own_device,
                        own_node,
                        from,
                        session_id,
                    );
                }
                Frame::SessMsg {
                    kind,
                    index,
                    total,
                    hex,
                } => {
                    let assembly = assemblies.entry(from.clone()).or_default();
                    match assembly.push(kind, index, total, &hex) {
                        Ok(Some(message)) => {
                            dispatch_message(&raft, &outbound, &from, kind, message);
                        }
                        Ok(None) => {}
                        // A malformed or oversized message drops its buffer and
                        // nothing else: the link stays up.
                        Err(_) => assembly.discard(kind),
                    }
                }
                _ => {}
            },
        }
    }
}

/// A peer's `SessHello`: record it, and either form the group (this member has
/// the smaller device id — the creator) or adopt the peer's session id.
#[allow(clippy::too_many_arguments)]
fn on_peer_hello(
    raft: &Arc<SessionRaftNode>,
    status: &Arc<Mutex<SessionLaneStatus>>,
    joined: &Arc<Mutex<BTreeMap<String, u64>>>,
    formation: &Arc<tokio::sync::Mutex<()>>,
    own_device: &str,
    own_node: u64,
    from: String,
    session_id: String,
) {
    let mut creator = true;
    if let Ok(mut status) = status.lock() {
        status.peers.insert(from.clone(), session_id);
        // The creator is the smallest device id of the members this node has
        // accepted (plan §4.8). A peer with a smaller id wins: this member
        // adopts its session id and waits for its entries instead of forming
        // a group of its own. A member that knows a smaller peer never forms.
        if let Some((smallest, smallest_session)) = status.peers.iter().next()
            && smallest.as_str() < own_device
        {
            creator = false;
            status.session_id = smallest_session.clone();
        }
    }
    if !creator {
        return;
    }
    if let Ok(mut joined) = joined.lock() {
        joined.insert(from.clone(), session_node_id(&from));
    }
    let raft = raft.clone();
    let joined = joined.clone();
    let formation = formation.clone();
    let status = status.clone();
    let own_device = own_device.to_string();
    tokio::spawn(async move {
        let _guard = formation.lock().await;
        let peers = joined
            .lock()
            .map(|joined| joined.clone())
            .unwrap_or_default();
        if let Err(message) = form_group(&raft, own_node, &own_device, &peers).await {
            set_error(&status, message);
        }
    });
}

/// Bring the Raft group to this member plus `peers`: initialise it with itself
/// (the creator), add every peer as a learner and change the membership to the
/// voters it should have. Idempotent: a peer that is already a voter or
/// learner is skipped and an unchanged membership writes nothing.
async fn form_group(
    raft: &SessionRaftNode,
    own_node: u64,
    own_device: &str,
    peers: &BTreeMap<String, u64>,
) -> Result<(), String> {
    let initialized = raft
        .is_initialized()
        .await
        .map_err(|error| format!("session group state: {error}"))?;
    let own = openraft::BasicNode {
        addr: own_device.to_string(),
    };
    if !initialized {
        raft.initialize(BTreeMap::from([(own_node, own.clone())]))
            .await
            .map_err(|error| format!("session group initialize: {error}"))?;
    }
    // The creator starts as the single voter of its group and elects itself
    // leader within one election window; a step that arrives before the
    // leadership (or while another member leads for a moment) is retried for
    // a bounded time instead of failing the formation.
    let mut last_error = String::new();
    for attempt in 0..25u32 {
        match reconcile_members(raft, own_node, &own, peers).await {
            Ok(()) => return Ok(()),
            Err(message) => {
                last_error = message;
                if attempt < 24 {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }
    Err(last_error)
}

/// One idempotent membership step of the creator: add every unknown peer as a
/// learner, then change the voters to `own` plus `peers`.
async fn reconcile_members(
    raft: &SessionRaftNode,
    own_node: u64,
    own: &openraft::BasicNode,
    peers: &BTreeMap<String, u64>,
) -> Result<(), String> {
    let metrics = raft.metrics().borrow_watched().clone();
    let voters: BTreeSet<u64> = metrics.membership_config.membership().voter_ids().collect();
    let learners: BTreeSet<u64> = metrics
        .membership_config
        .membership()
        .non_write_voter_ids()
        .collect();
    let mut desired: BTreeMap<u64, openraft::BasicNode> = BTreeMap::new();
    desired.insert(own_node, own.clone());
    for (device, node) in peers {
        desired.insert(
            *node,
            openraft::BasicNode {
                addr: device.clone(),
            },
        );
    }
    for (node, addr) in &desired {
        if voters.contains(node) || learners.contains(node) {
            continue;
        }
        raft.add_learner(*node, addr.clone(), true)
            .await
            .map_err(|error| format!("session group add learner {node}: {error}"))?;
    }
    let wanted: BTreeSet<u64> = desired.keys().copied().collect();
    if wanted != voters {
        raft.change_membership(wanted.clone(), false)
            .await
            .map_err(|error| format!("session group membership: {error}"))?;
    }
    Ok(())
}

/// One complete session message of `kind` from `from`: Raft RPCs are answered
/// (a vote, a pre-vote, an append), replies wake their waiter, and every other
/// kind is ignored until its card lands.
fn dispatch_message(
    raft: &Arc<SessionRaftNode>,
    outbound: &Arc<SessionOutbound>,
    from: &str,
    kind: SessKind,
    message: Vec<u8>,
) {
    if kind != SessKind::Raft {
        return;
    }
    let Ok(rpc) = serde_json::from_slice::<SessionRpc>(&message) else {
        return;
    };
    match rpc {
        SessionRpc::Vote { id, request } => {
            let raft = raft.clone();
            let outbound = outbound.clone();
            let peer = from.to_string();
            tokio::spawn(async move {
                let reply = match raft.vote(request).await {
                    Ok(response) => SessionRpc::VoteReply { id, response },
                    Err(error) => SessionRpc::Failed {
                        id,
                        message: error.to_string(),
                    },
                };
                send_rpc(&outbound, &peer, &reply);
            });
        }
        SessionRpc::PreVote { id, request } => {
            let raft = raft.clone();
            let outbound = outbound.clone();
            let peer = from.to_string();
            tokio::spawn(async move {
                let reply = match raft.pre_vote(request).await {
                    Ok(response) => SessionRpc::VoteReply { id, response },
                    Err(error) => SessionRpc::Failed {
                        id,
                        message: error.to_string(),
                    },
                };
                send_rpc(&outbound, &peer, &reply);
            });
        }
        SessionRpc::Append { id, request } => {
            let raft = raft.clone();
            let outbound = outbound.clone();
            let peer = from.to_string();
            tokio::spawn(async move {
                let reply = match raft.append_entries(request).await {
                    Ok(result) => SessionRpc::AppendReply {
                        id,
                        reply: AppendReply::from_result(result),
                    },
                    Err(error) => SessionRpc::Failed {
                        id,
                        message: error.to_string(),
                    },
                };
                send_rpc(&outbound, &peer, &reply);
            });
        }
        reply @ (SessionRpc::VoteReply { .. }
        | SessionRpc::AppendReply { .. }
        | SessionRpc::Failed { .. }) => {
            outbound.deliver(reply);
        }
    }
}

/// Send one RPC message to `peer` as `SessMsg { kind: "raft" }` chunks.
fn send_rpc(outbound: &SessionOutbound, peer: &str, message: &SessionRpc) {
    if let Ok(payload) = serde_json::to_vec(message) {
        let _ = outbound.send_message(peer, SessKind::Raft, &payload);
    }
}

/// Copy openraft's view (leader, voters) into the published status.
fn publish_metrics(raft: &SessionRaftNode, status: &Arc<Mutex<SessionLaneStatus>>) {
    let metrics = raft.metrics().borrow_watched().clone();
    let Ok(mut status) = status.lock() else {
        return;
    };
    status.leader = metrics.current_leader;
    status.members = metrics
        .membership_config
        .membership()
        .voter_ids()
        .collect::<Vec<_>>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn the_session_skeleton_names_one_openraft_and_one_loro_type() {
        let doc = session_document();
        let snapshot = doc
            .export(loro::ExportMode::Snapshot)
            .expect("a fresh loro document snapshots");
        assert!(!snapshot.is_empty());

        let runtime = session_runtime().expect("the current-thread session runtime builds");
        assert_eq!(runtime.block_on(async { 2 + 2 }), 4);
    }

    #[test]
    fn the_node_id_is_derived_from_the_device_id_and_never_zero() {
        let id = "0123456789abcdef0123456789abcdef";
        assert_eq!(session_node_id(id), session_node_id(id));
        assert_ne!(session_node_id(id), 0);
        assert_ne!(
            session_node_id(id),
            session_node_id("fedcba9876543210fedcba9876543210")
        );
        assert_ne!(session_node_id(""), 0);
        assert_eq!(fresh_session_id().len(), 32);
        assert_ne!(fresh_session_id(), fresh_session_id());
    }

    #[test]
    fn the_session_request_is_the_key_value_entry_of_the_group() {
        let request = SessionRequest {
            key: "plan".to_string(),
            value: "ride".to_string(),
        };
        assert_eq!(request.to_string(), "SessionSet(plan=ride)");
        let response = SessionResponse { applied: true };
        let json = serde_json::to_string(&response).unwrap();
        assert_eq!(json, "{\"applied\":true}");
    }

    #[test]
    fn a_stalled_session_lane_never_stalls_the_caller() {
        // PLT-05: the lane's outbox is never drained here, so nothing the lane
        // sends ever arrives and no entry can commit. The synchronous side must
        // still answer at once — a ride tick on another thread keeps counting.
        let lane = SessionLane::start("dev-stall");
        let handle = lane.handle();
        let (outbox, _undrained) = std::sync::mpsc::channel::<Frame>();
        let ticked = Arc::new(AtomicBool::new(false));
        let tick_flag = ticked.clone();
        let ride = std::thread::spawn(move || {
            let began = Instant::now();
            let mut beats = 0u32;
            while began.elapsed() < Duration::from_millis(200) {
                beats += 1;
                std::thread::sleep(Duration::from_millis(5));
            }
            tick_flag.store(beats > 10, Ordering::SeqCst);
            beats
        });
        let started = Instant::now();
        handle.link_up("dev-peer", outbox);
        for round in 0..20 {
            let _pending = handle.propose("plan", &format!("round-{round}"));
            handle.inbound_frame(
                "dev-peer",
                Frame::SessMsg {
                    kind: SessKind::Raft,
                    index: 0,
                    total: 1,
                    hex: "7b7d".to_string(),
                },
            );
        }
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_millis(200),
            "the synchronous side of the lane blocked for {elapsed:?}"
        );
        assert!(handle.has_link("dev-peer"));
        let beats = ride.join().expect("the ride tick thread ends");
        assert!(beats > 10, "the ride tick kept counting: {beats}");
        assert!(ticked.load(Ordering::SeqCst));
        // The lane thread is alive and publishes its status.
        let status = handle.status();
        assert_eq!(status.device_id, "dev-stall");
        assert_eq!(status.session_id.len(), 32);
        handle.link_down("dev-peer");
        assert!(!handle.has_link("dev-peer"));
    }

    fn wait_for(timeout: Duration, mut check: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if check() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn set_error_records_the_message_and_survives_a_poisoned_status() {
        let status = Arc::new(Mutex::new(SessionLaneStatus::default()));
        set_error(&status, "boom".to_string());
        assert_eq!(status.lock().unwrap().error.as_deref(), Some("boom"));
        let poisoned = Arc::new(Mutex::new(SessionLaneStatus::default()));
        let clone = poisoned.clone();
        let _ = std::thread::spawn(move || {
            let _guard = clone.lock().unwrap();
            panic!("poison the status lock");
        })
        .join();
        set_error(&poisoned, "after poison".to_string());
    }

    #[test]
    fn foreign_partial_and_malformed_frames_leave_the_lane_running() {
        let lane = SessionLane::start_with("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", 7);
        let handle = lane.handle();
        let (outbox, _rx) = std::sync::mpsc::channel::<Frame>();
        handle.link_up("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", outbox);
        // A frame that is not a session frame, a partial chunk of a two-chunk
        // message and a malformed chunk: none ends the lane.
        handle.inbound_frame("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", Frame::Ping);
        handle.inbound_frame(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            Frame::SessMsg {
                kind: SessKind::Crdt,
                index: 0,
                total: 2,
                hex: "7b7d".to_string(),
            },
        );
        handle.inbound_frame(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            Frame::SessMsg {
                kind: SessKind::Crdt,
                index: 2,
                total: 2,
                hex: "7b7d".to_string(),
            },
        );
        handle.inbound_frame(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            Frame::SessMsg {
                kind: SessKind::Raft,
                index: 0,
                total: 1,
                hex: "zz".to_string(),
            },
        );
        // A hello of a smaller peer is adopted: its session id wins.
        let adopted_id = "cafe".repeat(8);
        handle.inbound_frame(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            Frame::SessHello {
                sess: SESSION_PROTO,
                session_id: adopted_id.clone(),
            },
        );
        assert!(
            wait_for(Duration::from_secs(2), || {
                handle
                    .status()
                    .peers
                    .contains_key("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
            }),
            "the lane processed the queued frames"
        );
        let status = handle.status();
        assert_eq!(status.session_id, adopted_id);
        assert_eq!(status.peers.len(), 1);
        // An entry on an uninitialised group fails instead of hanging.
        let outcome = handle
            .propose("plan", "ride")
            .recv_timeout(Duration::from_secs(5))
            .expect("the lane answers the proposal");
        assert!(
            matches!(outcome, ProposeOutcome::Failed(_)),
            "an uninitialised group answers Failed: {outcome:?}"
        );
        handle.link_down("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        assert!(wait_for(Duration::from_secs(2), || !handle
            .has_link("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")));
        assert!(handle.applied_value("plan").is_none());
    }

    #[test]
    fn dispatch_answers_vote_and_pre_vote_messages_and_ignores_other_kinds() {
        let runtime = session_runtime().expect("the session runtime builds");
        runtime.block_on(async {
            let outbound = Arc::new(SessionOutbound::new());
            let (tx, rx) = std::sync::mpsc::channel::<Frame>();
            outbound.link_up("peer", tx);
            let factory = SessionNetworkFactory::new(outbound.clone());
            let raft = Arc::new(
                SessionRaftNode::new(
                    3u64,
                    Arc::new(raft::session_config()),
                    factory,
                    SessionLogStore::default(),
                    SessionStateMachine::default(),
                )
                .await
                .expect("the session raft node starts"),
            );
            // Another kind and a malformed Raft payload are ignored.
            dispatch_message(&raft, &outbound, "peer", SessKind::Crdt, b"{}".to_vec());
            dispatch_message(
                &raft,
                &outbound,
                "peer",
                SessKind::Raft,
                b"not json".to_vec(),
            );
            // A vote and a pre-vote from a peer are answered as `SessMsg`.
            let request = openraft::raft::VoteRequest {
                vote: openraft::Vote::new(2u64, 1u64),
                last_log_id: None,
                leadership_transfer_from: None,
            };
            let vote = SessionRpc::Vote {
                id: 11,
                request: request.clone(),
            };
            dispatch_message(
                &raft,
                &outbound,
                "peer",
                SessKind::Raft,
                serde_json::to_vec(&vote).unwrap(),
            );
            let pre_vote = SessionRpc::PreVote { id: 12, request };
            dispatch_message(
                &raft,
                &outbound,
                "peer",
                SessKind::Raft,
                serde_json::to_vec(&pre_vote).unwrap(),
            );
            tokio::time::sleep(Duration::from_millis(300)).await;
            let mut answered = 0usize;
            while let Ok(frame) = rx.try_recv() {
                if let Frame::SessMsg { kind, hex, .. } = frame {
                    assert_eq!(kind, SessKind::Raft);
                    assert!(!hex.is_empty());
                    answered += 1;
                }
            }
            assert!(answered >= 2, "the vote requests were answered: {answered}");
            drop(raft);
        });
    }
}
