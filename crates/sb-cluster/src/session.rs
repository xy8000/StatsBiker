//! The cluster session lane (Cluster-Session plan §4.1/§4.2/§4.3/§4.8; CS-01,
//! CS-04, CS-05).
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
//! **smaller device id** is the creator — it initialises the Raft group with
//! itself, commits a `Join` row for itself and for every peer that said hello
//! and reconciles the openraft membership against the **voter plan** of
//! [`membership::voter_plan`] (the pair rule: one voter and a learner Mirror
//! at N = 2, every member a voter from N = 3). The larger device id adopts the
//! creator's `session_id` and waits for the creator's entries. A peer whose
//! `SessHello.sess` is not `SESSION_PROTO` is refused with
//! `Refuse { reason: "protocol version" }` before the lane sees it (see
//! `protocol::check_session_version` and the link lane in `service`).
//!
//! CS-05 adds the replicated **membership table** ([`membership`]) and what
//! hangs on it:
//!
//! * the **session fence** — the leader proposes a `Leader` entry whenever it
//!   takes the fence in a new Raft term, and the log index of that committed
//!   entry is the fence every member sees (CLU-06, §8.7.1 rule 7);
//! * the **quorum per N and the pair rule** — the voter plan above, the
//!   `no quorum` state derived on every tick from the heartbeat of §8.7.2 and
//!   the recovery without a click when a quorum is held again;
//! * the **heartbeat** — the Raft append RPCs of the 500 ms beat are the
//!   heartbeat: every frame heard from a peer stamps its presence, and three
//!   missed beats (≈ 1.5 s) make it `lost` (CLU-11, `presence_of`);
//! * the **clean leave** — [`SessionLaneHandle::leave`] proposes the `Leave`
//!   entry, the row (and its peripherals) leave the table and the leader
//!   reconfigures N, so the survivors continue under the next row of the
//!   §8.7.2 table (3 → 2 pair, 2 → 1 single device);
//! * the **owner-loss fallback (Q22 = b)** — when the Main owns nothing and an
//!   owner left, the Main designates the best remaining eligible owner with a
//!   `Leader { basis: owner_loss_fallback }` entry; the voter plan makes that
//!   member the single voter, it takes the fence and is not preempted while it
//!   is healthy;
//! * the **election trigger ladder** (CLU-11) — while there is no leader and a
//!   majority is alive, the preferred eligible candidate calls
//!   `trigger().elect(false)` at once, the next-ranked one beat later, the
//!   third two beats later; openraft's own election timeout stays the backstop.
//!
//! CS-06 adds the **on-demand write permit, the fence and the write
//! authority** on top of the table (CLU-07, §8.7.3):
//!
//! * the permit entries of the log — `PermitRequest` (the owner asks when it
//!   has something to write), `PermitGrant` (the leader grants it at the next
//!   fence: the grant entry's log index, TTL `PERMIT_TTL_MS` = 3 s),
//!   `PermitRenew` (only while values change — the fence stays, the expiry
//!   moves), `PermitRelease` (the owner stops writing) and `PermitExpire`
//!   (the window passed without a renewal); one permit per peripheral, and
//!   the active-permit column of the inventory row is the permit table of the
//!   snapshot;
//! * the **owner's door** ([`SessionLaneHandle::submit_command`]) — a command
//!   is judged by the domain's `write_verdict` over the committed permit row:
//!   only the owner, only at the current fence (a stale fence is refused), only
//!   while the permit is valid and a quorum is held;
//! * the **write gate** ([`PeripheralWriteGate`], one per owned or claimed
//!   peripheral) — derived every tick: a failed renewal, quorum loss, expiry,
//!   release or a lost ownership claim (a competing claim) turns `Allowed` off
//!   and stamps `stopped_at_ms`, so a loser is a reader within 200 ms
//!   (`STOP_WRITES_MS`); without quorum there is no permit and no write —
//!   record only.
//!
//! A member that is not the Raft leader forwards a membership entry to the
//! leader over its trust link as `SessMsg { kind: "raft" }` `Propose` (the
//! leader commits it and answers the outcome). The `reading` / `command` /
//! `ack` kinds land with CS-10/CS-11.
//!
//! CS-09 adds the **replicated session document** ([`state`], one `loro`
//! document per session, carried as `SessMsg { kind: "crdt" }`): the session
//! words the Main writes, the adjusted plan, the last-writer-wins settings,
//! athlete values and plain desired values, the event list (one shape, unique
//! id, `requested at`, applied once by the Main), and the owner-published
//! inventory rows and 1 Hz metric series. The lane gossips the increments to
//! every linked peer, the Main ticks the document at 1 Hz (sequence, tick
//! count, 120 s metric window) and applies the pending events in its order,
//! and the **drop rule** of Q19/Q20 is applied when the published view is
//! built (`reconnecting cluster` while a non-Main receives nothing from the
//! Main; the Main drops a secondary's stale values). A **late joiner** asks
//! the Main for one atomic snapshot over `SessMsg { kind: "sync" }`
//! ([`SyncMessage`]), shows `joining` until it applied, discards a truncated
//! or corrupted snapshot and asks again, and consumes the increments from the
//! snapshot's sequence on.
//!
//! **Actions and the acknowledgement rule (CS-10, CLU-10, PLT-03).** A control
//! pressed on any member is a one-shot action event with a fresh unique id
//! ([`SessionLaneHandle::submit_action`]): nothing is applied locally before
//! the Main applies it — the control is pending until the Main's applied mark
//! reaches this member (`ActionOutcome::Applied`) and after
//! `ACTION_ACK_TIMEOUT_MS` (≈ 5 s) unacknowledged it ends as
//! `ActionOutcome::NotApplied` with one quiet `not_applied` notice and the
//! screen unchanged. Every member keeps a **shadow log** of the replicated
//! ride stream (the applied events and the 1 Hz metric samples it saw, under
//! the session's one ride id, for the whole ride); the Main finalises the
//! ride **once** from its own log and publishes that one finalisation (ride
//! id, log digest, row count) in the shared state, and
//! [`SessionLaneHandle::finalise_ride`] compares a member's shadow log with it
//! once — a member whose complete shadow log disagrees is a conflict for
//! review (one `ride_connection_log` `notice` row
//! `ConnectionLogEntry::shadow_log_conflict`), never a merge.

pub mod membership;
pub mod raft;
pub mod state;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use openraft::async_runtime::WatchReceiver;
use openraft::metrics::RaftMetrics;
use sb_domain::cluster_link::{LinkLevelHysteresis, cluster_link_score};
use sb_domain::cluster_session::{
    AckState, ActionWait, FinalisationOutcome as ShadowOutcome, GrantRefusal, LinkMeter,
    LinkTransport, MemberKind, Presence, REACH_WIRED_MIN_MBPS, Reach, ReachMeter,
    SESSION_HEARTBEAT_MS, SESSION_PROTO, SessionAction, SessionRole, ShadowLog, WindowStats,
    WriteVerdict, action_event_id, may_hold_permit, proxied_reading_stale, record_only,
};
use sb_ports::cluster_session::{
    ClusterSessionKnownDevice, ClusterSessionLease, ClusterSessionMember, ClusterSessionNotice,
    ClusterSessionPermit, ClusterSessionQuorum, ClusterSessionState, KnownDevice, NoticeSeverity,
    PeripheralCapability, PeripheralState, ProxiedReading, PublishedPeripheral, SessionCommand,
    SessionCommandAck, SessionMemberRole, SessionNoticeKind,
};
use sb_ports::{
    ClusterLogKind, ClusterPlatform, ClusterTransportKind, PeerLinkMeasurement, ThisDevice,
};
use tokio::sync::mpsc as tokio_mpsc;

use crate::protocol::{Frame, SessKind, SessionAssembly};
use crate::session::membership::{
    KnownRow, LeaderBasis, MemberRow, MembershipTable, MembershipView, PeripheralRow, PermitRow,
    SessionRequest, VoterPlan, fallback_holder, view, voter_plan,
};
use crate::session::raft::{
    AppendReply, SessionLogStore, SessionNetworkFactory, SessionOutbound, SessionRaftNode,
    SessionResponse, SessionRpc, SessionStateMachine, SessionTypeConfig,
};
use crate::session::state::{
    DropRule, PublishedRow, SessionDocView, SessionDocument, SnapshotApply, apply_snapshot,
};
use crate::trust::{hex_encode, sha256_hex};

/// How often the lane publishes the session state, copies openraft's metrics
/// and looks at its stop flag.
pub const SESSION_LANE_TICK_MS: u64 = 25;
/// How often the lane proposes the entries it queued, reconciles the openraft
/// membership against the voter plan and evaluates the owner-loss fallback.
pub const SESSION_LANE_DRIVE_MS: u64 = 100;
/// How often the lane sends its `Ping` heartbeat to every linked peer: half of
/// `SESSION_HEARTBEAT_MS`, so a live peer stays inside the one-beat `current`
/// window of `presence_from_heartbeat` even with scheduling jitter.
pub const SESSION_LANE_BEAT_MS: u64 = 250;
/// The shortest gap between two election triggers of one member (CLU-11: one
/// dropped packet changes nothing, NFR-53). A rejected pre-vote (the peers
/// still hold the leader lease) bumps no term, so the ladder retries on this
/// cadence until a leader is back.
pub const ELECTION_TRIGGER_AGAIN_MS: i64 = 250;

/// CLU-11: a leader whose heartbeat missed `SESSION_LOST_AFTER_BEATS` beats is
/// lost — the election ladder starts there (§8.7.5: "heartbeat misses reach
/// three at ≈ 1.5 s, the survivors re-elect in ≤ 1 s").
pub const LEADER_LOST_MS: i64 =
    sb_domain::cluster_session::SESSION_LOST_AFTER_BEATS as i64 * SESSION_HEARTBEAT_MS;

/// CLU-09: the joiner asks the Main for the snapshot again at this gap until
/// the snapshot applied (a discarded snapshot is re-requested).
pub const SYNC_REQUEST_AGAIN_MS: i64 = 250;

/// CLU-08: the 1 Hz tick of the replicated session document — the Main
/// advances the sequence and the tick count, stamps its clock and trims the
/// metric series to the last 120 s (`SNAPSHOT_METRICS_MS`).
pub const SESSION_DOC_TICK_MS: u64 = 1_000;

/// Issue 676: the supervisor of the session lane waits this long after the
/// first fault of its lane thread before it starts the lane again; every
/// further fault of the same thread doubles the wait up to
/// [`SESSION_LANE_RESTART_MAX_MS`].
pub const SESSION_LANE_RESTART_MIN_MS: u64 = 500;
/// Issue 676: the longest wait between two restarts of a dead session lane.
pub const SESSION_LANE_RESTART_MAX_MS: u64 = 8_000;

/// One message of the late-join handshake (CLU-09) over
/// `SessMsg { kind: "sync" }`: the joiner's request, the Main's atomic
/// snapshot with the sequence it was taken at.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "sync", rename_all = "snake_case")]
pub enum SyncMessage {
    /// The joiner asks the Main for the session document snapshot.
    Request { state_vector: Vec<u8> },
    /// The Main's snapshot and the session sequence it was taken at: the
    /// joiner consumes the increments from that sequence on.
    Snapshot { seq: u64, snapshot: Vec<u8> },
}

/// CLU-07: how long a permit request, renewal or release waits for its log
/// entry before the lane answers it as failed. A renewal that cannot reach
/// the quorum is a failed renewal: the owner stops writing.
pub const PERMIT_WAIT_MS: i64 = raft::SESSION_RPC_TIMEOUT_MS as i64;

/// CLU-16: how many routed-command acknowledgements a member keeps for its
/// controller to read back through the port (oldest dropped first).
pub const COMMAND_ACK_LIMIT: usize = 64;

/// CLU-16 (issue 734): how long an accepted routed command waits for the
/// owner's trainer write before the acknowledgement reports `WriteFailed`.
pub const COMMAND_WRITE_TIMEOUT_MS: i64 = 2_000;

/// CLU-16: one owner-published reading over `SessMsg { kind: "reading" }`:
/// the metric word, the value, the **owner's receipt timestamp** and the
/// owner device the reading was proxied through.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct ReadingWire {
    peripheral_id: String,
    metric: String,
    value: i64,
    owner_receipt_ms: i64,
    via_device_id: String,
}

impl ReadingWire {
    fn of(reading: &ProxiedReading) -> Self {
        Self {
            peripheral_id: reading.peripheral_id.clone(),
            metric: reading.metric.clone(),
            value: reading.value,
            owner_receipt_ms: reading.owner_receipt_ms,
            via_device_id: reading.via_device_id.clone(),
        }
    }

    fn into_reading(self) -> ProxiedReading {
        ProxiedReading {
            peripheral_id: self.peripheral_id,
            metric: self.metric,
            value: self.value,
            owner_receipt_ms: self.owner_receipt_ms,
            via_device_id: self.via_device_id,
        }
    }
}

/// CLU-16: one routed command over `SessMsg { kind: "command" }` — the
/// controller's command plus the controller's own device id so the owner
/// knows who waits for the acknowledgement.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct CommandWire {
    command_id: String,
    peripheral_id: String,
    action: String,
    value: Option<i64>,
    fence: u64,
    requested_at_ms: i64,
    controller_device_id: String,
}

impl CommandWire {
    fn of(command: &SessionCommand, controller_device_id: &str) -> Self {
        Self {
            command_id: command.command_id.clone(),
            peripheral_id: command.peripheral_id.clone(),
            action: command.action.clone(),
            value: command.value,
            fence: command.fence,
            requested_at_ms: command.requested_at_ms,
            controller_device_id: controller_device_id.to_string(),
        }
    }

    fn command(&self) -> SessionCommand {
        SessionCommand {
            command_id: self.command_id.clone(),
            peripheral_id: self.peripheral_id.clone(),
            action: self.action.clone(),
            value: self.value,
            fence: self.fence,
            requested_at_ms: self.requested_at_ms,
        }
    }
}

/// CLU-16: the owner's acknowledgement of one routed command over
/// `SessMsg { kind: "ack" }`: the command id, the owner's verdict at its
/// door and the owner's acknowledgement instant.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct AckWire {
    command_id: String,
    peripheral_id: String,
    owner_device_id: String,
    fence: u64,
    verdict: String,
    at_ms: i64,
}

/// CLU-16: one proxied reading held on the consumer with the local epoch
/// instant it arrived, so the stream can be marked stale after
/// `PROXY_STALE_MS` (LIVE-06).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ProxiedReadingEntry {
    reading: ProxiedReading,
    received_epoch_ms: i64,
}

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

/// This member's own identity for the membership row (CLU-03) and the join
/// entry the creator commits for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSelf {
    pub device_id: String,
    pub name: String,
    pub platform: ClusterPlatform,
}

impl SessionSelf {
    /// The row of this member at the given join instant.
    pub fn row(&self, at_ms: i64) -> MemberRow {
        MemberRow {
            device_id: self.device_id.clone(),
            name: self.name.clone(),
            // the platform contract word (`laptop` | `phone`)
            platform: self.platform.word().to_string(),
            display_only: false,
            reach_points: sb_domain::cluster_session::Reach::UNMEASURED.points(),
            joined_at_ms: at_ms,
        }
    }
}

/// What the lane publishes for its service: identity, the peers that said
/// hello, what openraft reports (leader, voters, learners) and the derived
/// session state the `ClusterSnapshot.session` block carries (CLU-03).
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// `true` while the openraft membership is a joint configuration (a
    /// membership change is in flight): a joint group elects nobody, so a
    /// change must settle before a Main loss can heal.
    pub joint: bool,
    /// The non-voting learners of the committed membership (the Mirror of the
    /// N = 2 pair rule).
    pub learners: Vec<u64>,
    /// This member's derived role.
    pub role: SessionRole,
    /// The committed session fence (the leader-change log index).
    pub fence: u64,
    /// The committed fence holder, `None` before the first leader change.
    pub main_device_id: Option<String>,
    /// The quorum of N and whether it is held right now.
    pub quorum: Option<ClusterSessionQuorum>,
    /// This member's write gates (CLU-07): one per peripheral it owns or
    /// claims, with the owner verdict, the fence and whether a write may go
    /// out right now.
    pub write_gates: Vec<PeripheralWriteGate>,
    /// This member's measured reach of its own link to the mesh (CS-07,
    /// CLU-04): internal diagnostics — the reach is never part of a DTO, a
    /// screen, a notice or a log line (NFR-55).
    pub reach: Reach,
    /// The measurements behind the reach of the current window (round-trip
    /// p95 and loss share, CS-07): diagnostics only, never shown (NFR-55).
    pub reach_measurements: Option<sb_domain::cluster_session::ReachMeasurements>,
    /// The raw window behind the own reach for the diagnostics export only
    /// (issue 698, NFR-55 exception): counts, RTT p50/p95/max and loss of the
    /// 10 s window.
    pub reach_window: Option<WindowStats>,
    /// CLU-19 amendment (issue 633): the debounced three-bar link level
    /// (1–3) of every linked peer, keyed by device id. Level 0 comes from the
    /// service's lost rule, never from this map.
    pub link_levels: BTreeMap<String, u8>,
    /// The per-peer cluster link measurements for the diagnostics export only
    /// (issue 698, NFR-55 exception), keyed by peer device id: the same 2 s
    /// recompute that fills `link_levels` records each peer's link class,
    /// level and raw window (counts, RTT p50/p95/max, loss, reconnects).
    pub link_measurements: BTreeMap<String, PeerLinkMeasurement>,
    /// The last error of the lane (a failed formation, a failed start).
    pub error: Option<String>,
    /// CLU-16: the fresh readings proxied from other members' peripherals —
    /// a stream whose last reading is stale (`PROXY_STALE_MS`, LIVE-06) is
    /// left out.
    pub proxied_readings: Vec<ProxiedReading>,
    /// CLU-16: the recent acknowledgements of routed commands, oldest first.
    pub command_acks: Vec<SessionCommandAck>,
    /// The session block for `ClusterSnapshot.session`: `None` while no
    /// session exists (nothing joined yet).
    pub state: Option<ClusterSessionState>,
}

impl Default for SessionLaneStatus {
    fn default() -> Self {
        Self {
            device_id: String::new(),
            node_id: 0,
            session_id: String::new(),
            peers: BTreeMap::new(),
            leader: None,
            members: Vec::new(),
            joint: false,
            learners: Vec::new(),
            role: SessionRole::Joining,
            fence: 0,
            main_device_id: None,
            quorum: None,
            write_gates: Vec::new(),
            reach: Reach::UNMEASURED,
            reach_measurements: None,
            reach_window: None,
            link_levels: BTreeMap::new(),
            link_measurements: BTreeMap::new(),
            error: None,
            proxied_readings: Vec::new(),
            command_acks: Vec::new(),
            state: None,
        }
    }
}

/// The outcome of one proposed entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposeOutcome {
    /// The entry committed and was applied.
    Committed(SessionResponse),
    /// The entry did not commit (no leader, no quorum, a fatal error).
    Failed(String),
}

/// The answer to one control press (CLU-10, PLT-03): the Main's
/// acknowledgement of the event it submitted, or the ≈ 5 s fallback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionOutcome {
    /// The Main ordered and applied the event — its applied mark reached this
    /// member, so the action is in the shared state.
    Applied { id: String },
    /// ≈ 5 s passed without the Main's applied mark: the spinner stops, one
    /// quiet `not applied` notice is raised and the screen stays as it was.
    NotApplied { id: String },
}

/// The answer to finalising the session's ride once from the Main's log
/// (CLU-10, DATA-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinaliseOutcome {
    /// Finalised once from the Main's log; the local shadow log agreed with
    /// it (or was a partial shadow: the member joined the ride mid-way).
    Agreed {
        ride_id: String,
        digest: String,
        rows: usize,
    },
    /// Finalised once from the Main's log; the local shadow log disagrees —
    /// the conflict record for the ride's connection log
    /// (`ConnectionLogEntry::shadow_log_conflict`), never merged.
    Conflict {
        ride_id: String,
        digest: String,
        rows: usize,
        local_digest: String,
        local_rows: usize,
    },
    /// Already finalised on this member: nothing is written, compared or
    /// merged again.
    AlreadyFinalised {
        ride_id: String,
        digest: String,
        rows: usize,
    },
    /// No finalisation yet: the ride has not finished or this member holds no
    /// shadow log for it.
    Pending,
}

/// The answer to one permit operation (CLU-07, §8.7.3 permit table). Every
/// answer except `Granted`/`Renewed` means the owner has no write authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermitOutcome {
    /// The quorum granted the permit: its fence is the grant entry's log index.
    Granted(PermitRow),
    /// The renewal reached the quorum: the fence stayed, the expiry moved.
    Renewed(PermitRow),
    /// Nothing changed — a renewal was not requested (values stood still).
    Unchanged,
    /// The renewal could not reach the quorum: a failed renewal; the owner
    /// stops writing within `STOP_WRITES_MS`.
    FailedRenewal(String),
    /// Refused before any entry: no quorum (record only) or a member that may
    /// not hold a permit (a Mirror at N = 2, a display-only member, a
    /// non-owner).
    Refused(GrantRefusal),
    /// No valid permit for this owner and peripheral.
    NoPermit,
    /// The owner released its permit; there is no standing permit afterwards.
    Released,
    /// The entry did not commit.
    Failed(String),
}

/// One peripheral's write gate on this member, derived on every tick from the
/// replicated table and the quorum census (CLU-07: "the owner is the only
/// writer; the owner refuses any write that does not carry the current
/// fence"). `Allowed` is the only verdict under which a write may go out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeripheralWriteGate {
    pub peripheral_id: String,
    /// The domain verdict at the owner's door (`WriteVerdict::Allowed` while a
    /// write may go out; `NotOwner` for the loser of a competing claim).
    pub verdict: WriteVerdict,
    /// The committed permit fence while one is held.
    pub fence: Option<u64>,
    /// The permit expiry (epoch ms) while one is held.
    pub expires_at_ms: Option<i64>,
    /// Whether a quorum is held right now: without quorum every permit lapses
    /// and nothing is written (record only).
    pub quorum_held: bool,
    /// Epoch ms when this gate last fell from allowed to not allowed (a
    /// failed renewal, quorum loss, expiry, release or lost ownership).
    pub stopped_at_ms: Option<i64>,
}

impl PeripheralWriteGate {
    /// Whether a write may go out right now.
    pub fn allowed(&self) -> bool {
        self.verdict == WriteVerdict::Allowed
    }
}

/// Which permit operation a lane event waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PermitOp {
    Request,
    Renew,
    Release,
}

/// One permit operation waiting for its log entry to commit (CLU-07): the
/// reply channel and the facts that tell its completion in the table.
struct PermitWaiter {
    op: PermitOp,
    /// Lane-relative ms the operation was queued.
    queued_at_ms: i64,
    /// For a renewal: the fence and the expiry before the entry.
    fence: u64,
    expires_at_ms: i64,
    reply: Sender<PermitOutcome>,
}

/// One thing that wakes the lane's loop.
enum LaneEvent {
    /// A link to a peer came up: its identity for the membership row and the
    /// peer's own link class for the cluster link level (CLU-19 amendment).
    LinkUp {
        device_id: String,
        name: String,
        platform: ClusterPlatform,
        transport: ClusterTransportKind,
    },
    /// The link to a peer went down.
    LinkDown { device_id: String },
    /// A fault raised on purpose inside the lane thread (issue 676): the seam
    /// of the lane supervision ([`SessionLaneHandle::inject_lane_fault`])
    /// panics the lane thread so a test can prove that a dead lane surfaces,
    /// reads unavailable and comes back. Nothing in the app sends it.
    Fault { message: String },
    /// A frame arrived from a peer on its trust link.
    Frame { from: String, frame: Frame },
    /// A synchronous caller proposed an entry.
    Propose {
        key: String,
        value: String,
        reply: Sender<ProposeOutcome>,
    },
    /// The device registry's peripherals of this member (CLU-15).
    Peripherals {
        peripherals: Vec<PublishedPeripheral>,
    },
    /// This member's remembered device list for the read-only `KNOWN`
    /// section (Q66 = b, CLU-15).
    Known { devices: Vec<KnownDevice> },
    /// This member's own reach points (CLU-04).
    Reach { points: u8 },
    /// One link-level probe sample of this member's own link (CS-07, CLU-04,
    /// issue 698): the echo round trip the link loop measured when the peer
    /// answered, `None` for a probe without a reply inside its TTL (one lost
    /// message). The link loop posts it; a test scripts a delay/loss profile
    /// through [`SessionLaneHandle::note_probe`].
    Probe { rtt_ms: Option<u32> },
    /// One link-level echo probe of `peer` settled on the link loop (answered
    /// or timed out): the sample feeds this member's reach window and the
    /// peer's own cluster link meter (CLU-19: one measurement, no second
    /// probe path).
    LinkProbe { peer: String, rtt_ms: Option<u32> },
    /// This member's own link class (`wired` on Ethernet, else the radio).
    Transport { kind: ClusterTransportKind },
    /// The one ride id of the session (CLU-08).
    Ride { ride_id: String },
    /// One plain desired value of the replicated document (CLU-08): watts,
    /// mode, scale, gear — no proposal path, the owner writes it.
    Desired {
        key: String,
        value: String,
        at_ms: i64,
        /// `None` resolves to the document's current ride id.
        ride_id: Option<String>,
    },
    /// One one-shot action submitted as an event (CLU-08, CLU-10).
    Event {
        id: String,
        action: SessionAction,
        requested_at_ms: i64,
        /// `None` resolves to the document's current ride id.
        ride_id: Option<String>,
    },
    /// The adjusted plan object being executed (CLU-09).
    Plan {
        plan_id: String,
        plan: String,
        at_ms: i64,
    },
    /// One last-writer-wins setting or athlete value (PLT-17).
    Setting {
        section: String,
        key: String,
        value: String,
        at_ms: i64,
    },
    /// One 1 Hz sample of an owner-published metric series (CLU-08).
    Metric {
        peripheral_id: String,
        metric: String,
        value: i64,
        at_ms: i64,
        /// `None` resolves to the document's current ride id.
        ride_id: Option<String>,
    },
    /// The host's ride position words of one tick (issue 695): every joined
    /// member may write them (no Main gate).
    Position(sb_ports::ClusterRidePosition),
    /// CLU-10: one control pressed on this member — a one-shot action
    /// submitted as an event with a fresh unique id; the answer is the Main's
    /// acknowledgement or the ≈ 5 s `not applied` fallback.
    Action {
        action: SessionAction,
        reply: Sender<ActionOutcome>,
    },
    /// CLU-10: finalise the session's ride once from the Main's log.
    FinaliseRide { reply: Sender<FinaliseOutcome> },
    /// This member leaves the session cleanly (§8.7.2 rule 4).
    Leave,
    /// CLU-07: the owner asks the quorum for a write permit.
    PermitRequest {
        peripheral_id: String,
        reply: Sender<PermitOutcome>,
    },
    /// CLU-07: the owner renews its permit, only while values change.
    PermitRenew {
        peripheral_id: String,
        values_changed: bool,
        reply: Sender<PermitOutcome>,
    },
    /// CLU-07: the owner releases its permit when writing stops.
    PermitRelease {
        peripheral_id: String,
        reply: Sender<PermitOutcome>,
    },
    /// CLU-07: one command at the owner's door.
    Command {
        command: SessionCommand,
        reply: Sender<WriteVerdict>,
    },
    /// CLU-16: one live reading of a peripheral this member owns, streamed
    /// to every consumer with the owner's receipt timestamp.
    Reading { reading: ProxiedReading },
    /// CLU-16: one command this member's controller sends for a peripheral —
    /// routed to the owner and acknowledged back.
    SendCommand { command: SessionCommand },
    /// CLU-16 (issue 734): the owner's shell reports whether the trainer write
    /// of one accepted routed command completed; the lane sends the ack.
    CommandCompleted { command_id: String, wrote: bool },
    /// A queued proposal committed: its queue entry can go.
    Committed { key: String },
    /// A queued proposal did not commit (retried on the next drive tick).
    Failed { key: String, error: String },
    /// A membership reconciliation finished.
    Reconciled { result: Result<(), String> },
}

/// One session lifecycle event the lane reports to the cluster service for the
/// Diagnostics cluster log (issue 670): what happened, the display name of the
/// device it is about, the state word (issue 738: the quorum, membership or
/// permit word) and the reason word where one applies (the leader-change
/// basis, the quorum census, the member role, the permit detail).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionLogEvent {
    /// The contract kind word of the entry.
    pub kind: ClusterLogKind,
    /// The display name of the device the event is about.
    pub device_name: String,
    /// The state word of a `sessionQuorum`, `sessionMember` or
    /// `sessionPermit` event (issue 738) or the desired key / `set_target` of
    /// the command and desired-value kinds (issue 734); `None` otherwise.
    pub state: Option<String>,
    /// The basis word of a `leaderChanged` event, the detail of the quorum,
    /// membership and permit events, or the reason of a command /
    /// desired-value event (issue 734); `None` otherwise.
    pub reason: Option<String>,
}

/// Issue 738 + 801: the `sessionMember` events of one publish — one event per
/// change of the live membership set (the first observation logs each alive
/// row as `joined` with its role) and one `joined role main` event when the
/// Main changed without a liveness flip, so a forming peer's log names the
/// Main instead of reading only "both mirrored". A first observation that
/// already logged the Main as `joined role main` is not repeated.
fn member_events(
    derived: &MembershipView,
    live_members: &BTreeMap<String, bool>,
    last_members: &BTreeMap<String, bool>,
    changed_main: Option<&str>,
    display: impl Fn(&str) -> String,
) -> Vec<(String, &'static str, String)> {
    let mut events: Vec<(String, &'static str, String)> = Vec::new();
    for (member_id, alive) in live_members {
        let previous = last_members.get(member_id).copied().unwrap_or(false);
        if previous == *alive {
            continue;
        }
        let state = if *alive { "joined" } else { "left" };
        let role = derived
            .members
            .iter()
            .find(|member| &member.device_id == member_id)
            .map(|member| {
                let kind = if member.display_only {
                    MemberKind::DisplayOnly
                } else {
                    MemberKind::Standard
                };
                SessionMemberRole::from_parts(member.role, kind).word()
            })
            .unwrap_or("lost");
        events.push((display(member_id), state, format!("role {role}")));
    }
    if let Some(new_main) = changed_main {
        let name = display(new_main);
        let already = events
            .iter()
            .any(|(n, state, reason)| n == &name && *state == "joined" && reason == "role main");
        if !already {
            events.push((name, "joined", "role main".to_string()));
        }
    }
    events
}

/// The state word and reason a permit answer records in the cluster log
/// (issue 738): `None` for `Unchanged` (no event), else the permit word and
/// `<peripheral>, <detail>`.
fn permit_log_event(peripheral: &str, outcome: &PermitOutcome) -> Option<(&'static str, String)> {
    match outcome {
        PermitOutcome::Unchanged => None,
        PermitOutcome::Granted(permit) => {
            Some(("granted", format!("{peripheral}, fence {}", permit.fence)))
        }
        PermitOutcome::Renewed(permit) => {
            Some(("renewed", format!("{peripheral}, fence {}", permit.fence)))
        }
        PermitOutcome::Refused(GrantRefusal::NoQuorum) => {
            Some(("refused", format!("{peripheral}, no quorum")))
        }
        PermitOutcome::Refused(GrantRefusal::NotPermitted) => {
            Some(("refused", format!("{peripheral}, not permitted")))
        }
        PermitOutcome::NoPermit => Some(("refused", format!("{peripheral}, no permit"))),
        PermitOutcome::FailedRenewal(_) => Some(("failed", format!("{peripheral}, no quorum"))),
        PermitOutcome::Failed(_) => Some(("failed", format!("{peripheral}, not committed"))),
        PermitOutcome::Released => Some(("released", peripheral.to_string())),
    }
}

/// The synchronous side of the lane: every method returns at once (a channel
/// send, a mutex read) — the lane's thread, never the caller, does the work.
#[derive(Clone)]
pub struct SessionLaneHandle {
    events: tokio_mpsc::UnboundedSender<LaneEvent>,
    outbound: Arc<SessionOutbound>,
    status: Arc<Mutex<SessionLaneStatus>>,
    state: SessionStateMachine,
    view: Arc<Mutex<SessionDocView>>,
    /// This member's shadow log of the replicated ride stream (CLU-10).
    shadow: Arc<Mutex<Option<ShadowLog>>>,
    /// The lifecycle events not yet taken by the cluster service (issue 670).
    log: Arc<Mutex<VecDeque<SessionLogEvent>>>,
    /// CLU-16 (issue 734): the shell sink that performs an accepted routed
    /// command on this member's own trainer; survives a lane restart.
    command_sink: Arc<Mutex<Option<Arc<dyn sb_ports::ClusterCommandSink>>>>,
    stop: Arc<AtomicBool>,
}

impl SessionLaneHandle {
    /// A link to `device_id` came up: register its outbox, remember its
    /// identity for the membership row and send our `SessHello` (the first
    /// session frame of the channel).
    pub fn link_up(
        &self,
        device_id: &str,
        name: &str,
        platform: ClusterPlatform,
        transport: ClusterTransportKind,
        outbox: Sender<Frame>,
    ) {
        // Issue 730: the `SessHello` is the first session frame of a channel
        // (plan §4.2). Queue it into the fresh outbox before the outbox
        // becomes reachable and before the lane hears `LinkUp`, so a `SessMsg`
        // the lane sends right away can never overtake it (the peer would end
        // the link with `frame error`).
        let session_id = self
            .status
            .lock()
            .map(|status| status.session_id.clone())
            .unwrap_or_default();
        let hello = Frame::SessHello {
            sess: SESSION_PROTO,
            session_id,
        };
        let _ = outbox.send(hello);
        self.outbound.link_up(device_id, outbox);
        let _ = self.events.send(LaneEvent::LinkUp {
            device_id: device_id.to_string(),
            name: name.to_string(),
            platform,
            transport,
        });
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

    /// Publish this member's live peripherals into the inventory (CLU-15):
    /// every peripheral of the list is owned by this member. A peripheral that
    /// is no longer in the list leaves the inventory (CLU-18).
    pub fn publish_peripherals(&self, peripherals: &[PublishedPeripheral]) {
        let _ = self.events.send(LaneEvent::Peripherals {
            peripherals: peripherals.to_vec(),
        });
    }

    /// Publish this member's remembered device list into the read-only `KNOWN`
    /// section of the session state (Q66 = b, CLU-15): names, roles and
    /// priority only. `remembered_devices` itself stays device-local in the
    /// store; the list is replaced as a whole and an empty list removes it.
    pub fn publish_known_devices(&self, devices: &[KnownDevice]) {
        let _ = self.events.send(LaneEvent::Known {
            devices: devices.to_vec(),
        });
    }

    /// CLU-16: publish one live reading of a peripheral this device owns —
    /// the owner's receipt timestamp travels with the sample and every other
    /// member receives it with the `via <device>` label. A reading for a
    /// peripheral this member does not own is dropped (one radio writer per
    /// peripheral).
    pub fn publish_reading(&self, reading: &ProxiedReading) {
        let _ = self.events.send(LaneEvent::Reading {
            reading: reading.clone(),
        });
    }

    /// CLU-16: send one command for a peripheral — routed to the owner,
    /// written by the owner under its on-demand permit and acknowledged back
    /// to this controller.
    pub fn send_command(&self, command: &SessionCommand) {
        let _ = self.events.send(LaneEvent::SendCommand {
            command: command.clone(),
        });
    }

    /// CLU-16 (issue 734): install the shell sink that performs a routed
    /// command accepted at this member's owner door.
    pub fn set_command_sink(&self, sink: Arc<dyn sb_ports::ClusterCommandSink>) {
        if let Ok(mut guard) = self.command_sink.lock() {
            *guard = Some(sink);
        }
    }

    /// CLU-16 (issue 734): the owner's shell reports whether the trainer write
    /// of one accepted routed command completed; the lane sends the ack.
    pub fn complete_command(&self, command_id: &str, wrote: bool) {
        let _ = self.events.send(LaneEvent::CommandCompleted {
            command_id: command_id.to_string(),
            wrote,
        });
    }

    /// CLU-16 / LIVE-06: the fresh readings proxied from other members'
    /// peripherals — a stream whose last reading is stale is left out.
    pub fn proxied_readings(&self) -> Vec<ProxiedReading> {
        self.status
            .lock()
            .map(|status| status.proxied_readings.clone())
            .unwrap_or_default()
    }

    /// CLU-16: the recent acknowledgements of routed commands this member
    /// received, oldest first.
    pub fn command_acks(&self) -> Vec<SessionCommandAck> {
        self.status
            .lock()
            .map(|status| status.command_acks.clone())
            .unwrap_or_default()
    }

    /// Publish this member's own reach points (CLU-04): `0` not yet measured,
    /// `1` marginal, `2` usable, `4` good, `6` wired.
    pub fn publish_reach(&self, points: u8) {
        let _ = self.events.send(LaneEvent::Reach { points });
    }

    /// Record one measured link-level echo round trip of this member's own
    /// link (CS-07, CLU-04, issue 698): the round trip in milliseconds when
    /// a peer answered, `None` for a probe that got no reply (one lost
    /// message). The link loop records every probe here; a test scripts a
    /// delay/loss profile on the same seam.
    pub fn note_probe(&self, rtt_ms: Option<u32>) {
        let _ = self.events.send(LaneEvent::Probe { rtt_ms });
    }

    /// Record one settled link-level probe of the link to `peer` (issue 698):
    /// the link loop posts the echo round trip (or the loss) here; the lane
    /// feeds this member's reach window and the peer's cluster link meter
    /// without answering anything itself.
    pub fn note_link_probe(&self, peer: &str, rtt_ms: Option<u32>) {
        let _ = self.events.send(LaneEvent::LinkProbe {
            peer: peer.to_string(),
            rtt_ms,
        });
    }

    /// This member's own link class for the reach table (`wired` is the
    /// Ethernet class of §8.7.1; `unknown` and `wifi` take the radio rows).
    pub fn set_transport(&self, kind: ClusterTransportKind) {
        let _ = self.events.send(LaneEvent::Transport { kind });
    }

    /// The one ride id of the session, created at Start (CLU-08).
    pub fn set_ride(&self, ride_id: &str) {
        let _ = self.events.send(LaneEvent::Ride {
            ride_id: ride_id.to_string(),
        });
    }

    /// Write one plain desired value into the replicated session document
    /// (CLU-08): watts, mode, scale and gear are plain values applied by the
    /// device that owns the peripheral — no proposal path, no Main as post
    /// office. `at_ms` is the write's `updated_at` on the caller's clock.
    pub fn desired(&self, key: &str, value: &str, at_ms: i64) {
        let _ = self.events.send(LaneEvent::Desired {
            key: key.to_string(),
            value: value.to_string(),
            at_ms,
            ride_id: None,
        });
    }

    /// Write one plain desired value for ride `ride_id` (issue 735).
    pub fn desired_for(&self, key: &str, value: &str, at_ms: i64, ride_id: &str) {
        let _ = self.events.send(LaneEvent::Desired {
            key: key.to_string(),
            value: value.to_string(),
            at_ms,
            ride_id: Some(ride_id.to_string()),
        });
    }

    /// Submit one one-shot action as an event of the shared state (CLU-08,
    /// CLU-10): one unique id per request — two devices requesting the same
    /// action are two requests.
    pub fn submit_event(&self, id: &str, action: SessionAction, requested_at_ms: i64) {
        let _ = self.events.send(LaneEvent::Event {
            id: id.to_string(),
            action,
            requested_at_ms,
            ride_id: None,
        });
    }

    /// Submit one one-shot action as an event of ride `ride_id` (issue 735).
    pub fn submit_event_for(
        &self,
        id: &str,
        action: SessionAction,
        requested_at_ms: i64,
        ride_id: &str,
    ) {
        let _ = self.events.send(LaneEvent::Event {
            id: id.to_string(),
            action,
            requested_at_ms,
            ride_id: Some(ride_id.to_string()),
        });
    }

    /// Write the adjusted plan object being executed into the document
    /// (CLU-09): the plan object, not the template file.
    pub fn write_plan(&self, plan_id: &str, plan: &str, at_ms: i64) {
        let _ = self.events.send(LaneEvent::Plan {
            plan_id: plan_id.to_string(),
            plan: plan.to_string(),
            at_ms,
        });
    }

    /// Write one last-writer-wins setting (`settings`) or athlete value
    /// (`athlete`) — PLT-17: last writer wins per key on `updated_at`, the
    /// Main's sequence ordering an exact tie.
    pub fn write_setting(&self, section: &str, key: &str, value: &str, at_ms: i64) {
        let _ = self.events.send(LaneEvent::Setting {
            section: section.to_string(),
            key: key.to_string(),
            value: value.to_string(),
            at_ms,
        });
    }

    /// Publish one 1 Hz sample of an owner-published metric series (CLU-08):
    /// the owner is the only writer of its own series; the series keeps the
    /// last 120 s.
    pub fn publish_metric(&self, peripheral_id: &str, metric: &str, value: i64, at_ms: i64) {
        let _ = self.events.send(LaneEvent::Metric {
            peripheral_id: peripheral_id.to_string(),
            metric: metric.to_string(),
            value,
            at_ms,
            ride_id: None,
        });
    }

    /// Publish one 1 Hz sample of ride `ride_id`'s series (issue 735).
    pub fn publish_metric_for(
        &self,
        peripheral_id: &str,
        metric: &str,
        value: i64,
        at_ms: i64,
        ride_id: &str,
    ) {
        let _ = self.events.send(LaneEvent::Metric {
            peripheral_id: peripheral_id.to_string(),
            metric: metric.to_string(),
            value,
            at_ms,
            ride_id: Some(ride_id.to_string()),
        });
    }

    /// Publish the host's ride position words into the replicated document
    /// (CLU-08, CLU-09, issue 695): any joined member may write them; the
    /// lane drops the event while the document is not live.
    pub fn position(&self, position: &sb_ports::ClusterRidePosition) {
        let _ = self.events.send(LaneEvent::Position(position.clone()));
    }

    /// The read view of the replicated session document after the drop rule
    /// (CLU-08, CLU-09): `joined` once the snapshot applied (or this member is
    /// the Main), the session words, the plan, the desired values, the event
    /// list, the kept inventory rows and metric series.
    pub fn document_view(&self) -> SessionDocView {
        self.view
            .lock()
            .map(|view| view.clone())
            .unwrap_or_default()
    }

    /// CLU-10: press one control. The action becomes an event of the shared
    /// state with a fresh unique id and this member's clock as its
    /// `requested at`; the answer is the Main's acknowledgement
    /// (`ActionOutcome::Applied`) or the ≈ 5 s `NotApplied` fallback. Nothing
    /// is applied locally before the acknowledgement.
    pub fn submit_action(&self, action: SessionAction) -> Receiver<ActionOutcome> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = self.events.send(LaneEvent::Action { action, reply: tx });
        rx
    }

    /// CLU-10: finalise the session's ride once from the Main's log — the
    /// Main's one finalisation record (its ride id, the digest of its shadow
    /// log and the log's row count) against this member's shadow log. A second
    /// call answers `AlreadyFinalised`; a disagreement answers `Conflict` with
    /// the record for the ride's connection log and is never merged.
    pub fn finalise_ride(&self) -> Receiver<FinaliseOutcome> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = self.events.send(LaneEvent::FinaliseRide { reply: tx });
        rx
    }

    /// This member's shadow log of the replicated ride stream (CLU-10): every
    /// applied event and every 1 Hz metric sample it saw, under the session's
    /// one ride id and for the whole ride. `None` before the ride id reached
    /// the shared document.
    pub fn shadow_log(&self) -> Option<ShadowLog> {
        self.shadow.lock().ok().and_then(|log| log.clone())
    }

    /// Leave the session cleanly (§8.7.2 rule 4, CLU-06): the `Leave` entry
    /// goes to the leader, the row leaves the table and N shrinks by one.
    pub fn leave(&self) {
        let _ = self.events.send(LaneEvent::Leave);
    }

    /// CLU-07: the owner asks the quorum for a write permit on a peripheral it
    /// owns, when it has something to write. The answer is the grant (its
    /// fence is the grant entry's log index), a refusal (`NoQuorum`: record
    /// only; `NotPermitted`: not the owner, a Mirror at N = 2, display only)
    /// or a failure of the entry.
    pub fn request_permit(&self, peripheral_id: &str) -> Receiver<PermitOutcome> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = self.events.send(LaneEvent::PermitRequest {
            peripheral_id: peripheral_id.to_string(),
            reply: tx,
        });
        rx
    }

    /// CLU-07: renew the permit — only while values change. A renewal that
    /// cannot reach the quorum answers `FailedRenewal` and the owner stops
    /// writing within `STOP_WRITES_MS`.
    pub fn renew_permit(
        &self,
        peripheral_id: &str,
        values_changed: bool,
    ) -> Receiver<PermitOutcome> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = self.events.send(LaneEvent::PermitRenew {
            peripheral_id: peripheral_id.to_string(),
            values_changed,
            reply: tx,
        });
        rx
    }

    /// CLU-07: the owner releases its permit when it stops writing — nobody
    /// holds write authority while nothing is written.
    pub fn release_permit(&self, peripheral_id: &str) -> Receiver<PermitOutcome> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = self.events.send(LaneEvent::PermitRelease {
            peripheral_id: peripheral_id.to_string(),
            reply: tx,
        });
        rx
    }

    /// CLU-07, §8.7.3 invariant 2: one command at this member's owner door.
    /// The answer is the domain verdict at the lane's clock: only the owner,
    /// only under a valid permit at the current fence (`FenceMismatch` for a
    /// stale one) and only with a quorum held.
    pub fn submit_command(&self, command: &SessionCommand) -> Receiver<WriteVerdict> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = self.events.send(LaneEvent::Command {
            command: command.clone(),
            reply: tx,
        });
        rx
    }

    /// The committed active permit of one peripheral (the replicated row):
    /// `None` while nothing is written or the permit expired.
    pub fn permit(&self, peripheral_id: &str) -> Option<PermitRow> {
        self.state
            .membership()
            .active_permit(peripheral_id)
            .cloned()
    }

    /// This member's write gates (CLU-07): one per peripheral it owns or
    /// claims, with the verdict, the fence and when a gate last stopped.
    pub fn write_gates(&self) -> Vec<PeripheralWriteGate> {
        self.status
            .lock()
            .map(|status| status.write_gates.clone())
            .unwrap_or_default()
    }

    /// The write gate of one peripheral of this member, `None` when the
    /// peripheral is neither owned nor claimed here.
    pub fn write_gate(&self, peripheral_id: &str) -> Option<PeripheralWriteGate> {
        self.write_gates()
            .into_iter()
            .find(|gate| gate.peripheral_id == peripheral_id)
    }

    /// What the lane published last: identity, peers, leader, voters and the
    /// derived session state.
    pub fn status(&self) -> SessionLaneStatus {
        self.status
            .lock()
            .map(|status| status.clone())
            .unwrap_or_default()
    }

    /// The session block of `ClusterSnapshot.session` (CLU-03): `None` while no
    /// session exists.
    pub fn session_state(&self) -> Option<ClusterSessionState> {
        self.status
            .lock()
            .ok()
            .and_then(|status| status.state.clone())
    }

    /// The debounced three-bar link level of one linked peer (CLU-19
    /// amendment, issue 633): `None` while no link quality is held for it.
    pub fn link_level(&self, device_id: &str) -> Option<u8> {
        self.status
            .lock()
            .ok()
            .and_then(|status| status.link_levels.get(device_id).copied())
    }

    /// The applied value of one key, `None` while nothing was applied for it.
    pub fn applied_value(&self, key: &str) -> Option<String> {
        self.state.value(key)
    }

    /// The replicated membership table the committed entries produced.
    pub fn membership(&self) -> MembershipTable {
        self.state.membership()
    }

    /// The last applied log index (`None` before the first entry).
    pub fn last_applied(&self) -> Option<u64> {
        self.state.last_applied().map(|log_id| log_id.index)
    }

    /// Whether a link to `device_id` is registered.
    pub fn has_link(&self, device_id: &str) -> bool {
        self.outbound.has_link(device_id)
    }

    /// Drain the session lifecycle events reported since the last call (issue
    /// 670): the cluster service moves them into its cluster-log ring.
    pub fn drain_log_events(&self) -> Vec<SessionLogEvent> {
        let Ok(mut queue) = self.log.lock() else {
            return Vec::new();
        };
        queue.drain(..).collect()
    }

    /// Ask the lane to stop (the [`SessionLane`] drop does this and joins).
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Raise a panic inside the lane thread (issue 676): the seam a test uses
    /// to prove that a dead lane surfaces as a fault, reads unavailable and
    /// restarts with backoff. Nothing in the app calls it — the panic takes the
    /// lane thread down the way a panic inside openraft does.
    #[doc(hidden)]
    pub fn inject_lane_fault(&self, message: &str) {
        let _ = self.events.send(LaneEvent::Fault {
            message: message.to_string(),
        });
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
    /// Start the lane of `device` with the node id derived from its device id.
    pub fn start(device: &ThisDevice, epoch_ms: i64) -> Self {
        let own = SessionSelf {
            device_id: device.id.clone(),
            name: device.name.clone(),
            platform: device.platform,
        };
        Self::start_full(own, session_node_id(&device.id), epoch_ms)
    }

    /// Start the lane of a bare device id with an explicit node id (the unit
    /// tests of this module).
    pub fn start_with(device_id: &str, node_id: u64) -> Self {
        let own = SessionSelf {
            device_id: device_id.to_string(),
            name: device_id.to_string(),
            platform: ClusterPlatform::Laptop,
        };
        Self::start_full(own, node_id, 0)
    }

    fn start_full(own: SessionSelf, node_id: u64, epoch_ms: i64) -> Self {
        let (events_tx, events_rx) = tokio_mpsc::unbounded_channel::<LaneEvent>();
        let outbound = Arc::new(SessionOutbound::new());
        let status = Arc::new(Mutex::new(SessionLaneStatus {
            device_id: own.device_id.clone(),
            node_id,
            session_id: fresh_session_id(),
            ..SessionLaneStatus::default()
        }));
        let share = LaneShare {
            events: events_tx.clone(),
            outbound: outbound.clone(),
            status: status.clone(),
            log_store: SessionLogStore::default(),
            machine: SessionStateMachine::default(),
            view: Arc::new(Mutex::new(SessionDocView::default())),
            shadow: Arc::new(Mutex::new(None)),
            doc: Arc::new(Mutex::new(None)),
            log: Arc::new(Mutex::new(VecDeque::new())),
            command_sink: Arc::new(Mutex::new(None)),
            stop: Arc::new(AtomicBool::new(false)),
        };
        let handle = SessionLaneHandle {
            events: events_tx,
            outbound,
            status,
            state: share.machine.clone(),
            view: share.view.clone(),
            shadow: share.shadow.clone(),
            log: share.log.clone(),
            command_sink: share.command_sink.clone(),
            stop: share.stop.clone(),
        };
        let thread = std::thread::Builder::new()
            .name(format!("sb-session-{}", own.device_id))
            .spawn(move || supervise_session_lane(share, own, node_id, epoch_ms, events_rx))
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

/// The fault that ended one run of the session lane (issue 676).
enum LaneFault {
    /// The lane thread panicked; the supervisor's panic boundary caught it.
    Panic(String),
    /// The openraft core task of the lane stopped under a running lane thread.
    Core(String),
    /// The lane's runtime or its openraft node could not be started.
    Start(String),
}

impl LaneFault {
    /// The fault word the cluster log entry carries: `panic`, `core` or
    /// `start`.
    fn word(&self) -> &'static str {
        match self {
            LaneFault::Panic(_) => "panic",
            LaneFault::Core(_) => "core",
            LaneFault::Start(_) => "start",
        }
    }

    /// The fault text, published as the lane's error.
    fn text(&self) -> &str {
        match self {
            LaneFault::Panic(message) | LaneFault::Core(message) | LaneFault::Start(message) => {
                message
            }
        }
    }
}

/// The pieces of one session lane that outlive its thread (issue 676): the
/// handle's synchronisation surface, the in-memory Raft log and state machine,
/// the session document and the shadow log the lane holds. A restarted lane
/// resumes its openraft node from them instead of starting empty, so a fault
/// of the lane thread does not cost the session.
struct LaneShare {
    events: tokio_mpsc::UnboundedSender<LaneEvent>,
    outbound: Arc<SessionOutbound>,
    status: Arc<Mutex<SessionLaneStatus>>,
    log_store: SessionLogStore,
    machine: SessionStateMachine,
    view: Arc<Mutex<SessionDocView>>,
    shadow: Arc<Mutex<Option<ShadowLog>>>,
    doc: Arc<Mutex<Option<SessionDocument>>>,
    log: Arc<Mutex<VecDeque<SessionLogEvent>>>,
    command_sink: Arc<Mutex<Option<Arc<dyn sb_ports::ClusterCommandSink>>>>,
    stop: Arc<AtomicBool>,
}

impl LaneShare {
    /// A panic of a dead lane may have poisoned the shared locks the handle
    /// still reads; the restarted lane is their one owner again.
    fn clear_poison(&self) {
        self.status.clear_poison();
        self.view.clear_poison();
        self.shadow.clear_poison();
        self.doc.clear_poison();
        self.log.clear_poison();
        self.log_store.clear_poison();
        self.machine.clear_poison();
    }
}

/// Supervise the session lane thread (issue 676): run the openraft node of the
/// lane, and when a run ends in a fault — a panic of the lane thread, an
/// openraft core that stopped under it, a node that cannot start — publish the
/// fault, clear the derived session state to unavailable and start the lane
/// again after a bounded backoff. The app is never restarted and the session
/// is not lost: [`LaneShare`] carries the log, the state machine and the
/// document into the next run.
fn supervise_session_lane(
    share: LaneShare,
    own: SessionSelf,
    node_id: u64,
    epoch_ms: i64,
    mut events: tokio_mpsc::UnboundedReceiver<LaneEvent>,
) {
    let mut backoff_ms = SESSION_LANE_RESTART_MIN_MS;
    loop {
        if share.stop.load(Ordering::SeqCst) {
            return;
        }
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_session_lane(&share, &own, node_id, epoch_ms, &mut events)
        }));
        let fault = match run {
            Ok(None) => return,
            Ok(Some(fault)) => fault,
            Err(payload) => LaneFault::Panic(panic_message(payload)),
        };
        publish_lane_fault(&share, &own, &fault);
        if share.stop.load(Ordering::SeqCst) {
            return;
        }
        let retry_at = Instant::now() + Duration::from_millis(backoff_ms);
        while Instant::now() < retry_at {
            if share.stop.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        backoff_ms = (backoff_ms * 2).min(SESSION_LANE_RESTART_MAX_MS);
    }
}

/// One run of the lane's openraft node on the lane thread's private runtime.
/// `None` when the lane stopped on request; `Some(fault)` when it died.
fn run_session_lane(
    share: &LaneShare,
    own: &SessionSelf,
    node_id: u64,
    epoch_ms: i64,
    events: &mut tokio_mpsc::UnboundedReceiver<LaneEvent>,
) -> Option<LaneFault> {
    let runtime = match session_runtime() {
        Ok(runtime) => runtime,
        Err(error) => return Some(LaneFault::Start(format!("session runtime: {error}"))),
    };
    share.clear_poison();
    if let Ok(mut status) = share.status.lock() {
        status.error = None;
    }
    runtime.block_on(async move {
        let factory = SessionNetworkFactory::new(share.outbound.clone());
        let raft = match SessionRaftNode::new(
            node_id,
            Arc::new(raft::session_config()),
            factory,
            share.log_store.clone(),
            share.machine.clone(),
        )
        .await
        {
            Ok(raft) => Arc::new(raft),
            Err(error) => return Some(LaneFault::Start(format!("raft node: {error}"))),
        };
        let doc = share.doc.lock().ok().and_then(|slot| slot.clone());
        let shadow = share.shadow.lock().ok().and_then(|slot| slot.clone());
        let mut lane = Lane {
            raft,
            outbound: share.outbound.clone(),
            events: share.events.clone(),
            status: share.status.clone(),
            machine: share.machine.clone(),
            own: own.clone(),
            own_node: node_id,
            started: Instant::now(),
            epoch_ms,
            stop: share.stop.clone(),
            assemblies: BTreeMap::new(),
            identities: BTreeMap::new(),
            last_heard: BTreeMap::new(),
            pending: Vec::new(),
            in_flight: BTreeSet::new(),
            join_requests: BTreeSet::new(),
            creator: false,
            formed: false,
            leader_term: None,
            leader_seen_ms: None,
            no_leader_since: None,
            last_trigger_ms: None,
            last_held: None,
            last_role: None,
            last_main: None,
            last_members: BTreeMap::new(),
            notice: None,
            left: false,
            published_peripherals: BTreeMap::new(),
            published_known: Vec::new(),
            joined: doc.is_some(),
            doc,
            snapshot_seq: None,
            snapshot_discards: 0,
            last_sync_request_ms: None,
            sent_vv: BTreeMap::new(),
            main_relay_epoch: None,
            view: share.view.clone(),
            log: share.log.clone(),
            cached_view: SessionDocView::default(),
            view_at_ms: None,
            view_version: None,
            pending_actions: Vec::new(),
            action_seq: 0,
            shadow,
            shadow_shared: share.shadow.clone(),
            doc_shared: share.doc.clone(),
            permit_waiters: BTreeMap::new(),
            gate_allowed: BTreeMap::new(),
            gate_stopped: BTreeMap::new(),
            lapsed_permits: BTreeMap::new(),
            reach: ReachMeter::new(),
            transport: ClusterTransportKind::Unknown,
            last_no_eligible: None,
            link_quality: BTreeMap::new(),
            last_record_only: None,
            proxied_readings: BTreeMap::new(),
            own_readings: BTreeMap::new(),
            command_acks: VecDeque::new(),
            command_sink: share.command_sink.clone(),
            awaiting_permit: Vec::new(),
            command_permits: BTreeMap::new(),
            pending_writes: BTreeMap::new(),
            command_sent_at: BTreeMap::new(),
        };
        // Issue 676: a lane that starts again knows the peers it already said
        // hello to (the shared status keeps them) and the links that are still
        // up, so it forms or joins the session without waiting for a new hello.
        let known: Vec<(String, String)> = share
            .status
            .lock()
            .map(|status| {
                status
                    .peers
                    .iter()
                    .map(|(device_id, session_id)| (device_id.clone(), session_id.clone()))
                    .collect()
            })
            .unwrap_or_default();
        for (peer, session_id) in known {
            lane.on_peer_hello(peer, session_id);
        }
        for peer in share.outbound.link_ids() {
            lane.last_heard.insert(peer, 0);
        }
        lane.run(events).await
    })
}

/// Publish the fault of a dead lane (issue 676): the lane's error text, a
/// derived session state that reads unavailable (never the stale block of the
/// dead lane) and one `sessionFault` entry in the cluster log the operator
/// reads in Diagnostics.
fn publish_lane_fault(share: &LaneShare, own: &SessionSelf, fault: &LaneFault) {
    if let Ok(mut status) = share.status.lock() {
        status.error = Some(fault.text().to_string());
        clear_derived(&mut status);
    }
    if let Ok(mut log) = share.log.lock() {
        log.push_back(SessionLogEvent {
            kind: ClusterLogKind::SessionFault,
            device_name: own.name.clone(),
            state: None,
            reason: Some(fault.word().to_string()),
        });
    }
}

/// Clear what the dead lane derived (issue 676): the session block, the role,
/// the quorum, the fence holder, the write gates, the link levels and the
/// proxied readings read unavailable until a restarted lane publishes again —
/// never stale.
fn clear_derived(status: &mut SessionLaneStatus) {
    status.state = None;
    status.role = SessionRole::Joining;
    status.leader = None;
    status.members.clear();
    status.learners.clear();
    status.joint = false;
    status.quorum = None;
    status.main_device_id = None;
    status.fence = 0;
    status.write_gates.clear();
    status.link_levels.clear();
    status.link_measurements.clear();
    status.proxied_readings.clear();
    status.command_acks.clear();
    status.reach = Reach::UNMEASURED;
    status.reach_measurements = None;
    status.reach_window = None;
}

/// The text of a panic payload caught at the lane boundary: the `&str` or
/// `String` an ordinary panic carries, a generic word otherwise.
fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        return (*text).to_string();
    }
    if let Some(text) = payload.downcast_ref::<String>() {
        return text.clone();
    }
    "session lane panicked".to_string()
}

/// The lane's own executor (ADR-0005 §2): one private current-thread `tokio`
/// runtime on the lane's thread, driving openraft's timers and tasks. Nothing
/// above the port awaits.
pub fn session_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
}

/// The CS-01 dependency proof: a bare `loro` document, snapshotted with
/// `ExportMode::Snapshot`. The replicated session document itself is
/// [`state::SessionDocument`] (CLU-08, CLU-09).
pub fn session_document() -> loro::LoroDoc {
    loro::LoroDoc::new()
}

/// CLU-11's election ladder: the preferred eligible candidate calls an
/// election at once, the next-ranked after one beat (500 ms), the third after
/// two; openraft's own election timeout stays as the backstop. `rank` is the
/// member's position in the `sb-domain` ranking of the table's candidates.
pub fn election_delay_ms(rank: usize) -> i64 {
    rank as i64 * SESSION_HEARTBEAT_MS
}

/// The queue key of one entry: entries of the same key replace each other, so
/// a member never queues two proposals of the same row or the same session
/// step (one `Leader`, one `Leave`, one row per peripheral or member).
fn pending_key(request: &SessionRequest) -> String {
    match request {
        SessionRequest::Set { key, .. } => format!("set:{key}"),
        SessionRequest::Join { member, .. } => format!("join:{}", member.device_id),
        SessionRequest::Leave { .. } => "leave".to_string(),
        SessionRequest::Peripheral(row) => format!("peripheral:{}", row.peripheral_id),
        SessionRequest::PeripheralGone { peripheral_id } => format!("peripheral:{peripheral_id}"),
        SessionRequest::Leader { .. } => "leader".to_string(),
        SessionRequest::Reach { .. } => "reach".to_string(),
        SessionRequest::Ride { .. } => "ride".to_string(),
        SessionRequest::Known { device_id, .. } => format!("known:{device_id}"),
        SessionRequest::PermitRequest { peripheral_id, .. } => {
            format!("permit_request:{peripheral_id}")
        }
        SessionRequest::PermitGrant { peripheral_id, .. } => {
            format!("permit_grant:{peripheral_id}")
        }
        SessionRequest::PermitRenew { peripheral_id, .. } => {
            format!("permit_renew:{peripheral_id}")
        }
        SessionRequest::PermitRelease { peripheral_id, .. } => {
            format!("permit_release:{peripheral_id}")
        }
        SessionRequest::PermitExpire { peripheral_id, .. } => {
            format!("permit_expire:{peripheral_id}")
        }
    }
}

/// The answer of a permit operation whose entry did not commit (CLU-07): a
/// renewal is a failed renewal, a request or a release failed. `None` for the
/// entries the leader drives itself (`permit_grant:`, `permit_expire:`), which
/// are retried on the next drive tick.
fn permit_failure(key: &str, error: String) -> Option<PermitOutcome> {
    if key.starts_with("permit_renew:") {
        Some(PermitOutcome::FailedRenewal(error))
    } else if key.starts_with("permit_request:") || key.starts_with("permit_release:") {
        Some(PermitOutcome::Failed(error))
    } else {
        None
    }
}

/// The owner's write gates of one member (CLU-07): one gate per peripheral
/// this member owns in the table or claims in its own live inventory. A gate
/// is `Allowed` only while this member owns the peripheral, holds a valid
/// permit at the current fence and a quorum is held; a competing claim (the
/// row names another owner now) reads `NotOwner` — the loser becomes a reader.
pub fn write_gates_of(
    table: &MembershipTable,
    view: &MembershipView,
    own_device: &str,
    claimed: &BTreeSet<String>,
    at_ms: i64,
) -> Vec<PeripheralWriteGate> {
    let mut ids = claimed.clone();
    for row in table.peripherals.values() {
        if row.owner_device_id == own_device {
            ids.insert(row.peripheral_id.clone());
        }
    }
    ids.into_iter()
        .map(|peripheral_id| {
            let permit = table.active_permit(&peripheral_id);
            let fence = permit.map(|permit| permit.fence);
            let mut verdict =
                table.write_verdict(&peripheral_id, own_device, fence.unwrap_or(0), at_ms);
            if verdict == WriteVerdict::Allowed && !view.held {
                // Quorum loss lapses every permit: the session records only.
                verdict = WriteVerdict::NoPermit;
            }
            PeripheralWriteGate {
                peripheral_id,
                verdict,
                fence,
                expires_at_ms: permit.map(|permit| permit.expires_at_ms),
                quorum_held: view.held,
                stopped_at_ms: None,
            }
        })
        .collect()
}

/// One queued entry waiting for a leader to commit it.
struct Pending {
    key: String,
    request: SessionRequest,
}

/// One control press waiting for the Main's acknowledgement (CLU-10): the
/// event it submitted (its unique id, action and `requested at`), whether the
/// event is in the shared state, and the caller waiting for the outcome.
struct PendingAction {
    wait: ActionWait,
    queued: bool,
    reply: Sender<ActionOutcome>,
}

/// The lane's own state, owned by the lane thread: nothing here is shared
/// except through the published [`SessionLaneStatus`].
struct Lane {
    raft: Arc<SessionRaftNode>,
    outbound: Arc<SessionOutbound>,
    events: tokio_mpsc::UnboundedSender<LaneEvent>,
    status: Arc<Mutex<SessionLaneStatus>>,
    machine: SessionStateMachine,
    own: SessionSelf,
    own_node: u64,
    started: Instant,
    epoch_ms: i64,
    stop: Arc<AtomicBool>,
    assemblies: BTreeMap<String, SessionAssembly>,
    /// device id → (name, platform) of a link that came up.
    identities: BTreeMap<String, (String, ClusterPlatform)>,
    /// device id → lane-relative ms of the last heartbeat heard from it.
    last_heard: BTreeMap<String, i64>,
    pending: Vec<Pending>,
    in_flight: BTreeSet<String>,
    /// The members the creator still has to commit a `Join` row for: itself
    /// after the group is formed and every peer that said hello (a fresh hello
    /// of a member that left cleanly re-joins it, CLU-06).
    join_requests: BTreeSet<String>,
    /// This member is the creator of the group (the smallest known device id).
    creator: bool,
    /// The group of this member is initialised (it may propose entries).
    formed: bool,
    /// The Raft term of the last leader-change entry this member queued.
    leader_term: Option<u64>,
    /// The last tick at which a leader was present (its heartbeat was not lost).
    leader_seen_ms: Option<i64>,
    no_leader_since: Option<i64>,
    last_trigger_ms: Option<i64>,
    last_held: Option<bool>,
    last_role: Option<SessionRole>,
    last_main: Option<String>,
    /// The live membership set of the last publication (issue 738): device id
    /// → alive, so a join or a loss is one `sessionMember` event.
    last_members: BTreeMap<String, bool>,
    notice: Option<ClusterSessionNotice>,
    left: bool,
    published_peripherals: BTreeMap<String, PeripheralRow>,
    /// The remembered device list this member last published (Q66 = b).
    published_known: Vec<KnownDevice>,
    /// The replicated session document (CLU-08, CLU-09): `None` on a joiner
    /// until the Main's snapshot applied.
    doc: Option<SessionDocument>,
    /// The session document of this member is live: it is the Main, or the
    /// Main's snapshot applied (`joining` until then, CLU-09).
    joined: bool,
    /// The session sequence the applied snapshot was taken at (CLU-09).
    snapshot_seq: Option<u64>,
    /// Snapshots that were truncated or corrupted and discarded (CLU-09).
    snapshot_discards: u32,
    /// Lane-relative ms of the last snapshot request of the joiner.
    last_sync_request_ms: Option<i64>,
    /// Per peer: the document version this member already sent it.
    sent_vv: BTreeMap<String, loro::VersionVector>,
    /// Epoch ms at which a document update last arrived from the Main — the
    /// anchor of the drop rule (Q19/Q20).
    main_relay_epoch: Option<i64>,
    /// The view published for [`SessionLaneHandle::document_view`].
    view: Arc<Mutex<SessionDocView>>,
    /// The lifecycle events not yet taken by the cluster service (issue 670).
    log: Arc<Mutex<VecDeque<SessionLogEvent>>>,
    /// Where the lane keeps the session document it holds, so a lane restarted
    /// after a fault (issue 676) finds it again instead of starting from an
    /// empty document.
    doc_shared: Arc<Mutex<Option<SessionDocument>>>,
    /// The cached view: the document is read out when it changed or at most
    /// every drive tick, never on every fast tick.
    cached_view: SessionDocView,
    /// Lane-relative ms of the last time the view was read out of the document.
    view_at_ms: Option<i64>,
    /// The document version the cached view was read at.
    view_version: Option<loro::VersionVector>,
    /// The control presses of this member waiting for the Main's
    /// acknowledgement (CLU-10), in the order they were pressed.
    pending_actions: Vec<PendingAction>,
    /// This member's action request counter (the unique event id).
    action_seq: u64,
    /// This member's shadow log of the replicated ride stream (CLU-10).
    shadow: Option<ShadowLog>,
    /// The shadow log as the handle reads it.
    shadow_shared: Arc<Mutex<Option<ShadowLog>>>,
    /// The permit operations of this member still waiting for their entry
    /// (CLU-07), one per peripheral.
    permit_waiters: BTreeMap<String, PermitWaiter>,
    /// Whether the write gate of a peripheral was allowed on the last tick.
    gate_allowed: BTreeMap<String, bool>,
    /// Epoch ms when the write gate of a peripheral last fell to not allowed.
    gate_stopped: BTreeMap<String, i64>,
    /// The grant fences that lapsed with a quorum loss (CLU-06: "on quorum
    /// loss every permit lapses"): the row keeps its window in the log until
    /// it expires, so the lane remembers which fence lapsed and keeps that
    /// gate closed until a fresh grant takes a new fence.
    lapsed_permits: BTreeMap<String, u64>,
    /// This member's own reach measurement (CS-07, CLU-04).
    reach: ReachMeter,
    /// This member's own link class for the reach table.
    transport: ClusterTransportKind,
    /// The `no eligible Main` state of the last published state (§8.7.1
    /// rule 9), so the warning notice is raised and cleared once.
    last_no_eligible: Option<bool>,
    /// The cluster link quality of every linked peer (CLU-19 amendment, issue
    /// 633): CS-07's probe round trips feed one `LinkMeter` per peer, the 2 s
    /// recompute of the meter feeds the level hysteresis and the debounced
    /// level is published into `SessionLaneStatus::link_levels`.
    link_quality: BTreeMap<String, PeerLinkQuality>,
    /// The record-only state of the last published state (CLU-15), so the
    /// record-only notice is raised at the transition and cleared once a
    /// controllable trainer is published.
    last_record_only: Option<bool>,
    /// CLU-16: the live readings proxied from other members' owners, newest
    /// per (peripheral, metric), with the local epoch instant each arrived.
    proxied_readings: BTreeMap<(String, String), ProxiedReadingEntry>,
    /// CLU-16: the latest reading this owner published per (peripheral,
    /// metric), re-sent to a peer whose link comes up.
    own_readings: BTreeMap<(String, String), ProxiedReading>,
    /// CLU-16: the recent acknowledgements of routed commands, oldest first.
    command_acks: VecDeque<SessionCommandAck>,
    /// CLU-16 (issue 734): the shell sink performing an accepted routed
    /// command on this member's trainer.
    command_sink: Arc<Mutex<Option<Arc<dyn sb_ports::ClusterCommandSink>>>>,
    /// CLU-16 (issue 734): routed commands waiting for the owner's permit.
    awaiting_permit: Vec<PendingCommand>,
    /// CLU-16 (issue 734): one outstanding permit request per peripheral for
    /// the routed commands waiting on it.
    command_permits: BTreeMap<String, Receiver<PermitOutcome>>,
    /// CLU-16 (issue 734): commands accepted under a permit and awaiting the
    /// owner's trainer write, keyed by command id.
    pending_writes: BTreeMap<String, PendingWrite>,
    /// CLU-16 (issue 734): controller-side send instants of routed commands,
    /// for the round-trip figure of the `commandAcked` log entry.
    command_sent_at: BTreeMap<String, i64>,
}

/// CLU-16 (issue 734): one routed command that reached this member as the
/// owner and still waits for its on-demand permit.
struct PendingCommand {
    command: SessionCommand,
    from: String,
    received_ms: i64,
}

/// CLU-16 (issue 734): one routed command accepted under a permit fence and
/// handed to the shell sink; the ack waits for `complete_command`.
struct PendingWrite {
    command: SessionCommand,
    from: String,
    fence: u64,
    since_ms: i64,
}

/// One linked peer's cluster link measurement: the CS-07 attempt window of
/// the probe round trips (missed replies as loss, reconnects in 5 min), the
/// peer's link class of its advert and the level hysteresis.
struct PeerLinkQuality {
    meter: LinkMeter,
    hysteresis: LinkLevelHysteresis,
    peer_transport: ClusterTransportKind,
}

impl PeerLinkQuality {
    /// The link class of the cluster link: cable only when both ends use the
    /// wired class (an IP link is wired end to end only then), else wireless.
    fn link_transport(&self, own: ClusterTransportKind) -> LinkTransport {
        if own == ClusterTransportKind::Wired && self.peer_transport == ClusterTransportKind::Wired
        {
            LinkTransport::Cable
        } else {
            LinkTransport::Wireless
        }
    }
}

impl Lane {
    /// Lane-relative milliseconds since the lane started.
    fn uptime_ms(&self) -> i64 {
        self.started.elapsed().as_millis() as i64
    }

    /// The epoch milliseconds of an instant on the lane's clock (the service
    /// clock's epoch at start plus the lane's uptime).
    fn epoch_at(&self, uptime_ms: i64) -> i64 {
        self.epoch_ms + uptime_ms
    }

    /// The body of the lane thread: receive events, publish, drive the
    /// membership. Ends with `None` when the lane was asked to stop, and with
    /// the fault when the openraft core of the lane stopped under the running
    /// thread (issue 676) — a panic inside openraft is caught by its tokio task
    /// and does not unwind this thread, so the lane hears its core end through
    /// the metrics channel openraft closes with the core task.
    async fn run(
        &mut self,
        events: &mut tokio_mpsc::UnboundedReceiver<LaneEvent>,
    ) -> Option<LaneFault> {
        let mut fast = tokio::time::interval(Duration::from_millis(SESSION_LANE_TICK_MS));
        let mut slow = tokio::time::interval(Duration::from_millis(SESSION_LANE_DRIVE_MS));
        let mut beat = tokio::time::interval(Duration::from_millis(SESSION_LANE_BEAT_MS));
        let mut second = tokio::time::interval(Duration::from_millis(SESSION_DOC_TICK_MS));
        // Issue 676: openraft 0.10 `Raft::wait` with a condition that never
        // holds ends with `WaitError::ShuttingDown` when the core task is gone
        // — including a core that stopped on a panic (`Fatal::Panicked`).
        let wait = self.raft.wait(None);
        let mut core_gone = std::pin::pin!(wait.metrics(|_| false, "the session lane core"));
        loop {
            tokio::select! {
                _ = &mut core_gone => {
                    return Some(LaneFault::Core(
                        "the openraft core of the session lane stopped".to_string(),
                    ));
                }
                event = events.recv() => match event {
                    Some(event) => {
                        self.on_event(event);
                        // Issue 692: the Main applies a submitted or merged
                        // event now instead of at the 100 ms drive tick, and
                        // answers the press that queued it.
                        self.apply_events();
                        self.resolve_actions();
                        // A local session write/action goes out now, not at the
                        // next 25 ms lane tick. `gossip` sends only what the
                        // peer does not have yet, so an event that changed
                        // nothing sends nothing (no busy spin).
                        self.publish_doc_view_now();
                        self.gossip();
                    }
                    None => break,
                },
                _ = fast.tick() => {
                    if self.stop.load(Ordering::SeqCst) {
                        break;
                    }
                    self.tick().await;
                }
                _ = slow.tick() => {
                    if self.stop.load(Ordering::SeqCst) {
                        break;
                    }
                    self.drive().await;
                    // Issue 692: the Main's applied events (the phase words)
                    // leave at once, not at the next fast tick.
                    self.publish_doc_view_now();
                    self.gossip();
                }
                _ = beat.tick() => {
                    if self.stop.load(Ordering::SeqCst) {
                        break;
                    }
                    self.beat();
                }
                _ = second.tick() => {
                    if self.stop.load(Ordering::SeqCst) {
                        break;
                    }
                    self.second_tick();
                    // Issue 692: the 1 Hz document tick goes out at once.
                    self.publish_doc_view_now();
                    self.gossip();
                }
            }
        }
        None
    }

    /// The 250 ms heartbeat of CLU-11: one `Ping` to every linked peer. The
    /// Raft append RPCs only flow between the leader and its followers, so the
    /// beat is what lets two followers hear each other; every frame heard
    /// stamps the sender's presence (`presence_from_heartbeat`, three missed
    /// beats = lost). The reach measurement is the link loop's own echo probe
    /// (`Frame::LinkProbe`, issue 698) and never travels through this beat.
    fn beat(&mut self) {
        for peer in self.outbound.link_ids() {
            let _ = self.outbound.send_frame(&peer, &Frame::Ping);
        }
    }

    /// One link-level echo probe of `peer` settled on the link loop (issue
    /// 698): the round trip (or the loss) enters this member's reach window
    /// and the peer's own cluster link meter (CLU-19 amendment: the same
    /// measurement, no second probe path).
    fn on_link_probe(&mut self, peer: String, rtt_ms: Option<u32>) {
        let now = self.uptime_ms();
        self.reach.record_probe(now, rtt_ms);
        if let Some(quality) = self.link_quality.get_mut(&peer) {
            quality.meter.record_attempt(now, rtt_ms.is_some(), rtt_ms);
        }
    }

    /// One wake-up event: frames, link identities, the synchronous handle's
    /// calls and the completion of a spawned proposal.
    fn on_event(&mut self, event: LaneEvent) {
        match event {
            LaneEvent::LinkUp {
                device_id,
                name,
                platform,
                transport,
            } => {
                self.identities.insert(device_id.clone(), (name, platform));
                self.resend_readings(&device_id);
                let now = self.uptime_ms();
                let class = if self.transport == ClusterTransportKind::Wired
                    && transport == ClusterTransportKind::Wired
                {
                    LinkTransport::Cable
                } else {
                    LinkTransport::Wireless
                };
                if let Some(quality) = self.link_quality.get_mut(&device_id) {
                    // The link came back: one reconnect in the 5 min window
                    // and a fresh level baseline (no stale bars, CLU-19).
                    quality.peer_transport = transport;
                    quality.meter.set_transport(class);
                    quality.meter.record_reconnect(now);
                    quality.hysteresis.reset();
                } else {
                    self.link_quality.insert(
                        device_id,
                        PeerLinkQuality {
                            meter: LinkMeter::new(class),
                            hysteresis: LinkLevelHysteresis::new(),
                            peer_transport: transport,
                        },
                    );
                }
            }
            LaneEvent::LinkDown { device_id } => {
                self.assemblies.remove(&device_id);
                if let Some(quality) = self.link_quality.get_mut(&device_id) {
                    // Keep the meter (its reconnect window spans the drop) and
                    // reset the shown level to the fresh baseline.
                    quality.hysteresis.reset();
                }
            }
            LaneEvent::Fault { message } => {
                // Issue 676: the fault seam of the lane (`inject_lane_fault`).
                // The panic takes the lane thread down; the supervisor's panic
                // boundary catches it, publishes the fault and restarts.
                panic!("{message}");
            }
            LaneEvent::Propose { key, value, reply } => {
                self.spawn_propose(SessionRequest::Set { key, value }, reply);
            }
            LaneEvent::Peripherals { peripherals } => {
                self.publish_peripherals(&peripherals);
            }
            LaneEvent::Known { devices } => {
                self.publish_known(&devices);
            }
            LaneEvent::Reach { points } => {
                self.queue(SessionRequest::Reach {
                    device_id: self.own.device_id.clone(),
                    points,
                });
            }
            LaneEvent::Probe { rtt_ms } => {
                let now = self.uptime_ms();
                self.reach.record_probe(now, rtt_ms);
            }
            LaneEvent::LinkProbe { peer, rtt_ms } => {
                self.on_link_probe(peer, rtt_ms);
            }
            LaneEvent::Transport { kind } => {
                self.transport = kind;
                let own = self.transport;
                // The link class changed (plug inserted or pulled): the reach
                // starts a fresh baseline (CLU-05, issue 698).
                self.reach.reset();
                for quality in self.link_quality.values_mut() {
                    let class = quality.link_transport(own);
                    quality.meter.set_transport(class);
                }
            }
            LaneEvent::Ride { ride_id } => {
                self.queue(SessionRequest::Ride { ride_id });
            }
            LaneEvent::Desired {
                key,
                value,
                at_ms,
                ride_id,
            } => {
                if self.joined
                    && let Some(doc) = self.doc.as_ref()
                {
                    let ride_id = ride_id
                        .unwrap_or_else(|| doc.session(state::KEY_RIDE_ID).unwrap_or_default());
                    let seq = doc.session_u64(state::KEY_SEQ);
                    doc.write_desired(&key, &value, at_ms, seq, &self.own.device_id, &ride_id);
                }
            }
            LaneEvent::Event {
                id,
                action,
                requested_at_ms,
                ride_id,
            } => {
                if self.joined
                    && let Some(doc) = self.doc.as_ref()
                {
                    let ride_id = ride_id
                        .unwrap_or_else(|| doc.session(state::KEY_RIDE_ID).unwrap_or_default());
                    doc.submit_event(&id, action, requested_at_ms, &ride_id);
                }
            }
            LaneEvent::Plan {
                plan_id,
                plan,
                at_ms,
            } => {
                if self.joined
                    && let Some(doc) = self.doc.as_ref()
                {
                    doc.set_plan(&plan_id, &plan, at_ms);
                }
            }
            LaneEvent::Setting {
                section,
                key,
                value,
                at_ms,
            } => {
                self.write_doc_lww(&section, &key, &value, at_ms, "");
            }
            LaneEvent::Metric {
                peripheral_id,
                metric,
                value,
                at_ms,
                ride_id,
            } => {
                if self.joined
                    && let Some(doc) = self.doc.as_ref()
                {
                    let ride_id = ride_id
                        .unwrap_or_else(|| doc.session(state::KEY_RIDE_ID).unwrap_or_default());
                    doc.publish_metric(
                        &ride_id,
                        &self.own.device_id,
                        &peripheral_id,
                        &metric,
                        value,
                        at_ms,
                    );
                }
            }
            LaneEvent::Position(position) => {
                if self.joined
                    && let Some(doc) = self.doc.as_ref()
                {
                    doc.write_position(&position);
                }
            }
            LaneEvent::Action { action, reply } => {
                let now = self.uptime_ms();
                let requested_at_ms = self.epoch_at(now);
                let id = action_event_id(&self.own.device_id, requested_at_ms, self.action_seq);
                self.action_seq = self.action_seq.wrapping_add(1);
                self.pending_actions.push(PendingAction {
                    wait: ActionWait::new(id, action, requested_at_ms),
                    queued: false,
                    reply,
                });
                // Queue it at once when the document is live; a press while
                // `joining` waits for the document (the ack rule still runs).
                self.resolve_actions();
            }
            LaneEvent::FinaliseRide { reply } => self.answer_finalise(reply),
            LaneEvent::Leave => {
                self.left = true;
                self.join_requests.clear();
                self.queue(SessionRequest::Leave {
                    device_id: self.own.device_id.clone(),
                });
            }
            LaneEvent::PermitRequest {
                peripheral_id,
                reply,
            } => self.request_permit(&peripheral_id, reply),
            LaneEvent::PermitRenew {
                peripheral_id,
                values_changed,
                reply,
            } => self.renew_permit(&peripheral_id, values_changed, reply),
            LaneEvent::PermitRelease {
                peripheral_id,
                reply,
            } => self.release_permit(&peripheral_id, reply),
            LaneEvent::Command { command, reply } => self.answer_command(&command, reply),
            LaneEvent::Reading { reading } => self.publish_reading(&reading),
            LaneEvent::SendCommand { command } => self.send_command(&command),
            LaneEvent::CommandCompleted { command_id, wrote } => {
                self.complete_command(&command_id, wrote)
            }
            LaneEvent::Committed { key } => {
                self.pending.retain(|entry| entry.key != key);
                self.in_flight.remove(&key);
            }
            LaneEvent::Failed { key, error } => {
                self.in_flight.remove(&key);
                // A permit operation whose entry did not commit answers its
                // caller now and is not retried: a renewal that cannot reach
                // the quorum is a failed renewal (CLU-07).
                if let Some(outcome) = permit_failure(&key, error) {
                    self.pending.retain(|entry| entry.key != key);
                    if let Some(peripheral_id) = key.split_once(':').map(|(_, id)| id.to_string())
                        && let Some(waiter) = self.permit_waiters.remove(&peripheral_id)
                    {
                        let _ = waiter.reply.send(outcome);
                    }
                }
            }
            LaneEvent::Reconciled { result } => {
                self.in_flight.remove("reconcile");
                if let Err(message) = result {
                    set_error(&self.status, message);
                }
            }
            LaneEvent::Frame { from, frame } => self.on_frame(from, frame),
        }
    }

    /// One session frame from `from`. Every frame is a heartbeat.
    fn on_frame(&mut self, from: String, frame: Frame) {
        let now = self.uptime_ms();
        self.last_heard.insert(from.clone(), now);
        match frame {
            Frame::SessHello { session_id, .. } => self.on_peer_hello(from, session_id),
            Frame::SessMsg {
                kind,
                index,
                total,
                hex,
            } => {
                // A malformed or oversized message drops its buffer and
                // nothing else: the link stays up. The borrow of the assembly
                // ends before the message is handled.
                let complete = {
                    let assembly = self.assemblies.entry(from.clone()).or_default();
                    match assembly.push(kind, index, total, &hex) {
                        Ok(Some(message)) => Some(message),
                        Ok(None) => None,
                        Err(_) => {
                            assembly.discard(kind);
                            None
                        }
                    }
                };
                if let Some(message) = complete {
                    match kind {
                        // The replicated document (CLU-08) and the joiner
                        // handshake (CLU-09) belong to the lane; the live
                        // reading (CLU-16), the routed command and its ack
                        // travel as `reading` / `command` / `ack`.
                        SessKind::Crdt => self.on_crdt(&from, &message),
                        SessKind::Sync => self.on_sync(&from, &message),
                        SessKind::Reading => self.on_reading(&from, &message),
                        SessKind::Command => self.on_command(&from, &message),
                        SessKind::Ack => self.on_ack(&from, &message),
                        SessKind::Raft => {
                            dispatch_message(&self.raft, &self.outbound, &from, kind, message)
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Record one session lifecycle event for the cluster log (issue 670): the
    /// service drains it into the ring and stamps it with the injected clock.
    /// Issue 738: the event carries its state word where it has one.
    fn log_event(
        &self,
        kind: ClusterLogKind,
        device_name: String,
        state: Option<&str>,
        reason: Option<&str>,
    ) {
        if let Ok(mut queue) = self.log.lock() {
            queue.push_back(SessionLogEvent {
                kind,
                device_name,
                state: state.map(str::to_owned),
                reason: reason.map(str::to_owned),
            });
        }
    }

    /// Record one named cluster event with a state word (issue 734: the
    /// desired-value and command path).
    fn log_event_full(
        &self,
        kind: ClusterLogKind,
        device_name: String,
        state: Option<&str>,
        reason: Option<&str>,
    ) {
        self.log_event(kind, device_name, state, reason);
    }

    /// The display name of a device for the cluster-log entries (issue 670):
    /// this member's own name, the name of a peer that said hello on a link,
    /// the name of a membership row, the id otherwise.
    fn display_name(&self, device_id: &str) -> String {
        if device_id == self.own.device_id {
            return self.own.name.clone();
        }
        if let Some((name, _)) = self.identities.get(device_id) {
            return name.clone();
        }
        if let Some(row) = self.machine.membership().members.get(device_id) {
            return row.name.clone();
        }
        device_id.to_string()
    }

    /// A peer's `SessHello`: record it (the status keeps device id → session
    /// id) and decide whether this member is the creator of the group — the
    /// smallest device id of the members it accepted (plan §4.8). A member
    /// that learns of a smaller peer adopts its session id and never forms.
    fn on_peer_hello(&mut self, from: String, session_id: String) {
        let mut adopted_from: Option<String> = None;
        if let Ok(mut status) = self.status.lock() {
            status.peers.insert(from.clone(), session_id.clone());
            let smallest = status
                .peers
                .iter()
                .next()
                .map(|(id, session)| (id.clone(), session.clone()));
            if let Some((smallest_id, smallest_session)) = smallest
                && smallest_id.as_str() < self.own.device_id.as_str()
                && status.session_id != smallest_session
            {
                status.session_id = smallest_session;
                adopted_from = Some(smallest_id);
            }
        }
        // Issue 670: this member adopted a smaller peer's session id instead
        // of forming its own group.
        if let Some(smallest) = adopted_from {
            let name = self.display_name(&smallest);
            self.log_event(ClusterLogKind::SessionAdopted, name, None, None);
        }
        let smallest_peer_is_smaller = self
            .status
            .lock()
            .map(|status| {
                status
                    .peers
                    .keys()
                    .next()
                    .is_some_and(|smallest| smallest.as_str() < self.own.device_id.as_str())
            })
            .unwrap_or(true);
        self.creator = !smallest_peer_is_smaller;
        if self.creator {
            self.join_requests.insert(from);
        }
    }

    /// The creator commits one `Join` row per member it knows about: itself
    /// once the group is formed and every peer that said hello. A member that
    /// is already in the table is dropped from the requests; an entry still
    /// waiting or in flight is not queued twice.
    fn queue_joins(&mut self) {
        if !self.creator || !self.formed || self.left {
            return;
        }
        let table = self.machine.membership();
        let session_id = if table.session_id.is_empty() {
            self.status
                .lock()
                .map(|status| status.session_id.clone())
                .unwrap_or_default()
        } else {
            table.session_id.clone()
        };
        let now = self.epoch_at(self.uptime_ms());
        let requests: Vec<String> = self.join_requests.iter().cloned().collect();
        for device_id in requests {
            if table.members.contains_key(&device_id) {
                self.join_requests.remove(&device_id);
                continue;
            }
            let key = format!("join:{device_id}");
            if self.pending.iter().any(|entry| entry.key == key) || self.in_flight.contains(&key) {
                continue;
            }
            let member = if device_id == self.own.device_id {
                self.own.row(now)
            } else {
                let (name, platform) = self
                    .identities
                    .get(&device_id)
                    .cloned()
                    .unwrap_or_else(|| (device_id.clone(), ClusterPlatform::Laptop));
                MemberRow {
                    device_id: device_id.clone(),
                    name,
                    platform: platform.word().to_string(),
                    display_only: false,
                    reach_points: sb_domain::cluster_session::Reach::UNMEASURED.points(),
                    joined_at_ms: now,
                }
            };
            self.pending.push(Pending {
                key,
                request: SessionRequest::Join {
                    session_id: session_id.clone(),
                    member,
                },
            });
        }
    }

    /// Queue one entry, replacing any queued entry of the same key.
    fn queue(&mut self, request: SessionRequest) {
        let key = pending_key(&request);
        self.pending.retain(|entry| entry.key != key);
        self.in_flight.remove(&key);
        self.pending.push(Pending { key, request });
    }

    /// Diff this member's live peripherals against what it published: new and
    /// changed rows enter the inventory owned by this member, vanished rows
    /// leave it (CLU-15, CLU-18).
    fn publish_peripherals(&mut self, peripherals: &[PublishedPeripheral]) {
        let mut live: BTreeMap<String, PeripheralRow> = BTreeMap::new();
        for peripheral in peripherals {
            live.insert(
                peripheral.peripheral_id.clone(),
                PeripheralRow {
                    peripheral_id: peripheral.peripheral_id.clone(),
                    name: peripheral.name.clone(),
                    kind: peripheral.kind.clone(),
                    protocol: peripheral.protocol.clone(),
                    capability: peripheral.capability.word().to_string(),
                    owner_device_id: self.own.device_id.clone(),
                    score: peripheral.score.value(),
                    rssi_dbm: peripheral.rssi_dbm,
                    rtt_p95_ms: peripheral.rtt_p95_ms,
                    loss_permille: peripheral.loss_permille,
                    active_permit: None,
                },
            );
        }
        let vanished: Vec<String> = self
            .published_peripherals
            .keys()
            .filter(|id| !live.contains_key(*id))
            .cloned()
            .collect();
        for peripheral_id in vanished {
            self.queue(SessionRequest::PeripheralGone { peripheral_id });
        }
        for (peripheral_id, row) in live {
            if self.published_peripherals.get(&peripheral_id) != Some(&row) {
                self.queue(SessionRequest::Peripheral(row));
            }
        }
        self.published_peripherals = peripherals
            .iter()
            .map(|peripheral| {
                (
                    peripheral.peripheral_id.clone(),
                    PeripheralRow {
                        peripheral_id: peripheral.peripheral_id.clone(),
                        name: peripheral.name.clone(),
                        kind: peripheral.kind.clone(),
                        protocol: peripheral.protocol.clone(),
                        capability: peripheral.capability.word().to_string(),
                        owner_device_id: self.own.device_id.clone(),
                        score: peripheral.score.value(),
                        rssi_dbm: peripheral.rssi_dbm,
                        rtt_p95_ms: peripheral.rtt_p95_ms,
                        loss_permille: peripheral.loss_permille,
                        active_permit: None,
                    },
                )
            })
            .collect();
        // CLU-08: the owner-published inventory row and its score in the
        // replicated document, refreshed with every publish so the drop rule
        // sees a fresh timestamp (Q19/Q20).
        if self.joined
            && let Some(doc) = self.doc.as_ref()
        {
            let at_ms = self.epoch_at(self.uptime_ms());
            for peripheral in peripherals {
                doc.publish_inventory(&PublishedRow {
                    device_id: self.own.device_id.clone(),
                    peripheral_id: peripheral.peripheral_id.clone(),
                    name: peripheral.name.clone(),
                    kind: peripheral.kind.clone(),
                    protocol: peripheral.protocol.clone(),
                    capability: peripheral.capability.word().to_string(),
                    score: peripheral.score.value(),
                    rssi_dbm: peripheral.rssi_dbm,
                    rtt_p95_ms: peripheral.rtt_p95_ms,
                    loss_permille: peripheral.loss_permille,
                    at_ms,
                });
            }
        }
    }

    /// The device id of the current Main (the committed fence holder, CLU-06).
    fn main_device(&self) -> Option<String> {
        self.machine.membership().main_device_id
    }

    /// Write one last-writer-wins value into the document with the Main's
    /// sequence as the tie-break of PLT-17.
    fn write_doc_lww(&mut self, section: &str, key: &str, value: &str, at_ms: i64, ride_id: &str) {
        if !self.joined {
            return;
        }
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let seq = doc.session_u64(state::KEY_SEQ);
        doc.write_lww(
            section,
            key,
            value,
            at_ms,
            seq,
            &self.own.device_id,
            ride_id,
        );
    }

    /// One document update (`SessMsg { kind: "crdt" }`) arrived from `from`
    /// (CLU-08): merge it; the increments after the snapshot apply on top of
    /// the applied snapshot. Before the snapshot nothing is merged — the
    /// snapshot carries the whole state up to its sequence (CLU-09).
    fn on_crdt(&mut self, from: &str, bytes: &[u8]) {
        if !self.joined {
            return;
        }
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        if doc.import(bytes).is_err() {
            return;
        }
        // The sender has what it sent, not what this member wrote since: the
        // per-peer bookkeeping is never advanced here, so the next gossip
        // round carries the own writes to it (an echoed op is a no-op on its
        // side).
        if self.main_device().as_deref() == Some(from) {
            self.main_relay_epoch = Some(self.epoch_at(self.uptime_ms()));
        }
    }

    /// One joiner-handshake message (`SessMsg { kind: "sync" }`, CLU-09).
    fn on_sync(&mut self, from: &str, bytes: &[u8]) {
        let Ok(message) = serde_json::from_slice::<SyncMessage>(bytes) else {
            return;
        };
        match message {
            SyncMessage::Request { .. } => self.answer_sync(from),
            SyncMessage::Snapshot { seq, snapshot } => self.take_snapshot(from, seq, &snapshot),
        }
    }

    /// The Main answers a joiner's snapshot request with one atomic snapshot
    /// of the session document and the sequence it was taken at (CLU-09). A
    /// member that is not the Main answers nothing: the joiner asks again and
    /// reaches the Main through its snapshot.
    fn answer_sync(&mut self, from: &str) {
        if !self.joined {
            return;
        }
        if self.main_device().as_deref() != Some(self.own.device_id.as_str()) {
            return;
        }
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let Ok(snapshot) = doc.export_snapshot() else {
            return;
        };
        let seq = doc.session_u64(state::KEY_SEQ);
        let message = SyncMessage::Snapshot { seq, snapshot };
        if let Ok(payload) = serde_json::to_vec(&message) {
            let _ = self.outbound.send_message(from, SessKind::Sync, &payload);
        }
    }

    /// The joiner takes the Main's snapshot atomically (CLU-09): a truncated
    /// or corrupted snapshot is discarded and the next request goes out; a
    /// good one replaces the document in one step and the increments from its
    /// sequence on apply on top.
    fn take_snapshot(&mut self, from: &str, seq: u64, bytes: &[u8]) {
        if self.joined {
            return;
        }
        match apply_snapshot(
            &mut self.doc,
            &mut self.joined,
            &mut self.snapshot_discards,
            self.own_node,
            seq,
            bytes,
        ) {
            SnapshotApply::Applied { seq: applied } => {
                self.snapshot_seq = Some(applied);
                self.main_relay_epoch = Some(self.epoch_at(self.uptime_ms()));
                self.sent_vv.clear();
                if let Some(doc) = self.doc.as_ref() {
                    // The snapshot's sender already holds everything in it.
                    self.sent_vv.insert(from.to_string(), doc.version());
                }
            }
            SnapshotApply::Discarded(_) => {}
        }
    }

    /// The joiner side of the handshake: while this member has no document,
    /// ask the Main (or every linked peer before a Main is known) for the
    /// snapshot, at most every [`SYNC_REQUEST_AGAIN_MS`] (CLU-09).
    fn request_snapshot(&mut self) {
        if self.joined || self.left {
            return;
        }
        let now = self.uptime_ms();
        if self
            .last_sync_request_ms
            .is_some_and(|at| now - at < SYNC_REQUEST_AGAIN_MS)
        {
            return;
        }
        let state_vector = self
            .doc
            .as_ref()
            .map(SessionDocument::state_vector)
            .unwrap_or_default();
        let Ok(payload) = serde_json::to_vec(&SyncMessage::Request { state_vector }) else {
            return;
        };
        let targets: Vec<String> = match self.main_device() {
            Some(main) if self.outbound.has_link(&main) => vec![main],
            _ => self.outbound.link_ids(),
        };
        if targets.is_empty() {
            return;
        }
        for target in targets {
            let _ = self
                .outbound
                .send_message(&target, SessKind::Sync, &payload);
        }
        self.last_sync_request_ms = Some(now);
    }

    /// Send the document increments to every linked peer: whatever the peer
    /// does not have yet since the last thing this member sent it (CLU-08).
    /// The Main's own writes and every merged update ride the same loop, so a
    /// member that missed one update is caught up by the next one.
    fn gossip(&mut self) {
        if !self.joined {
            return;
        }
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let version = doc.version();
        for peer in self.outbound.link_ids() {
            let known = self.sent_vv.get(&peer).cloned().unwrap_or_default();
            if known == version {
                continue;
            }
            let Ok(Some(update)) = doc.export_updates_since(&known) else {
                continue;
            };
            if self
                .outbound
                .send_message(&peer, SessKind::Crdt, &update)
                .is_ok()
            {
                self.sent_vv.insert(peer, version.clone());
            }
        }
    }

    /// Issue 692: refresh the published document view the moment the document
    /// changed — after a local write/action or a merged remote update in the
    /// lane loop — so the mirrored state reads at once instead of at the next
    /// 25 ms fast tick. A view already on this version is left untouched.
    fn publish_doc_view_now(&mut self) {
        let now = self.uptime_ms();
        let epoch = self.epoch_at(now);
        let table = self.machine.membership();
        let derived = view(&table, &self.own.device_id, &self.last_heard, now);
        let own_is_main =
            !self.left && derived.main_device_id.as_deref() == Some(self.own.device_id.as_str());
        if own_is_main {
            self.joined = true;
        }
        let Some(version) = self.doc.as_ref().map(SessionDocument::version) else {
            return;
        };
        if !self.joined || self.view_version.as_ref() == Some(&version) {
            return;
        }
        let drop_rule = DropRule {
            is_main: own_is_main,
            now_ms: epoch,
            main_relay_ms: self.main_relay_epoch,
        };
        let reconnecting = drop_rule.reconnecting();
        self.cached_view = match self.doc.as_ref() {
            Some(doc) => doc.view(&self.own.device_id, &drop_rule),
            None => SessionDocView::default(),
        };
        self.view_version = Some(version);
        self.view_at_ms = Some(now);
        self.cached_view.joined = self.joined;
        self.cached_view.reconnecting = reconnecting;
        if let Ok(mut guard) = self.view.lock() {
            *guard = self.cached_view.clone();
        }
    }

    /// The 1 Hz tick of the replicated document (CLU-08): the Main advances
    /// the session sequence and the tick count, stamps its clock for the drop
    /// rule and trims every metric series to the last 120 s (CLU-09).
    fn second_tick(&mut self) {
        if !self.joined || self.left {
            return;
        }
        if self.main_device().as_deref() != Some(self.own.device_id.as_str()) {
            return;
        }
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let now = self.epoch_at(self.uptime_ms());
        doc.bump_session(state::KEY_SEQ);
        doc.bump_session(state::KEY_TICK);
        doc.put_session(state::KEY_NOW_MS, &now.to_string());
        doc.prune_metrics(now);
    }

    /// The Main orders the pending events of the document and applies each
    /// exactly once (CLU-08, CLU-10): `(requested_at, id)` order; the
    /// resulting state lands in the shared state (the `pause` / `resume` /
    /// `stop` / `end ride` phase words) and the applied mark keeps a re-sync
    /// from applying it twice.
    fn apply_events(&mut self) {
        if !self.joined || self.left {
            return;
        }
        if self.main_device().as_deref() != Some(self.own.device_id.as_str()) {
            return;
        }
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let ride_id = doc.session(state::KEY_RIDE_ID).unwrap_or_default();
        while let Some((_id, action)) = doc.apply_next_event(&ride_id) {
            match action {
                SessionAction::Pause => doc.put_session(state::KEY_PHASE, state::PHASE_PAUSED),
                SessionAction::Resume => doc.put_session(state::KEY_PHASE, state::PHASE_RUNNING),
                SessionAction::EndRide => doc.put_session(state::KEY_PHASE, state::PHASE_FINISHED),
                SessionAction::Stop => doc.put_session(state::KEY_PHASE, state::PHASE_DISCARDED),
                SessionAction::Next | SessionAction::SkipInterval => {}
            }
            doc.put_session(state::KEY_LAST_ACTION, action.word());
            doc.bump_session(state::KEY_APPLIED_EVENTS);
        }
    }

    /// Diff this member's remembered device list against what it published
    /// (Q66 = b, CLU-15): a changed list replaces the member's `KNOWN` rows,
    /// an empty list removes them. Names, roles and priority only — the store's
    /// `remembered_devices` stays device-local.
    fn publish_known(&mut self, devices: &[KnownDevice]) {
        if self.published_known == devices {
            return;
        }
        let rows: Vec<KnownRow> = devices
            .iter()
            .map(|device| KnownRow {
                device_id: device.device_id.clone(),
                name: device.name.clone(),
                role: device.role.clone(),
                priority: device.priority,
            })
            .collect();
        self.queue(SessionRequest::Known {
            device_id: self.own.device_id.clone(),
            devices: rows,
        });
        self.published_known = devices.to_vec();
    }

    /// Answer one permit operation and record the named `sessionPermit` event
    /// for the cluster log (issue 738): `Unchanged` is not an event; every
    /// other outcome carries its state word and the peripheral detail.
    fn permit_reply(
        &mut self,
        peripheral_id: &str,
        outcome: PermitOutcome,
        reply: Sender<PermitOutcome>,
    ) {
        let peripheral = self
            .published_peripherals
            .get(peripheral_id)
            .map(|row| row.name.clone())
            .unwrap_or_else(|| peripheral_id.to_string());
        if let Some((state, reason)) = permit_log_event(&peripheral, &outcome) {
            self.log_event(
                ClusterLogKind::SessionPermit,
                self.own.name.clone(),
                Some(state),
                Some(&reason),
            );
        }
        let _ = reply.send(outcome);
    }

    /// CLU-07: one permit request at this member's own lane. Checked against
    /// the table and the quorum before anything is proposed: without quorum
    /// there is no permit (record only), and a permit is never granted to a
    /// non-owner or to a member that may not hold one. A valid permit already
    /// held is answered as is — one permit per peripheral, no second fence.
    fn request_permit(&mut self, peripheral_id: &str, reply: Sender<PermitOutcome>) {
        let now = self.uptime_ms();
        let epoch = self.epoch_at(now);
        let table = self.machine.membership();
        let derived = view(&table, &self.own.device_id, &self.last_heard, now);
        let Some(row) = table.peripherals.get(peripheral_id) else {
            self.permit_reply(
                peripheral_id,
                PermitOutcome::Refused(GrantRefusal::NotPermitted),
                reply,
            );
            return;
        };
        if row.owner_device_id != self.own.device_id {
            self.permit_reply(
                peripheral_id,
                PermitOutcome::Refused(GrantRefusal::NotPermitted),
                reply,
            );
            return;
        }
        if !derived.held {
            self.permit_reply(
                peripheral_id,
                PermitOutcome::Refused(GrantRefusal::NoQuorum),
                reply,
            );
            return;
        }
        let own_kind = table
            .members
            .get(&self.own.device_id)
            .map(MemberRow::kind)
            .unwrap_or(MemberKind::Standard);
        if !may_hold_permit(derived.own_role, own_kind, derived.quorum.members) {
            self.permit_reply(
                peripheral_id,
                PermitOutcome::Refused(GrantRefusal::NotPermitted),
                reply,
            );
            return;
        }
        if let Some(permit) = row.active_permit.as_ref().filter(|permit| {
            permit.holder_device_id == self.own.device_id
                && permit.is_valid_at(epoch)
                && self.lapsed_permits.get(peripheral_id) != Some(&permit.fence)
        }) {
            self.permit_reply(peripheral_id, PermitOutcome::Granted(permit.clone()), reply);
            return;
        }
        self.permit_waiters.insert(
            peripheral_id.to_string(),
            PermitWaiter {
                op: PermitOp::Request,
                queued_at_ms: now,
                fence: 0,
                expires_at_ms: 0,
                reply,
            },
        );
        self.queue(SessionRequest::PermitRequest {
            peripheral_id: peripheral_id.to_string(),
            owner_device_id: self.own.device_id.clone(),
            requested_at_ms: epoch,
        });
    }

    /// CLU-07: one renewal at this member's own lane — renewed only while
    /// values change, and only on a quorum acknowledgement; a renewal that
    /// cannot reach the quorum is a failed renewal.
    fn renew_permit(
        &mut self,
        peripheral_id: &str,
        values_changed: bool,
        reply: Sender<PermitOutcome>,
    ) {
        if !values_changed {
            self.permit_reply(peripheral_id, PermitOutcome::Unchanged, reply);
            return;
        }
        let now = self.uptime_ms();
        let epoch = self.epoch_at(now);
        let table = self.machine.membership();
        let derived = view(&table, &self.own.device_id, &self.last_heard, now);
        let Some(permit) = table
            .active_permit(peripheral_id)
            .cloned()
            .filter(|permit| {
                permit.holder_device_id == self.own.device_id && permit.is_valid_at(epoch)
            })
        else {
            self.permit_reply(peripheral_id, PermitOutcome::NoPermit, reply);
            return;
        };
        if !derived.held || self.lapsed_permits.get(peripheral_id) == Some(&permit.fence) {
            // A renewal that cannot reach the quorum is a failed renewal; a
            // permit that lapsed with the quorum loss has nothing to renew.
            self.permit_reply(
                peripheral_id,
                PermitOutcome::FailedRenewal("no quorum".to_string()),
                reply,
            );
            return;
        }
        self.permit_waiters.insert(
            peripheral_id.to_string(),
            PermitWaiter {
                op: PermitOp::Renew,
                queued_at_ms: now,
                fence: permit.fence,
                expires_at_ms: permit.expires_at_ms,
                reply,
            },
        );
        self.queue(SessionRequest::PermitRenew {
            peripheral_id: peripheral_id.to_string(),
            owner_device_id: self.own.device_id.clone(),
            at_ms: epoch,
            values_changed: true,
        });
    }

    /// CLU-07: the owner releases its permit when it stops writing. Nothing
    /// held, nothing to release: the answer is `Released` at once.
    fn release_permit(&mut self, peripheral_id: &str, reply: Sender<PermitOutcome>) {
        let now = self.uptime_ms();
        let table = self.machine.membership();
        let held = table
            .active_permit(peripheral_id)
            .is_some_and(|permit| permit.holder_device_id == self.own.device_id);
        if !held {
            self.permit_reply(peripheral_id, PermitOutcome::Released, reply);
            return;
        }
        self.permit_waiters.insert(
            peripheral_id.to_string(),
            PermitWaiter {
                op: PermitOp::Release,
                queued_at_ms: now,
                fence: 0,
                expires_at_ms: 0,
                reply,
            },
        );
        self.queue(SessionRequest::PermitRelease {
            peripheral_id: peripheral_id.to_string(),
            owner_device_id: self.own.device_id.clone(),
        });
    }

    /// CLU-16: publish one reading of a peripheral this member owns: the
    /// owner receipt timestamp travels unchanged and every linked peer gets
    /// one `SessMsg { kind: "reading" }`. A reading for a peripheral this
    /// member does not own is dropped — one radio writer per peripheral.
    fn publish_reading(&mut self, reading: &ProxiedReading) {
        let table = self.machine.membership();
        let owns = table
            .peripherals
            .get(&reading.peripheral_id)
            .is_some_and(|row| row.owner_device_id == self.own.device_id);
        if !owns {
            return;
        }
        let mut wire = ReadingWire::of(reading);
        wire.via_device_id = self.own.device_id.clone();
        self.own_readings.insert(
            (wire.peripheral_id.clone(), wire.metric.clone()),
            wire.clone().into_reading(),
        );
        let Ok(payload) = serde_json::to_vec(&wire) else {
            return;
        };
        for peer in self.outbound.link_ids() {
            let _ = self
                .outbound
                .send_message(&peer, SessKind::Reading, &payload);
        }
    }

    /// CLU-16: the latest own readings go to a peer whose link just came up
    /// (a joiner sees the live stream without waiting for the next sample).
    fn resend_readings(&self, peer: &str) {
        for reading in self.own_readings.values() {
            let wire = ReadingWire::of(reading);
            if let Ok(payload) = serde_json::to_vec(&wire) {
                let _ = self
                    .outbound
                    .send_message(peer, SessKind::Reading, &payload);
            }
        }
    }

    /// CLU-16: one reading arrived from its owner `from`: stored with the
    /// local receipt instant so the consumer marks the stream stale after
    /// `PROXY_STALE_MS` (LIVE-06). Only the peripheral's owner may publish
    /// its stream; anything else is dropped.
    fn on_reading(&mut self, from: &str, bytes: &[u8]) {
        let table = self.machine.membership();
        let Some(reading) = parse_reading_wire(from, &self.own.device_id, &table, bytes) else {
            return;
        };
        let received_epoch_ms = self.epoch_at(self.uptime_ms());
        self.proxied_readings.insert(
            (reading.peripheral_id.clone(), reading.metric.clone()),
            ProxiedReadingEntry {
                reading,
                received_epoch_ms,
            },
        );
    }

    /// CLU-16 (issue 734): one routed command arrived for a peripheral this
    /// member owns. The door verdict stays here: not the owner or no quorum is
    /// refused at once; an accepted command waits for a valid permit (asking
    /// for one on demand), is handed to the shell sink, and the acknowledgement
    /// follows the trainer's write (`complete_command`). No sink means no
    /// write, so the ack is `WriteFailed`, never `Allowed`.
    fn on_command(&mut self, from: &str, bytes: &[u8]) {
        let Some(command) = parse_command_wire(bytes) else {
            return;
        };
        let now = self.uptime_ms();
        let table = self.machine.membership();
        let Some(owner) = table
            .peripherals
            .get(&command.peripheral_id)
            .map(|row| row.owner_device_id.clone())
        else {
            self.ack_command(from, &command, command.fence, WriteVerdict::NotOwner);
            return;
        };
        if owner != self.own.device_id {
            self.ack_command(from, &command, command.fence, WriteVerdict::NotOwner);
            return;
        }
        let derived = view(&table, &self.own.device_id, &self.last_heard, now);
        if !derived.held {
            self.ack_command(from, &command, command.fence, WriteVerdict::NoPermit);
            return;
        }
        let epoch = self.epoch_at(now);
        let active = table
            .active_permit(&command.peripheral_id)
            .cloned()
            .filter(|permit| {
                permit.holder_device_id == self.own.device_id
                    && permit.is_valid_at(epoch)
                    && self.lapsed_permits.get(&command.peripheral_id) != Some(&permit.fence)
            });
        if let Some(permit) = active {
            if command.fence != 0 && command.fence != permit.fence {
                self.ack_command(from, &command, permit.fence, WriteVerdict::FenceMismatch);
                return;
            }
            self.proceed_command(from, command, permit.fence, now);
            return;
        }
        // No valid permit: ask on demand (CLU-07), sharing one pending request
        // per peripheral across the commands waiting on it.
        let peripheral_id = command.peripheral_id.clone();
        self.awaiting_permit.push(PendingCommand {
            command,
            from: from.to_string(),
            received_ms: now,
        });
        self.ensure_command_permit(&peripheral_id);
    }

    /// Request one on-demand permit for the routed commands waiting on
    /// `peripheral_id`, unless a request for it is already pending.
    fn ensure_command_permit(&mut self, peripheral_id: &str) {
        if self.command_permits.contains_key(peripheral_id) {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.request_permit(peripheral_id, tx);
        self.command_permits.insert(peripheral_id.to_string(), rx);
    }

    /// Hand one accepted routed command to the owner's shell sink under
    /// `fence`; the ack waits for `complete_command`.
    fn proceed_command(&mut self, from: &str, command: SessionCommand, fence: u64, now: i64) {
        let sink = self
            .command_sink
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        let Some(sink) = sink else {
            self.ack_command(from, &command, fence, WriteVerdict::WriteFailed);
            return;
        };
        self.pending_writes.insert(
            command.command_id.clone(),
            PendingWrite {
                command: command.clone(),
                from: from.to_string(),
                fence,
                since_ms: now,
            },
        );
        sink.command(&command, fence);
    }

    /// Send the owner's acknowledgement of one command and, when it is not
    /// `Allowed`, record the refusal in the cluster log.
    fn ack_command(&self, to: &str, command: &SessionCommand, fence: u64, verdict: WriteVerdict) {
        let at_ms = self.epoch_at(self.uptime_ms());
        let ack = AckWire {
            command_id: command.command_id.clone(),
            peripheral_id: command.peripheral_id.clone(),
            owner_device_id: self.own.device_id.clone(),
            fence,
            verdict: verdict.word().to_string(),
            at_ms,
        };
        if verdict != WriteVerdict::Allowed {
            self.log_event_full(
                ClusterLogKind::CommandRefused,
                self.display_name(&self.own.device_id),
                Some(command.action.as_str()),
                Some(&format!(
                    "verdict={} cmd={}",
                    verdict.word(),
                    command.command_id
                )),
            );
        }
        if let Ok(payload) = serde_json::to_vec(&ack) {
            let _ = self.outbound.send_message(to, SessKind::Ack, &payload);
        }
    }

    /// CLU-16 (issue 734): the owner's shell reported the trainer write of one
    /// accepted routed command: the ack follows it (`Allowed` on a completed
    /// write, `WriteFailed` otherwise).
    fn complete_command(&mut self, command_id: &str, wrote: bool) {
        let Some(write) = self.pending_writes.remove(command_id) else {
            return;
        };
        if wrote {
            self.log_event_full(
                ClusterLogKind::CommandWritten,
                self.display_name(&self.own.device_id),
                Some(write.command.action.as_str()),
                Some(&format!(
                    "value={} fence={} cmd={}",
                    write.command.value.unwrap_or(0),
                    write.fence,
                    command_id
                )),
            );
        }
        let verdict = if wrote {
            WriteVerdict::Allowed
        } else {
            WriteVerdict::WriteFailed
        };
        self.ack_command(&write.from, &write.command, write.fence, verdict);
    }

    /// Poll the permit outcomes, the pending write budget and the permit
    /// safety budget of the routed commands (CLU-16, issue 734).
    fn poll_pending_commands(&mut self) {
        let now = self.uptime_ms();
        let peripherals: Vec<String> = self.command_permits.keys().cloned().collect();
        for peripheral_id in peripherals {
            let outcome = match self
                .command_permits
                .get(&peripheral_id)
                .map(Receiver::try_recv)
            {
                Some(Ok(outcome)) => Some(outcome),
                Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                    Some(PermitOutcome::NoPermit)
                }
                Some(Err(std::sync::mpsc::TryRecvError::Empty)) | None => None,
            };
            let Some(outcome) = outcome else {
                continue;
            };
            self.command_permits.remove(&peripheral_id);
            let (matching, rest): (Vec<PendingCommand>, Vec<PendingCommand>) = self
                .awaiting_permit
                .drain(..)
                .partition(|pending| pending.command.peripheral_id == peripheral_id);
            self.awaiting_permit = rest;
            match outcome {
                PermitOutcome::Granted(permit) => {
                    for pending in matching {
                        if pending.command.fence != 0 && pending.command.fence != permit.fence {
                            self.ack_command(
                                &pending.from,
                                &pending.command,
                                permit.fence,
                                WriteVerdict::FenceMismatch,
                            );
                        } else {
                            self.proceed_command(&pending.from, pending.command, permit.fence, now);
                        }
                    }
                }
                _ => {
                    for pending in matching {
                        let fence = pending.command.fence;
                        self.ack_command(
                            &pending.from,
                            &pending.command,
                            fence,
                            WriteVerdict::NoPermit,
                        );
                    }
                }
            }
        }
        // A permit request that never answers fails the waiting commands.
        let stale_budget = PERMIT_WAIT_MS + 1_000;
        let (expired, kept): (Vec<PendingCommand>, Vec<PendingCommand>) = self
            .awaiting_permit
            .drain(..)
            .partition(|pending| now - pending.received_ms >= stale_budget);
        self.awaiting_permit = kept;
        for pending in expired {
            let fence = pending.command.fence;
            self.ack_command(
                &pending.from,
                &pending.command,
                fence,
                WriteVerdict::NoPermit,
            );
        }
        // A command accepted under a permit whose trainer write never answered
        // inside the budget is acknowledged `WriteFailed`.
        let timed_out: Vec<String> = self
            .pending_writes
            .iter()
            .filter(|(_, write)| now - write.since_ms >= COMMAND_WRITE_TIMEOUT_MS)
            .map(|(id, _)| id.clone())
            .collect();
        for command_id in timed_out {
            if let Some(write) = self.pending_writes.remove(&command_id) {
                self.ack_command(
                    &write.from,
                    &write.command,
                    write.fence,
                    WriteVerdict::WriteFailed,
                );
            }
        }
    }

    /// CLU-16: the owner's acknowledgement came back to this controller:
    /// recorded for `command_acks()` (bounded, oldest first) and logged.
    fn on_ack(&mut self, from: &str, bytes: &[u8]) {
        if let Some(ack) = parse_ack_wire(from, bytes) {
            let name = self.display_name(&ack.owner_device_id);
            let sent = self.command_sent_at.remove(&ack.command_id);
            if ack.verdict == WriteVerdict::Allowed {
                let rtt = sent
                    .map(|at| self.uptime_ms().saturating_sub(at))
                    .unwrap_or(0);
                self.log_event_full(
                    ClusterLogKind::CommandAcked,
                    name,
                    Some("set_target"),
                    Some(&format!(
                        "fence={} cmd={} ms={rtt}",
                        ack.fence, ack.command_id
                    )),
                );
            } else {
                self.log_event_full(
                    ClusterLogKind::CommandRefused,
                    name,
                    Some("set_target"),
                    Some(&format!(
                        "verdict={} cmd={}",
                        ack.verdict.word(),
                        ack.command_id
                    )),
                );
            }
            self.record_ack(ack);
        }
    }

    /// Keep the last `COMMAND_ACK_LIMIT` acknowledgements, oldest first.
    fn record_ack(&mut self, ack: SessionCommandAck) {
        self.command_acks.push_back(ack);
        while self.command_acks.len() > COMMAND_ACK_LIMIT {
            self.command_acks.pop_front();
        }
    }

    /// CLU-16: route one command — to the owner of the peripheral over
    /// `SessMsg { kind: "command" }`, or at this member's own door with an
    /// immediate local acknowledgement.
    fn send_command(&mut self, command: &SessionCommand) {
        let table = self.machine.membership();
        let owner = table
            .peripherals
            .get(&command.peripheral_id)
            .map(|row| row.owner_device_id.clone());
        let Some(owner) = owner else {
            self.log_event_full(
                ClusterLogKind::CommandRefused,
                self.display_name(&self.own.device_id),
                Some(command.action.as_str()),
                Some(&format!("verdict=not_owner cmd={}", command.command_id)),
            );
            let at_ms = self.epoch_at(self.uptime_ms());
            self.record_ack(SessionCommandAck {
                command_id: command.command_id.clone(),
                peripheral_id: command.peripheral_id.clone(),
                owner_device_id: String::new(),
                fence: command.fence,
                verdict: WriteVerdict::NotOwner,
                at_ms,
            });
            return;
        };
        self.command_sent_at
            .insert(command.command_id.clone(), self.uptime_ms());
        self.log_event_full(
            ClusterLogKind::CommandSent,
            self.display_name(&owner),
            Some(command.action.as_str()),
            Some(&format!(
                "value={} fence={} cmd={}",
                command.value.unwrap_or(0),
                command.fence,
                command.command_id
            )),
        );
        if owner == self.own.device_id {
            let verdict = self.owner_verdict(command);
            let at_ms = self.epoch_at(self.uptime_ms());
            self.record_ack(SessionCommandAck {
                command_id: command.command_id.clone(),
                peripheral_id: command.peripheral_id.clone(),
                owner_device_id: owner,
                fence: command.fence,
                verdict,
                at_ms,
            });
            return;
        }
        let wire = CommandWire::of(command, &self.own.device_id);
        if let Ok(payload) = serde_json::to_vec(&wire) {
            let _ = self
                .outbound
                .send_message(&owner, SessKind::Command, &payload);
        }
    }

    /// The verdict at this member's owner door for a command at the lane's
    /// clock (CLU-07, §8.7.3 invariant 2): only the owner, only a valid
    /// permit at the current fence and only with a quorum held — without
    /// quorum every permit lapses, so nothing is allowed.
    fn owner_verdict(&self, command: &SessionCommand) -> WriteVerdict {
        let now = self.uptime_ms();
        let epoch = self.epoch_at(now);
        let table = self.machine.membership();
        let derived = view(&table, &self.own.device_id, &self.last_heard, now);
        let mut verdict = table.write_verdict(
            &command.peripheral_id,
            &self.own.device_id,
            command.fence,
            epoch,
        );
        if verdict == WriteVerdict::Allowed
            && (!derived.held
                || table
                    .active_permit(&command.peripheral_id)
                    .is_some_and(|permit| {
                        self.lapsed_permits.get(&command.peripheral_id) == Some(&permit.fence)
                    }))
        {
            verdict = WriteVerdict::NoPermit;
        }
        verdict
    }

    /// CLU-07, §8.7.3 invariant 2: one command at this owner's door. The
    /// verdict is the domain rule over the committed permit row at the lane's
    /// clock; without quorum every permit lapses, so nothing is allowed.
    fn answer_command(&mut self, command: &SessionCommand, reply: Sender<WriteVerdict>) {
        let verdict = self.owner_verdict(command);
        let _ = reply.send(verdict);
    }

    /// Answer the permit operations whose entry committed: the table is the
    /// evidence (the grant row of this owner, the moved expiry at the same
    /// fence, the cleared row), or the wait budget of `PERMIT_WAIT_MS` ran
    /// out (CLU-07).
    fn resolve_permits(&mut self, table: &MembershipTable, now: i64, derived: &MembershipView) {
        let ids: Vec<String> = self.permit_waiters.keys().cloned().collect();
        for peripheral_id in ids {
            let Some(waiter) = self.permit_waiters.get(&peripheral_id) else {
                continue;
            };
            let permit = table.active_permit(&peripheral_id).cloned();
            let held_by_own = permit
                .as_ref()
                .is_some_and(|permit| permit.holder_device_id == self.own.device_id);
            let outcome = match waiter.op {
                PermitOp::Request => permit
                    .filter(|permit| {
                        held_by_own
                            && self.lapsed_permits.get(&peripheral_id) != Some(&permit.fence)
                    })
                    .map(PermitOutcome::Granted),
                PermitOp::Renew => match permit {
                    Some(permit)
                        if held_by_own
                            && permit.fence == waiter.fence
                            && permit.expires_at_ms > waiter.expires_at_ms =>
                    {
                        Some(PermitOutcome::Renewed(permit))
                    }
                    Some(permit) if held_by_own && permit.fence == waiter.fence => None,
                    _ => Some(PermitOutcome::NoPermit),
                },
                PermitOp::Release => (!held_by_own).then_some(PermitOutcome::Released),
            };
            let outcome = outcome.or_else(|| {
                if now - waiter.queued_at_ms < PERMIT_WAIT_MS {
                    return None;
                }
                Some(match waiter.op {
                    PermitOp::Request => {
                        PermitOutcome::Failed("no permit grant committed".to_string())
                    }
                    PermitOp::Renew => {
                        PermitOutcome::FailedRenewal("no quorum acknowledgement".to_string())
                    }
                    PermitOp::Release => {
                        PermitOutcome::Failed("no release entry committed".to_string())
                    }
                })
            });
            // Without quorum a pending renewal has failed whatever the budget:
            // the owner stops writing on this tick (CLU-07, STOP_WRITES_MS).
            if outcome.is_none()
                && waiter.op == PermitOp::Renew
                && !derived.held
                && now - waiter.queued_at_ms >= sb_domain::cluster_session::STOP_WRITES_MS
            {
                if let Some(waiter) = self.permit_waiters.remove(&peripheral_id) {
                    self.permit_reply(
                        &peripheral_id,
                        PermitOutcome::FailedRenewal("no quorum".to_string()),
                        waiter.reply,
                    );
                }
                continue;
            }
            if let Some(outcome) = outcome
                && let Some(waiter) = self.permit_waiters.remove(&peripheral_id)
            {
                self.permit_reply(&peripheral_id, outcome, waiter.reply);
            }
        }
    }

    /// CLU-07: the leader grants the pending permit requests of the table at
    /// the next fence — the grant entry's log index. Without quorum nothing
    /// is granted; a holder that may not hold a permit is left to the state
    /// machine, which refuses its grant.
    fn grant_pending_permits(
        &mut self,
        table: &MembershipTable,
        derived: &MembershipView,
        epoch: i64,
    ) {
        if !derived.held {
            return;
        }
        for (peripheral_id, pending) in &table.pending_permits {
            let authority = table.grant_authority(&pending.owner_device_id, derived.held);
            if !may_hold_permit(authority.role, authority.kind, authority.members) {
                continue;
            }
            let key = format!("permit_grant:{peripheral_id}");
            if self.pending.iter().any(|entry| entry.key == key) || self.in_flight.contains(&key) {
                continue;
            }
            self.queue(SessionRequest::PermitGrant {
                peripheral_id: peripheral_id.clone(),
                owner_device_id: pending.owner_device_id.clone(),
                issued_at_ms: epoch,
            });
        }
    }

    /// CLU-07: a permit whose validity window passed leaves the table through
    /// one `PermitExpire` entry, so the expiry is in the log on every member.
    fn expire_lapsed_permits(&mut self, table: &MembershipTable, epoch: i64) {
        for (peripheral_id, holder) in table.expired_permits(epoch) {
            let key = format!("permit_expire:{peripheral_id}");
            if self.pending.iter().any(|entry| entry.key == key) || self.in_flight.contains(&key) {
                continue;
            }
            self.queue(SessionRequest::PermitExpire {
                peripheral_id: peripheral_id.clone(),
                owner_device_id: holder,
                at_ms: epoch,
            });
        }
    }

    /// CLU-06/CLU-07: on quorum loss every permit lapses. The row keeps its
    /// window in the log until the expiry entry commits, so the lane remembers
    /// the fence that lapsed: the gate stays closed and only a fresh grant —
    /// a new fence — reopens the write.
    fn note_permit_lapse(&mut self, table: &MembershipTable, derived: &MembershipView) {
        if !derived.held {
            for row in table.peripherals.values() {
                if let Some(permit) = row.active_permit.as_ref() {
                    self.lapsed_permits
                        .insert(row.peripheral_id.clone(), permit.fence);
                }
            }
            return;
        }
        self.lapsed_permits.retain(|peripheral_id, fence| {
            table
                .active_permit(peripheral_id)
                .is_some_and(|permit| permit.fence == *fence)
        });
    }

    /// Derive the write gates of this member for the tick (CLU-07) and stamp
    /// the instant a gate fell to not allowed (a failed renewal, quorum loss,
    /// expiry, release or a lost ownership claim).
    fn update_write_gates(
        &mut self,
        table: &MembershipTable,
        derived: &MembershipView,
        epoch: i64,
    ) -> Vec<PeripheralWriteGate> {
        self.note_permit_lapse(table, derived);
        let claimed: BTreeSet<String> = self.published_peripherals.keys().cloned().collect();
        let mut gates = write_gates_of(table, derived, &self.own.device_id, &claimed, epoch);
        for gate in &mut gates {
            // A permit that lapsed with a quorum loss is no permit: the row is
            // the old fence until the expiry or a fresh grant replaces it.
            if let Some(fence) = gate.fence
                && self.lapsed_permits.get(&gate.peripheral_id) == Some(&fence)
            {
                gate.verdict = WriteVerdict::NoPermit;
                gate.fence = None;
                gate.expires_at_ms = None;
            }
            let was_allowed = self
                .gate_allowed
                .get(&gate.peripheral_id)
                .copied()
                .unwrap_or(false);
            let allowed = gate.allowed();
            if was_allowed && !allowed {
                self.gate_stopped.insert(gate.peripheral_id.clone(), epoch);
            }
            if allowed {
                self.gate_stopped.remove(&gate.peripheral_id);
            }
            self.gate_allowed
                .insert(gate.peripheral_id.clone(), allowed);
            gate.stopped_at_ms = self.gate_stopped.get(&gate.peripheral_id).copied();
        }
        gates
    }

    /// Spawn one proposal of the synchronous handle: `client_write` on the
    /// leader, the answer travels back over the reply channel.
    fn spawn_propose(&self, request: SessionRequest, reply: Sender<ProposeOutcome>) {
        let raft = self.raft.clone();
        let outbound = self.outbound.clone();
        let leader_device = self.leader_device();
        tokio::spawn(async move {
            let outcome =
                match propose_one(&raft, &outbound, leader_device.as_deref(), request).await {
                    Ok(response) => ProposeOutcome::Committed(response),
                    Err(error) => ProposeOutcome::Failed(error),
                };
            let _ = reply.send(outcome);
        });
    }

    /// The device id of the current Raft leader (the `BasicNode.addr` of the
    /// leader's node id), `None` while there is none.
    fn leader_device(&self) -> Option<String> {
        let metrics = self.raft.metrics().borrow_watched().clone();
        metrics.current_leader.and_then(|leader| {
            metrics
                .membership_config
                .membership()
                .get_node(&leader)
                .map(|node| node.addr.clone())
        })
    }

    /// The fast tick: publish what the table says, propose the leader-change
    /// entry when this member leads in a new term and call an election when
    /// the preferred candidate ladder is due.
    async fn tick(&mut self) {
        let metrics = self.raft.metrics().borrow_watched().clone();
        self.publish(&metrics);
        self.gossip();
        let now = self.uptime_ms();
        // Answer the permit operations whose log entry committed (CLU-07).
        let table = self.machine.membership();
        let derived = view(&table, &self.own.device_id, &self.last_heard, now);
        self.resolve_permits(&table, now, &derived);
        self.poll_pending_commands();
        // The last instant the leader's heartbeat was on time: the three-beat
        // loss window of CLU-11 counts from here.
        if self.leader_heard_now(&metrics, now) {
            self.leader_seen_ms = Some(now);
        }
        if metrics.current_leader == Some(self.own_node) && !self.left {
            self.no_leader_since = None;
            if self.leader_term != Some(metrics.current_term) {
                self.leader_term = Some(metrics.current_term);
                let table = self.machine.membership();
                // The basis of §8.7.1 rule 10 is kept only while the same
                // member holds the fence: a fresh election is a weight election.
                let basis = if table.main_device_id.as_deref() == Some(self.own.device_id.as_str())
                {
                    table.basis.unwrap_or(LeaderBasis::WeightElection)
                } else {
                    LeaderBasis::WeightElection
                };
                self.queue(SessionRequest::Leader {
                    device_id: self.own.device_id.clone(),
                    basis,
                    at_ms: self.epoch_at(self.uptime_ms()),
                });
            }
        } else {
            self.maybe_trigger_election(&metrics);
        }
    }

    /// The slow tick: form the group, propose the queued entries, reconcile
    /// the openraft membership against the voter plan and evaluate the
    /// owner-loss fallback (Q22 = b).
    async fn drive(&mut self) {
        self.form_if_creator().await;
        let metrics = self.raft.metrics().borrow_watched().clone();
        let leader = metrics.current_leader == Some(self.own_node);
        let now = self.uptime_ms();
        self.publish_reach(now);
        if leader {
            let table = self.machine.membership();
            let main = table.main_device_id.clone();
            // A member that left cleanly never designates a successor, but it
            // still reconciles the membership it is handing over (the pair's
            // single voter moving to the survivor, §8.7.2 clean-leave row).
            if !self.left
                && main.as_deref() == Some(self.own.device_id.as_str())
                && !table.owns_any(&self.own.device_id)
                && table.an_owner_left()
                && table.basis != Some(LeaderBasis::OwnerLossFallback)
                && let Some(holder) = fallback_holder(&table, &self.own.device_id)
            {
                self.queue(SessionRequest::Leader {
                    device_id: holder,
                    basis: LeaderBasis::OwnerLossFallback,
                    at_ms: self.epoch_at(now),
                });
            }
            self.spawn_reconcile(&table, &metrics);
            // CLU-07: grant the pending permit requests at the next fence and
            // put the expiry of a lapsed permit into the log.
            let derived = view(&table, &self.own.device_id, &self.last_heard, now);
            let epoch = self.epoch_at(now);
            self.grant_pending_permits(&table, &derived, epoch);
            self.expire_lapsed_permits(&table, epoch);
        }
        // CLU-09: the joiner asks for its snapshot; CLU-08/CLU-10: the Main
        // applies the pending events of the document in its order.
        self.request_snapshot();
        // CLU-08: the Main writes the session's ride id into the shared state
        // before it applies the events of the ride (one ride id on every
        // member, and the key of every shadow log).
        self.write_ride_id();
        self.apply_events();
        // CLU-10: the shadow log of the replicated stream, the Main's one
        // finalisation of a finished ride and the acknowledgement rule of the
        // control presses.
        self.record_shadow();
        self.finalise_main_log();
        self.resolve_actions();
        self.poll_pending_commands();
        self.spawn_pending(&metrics);
    }

    /// CLU-08: one ride id on every member — the Main writes the session's
    /// ride id (the `Ride` row of the membership table, created at Start) into
    /// the session words of the shared document.
    fn write_ride_id(&mut self) {
        if !self.joined || self.left {
            return;
        }
        if self.main_device().as_deref() != Some(self.own.device_id.as_str()) {
            return;
        }
        let Some(ride_id) = self.machine.membership().ride_id else {
            return;
        };
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        if doc.session(state::KEY_RIDE_ID).as_deref() != Some(ride_id.as_str()) {
            doc.put_session(state::KEY_RIDE_ID, &ride_id);
            // Issue 735: the phase word is per ride — a new ride never
            // inherits the previous ride's `finished`/`discarded` phase.
            doc.put_session(state::KEY_PHASE, state::PHASE_RUNNING);
        }
    }

    /// CLU-10: this member's shadow log of the replicated ride stream. Every
    /// applied event and every 1 Hz metric sample the document holds is
    /// recorded under the session's one ride id for the whole ride (not the
    /// document's 120 s metric window), so a failover loses nothing this
    /// member saw. A shadow log begins when the ride id lands in the document:
    /// a member that already holds ride rows then joined the ride mid-way and
    /// keeps a partial shadow (it never raises a conflict).
    fn record_shadow(&mut self) {
        if !self.joined || self.left {
            return;
        }
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let Some(ride_id) = doc.session(state::KEY_RIDE_ID) else {
            return;
        };
        let events = doc.events_for(&ride_id);
        let series: Vec<_> = doc
            .metric_series()
            .into_iter()
            .filter(|series| series.ride_id == ride_id)
            .collect();
        let mut changed = false;
        if self.shadow.as_ref().map(ShadowLog::ride_id) != Some(ride_id.as_str()) {
            let has_rows = events.iter().any(|event| event.applied) || !series.is_empty();
            self.shadow = Some(ShadowLog::new(ride_id.as_str(), !has_rows));
            changed = true;
        }
        if let Some(shadow) = self.shadow.as_mut() {
            for event in &events {
                changed |= shadow.record_event(event);
            }
            for series in &series {
                for (at_ms, value) in &series.samples {
                    changed |= shadow.record_metric(
                        &series.device_id,
                        &series.peripheral_id,
                        &series.metric,
                        *at_ms,
                        *value,
                    );
                }
            }
        }
        if changed && let Ok(mut guard) = self.shadow_shared.lock() {
            *guard = self.shadow.clone();
        }
    }

    /// CLU-10: the Main finalises the ride once from its own log. When the
    /// ride reached its end (the applied `stop` / `end ride` event set the
    /// finished phase) it writes the one finalisation record into the shared
    /// state — the ride id, the digest of its shadow log and the log's row
    /// count — once per ride: a second end never overwrites it (DATA-02).
    fn finalise_main_log(&mut self) {
        if !self.joined || self.left {
            return;
        }
        if self.main_device().as_deref() != Some(self.own.device_id.as_str()) {
            return;
        }
        let epoch = self.epoch_at(self.uptime_ms());
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let Some(ride_id) = doc.session(state::KEY_RIDE_ID) else {
            return;
        };
        if doc.session(state::KEY_PHASE).as_deref() != Some(state::PHASE_FINISHED) {
            return;
        }
        if doc.session(state::KEY_FINALISED_RIDE).as_deref() == Some(ride_id.as_str()) {
            return;
        }
        let Some(shadow) = self.shadow.as_ref().filter(|log| log.ride_id() == ride_id) else {
            return;
        };
        let digest = shadow.digest();
        let rows = shadow.len();
        doc.put_session(state::KEY_FINALISED_RIDE, &ride_id);
        doc.put_session(state::KEY_FINALISED_DIGEST, &digest);
        doc.put_session(state::KEY_FINALISED_ROWS, &rows.to_string());
        doc.put_session(state::KEY_FINALISED_AT, &epoch.to_string());
    }

    /// CLU-10: the acknowledgement rule. A control pressed on this member is
    /// an event with a fresh unique id (queued as soon as the document is
    /// live); nothing is applied locally before the Main's applied mark —
    /// the control stays pending until the mark reaches this member and ends
    /// `Applied`. Still unacknowledged after `ACTION_ACK_TIMEOUT_MS` (≈ 5 s)
    /// the wait ends `NotApplied`: one quiet `not applied` notice and the
    /// screen stays as it was.
    fn resolve_actions(&mut self) {
        let epoch = self.epoch_at(self.uptime_ms());
        for pending in self.pending_actions.iter_mut() {
            if !pending.queued
                && self.joined
                && let Some(doc) = self.doc.as_ref()
            {
                let ride_id = doc.session(state::KEY_RIDE_ID).unwrap_or_default();
                doc.submit_event(
                    &pending.wait.id,
                    pending.wait.action,
                    pending.wait.requested_at_ms,
                    &ride_id,
                );
                pending.queued = true;
            }
        }
        let applied: Vec<String> = match self.doc.as_ref().filter(|_| self.joined) {
            Some(doc) => doc
                .events()
                .into_iter()
                .filter(|event| event.applied)
                .map(|event| event.id)
                .collect(),
            None => Vec::new(),
        };
        let mut resolved: Vec<(usize, ActionOutcome)> = Vec::new();
        for (index, pending) in self.pending_actions.iter().enumerate() {
            let acknowledged = applied.contains(&pending.wait.id);
            match pending.wait.state(epoch, acknowledged) {
                AckState::Pending => {}
                AckState::Acknowledged => resolved.push((
                    index,
                    ActionOutcome::Applied {
                        id: pending.wait.id.clone(),
                    },
                )),
                AckState::NotApplied => resolved.push((
                    index,
                    ActionOutcome::NotApplied {
                        id: pending.wait.id.clone(),
                    },
                )),
            }
        }
        let mut not_applied = false;
        for (index, outcome) in resolved.into_iter().rev() {
            not_applied |= matches!(outcome, ActionOutcome::NotApplied { .. });
            let pending = self.pending_actions.remove(index);
            let _ = pending.reply.send(outcome);
        }
        if not_applied {
            // One quiet notice: the spinner stops and the screen stays as it
            // was (no optimistic apply, CLU-10).
            self.notice = Some(ClusterSessionNotice {
                kind: SessionNoticeKind::NotApplied,
                severity: NoticeSeverity::Info,
                at_ms: epoch,
            });
        }
    }

    /// CLU-10: finalise this member's ride once from the Main's log. The
    /// Main's one finalisation record lives in the shared state; the local
    /// shadow log is compared with it once — a disagreement answers
    /// `Conflict` (the record for the ride's connection log) and never
    /// merges the two logs.
    fn answer_finalise(&mut self, reply: Sender<FinaliseOutcome>) {
        let _ = reply.send(self.finalise_outcome());
    }

    fn finalise_outcome(&mut self) -> FinaliseOutcome {
        let epoch = self.epoch_at(self.uptime_ms());
        let Some(doc) = self.doc.as_ref().filter(|_| self.joined) else {
            return FinaliseOutcome::Pending;
        };
        let ride_id = doc.session(state::KEY_FINALISED_RIDE);
        let digest = doc.session(state::KEY_FINALISED_DIGEST);
        let rows = doc
            .session(state::KEY_FINALISED_ROWS)
            .and_then(|value| value.parse::<usize>().ok());
        let (Some(ride_id), Some(digest), Some(rows)) = (ride_id, digest, rows) else {
            return FinaliseOutcome::Pending;
        };
        let Some(shadow) = self.shadow.as_mut().filter(|log| log.ride_id() == ride_id) else {
            return FinaliseOutcome::Pending;
        };
        let local_digest = shadow.digest();
        let local_rows = shadow.len();
        let outcome = shadow.finalise_once(&digest, rows, epoch);
        if let Ok(mut guard) = self.shadow_shared.lock() {
            *guard = self.shadow.clone();
        }
        match outcome {
            ShadowOutcome::Agreed(finalised) => FinaliseOutcome::Agreed {
                ride_id: finalised.ride_id,
                digest: finalised.digest,
                rows: finalised.rows,
            },
            ShadowOutcome::Conflict(finalised) => FinaliseOutcome::Conflict {
                ride_id: finalised.ride_id,
                digest: finalised.digest,
                rows: finalised.rows,
                local_digest,
                local_rows,
            },
            ShadowOutcome::AlreadyFinalised(finalised) => FinaliseOutcome::AlreadyFinalised {
                ride_id: finalised.ride_id,
                digest: finalised.digest,
                rows: finalised.rows,
            },
        }
    }

    /// The creator initialises the group with itself once it knows a peer;
    /// every member queues the join rows it is missing afterwards.
    async fn form_if_creator(&mut self) {
        if !self.formed {
            match self.raft.is_initialized().await {
                Ok(true) => {
                    self.formed = true;
                    // Issue 670: the group of this member is formed.
                    self.log_event(
                        ClusterLogKind::SessionFormed,
                        self.own.name.clone(),
                        None,
                        None,
                    );
                }
                Ok(false) => {
                    let creator = self.creator;
                    let has_peer = self
                        .status
                        .lock()
                        .map(|status| !status.peers.is_empty())
                        .unwrap_or(false);
                    if creator && has_peer {
                        let own = openraft::BasicNode {
                            addr: self.own.device_id.clone(),
                        };
                        match self
                            .raft
                            .initialize(BTreeMap::from([(self.own_node, own)]))
                            .await
                        {
                            Ok(()) => {
                                self.formed = true;
                                // Issue 670: the creator formed the session group.
                                self.log_event(
                                    ClusterLogKind::SessionFormed,
                                    self.own.name.clone(),
                                    None,
                                    None,
                                );
                                self.join_requests.insert(self.own.device_id.clone());
                            }
                            Err(error) => set_error(
                                &self.status,
                                format!("session group initialize: {error}"),
                            ),
                        }
                    } else {
                        return;
                    }
                }
                Err(error) => {
                    set_error(&self.status, format!("session group state: {error}"));
                    return;
                }
            }
        }
        if self.creator {
            self.queue_joins();
        }
    }

    /// Reconcile the openraft membership with the voter plan of the table (the
    /// leader only, one reconciliation in flight at a time).
    fn spawn_reconcile(
        &mut self,
        table: &MembershipTable,
        metrics: &RaftMetrics<SessionTypeConfig>,
    ) {
        if self.in_flight.contains("reconcile") || table.members.is_empty() {
            return;
        }
        let now = self.uptime_ms();
        let live: BTreeSet<String> = table
            .members
            .keys()
            .filter(|id| {
                membership::presence_of(id, &self.own.device_id, &self.last_heard, now)
                    != Presence::Lost
            })
            .cloned()
            .collect();
        let plan = voter_plan(table, &live, session_node_id);
        let voters: BTreeSet<u64> = metrics.membership_config.membership().voter_ids().collect();
        let learners: BTreeSet<u64> = metrics
            .membership_config
            .membership()
            .non_write_voter_ids()
            .collect();
        let stale_learner = learners
            .iter()
            .any(|node| !plan.voters.contains(node) && !plan.learners.contains(node));
        let missing = plan
            .nodes()
            .iter()
            .any(|node| !voters.contains(node) && !learners.contains(node));
        if plan.voters == voters && !stale_learner && !missing {
            return;
        }
        let nodes: BTreeMap<u64, String> = table
            .members
            .keys()
            .map(|id| (session_node_id(id), id.clone()))
            .collect();
        self.in_flight.insert("reconcile".to_string());
        let raft = self.raft.clone();
        let events = self.events.clone();
        tokio::spawn(async move {
            let result = reconcile_membership(&raft, &plan, &nodes).await;
            let _ = events.send(LaneEvent::Reconciled { result });
        });
    }

    /// Spawn one proposal per queued entry that is not in flight yet.
    fn spawn_pending(&mut self, metrics: &RaftMetrics<SessionTypeConfig>) {
        if !self.formed {
            return;
        }
        let leader_device = metrics.current_leader.and_then(|leader| {
            metrics
                .membership_config
                .membership()
                .get_node(&leader)
                .map(|node| node.addr.clone())
        });
        let queued: Vec<(String, SessionRequest)> = self
            .pending
            .iter()
            .filter(|entry| !self.in_flight.contains(&entry.key))
            .map(|entry| (entry.key.clone(), entry.request.clone()))
            .collect();
        for (key, request) in queued {
            if self.membership_has(&request) {
                self.pending.retain(|entry| entry.key != key);
                continue;
            }
            self.in_flight.insert(key.clone());
            let raft = self.raft.clone();
            let outbound = self.outbound.clone();
            let events = self.events.clone();
            let leader = leader_device.clone();
            tokio::spawn(async move {
                let proposed = propose_one(&raft, &outbound, leader.as_deref(), request);
                let result = if key.starts_with("permit_") {
                    // A permit entry that cannot commit (no quorum) is a
                    // failed renewal / refused grant (CLU-07): it must not
                    // hang the caller past its wait budget.
                    match tokio::time::timeout(
                        Duration::from_millis(raft::SESSION_RPC_TIMEOUT_MS),
                        proposed,
                    )
                    .await
                    {
                        Ok(result) => result,
                        Err(_) => Err("no quorum acknowledgement".to_string()),
                    }
                } else {
                    proposed.await
                };
                match result {
                    Ok(_) => {
                        let _ = events.send(LaneEvent::Committed { key });
                    }
                    Err(error) => {
                        let _ = events.send(LaneEvent::Failed { key, error });
                    }
                }
            });
        }
    }

    /// Whether the table already holds what this entry would write (a
    /// re-queued join row of a member that is in the table).
    fn membership_has(&self, request: &SessionRequest) -> bool {
        let table = self.machine.membership();
        match request {
            SessionRequest::Join { member, .. } => table.members.contains_key(&member.device_id),
            SessionRequest::Leave { device_id } => !table.members.contains_key(device_id),
            SessionRequest::Ride { ride_id } => table.ride_id.as_deref() == Some(ride_id.as_str()),
            SessionRequest::Leader {
                device_id, basis, ..
            } => {
                table.main_device_id.as_deref() == Some(device_id.as_str())
                    && table.basis == Some(*basis)
                    && table.fence > 0
            }
            // The grant already applied: its pending request is consumed.
            SessionRequest::PermitGrant {
                peripheral_id,
                owner_device_id,
                ..
            } => table
                .pending_permit(peripheral_id)
                .is_none_or(|pending| pending.owner_device_id != *owner_device_id),
            // The permit already lapsed or was replaced: nothing to expire.
            SessionRequest::PermitExpire {
                peripheral_id,
                owner_device_id,
                ..
            } => table
                .active_permit(peripheral_id)
                .is_none_or(|permit| permit.holder_device_id != *owner_device_id),
            _ => false,
        }
    }

    /// Whether the leader's heartbeat is on time right now (presence
    /// `current`): the anchor of the three-beat loss window.
    fn leader_heard_now(&self, metrics: &RaftMetrics<SessionTypeConfig>, now: i64) -> bool {
        let Some(leader) = metrics.current_leader else {
            return false;
        };
        let Some(device) = metrics
            .membership_config
            .membership()
            .get_node(&leader)
            .map(|node| node.addr.clone())
        else {
            return false;
        };
        membership::presence_of(&device, &self.own.device_id, &self.last_heard, now)
            == Presence::Current
    }

    /// Whether a leader is present: openraft knows one and its heartbeat is
    /// not lost (three missed beats, `LEADER_LOST_MS`).
    fn leader_present(&self, metrics: &RaftMetrics<SessionTypeConfig>, now: i64) -> bool {
        let Some(leader) = metrics.current_leader else {
            return false;
        };
        let Some(device) = metrics
            .membership_config
            .membership()
            .get_node(&leader)
            .map(|node| node.addr.clone())
        else {
            return false;
        };
        membership::presence_of(&device, &self.own.device_id, &self.last_heard, now)
            != Presence::Lost
    }

    /// CLU-11's election ladder: while there is no leader and a majority of
    /// the set is alive, the preferred eligible candidate of the table calls
    /// an election at once, the next-ranked one beat later, the third two
    /// beats later. Learners never campaign (the pair rule's Mirror).
    fn maybe_trigger_election(&mut self, metrics: &RaftMetrics<SessionTypeConfig>) {
        if self.left {
            return;
        }
        let now = self.uptime_ms();
        if self.leader_present(metrics, now) {
            self.no_leader_since = None;
            return;
        }
        let since = match self.no_leader_since {
            Some(since) => since,
            None => {
                // The ladder starts when the leader's heartbeat missed three
                // beats (CLU-11, §8.7.5); a member that never saw a leader at
                // all starts counting from now.
                let since = self.leader_seen_ms.unwrap_or(now) + LEADER_LOST_MS;
                self.no_leader_since = Some(since);
                since
            }
        };
        let table = self.machine.membership();
        if table.members.is_empty() {
            return;
        }
        let voters: BTreeSet<u64> = metrics.membership_config.membership().voter_ids().collect();
        if !voters.contains(&self.own_node) {
            return;
        }
        let derived = view(&table, &self.own.device_id, &self.last_heard, now);
        if derived.alive < derived.quorum.quorum {
            return;
        }
        // The preferred live candidate of the table initiates: the ranking is
        // the domain's (§8.7.1 rule 3), a lost member cannot campaign and —
        // once any member publishes a measured reach (CS-07) — a member below
        // reach 2 is no candidate at all (rule 2, `no eligible Main`).
        let live: Vec<_> = membership::candidates(&table, "")
            .into_iter()
            .filter(|candidate| {
                membership::presence_of(
                    candidate.device_id.as_str(),
                    &self.own.device_id,
                    &self.last_heard,
                    now,
                ) != Presence::Lost
            })
            .collect();
        let measured = live
            .iter()
            .any(|candidate| candidate.reach != sb_domain::cluster_session::Reach::UNMEASURED);
        let eligible: Vec<_> = live
            .into_iter()
            .filter(|candidate| !measured || candidate.eligible())
            .collect();
        let ranked = sb_domain::cluster_session::rank_candidates(&eligible);
        let Some(rank) = ranked
            .iter()
            .position(|candidate| candidate.device_id.as_str() == self.own.device_id.as_str())
        else {
            return;
        };
        if now - since < election_delay_ms(rank) {
            return;
        }
        if self
            .last_trigger_ms
            .is_some_and(|at| now - at < ELECTION_TRIGGER_AGAIN_MS)
        {
            return;
        }
        self.last_trigger_ms = Some(now);
        let raft = self.raft.clone();
        tokio::spawn(async move {
            // Pre-vote first: a candidate that cannot win a quorum does not
            // bump the term of the group (NFR-53: no noise elections).
            let _ = raft.trigger().elect(true).await;
        });
    }

    /// The wired Mbps of the reach table: the Ethernet class when this
    /// member's own link is wired (the platform port exposes the class, not
    /// the OS link speed), `None` on the radio.
    fn wired_mbps(&self) -> Option<u32> {
        (self.transport == ClusterTransportKind::Wired).then_some(REACH_WIRED_MIN_MBPS)
    }

    /// Publish this member's own reach into the replicated table (CS-07,
    /// CLU-04): the measurement is recomputed every `SCORE_RECOMPUTE_MS` and
    /// the `Reach` entry is queued whenever the measured points differ from
    /// this member's row, so every member reads the same reach of every member.
    fn publish_reach(&mut self, now: i64) {
        if self.left {
            return;
        }
        // The wired row of the reach table is the Ethernet class of §8.7.1.
        let wired_mbps = self.wired_mbps();
        let Some(measured) = self.reach.recompute(now, wired_mbps) else {
            return;
        };
        let table = self.machine.membership();
        let Some(row) = table.members.get(&self.own.device_id) else {
            // No join row committed yet: the join carries reach 0 and the
            // measurement is queued on the first drive tick after it.
            return;
        };
        if row.reach_points != measured.points() {
            self.queue(SessionRequest::Reach {
                device_id: self.own.device_id.clone(),
                points: measured.points(),
            });
        }
    }

    /// §8.7.1 rule 9: every member's reach is measured and none is 2 or above.
    fn no_eligible_main(&self, table: &MembershipTable) -> bool {
        let candidates = membership::candidates(table, "");
        candidates
            .iter()
            .any(|candidate| candidate.reach != Reach::UNMEASURED)
            && !candidates
                .iter()
                .any(|candidate| candidate.reach.is_eligible())
    }

    /// CLU-19 amendment (issue 633): the 2 s recompute of every linked peer's
    /// cluster link meter through the level hysteresis; answers the debounced
    /// three-bar map the service publishes on the snapshot and the per-peer
    /// measurements the diagnostics export carries (issue 698, NFR-55
    /// exception).
    fn publish_link_levels(
        &mut self,
        now: i64,
    ) -> (BTreeMap<String, u8>, BTreeMap<String, PeerLinkMeasurement>) {
        let own = self.transport;
        let names: BTreeMap<String, String> = self
            .link_quality
            .keys()
            .map(|device_id| (device_id.clone(), self.display_name(device_id)))
            .collect();
        let mut levels = BTreeMap::new();
        let mut measurements = BTreeMap::new();
        for (device_id, quality) in self.link_quality.iter_mut() {
            let class = quality.link_transport(own);
            quality.meter.set_transport(class);
            if let Some(raw) = quality.meter.recompute_with(now, cluster_link_score) {
                quality.hysteresis.observe(raw);
            }
            let level = quality.hysteresis.level();
            levels.insert(device_id.clone(), level);
            measurements.insert(
                device_id.clone(),
                PeerLinkMeasurement {
                    peer_name: names.get(device_id).cloned().unwrap_or_default(),
                    peer_transport: quality.peer_transport,
                    link_class: class,
                    link_level: level,
                    window: quality.meter.window_stats(now),
                },
            );
        }
        (levels, measurements)
    }

    /// Derive and publish the session state of the table (CLU-03, CLU-06,
    /// CLU-11): role, presence, quorum of N, fence, inventory rows and the
    /// newest notice.
    fn publish(&mut self, metrics: &RaftMetrics<SessionTypeConfig>) {
        let now = self.uptime_ms();
        let table = self.machine.membership();
        let derived = view(&table, &self.own.device_id, &self.last_heard, now);
        let epoch = self.epoch_at(now);
        // CLU-09: the Main is the source of the session document; a member
        // that is not the Main is live only once the Main's snapshot applied
        // and shows `joining` until then.
        let own_is_main =
            !self.left && derived.main_device_id.as_deref() == Some(self.own.device_id.as_str());
        if own_is_main {
            self.joined = true;
            if self.doc.is_none() {
                self.doc = Some(SessionDocument::new(self.own_node));
            }
        }
        // Issue 676: the document this member holds is where a lane restarted
        // after a fault finds it again.
        if self.joined
            && let Ok(mut slot) = self.doc_shared.lock()
        {
            *slot = self.doc.clone();
        }
        // CLU-08: the drop rule of Q19/Q20 applied to the document view.
        let drop_rule = DropRule {
            is_main: own_is_main,
            now_ms: epoch,
            main_relay_ms: self.main_relay_epoch,
        };
        let reconnecting = self.joined && drop_rule.reconnecting();
        // Read the document out when it changed, or at most every drive tick
        // (the drop rule is also a matter of the clock).
        let version = self.doc.as_ref().map(SessionDocument::version);
        let due = self
            .view_at_ms
            .is_none_or(|at| now - at >= SESSION_LANE_DRIVE_MS as i64);
        if due || version != self.view_version {
            self.cached_view = match self.doc.as_ref() {
                Some(doc) if self.joined => doc.view(&self.own.device_id, &drop_rule),
                _ => SessionDocView::default(),
            };
            self.view_version = version;
            self.view_at_ms = Some(now);
        }
        self.cached_view.joined = self.joined;
        self.cached_view.reconnecting = reconnecting;
        if let Ok(mut guard) = self.view.lock() {
            *guard = self.cached_view.clone();
        }
        let own_role = if self.left {
            SessionRole::Lost
        } else if !self.joined {
            SessionRole::Joining
        } else {
            derived.own_role
        };
        let no_eligible = self.no_eligible_main(&table);
        let record_only_now = table.ride_id.is_some()
            && record_only(
                table
                    .peripherals
                    .values()
                    .map(|row| (row.kind.as_str(), row.capability.as_str())),
            );
        // Issue 670: the fence holder changed — the cluster log names the new
        // Main and the basis word of the change.
        let changed_main = (self.last_main != derived.main_device_id)
            .then(|| derived.main_device_id.clone())
            .flatten();
        if let Some(new_main) = changed_main.clone() {
            let basis = table.basis.unwrap_or(LeaderBasis::WeightElection);
            let name = self.display_name(&new_main);
            self.log_event(
                ClusterLogKind::LeaderChanged,
                name,
                None,
                Some(basis.word()),
            );
        }
        self.record_notice(&derived, epoch, no_eligible, record_only_now);
        // Issue 738: one `sessionMember` event per change of the live
        // membership set (the same presence rule as the voter plan); the
        // first observation logs each alive row as `joined`.
        let mut live_members: BTreeMap<String, bool> = BTreeMap::new();
        for row in table.members.values() {
            let alive =
                membership::presence_of(&row.device_id, &self.own.device_id, &self.last_heard, now)
                    != Presence::Lost;
            live_members.insert(row.device_id.clone(), alive);
        }
        let member_events = member_events(
            &derived,
            &live_members,
            &self.last_members,
            changed_main.as_deref(),
            |id| self.display_name(id),
        );
        // A row that left the table is dropped from the comparison set.
        self.last_members = live_members;
        for (name, state, reason) in member_events {
            self.log_event(
                ClusterLogKind::SessionMember,
                name,
                Some(state),
                Some(&reason),
            );
        }
        // CLU-16 / LIVE-06: the proxied readings held for other members'
        // peripherals, aged against the clock — an entry of a peripheral that
        // left the inventory is dropped; a stream older than `PROXY_STALE_MS`
        // leaves the fresh list and reads `stale` on its lease row.
        let own_id = self.own.device_id.clone();
        self.proxied_readings.retain(|(peripheral_id, _), _| {
            table
                .peripherals
                .get(peripheral_id)
                .is_some_and(|row| row.owner_device_id != own_id)
        });
        let proxied_live: Vec<ProxiedReading> = self
            .proxied_readings
            .values()
            .filter(|entry| !proxied_reading_stale(epoch - entry.received_epoch_ms))
            .map(|entry| entry.reading.clone())
            .collect();
        let gates = self.update_write_gates(&table, &derived, epoch);
        let (link_levels, link_measurements) = self.publish_link_levels(now);
        let own_session_id = self
            .status
            .lock()
            .map(|status| status.session_id.clone())
            .unwrap_or_default();
        let session_id = if table.session_id.is_empty() {
            own_session_id.clone()
        } else {
            table.session_id.clone()
        };
        let state = build_state(
            &table,
            &derived,
            &self.own.device_id,
            &session_id,
            own_role,
            StateExtras {
                reconnecting,
                notice: self.notice.clone(),
                proxied: &self.proxied_readings,
                now_epoch_ms: epoch,
            },
        );
        let Ok(mut status) = self.status.lock() else {
            return;
        };
        status.session_id = session_id;
        status.leader = metrics.current_leader;
        status.members = metrics.membership_config.membership().voter_ids().collect();
        status.joint = metrics
            .membership_config
            .membership()
            .get_joint_config()
            .len()
            > 1;
        status.learners = metrics
            .membership_config
            .membership()
            .non_write_voter_ids()
            .collect();
        status.role = own_role;
        status.fence = table.fence;
        status.main_device_id = derived.main_device_id.clone();
        status.reach = self.reach.reach();
        status.reach_measurements = Some(self.reach.measurements(now, self.wired_mbps()));
        status.reach_window = Some(self.reach.window_stats(now));
        status.link_levels = link_levels;
        status.link_measurements = link_measurements;
        status.quorum = Some(ClusterSessionQuorum {
            members: derived.quorum.members,
            quorum: derived.quorum.quorum,
            held: derived.held,
            pair: derived.quorum.pair,
        });
        status.write_gates = gates;
        status.proxied_readings = proxied_live;
        status.command_acks = self.command_acks.iter().cloned().collect();
        status.state = state;
    }

    /// The newest notice of the session (CLU-12): quorum loss and restoration
    /// take the rail first, then the record-only notice of CLU-15 (raised when
    /// the ride starts with no controllable trainer in the inventory, cleared
    /// without a click when one is published mid-ride), then a role or Main
    /// change, then the `no eligible Main` warning of §8.7.1 rule 9 (CS-07).
    /// The first published state raises no notice.
    fn record_notice(
        &mut self,
        view: &MembershipView,
        epoch_ms: i64,
        no_eligible: bool,
        record_only: bool,
    ) {
        let held_changed = self.last_held.map(|held| (held, view.held));
        let role_changed = self
            .last_role
            .is_some_and(|role| role != view.own_role || self.last_main != view.main_device_id);
        let eligibility_changed = self.last_no_eligible != Some(no_eligible);
        let entered_record_only = self.last_record_only == Some(false) && record_only;
        let left_record_only = self.last_record_only == Some(true) && !record_only;
        if let Some((was, now)) = held_changed
            && was != now
        {
            let kind = if now {
                SessionNoticeKind::QuorumRestored
            } else {
                SessionNoticeKind::QuorumLoss
            };
            let severity = if now {
                NoticeSeverity::Info
            } else {
                NoticeSeverity::Warning
            };
            self.notice = Some(ClusterSessionNotice {
                kind,
                severity,
                at_ms: epoch_ms,
            });
        } else if entered_record_only {
            // CLU-15: no trainer in the inventory at Start — the notice names
            // the missing trainer (`No trainer · record only`).
            self.notice = Some(ClusterSessionNotice {
                kind: SessionNoticeKind::RecordOnly,
                severity: NoticeSeverity::Warning,
                at_ms: epoch_ms,
            });
        } else if role_changed {
            self.notice = Some(ClusterSessionNotice {
                kind: SessionNoticeKind::RoleChange,
                severity: NoticeSeverity::Info,
                at_ms: epoch_ms,
            });
        } else if eligibility_changed && no_eligible {
            self.notice = Some(ClusterSessionNotice {
                kind: SessionNoticeKind::NoEligibleMain,
                severity: NoticeSeverity::Warning,
                at_ms: epoch_ms,
            });
        } else if eligibility_changed
            && self
                .notice
                .as_ref()
                .is_some_and(|notice| notice.kind == SessionNoticeKind::NoEligibleMain)
        {
            // The first member back at reach 2 resolves the warning on its own.
            self.notice = None;
        } else if left_record_only
            && self
                .notice
                .as_ref()
                .is_some_and(|notice| notice.kind == SessionNoticeKind::RecordOnly)
        {
            // The late trainer is published and controlled mid-ride: the
            // record-only notice resolves on its own, without a click.
            self.notice = None;
        }
        self.last_role = Some(view.own_role);
        self.last_main = view.main_device_id.clone();
        // Issue 738: the quorum of N is one `sessionQuorum` event on the first
        // observation and on every held/lost change.
        if self.last_held != Some(view.held) {
            let state = if view.held { "held" } else { "lost" };
            let reason = format!("members {} of {}", view.quorum.members, view.quorum.quorum);
            self.log_event(
                ClusterLogKind::SessionQuorum,
                self.own.name.clone(),
                Some(state),
                Some(&reason),
            );
        }
        self.last_held = Some(view.held);
        self.last_no_eligible = Some(no_eligible);
        self.last_record_only = Some(record_only);
    }
}

/// The session block of the snapshot from the table and its view: the members
/// with role, presence, kind and owned peripherals, the inventory rows with
/// owner and active permit, the quorum of N and the newest notice.
/// The per-publication extras of the session state: the drop-rule reconnect
/// flag (Q19/Q20), the newest notice and the proxied readings with the read
/// instant (CLU-16, LIVE-06).
struct StateExtras<'a> {
    reconnecting: bool,
    notice: Option<ClusterSessionNotice>,
    proxied: &'a BTreeMap<(String, String), ProxiedReadingEntry>,
    now_epoch_ms: i64,
}

#[cfg(test)]
impl StateExtras<'static> {
    /// No proxied readings and no reconnect: the plain state (unit tests).
    fn plain() -> Self {
        static EMPTY: std::sync::OnceLock<BTreeMap<(String, String), ProxiedReadingEntry>> =
            std::sync::OnceLock::new();
        Self {
            reconnecting: false,
            notice: None,
            proxied: EMPTY.get_or_init(BTreeMap::new),
            now_epoch_ms: 0,
        }
    }
}

fn build_state(
    table: &MembershipTable,
    view: &MembershipView,
    own_device: &str,
    session_id: &str,
    own_role: SessionRole,
    extras: StateExtras<'_>,
) -> Option<ClusterSessionState> {
    if table.members.is_empty() {
        return None;
    }
    let members: Vec<ClusterSessionMember> = view
        .members
        .iter()
        .map(|member| {
            let kind = if member.display_only {
                MemberKind::DisplayOnly
            } else {
                MemberKind::Standard
            };
            ClusterSessionMember {
                device_id: member.device_id.clone(),
                name: member.name.clone(),
                platform: ClusterPlatform::parse(&member.platform)
                    .unwrap_or(ClusterPlatform::Laptop),
                role: SessionMemberRole::from_parts(member.role, kind),
                presence: member.presence,
                // The transport of a member's mesh link lands with CS-07.
                transport: ClusterTransportKind::Unknown,
                owns: member.owns.clone(),
                display_only: member.display_only,
            }
        })
        .collect();
    let leases: Vec<ClusterSessionLease> = table
        .peripherals
        .values()
        .map(|row| {
            let owner = view
                .members
                .iter()
                .find(|member| member.device_id == row.owner_device_id);
            let owner_lost = owner.is_none_or(|member| member.presence == Presence::Lost);
            // CLU-16 / LIVE-06: the freshest proxied reading of this
            // peripheral held here, aged against the read instant. A stream
            // whose last reading is `PROXY_STALE_MS` old reads `stale` and is
            // no longer live; the first fresh reading clears it.
            let proxied_entry = extras
                .proxied
                .iter()
                .filter(|((peripheral_id, _), _)| peripheral_id == &row.peripheral_id)
                .max_by_key(|(_, entry)| entry.received_epoch_ms)
                .map(|(_, entry)| entry);
            let proxied_age_ms =
                proxied_entry.map(|entry| (extras.now_epoch_ms - entry.received_epoch_ms).max(0));
            let proxied_stale = proxied_age_ms.is_some_and(proxied_reading_stale);
            let state = if owner_lost {
                PeripheralState::Lost
            } else if !view.held {
                PeripheralState::Halted
            } else if proxied_stale {
                PeripheralState::Stale
            } else {
                // The owner may request a permit; `active_permit` stays `None`
                // until a grant commits (CS-06).
                PeripheralState::Permit
            };
            ClusterSessionLease {
                peripheral_id: row.peripheral_id.clone(),
                name: row.name.clone(),
                kind: row.kind.clone(),
                owner_device_id: row.owner_device_id.clone(),
                owner_device_name: owner.map(|member| member.name.clone()).unwrap_or_default(),
                capability: PeripheralCapability::parse(&row.capability)
                    .unwrap_or(PeripheralCapability::Read),
                score: row.link_score(),
                rssi_dbm: row.rssi_dbm,
                rtt_p95_ms: row.rtt_p95_ms,
                loss_permille: row.loss_permille,
                active_permit: row
                    .active_permit
                    .as_ref()
                    .map(|permit| ClusterSessionPermit {
                        holder_device_id: permit.holder_device_id.clone(),
                        fence: permit.fence,
                        expires_at_ms: permit.expires_at_ms,
                    }),
                state,
                // CLU-16: `via <device>` — the owner device the stream is
                // proxied through, with the age of the last reading received
                // here. `None` until a reading of a foreign owner arrived.
                via_device_id: proxied_entry.map(|entry| entry.reading.via_device_id.clone()),
                via_device_name: proxied_entry.map(|entry| {
                    owner.map_or_else(
                        || entry.reading.via_device_id.clone(),
                        |member| member.name.clone(),
                    )
                }),
                received_age_ms: proxied_age_ms.map(|age| age as u64),
            }
        })
        .collect();
    let kind = table
        .members
        .get(own_device)
        .map(MemberRow::kind)
        .unwrap_or(MemberKind::Standard);
    // CLU-15: record-only while the ride runs with no controllable trainer in
    // the inventory (clock and recording run, no setpoint written); a trainer
    // published mid-ride clears it without restarting the ride.
    let record_only_now = table.ride_id.is_some()
        && record_only(
            table
                .peripherals
                .values()
                .map(|row| (row.kind.as_str(), row.capability.as_str())),
        );
    // Q66 = b: the read-only KNOWN section — every member's remembered device
    // list, names/roles/priority only, in member order.
    let known: Vec<ClusterSessionKnownDevice> = table
        .known
        .iter()
        .flat_map(|(member_id, rows)| {
            let member_name = view
                .members
                .iter()
                .find(|member| &member.device_id == member_id)
                .map(|member| member.name.clone())
                .unwrap_or_default();
            rows.iter().map(move |row| ClusterSessionKnownDevice {
                device_id: row.device_id.clone(),
                name: row.name.clone(),
                role: row.role.clone(),
                priority: row.priority,
                remembered_by_device_id: member_id.clone(),
                remembered_by_device_name: member_name.clone(),
            })
        })
        .collect();
    Some(ClusterSessionState {
        session_id: session_id.to_string(),
        ride_id: table.ride_id.clone(),
        role: SessionMemberRole::from_parts(own_role, kind),
        fence: table.fence,
        quorum: ClusterSessionQuorum {
            members: view.quorum.members,
            quorum: view.quorum.quorum,
            held: view.held,
            pair: view.quorum.pair,
        },
        members,
        leases,
        // CLU-08 drop rule (Q19/Q20): `reconnecting cluster` while a non-Main
        // no longer receives the Main's updates.
        reconnecting: extras.reconnecting,
        record_only: record_only_now,
        known,
        notice: extras.notice,
    })
}

/// CLU-16: one reading over `SessMsg { kind: "reading" }` is accepted only
/// from the peripheral's owner on this member's table and only when the wire
/// names that owner as its `via` device — one radio writer per peripheral.
fn parse_reading_wire(
    from: &str,
    own_device: &str,
    table: &MembershipTable,
    bytes: &[u8],
) -> Option<ProxiedReading> {
    let wire: ReadingWire = serde_json::from_slice(bytes).ok()?;
    if wire.via_device_id != from || from == own_device {
        return None;
    }
    let owned_by_sender = table
        .peripherals
        .get(&wire.peripheral_id)
        .is_some_and(|row| row.owner_device_id == from);
    owned_by_sender.then(|| wire.into_reading())
}

/// CLU-16: the acknowledgement of a routed command is accepted only from the
/// owner it names and only with a verdict word of the domain.
fn parse_ack_wire(from: &str, bytes: &[u8]) -> Option<SessionCommandAck> {
    let wire: AckWire = serde_json::from_slice(bytes).ok()?;
    if wire.owner_device_id != from {
        return None;
    }
    let verdict = WriteVerdict::parse(&wire.verdict)?;
    Some(SessionCommandAck {
        command_id: wire.command_id,
        peripheral_id: wire.peripheral_id,
        owner_device_id: wire.owner_device_id,
        fence: wire.fence,
        verdict,
        at_ms: wire.at_ms,
    })
}

/// CLU-16: the command payload of `SessMsg { kind: "command" }`.
fn parse_command_wire(bytes: &[u8]) -> Option<SessionCommand> {
    serde_json::from_slice::<CommandWire>(bytes)
        .ok()
        .map(|wire| wire.command())
}

/// Commit one entry: `client_write` when this member is the Raft leader,
/// otherwise one `Propose` RPC to `leader_device` over the trust link.
async fn propose_one(
    raft: &SessionRaftNode,
    outbound: &SessionOutbound,
    leader_device: Option<&str>,
    request: SessionRequest,
) -> Result<SessionResponse, String> {
    if raft.is_leader() {
        return match raft.client_write(request).await {
            Ok(response) => Ok(response.data),
            Err(error) => Err(error.to_string()),
        };
    }
    let Some(leader) = leader_device else {
        return Err("no session leader".to_string());
    };
    let id = outbound.next_id();
    let Some(waiter) = outbound.register(id) else {
        return Err(format!("duplicate session rpc id {id}"));
    };
    let message = SessionRpc::Propose { id, request };
    let payload = match serde_json::to_vec(&message) {
        Ok(payload) => payload,
        Err(error) => {
            outbound.forget(id);
            return Err(format!("session rpc could not be encoded: {error}"));
        }
    };
    if let Err(reason) = outbound.send_message(leader, SessKind::Raft, &payload) {
        outbound.forget(id);
        return Err(reason);
    }
    match tokio::time::timeout(Duration::from_millis(raft::SESSION_RPC_TIMEOUT_MS), waiter).await {
        Ok(Ok(SessionRpc::ProposeReply { result, .. })) => result,
        Ok(Ok(_)) => Err("unexpected propose reply".to_string()),
        Ok(Err(_)) => {
            outbound.forget(id);
            Err(format!("session reply from {leader} dropped"))
        }
        Err(_) => {
            outbound.forget(id);
            Err(format!("no propose reply from {leader}"))
        }
    }
}

/// Bring the openraft membership to the voter plan: add every planned node
/// that is not in the membership yet as a learner, then change the voters when
/// they differ (a planned learner that is a voter becomes a learner, and a
/// learner no longer in the plan is dropped).
async fn reconcile_membership(
    raft: &SessionRaftNode,
    plan: &VoterPlan,
    nodes: &BTreeMap<u64, String>,
) -> Result<(), String> {
    let metrics = raft.metrics().borrow_watched().clone();
    let voters: BTreeSet<u64> = metrics.membership_config.membership().voter_ids().collect();
    let learners: BTreeSet<u64> = metrics
        .membership_config
        .membership()
        .non_write_voter_ids()
        .collect();
    for node in plan.nodes() {
        if voters.contains(&node) || learners.contains(&node) {
            continue;
        }
        let Some(device) = nodes.get(&node) else {
            continue;
        };
        raft.add_learner(
            node,
            openraft::BasicNode {
                addr: device.clone(),
            },
            true,
        )
        .await
        .map_err(|error| format!("session group add learner {node}: {error}"))?;
    }
    let demoting = plan.learners.iter().any(|node| voters.contains(node));
    // A member that left the table cleanly must not linger in the openraft
    // membership: `retain` keeps demoted voters as learners, so a node the plan
    // no longer names is removed explicitly in the same edit.
    let stale: BTreeSet<u64> = learners
        .iter()
        .filter(|node| !plan.voters.contains(node) && !plan.learners.contains(node))
        .copied()
        .collect();
    if plan.voters != voters || !stale.is_empty() {
        let mut edits: Vec<openraft::ChangeMembers<u64, openraft::BasicNode>> =
            vec![openraft::ChangeMembers::ReplaceAllVoters(
                plan.voters.clone(),
            )];
        if !stale.is_empty() {
            edits.push(openraft::ChangeMembers::RemoveNodes(stale));
        }
        let edit = if edits.len() == 1 {
            edits.remove(0)
        } else {
            openraft::ChangeMembers::Batch(edits)
        };
        raft.change_membership(edit, demoting)
            .await
            .map_err(|error| format!("session group membership: {error}"))?;
    }
    Ok(())
}

/// One complete session message of `kind` from `from`: Raft RPCs are answered
/// (a vote, a pre-vote, an append, a forwarded proposal), replies wake their
/// waiter, and every other kind is ignored until its card lands.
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
        SessionRpc::Propose { id, request } => {
            let raft = raft.clone();
            let outbound = outbound.clone();
            let peer = from.to_string();
            tokio::spawn(async move {
                let result = if raft.is_leader() {
                    match raft.client_write(request).await {
                        Ok(response) => Ok(response.data),
                        Err(error) => Err(error.to_string()),
                    }
                } else {
                    Err("not the session leader".to_string())
                };
                send_rpc(&outbound, &peer, &SessionRpc::ProposeReply { id, result });
            });
        }
        reply @ (SessionRpc::VoteReply { .. }
        | SessionRpc::AppendReply { .. }
        | SessionRpc::ProposeReply { .. }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::membership::PeripheralRow;
    use std::time::Instant;

    const A: &str = "0000000000000000000000000000000a";
    const B: &str = "0000000000000000000000000000000b";

    fn row(id: &str, name: &str) -> MemberRow {
        MemberRow {
            device_id: id.to_string(),
            name: name.to_string(),
            platform: "laptop".to_string(),
            display_only: false,
            reach_points: 4,
            joined_at_ms: 1,
        }
    }

    fn table_of_two() -> MembershipTable {
        let mut table = MembershipTable::default();
        table.apply(
            1,
            &SessionRequest::Join {
                session_id: "b41c".to_string(),
                member: row(A, "LP-XPS 15"),
            },
        );
        table.apply(
            2,
            &SessionRequest::Join {
                session_id: "b41c".to_string(),
                member: row(B, "Pixel 8"),
            },
        );
        table.apply(
            3,
            &SessionRequest::Leader {
                device_id: A.to_string(),
                basis: LeaderBasis::WeightElection,
                at_ms: 10,
            },
        );
        table
    }

    fn peripheral(id: &str, owner: &str, capability: &str, score: u8) -> PeripheralRow {
        PeripheralRow {
            peripheral_id: id.to_string(),
            name: "Tacx NEO 2T".to_string(),
            kind: "trainer".to_string(),
            protocol: "ble".to_string(),
            capability: capability.to_string(),
            owner_device_id: owner.to_string(),
            score,
            rssi_dbm: Some(-52),
            rtt_p95_ms: Some(18),
            loss_permille: Some(2),
            active_permit: None,
        }
    }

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
        let request = SessionRequest::Set {
            key: "plan".to_string(),
            value: "ride".to_string(),
        };
        assert_eq!(request.to_string(), "SessionSet(plan=ride)");
        let response = SessionResponse { applied: true };
        let json = serde_json::to_string(&response).unwrap();
        assert_eq!(json, "{\"applied\":true}");
        // Every entry of the membership table round-trips through JSON.
        for entry in [
            SessionRequest::Leader {
                device_id: A.to_string(),
                basis: LeaderBasis::OwnerLossFallback,
                at_ms: 5,
            },
            SessionRequest::Ride {
                ride_id: "8f3c".to_string(),
            },
            SessionRequest::Leave {
                device_id: B.to_string(),
            },
            SessionRequest::PeripheralGone {
                peripheral_id: "t1".to_string(),
            },
            SessionRequest::Peripheral(peripheral("t1", B, "control", 3)),
            SessionRequest::Reach {
                device_id: A.to_string(),
                points: 4,
            },
            SessionRequest::Join {
                session_id: "b41c".to_string(),
                member: row(A, "LP-XPS 15"),
            },
            SessionRequest::PermitRequest {
                peripheral_id: "t1".to_string(),
                owner_device_id: A.to_string(),
                requested_at_ms: 1_000,
            },
            SessionRequest::PermitGrant {
                peripheral_id: "t1".to_string(),
                owner_device_id: A.to_string(),
                issued_at_ms: 1_000,
            },
            SessionRequest::PermitRenew {
                peripheral_id: "t1".to_string(),
                owner_device_id: A.to_string(),
                at_ms: 2_000,
                values_changed: true,
            },
            SessionRequest::PermitRelease {
                peripheral_id: "t1".to_string(),
                owner_device_id: A.to_string(),
            },
            SessionRequest::PermitExpire {
                peripheral_id: "t1".to_string(),
                owner_device_id: A.to_string(),
                at_ms: 4_000,
            },
        ] {
            let json = serde_json::to_string(&entry).unwrap();
            let back: SessionRequest = serde_json::from_str(&json).unwrap();
            assert_eq!(back, entry);
        }
    }

    #[test]
    fn the_own_row_carries_the_identity_and_the_unmeasured_reach() {
        let own = SessionSelf {
            device_id: A.to_string(),
            name: "LP-XPS 15".to_string(),
            platform: ClusterPlatform::Laptop,
        };
        let row = own.row(42);
        assert_eq!(row.platform, "laptop");
        assert_eq!(row.reach().points(), 0, "reach is 0 until measured");
        assert_eq!(row.kind(), MemberKind::Standard);
        let phone = SessionSelf {
            platform: ClusterPlatform::Phone,
            ..own
        };
        assert_eq!(phone.row(1).platform, "phone");
    }

    #[test]
    fn clu11_the_election_ladder_waits_one_beat_per_rank() {
        assert_eq!(election_delay_ms(0), 0);
        assert_eq!(election_delay_ms(1), SESSION_HEARTBEAT_MS);
        assert_eq!(election_delay_ms(2), 2 * SESSION_HEARTBEAT_MS);
    }

    /// Issue 801: a Main change is logged as `sessionMember <name> joined
    /// role main` even without a liveness flip, so a forming peer's log names
    /// the Main instead of reading only "both mirrored"; a first observation
    /// that already logged the Main does not repeat the line.
    #[test]
    fn issue801_a_main_change_logs_a_session_member_joined_role_main_event() {
        let mut table = table_of_two();
        let now = 100;
        let heard = BTreeMap::from([(A.to_string(), 0i64), (B.to_string(), 0i64)]);
        let derived = view(&table, A, &heard, now);
        let live = BTreeMap::from([(A.to_string(), true), (B.to_string(), true)]);
        let events = member_events(&derived, &live, &BTreeMap::new(), Some(A), |id| {
            format!("name-{id}")
        });
        assert_eq!(
            events,
            vec![
                (format!("name-{A}"), "joined", "role main".to_string()),
                (format!("name-{B}"), "joined", "role mirrored".to_string()),
            ]
        );
        table.apply(
            4,
            &SessionRequest::Leader {
                device_id: B.to_string(),
                basis: LeaderBasis::WeightElection,
                at_ms: 20,
            },
        );
        let derived = view(&table, A, &heard, now);
        let events = member_events(&derived, &live, &live, Some(B), |id| format!("name-{id}"));
        assert_eq!(
            events,
            vec![(format!("name-{B}"), "joined", "role main".to_string())]
        );
    }

    #[test]
    fn clu03_build_state_carries_members_quorum_and_the_notice() {
        let mut table = table_of_two();
        table.apply(
            4,
            &SessionRequest::Peripheral(peripheral("t1", B, "control", 3)),
        );
        table.apply(
            5,
            &SessionRequest::Ride {
                ride_id: "8f3c".to_string(),
            },
        );
        let now = 100;
        let heard = BTreeMap::from([(A.to_string(), 0i64), (B.to_string(), 0i64)]);
        let derived = view(&table, B, &heard, now);
        let state = build_state(
            &table,
            &derived,
            B,
            "b41c",
            derived.own_role,
            StateExtras::plain(),
        )
        .expect("a session");
        assert_eq!(state.session_id, "b41c");
        assert_eq!(state.ride_id.as_deref(), Some("8f3c"));
        assert_eq!(state.role, SessionMemberRole::Mirrored);
        assert_eq!(state.fence, 3);
        assert_eq!(state.quorum.members, 2);
        assert_eq!(state.quorum.quorum, 1);
        assert!(state.quorum.pair && state.quorum.held);
        assert_eq!(state.members.len(), 2);
        assert_eq!(state.members[0].role, SessionMemberRole::Main);
        assert_eq!(state.members[1].presence, Presence::Current);
        assert_eq!(state.members[1].owns, vec!["trainer".to_string()]);
        assert!(!state.reconnecting);
        let lease = &state.leases[0];
        assert_eq!(lease.owner_device_id, B);
        assert_eq!(lease.owner_device_name, "Pixel 8");
        assert_eq!(lease.capability, PeripheralCapability::Control);
        assert_eq!(lease.score.value(), 3);
        assert!(lease.active_permit.is_none());
        assert_eq!(lease.state, PeripheralState::Permit);
        assert!(lease.via_device_id.is_none());
        // the Main lost: no quorum → the row is halted, and the notice rides along
        let main_lost = view(&table, B, &BTreeMap::new(), 10_000);
        let notice = ClusterSessionNotice {
            kind: SessionNoticeKind::QuorumLoss,
            severity: NoticeSeverity::Warning,
            at_ms: 9_000,
        };
        let state = build_state(
            &table,
            &main_lost,
            B,
            "b41c",
            main_lost.own_role,
            StateExtras {
                reconnecting: false,
                notice: Some(notice),
                ..StateExtras::plain()
            },
        )
        .unwrap();
        assert!(!state.quorum.held);
        assert_eq!(state.leases[0].state, PeripheralState::Halted);
        assert_eq!(
            state.members[0].role,
            SessionMemberRole::Lost,
            "the lost fence holder reads lost"
        );
        assert_eq!(
            state.notice.map(|notice| notice.kind),
            Some(SessionNoticeKind::QuorumLoss)
        );
        // the owner lost → lost; a left member reads `lost`; no table → no session
        let mut table_lost_owner = table.clone();
        table_lost_owner.apply(
            6,
            &SessionRequest::Peripheral(peripheral("h1", A, "read", 1)),
        );
        let own_side = view(&table_lost_owner, A, &BTreeMap::new(), 10_000);
        let state = build_state(
            &table_lost_owner,
            &own_side,
            A,
            "b41c",
            own_side.own_role,
            StateExtras::plain(),
        )
        .unwrap();
        assert_eq!(state.leases.len(), 2);
        assert_eq!(
            state.role,
            SessionMemberRole::Main,
            "the own device is current"
        );
        // the rows are ordered by peripheral id: h1 (own, read) then t1 (lost owner)
        assert_eq!(state.leases[0].peripheral_id, "h1");
        assert_eq!(state.leases[0].capability, PeripheralCapability::Read);
        // the active-permit column of the table reaches the lease row (CLU-07)
        let mut with_permit = table_lost_owner.clone();
        let mut h1 = with_permit.peripherals["h1"].clone();
        h1.active_permit = Some(crate::session::membership::PermitRow {
            holder_device_id: A.to_string(),
            fence: 9,
            issued_at_ms: 1_000,
            expires_at_ms: 3_000,
        });
        with_permit.apply(7, &SessionRequest::Peripheral(h1));
        let verdict = view(&with_permit, A, &BTreeMap::new(), 10_000);
        let state = build_state(
            &with_permit,
            &verdict,
            A,
            "b41c",
            verdict.own_role,
            StateExtras::plain(),
        )
        .unwrap();
        let permit = state.leases[0]
            .active_permit
            .as_ref()
            .expect("the row carries its active permit");
        assert_eq!(permit.holder_device_id, A);
        assert_eq!(permit.fence, 9);
        assert_eq!(permit.expires_at_ms, 3_000);
        assert_eq!(state.leases[0].state, PeripheralState::Permit);
        assert_eq!(
            state.leases[1].state,
            PeripheralState::Lost,
            "the peripheral of a lost owner reads lost"
        );
        let gone = build_state(
            &MembershipTable::default(),
            &view(&MembershipTable::default(), A, &BTreeMap::new(), 1),
            A,
            "b41c",
            SessionRole::Joining,
            StateExtras::plain(),
        );
        assert!(gone.is_none());
        // a display-only member reads `displayOnly` and owns nothing
        let mut display = table.clone();
        let mut tv = row("0000000000000000000000000000000d", "TV");
        tv.display_only = true;
        display.apply(
            7,
            &SessionRequest::Join {
                session_id: "b41c".to_string(),
                member: tv,
            },
        );
        let verdict = view(&display, "0000000000000000000000000000000d", &heard, now);
        let state = build_state(
            &display,
            &verdict,
            "0000000000000000000000000000000d",
            "b41c",
            verdict.own_role,
            StateExtras::plain(),
        )
        .unwrap();
        assert_eq!(state.role, SessionMemberRole::DisplayOnly);
        assert_eq!(state.quorum.members, 3);
        assert_eq!(state.quorum.quorum, 2);
        assert!(state.members[2].display_only);
        // a leaving member stops reading as a member of the set
        let state = build_state(
            &table,
            &view(&table, A, &heard, now),
            A,
            "b41c",
            SessionRole::Lost,
            StateExtras::plain(),
        )
        .unwrap();
        assert_eq!(state.role, SessionMemberRole::Lost);
    }

    #[test]
    fn a_stalled_session_lane_never_stalls_the_caller() {
        // PLT-05: the lane's outbox is never drained here, so nothing the lane
        // sends ever arrives and no entry can commit. The synchronous side must
        // still answer at once — a ride tick on another thread keeps counting.
        let lane = SessionLane::start_with("dev-stall", 7);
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
        handle.link_up(
            "dev-peer",
            "Peer",
            ClusterPlatform::Phone,
            ClusterTransportKind::Unknown,
            outbox,
        );
        handle.publish_reach(4);
        handle.set_ride("8f3c");
        handle.publish_peripherals(&[PublishedPeripheral {
            peripheral_id: "t1".to_string(),
            name: "Tacx".to_string(),
            kind: "trainer".to_string(),
            protocol: "ble".to_string(),
            capability: PeripheralCapability::Control,
            score: sb_domain::cluster_session::LinkScore::THREE,
            rssi_dbm: None,
            rtt_p95_ms: None,
            loss_permille: None,
        }]);
        handle.publish_peripherals(&[]);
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
        assert!(handle.membership().members.is_empty(), "nothing committed");
        assert!(handle.session_state().is_none(), "no session published yet");
        handle.leave();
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
    fn issue676_the_lane_fault_words_and_the_panic_text() {
        assert_eq!(LaneFault::Panic("p".to_string()).word(), "panic");
        assert_eq!(LaneFault::Panic("p".to_string()).text(), "p");
        assert_eq!(LaneFault::Core("c".to_string()).word(), "core");
        assert_eq!(LaneFault::Core("c".to_string()).text(), "c");
        assert_eq!(LaneFault::Start("s".to_string()).word(), "start");
        assert_eq!(LaneFault::Start("s".to_string()).text(), "s");

        let literal: Box<dyn std::any::Any + Send> = Box::new("a literal");
        assert_eq!(panic_message(literal), "a literal");
        let owned: Box<dyn std::any::Any + Send> = Box::new("an owned text".to_string());
        assert_eq!(panic_message(owned), "an owned text");
        let other: Box<dyn std::any::Any + Send> = Box::new(7_u8);
        assert_eq!(panic_message(other), "session lane panicked");
    }

    #[test]
    fn issue676_the_session_config_allows_the_log_reversion_of_a_reopened_member() {
        assert_eq!(raft::session_config().allow_log_reversion, Some(true));
    }

    #[test]
    fn issue676_clear_derived_reads_unavailable_and_keeps_the_lane_identity() {
        let mut status = SessionLaneStatus {
            device_id: "dev-a".to_string(),
            node_id: 7,
            session_id: "abcd".to_string(),
            leader: Some(7),
            members: vec![7],
            learners: vec![9],
            joint: true,
            fence: 4,
            main_device_id: Some("dev-a".to_string()),
            quorum: Some(ClusterSessionQuorum {
                members: 2,
                quorum: 1,
                held: true,
                pair: true,
            }),
            link_levels: BTreeMap::from([("dev-b".to_string(), 3)]),
            reach_window: Some(WindowStats::default()),
            link_measurements: BTreeMap::from([(
                "dev-b".to_string(),
                PeerLinkMeasurement {
                    peer_name: "Phone".to_string(),
                    peer_transport: ClusterTransportKind::Wifi,
                    link_class: LinkTransport::Wireless,
                    link_level: 3,
                    window: WindowStats::default(),
                },
            )]),
            ..SessionLaneStatus::default()
        };
        status.peers.insert("dev-b".to_string(), "abcd".to_string());
        clear_derived(&mut status);
        assert!(
            status.state.is_none(),
            "the session block reads unavailable"
        );
        assert_eq!(status.role, SessionRole::Joining);
        assert!(status.quorum.is_none());
        assert!(status.leader.is_none());
        assert!(status.members.is_empty());
        assert!(status.learners.is_empty());
        assert!(!status.joint);
        assert!(status.main_device_id.is_none());
        assert_eq!(status.fence, 0);
        assert!(status.link_levels.is_empty());
        assert!(
            status.link_measurements.is_empty(),
            "issue698: the link measurements clear with the derived state"
        );
        assert!(
            status.reach_window.is_none(),
            "issue698: the reach window clears with the derived state"
        );
        assert_eq!(status.device_id, "dev-a");
        assert_eq!(status.node_id, 7);
        assert_eq!(status.session_id, "abcd");
        assert_eq!(status.peers.len(), 1, "the known peers stay");
    }

    #[test]
    fn issue730_link_up_queues_the_sess_hello_before_any_session_message() {
        let lane = SessionLane::start_with("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", 7);
        let handle = lane.handle();
        let (outbox, rx) = std::sync::mpsc::channel::<Frame>();
        handle.link_up(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "LP-XPS 15",
            ClusterPlatform::Laptop,
            ClusterTransportKind::Unknown,
            outbox,
        );
        // A message queued right after registration must follow the hello:
        // the peer ends a channel whose first session frame is not SessHello.
        handle
            .outbound
            .send_message("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", SessKind::Crdt, b"{}")
            .expect("the outbox accepts a message right after link_up");
        let first = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("the link_up drains frames");
        assert!(
            matches!(first, Frame::SessHello { .. }),
            "the first session frame is SessHello, got {first:?}"
        );
        let second = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("the message frame follows");
        assert!(
            matches!(second, Frame::SessMsg { .. }),
            "the message drains after the hello, got {second:?}"
        );
        handle.link_down("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    }

    #[test]
    fn foreign_partial_and_malformed_frames_leave_the_lane_running() {
        let lane = SessionLane::start_with("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", 7);
        let handle = lane.handle();
        let (outbox, _rx) = std::sync::mpsc::channel::<Frame>();
        handle.link_up(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "LP-XPS 15",
            ClusterPlatform::Laptop,
            ClusterTransportKind::Unknown,
            outbox,
        );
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
        assert!(
            status.state.is_none(),
            "a member that is not the creator never forms a group of its own"
        );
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
            // A forwarded proposal on a member that is not the leader is
            // answered with `not the session leader`.
            let propose = SessionRpc::Propose {
                id: 13,
                request: SessionRequest::Ride {
                    ride_id: "8f3c".to_string(),
                },
            };
            dispatch_message(
                &raft,
                &outbound,
                "peer",
                SessKind::Raft,
                serde_json::to_vec(&propose).unwrap(),
            );
            tokio::time::sleep(Duration::from_millis(300)).await;
            let mut answered = 0usize;
            let mut refused = false;
            while let Ok(frame) = rx.try_recv() {
                if let Frame::SessMsg { kind, hex, .. } = frame {
                    assert_eq!(kind, SessKind::Raft);
                    let payload = unhex(&hex);
                    let rpc: SessionRpc = serde_json::from_slice(&payload).unwrap();
                    match rpc {
                        SessionRpc::ProposeReply { result, .. } => {
                            refused = result.is_err();
                        }
                        _ => answered += 1,
                    }
                }
            }
            assert!(answered >= 2, "the vote requests were answered: {answered}");
            assert!(refused, "a proposal on a follower is refused");
            drop(raft);
        });
    }

    #[test]
    fn clu03_the_queue_keys_of_the_membership_entries_are_distinct_per_row() {
        let trainer = peripheral("t1", A, "control", 3);
        let keys: Vec<String> = [
            SessionRequest::Set {
                key: "plan".to_string(),
                value: "ride".to_string(),
            },
            SessionRequest::Join {
                session_id: "b41c".to_string(),
                member: row(A, "LP-XPS 15"),
            },
            SessionRequest::Leave {
                device_id: A.to_string(),
            },
            SessionRequest::Peripheral(trainer),
            SessionRequest::PeripheralGone {
                peripheral_id: "t1".to_string(),
            },
            SessionRequest::Leader {
                device_id: A.to_string(),
                basis: LeaderBasis::OwnerLossFallback,
                at_ms: 3,
            },
            SessionRequest::Reach {
                device_id: A.to_string(),
                points: 4,
            },
            SessionRequest::Ride {
                ride_id: "8f3c".to_string(),
            },
            SessionRequest::PermitRequest {
                peripheral_id: "t1".to_string(),
                owner_device_id: A.to_string(),
                requested_at_ms: 1,
            },
            SessionRequest::PermitGrant {
                peripheral_id: "t1".to_string(),
                owner_device_id: A.to_string(),
                issued_at_ms: 1,
            },
            SessionRequest::PermitRenew {
                peripheral_id: "t1".to_string(),
                owner_device_id: A.to_string(),
                at_ms: 2,
                values_changed: true,
            },
            SessionRequest::PermitRelease {
                peripheral_id: "t1".to_string(),
                owner_device_id: A.to_string(),
            },
            SessionRequest::PermitExpire {
                peripheral_id: "t1".to_string(),
                owner_device_id: A.to_string(),
                at_ms: 3,
            },
        ]
        .iter()
        .map(pending_key)
        .collect();
        assert_eq!(keys[0], "set:plan");
        assert_eq!(keys[1], format!("join:{A}"));
        assert_eq!(keys[2], "leave");
        assert_eq!(
            keys[3], "peripheral:t1",
            "a row and its removal share one key"
        );
        assert_eq!(keys[4], "peripheral:t1");
        assert_eq!(keys[5], "leader");
        assert_eq!(keys[6], "reach");
        assert_eq!(keys[7], "ride");
        assert_eq!(
            keys[8..],
            [
                "permit_request:t1",
                "permit_grant:t1",
                "permit_renew:t1",
                "permit_release:t1",
                "permit_expire:t1",
            ],
            "every permit step of one peripheral has its own queue key"
        );
    }

    #[test]
    fn clu07_a_failed_permit_entry_is_a_failed_renewal_or_a_failed_request() {
        let error = || "no quorum acknowledgement".to_string();
        assert_eq!(
            permit_failure("permit_renew:t1", error()),
            Some(PermitOutcome::FailedRenewal(error()))
        );
        assert_eq!(
            permit_failure("permit_request:t1", error()),
            Some(PermitOutcome::Failed(error()))
        );
        assert_eq!(
            permit_failure("permit_release:t1", error()),
            Some(PermitOutcome::Failed(error()))
        );
        // the leader's own bookkeeping entries are retried, never answered
        assert_eq!(permit_failure("permit_grant:t1", error()), None);
        assert_eq!(permit_failure("permit_expire:t1", error()), None);
        assert_eq!(permit_failure("leader", error()), None);
    }

    #[test]
    fn clu07_the_write_gate_follows_the_owner_the_permit_the_fence_and_the_quorum() {
        let mut table = table_of_two();
        table.apply(
            4,
            &SessionRequest::Peripheral(peripheral("t1", A, "control", 3)),
        );
        table.apply(
            5,
            &SessionRequest::PermitRequest {
                peripheral_id: "t1".to_string(),
                owner_device_id: A.to_string(),
                requested_at_ms: 1_000,
            },
        );
        table.apply(
            6,
            &SessionRequest::PermitGrant {
                peripheral_id: "t1".to_string(),
                owner_device_id: A.to_string(),
                issued_at_ms: 1_000,
            },
        );
        let heard = BTreeMap::from([(A.to_string(), 0i64), (B.to_string(), 0i64)]);
        let claimed = BTreeSet::from(["t1".to_string()]);
        // The owner writes under the grant at its fence while the window is open.
        let derived = view(&table, A, &heard, 2_000);
        let gates = write_gates_of(&table, &derived, A, &claimed, 2_000);
        assert_eq!(gates.len(), 1);
        assert!(gates[0].allowed());
        assert_eq!(gates[0].fence, Some(6), "the grant entry's log index");
        assert_eq!(gates[0].expires_at_ms, Some(4_000));
        assert!(gates[0].quorum_held);
        assert!(gates[0].stopped_at_ms.is_none());
        // At the expiry the gate is refused (exclusive) — expiry in the table
        // or not, the owner stops accepting.
        let derived = view(&table, A, &heard, 4_000);
        let gates = write_gates_of(&table, &derived, A, &claimed, 4_000);
        assert_eq!(gates[0].verdict, WriteVerdict::Expired);
        // A claimed peripheral of another member reads NotOwner: the loser of
        // a competing claim becomes a reader.
        let gates = write_gates_of(&table, &derived, B, &claimed, 2_000);
        assert_eq!(gates.len(), 1);
        assert_eq!(gates[0].verdict, WriteVerdict::NotOwner);
        assert!(!gates[0].allowed(), "the loser of a claim is a reader");
        // A claimed peripheral not in the inventory has no permit to write under.
        let unknown = BTreeSet::from(["t9".to_string()]);
        let gates = write_gates_of(&table, &derived, A, &unknown, 2_000);
        let unknown_gate = gates
            .iter()
            .find(|gate| gate.peripheral_id == "t9")
            .expect("the claimed peripheral stays gated");
        assert_eq!(unknown_gate.verdict, WriteVerdict::NoPermit);
        assert!(unknown_gate.fence.is_none());
        // Quorum loss lapses the permit: at N = 2 the Main keeps the quorum
        // (pair rule), so the no-quorum row needs a third member.
        let mut three = table.clone();
        three.apply(
            7,
            &SessionRequest::Join {
                session_id: "b41c".to_string(),
                member: row("0000000000000000000000000000000c", "TV"),
            },
        );
        three.apply(
            8,
            &SessionRequest::Peripheral(peripheral("t2", A, "control", 3)),
        );
        three.apply(
            9,
            &SessionRequest::PermitRequest {
                peripheral_id: "t2".to_string(),
                owner_device_id: A.to_string(),
                requested_at_ms: 1_000,
            },
        );
        three.apply(
            10,
            &SessionRequest::PermitGrant {
                peripheral_id: "t2".to_string(),
                owner_device_id: A.to_string(),
                issued_at_ms: 1_000,
            },
        );
        let alone = view(&three, A, &BTreeMap::new(), 2_000);
        assert!(!alone.held, "one of three alive is no quorum");
        let gates = write_gates_of(&three, &alone, A, &BTreeSet::new(), 2_000);
        assert_eq!(gates.len(), 2, "both peripherals of the owner stay gated");
        assert!(
            gates
                .iter()
                .all(|gate| gate.verdict == WriteVerdict::NoPermit),
            "without quorum there is no permit and no write: {gates:?}"
        );
        assert!(gates.iter().all(|gate| !gate.quorum_held));
    }

    fn unhex(hex: &str) -> Vec<u8> {
        (0..hex.len() / 2)
            .map(|index| u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).unwrap_or_default())
            .collect()
    }

    // --- CLU-16: the reading / command / ack wires of the foreign use -----

    fn reading_bytes(reading: &ProxiedReading) -> Vec<u8> {
        serde_json::to_vec(&ReadingWire::of(reading)).expect("the reading wire encodes")
    }

    #[test]
    fn clu16_a_reading_wire_round_trips_and_only_the_peripheral_owner_is_accepted() {
        let mut table = table_of_two();
        table.apply(
            4,
            &SessionRequest::Peripheral(peripheral("h1", B, "read", 3)),
        );
        let reading = ProxiedReading {
            peripheral_id: "h1".to_string(),
            metric: "heart_rate".to_string(),
            value: 142,
            owner_receipt_ms: 1_234_567,
            via_device_id: B.to_string(),
        };
        let bytes = reading_bytes(&reading);
        let wire: ReadingWire = serde_json::from_slice(&bytes).expect("the wire decodes");
        assert_eq!(wire.clone().into_reading(), reading);
        // The owner's reading is accepted with the receipt timestamp intact.
        assert_eq!(
            parse_reading_wire(B, A, &table, &bytes),
            Some(reading.clone())
        );
        // A reading of a peripheral that is not this owner's is dropped.
        assert_eq!(parse_reading_wire(A, A, &table, &bytes), None);
        assert_eq!(parse_reading_wire(B, B, &table, &bytes), None);
        // Ownership matters: a sender that is not the table owner is dropped.
        let mut foreign = reading.clone();
        foreign.via_device_id = A.to_string();
        assert_eq!(
            parse_reading_wire(A, B, &table, &reading_bytes(&foreign)),
            None
        );
        // A peripheral that left the inventory takes its stream with it.
        let gone = ProxiedReading {
            peripheral_id: "gone".to_string(),
            ..reading.clone()
        };
        assert_eq!(
            parse_reading_wire(B, A, &table, &reading_bytes(&gone)),
            None
        );
        // Malformed bytes never enter the lane.
        assert_eq!(parse_reading_wire(B, A, &table, b"not json"), None);
    }

    #[test]
    fn clu16_a_command_wire_round_trips_and_a_bad_ack_is_refused() {
        let command = SessionCommand {
            command_id: "cmd-7".to_string(),
            peripheral_id: "t1".to_string(),
            action: "set_target".to_string(),
            value: Some(210),
            fence: 9,
            requested_at_ms: 1_700_000,
        };
        let wire = CommandWire::of(&command, A);
        let bytes = serde_json::to_vec(&wire).expect("the command wire encodes");
        assert_eq!(wire.clone().command(), command);
        assert_eq!(parse_command_wire(&bytes), Some(command.clone()));
        assert_eq!(parse_command_wire(b"{}"), None);
        assert_eq!(parse_command_wire(b"not json"), None);

        let ack = AckWire {
            command_id: "cmd-7".to_string(),
            peripheral_id: "t1".to_string(),
            owner_device_id: B.to_string(),
            fence: 9,
            verdict: "allowed".to_string(),
            at_ms: 1_700_010,
        };
        let bytes = serde_json::to_vec(&ack).expect("the ack wire encodes");
        assert_eq!(
            parse_ack_wire(B, &bytes),
            Some(SessionCommandAck {
                command_id: "cmd-7".to_string(),
                peripheral_id: "t1".to_string(),
                owner_device_id: B.to_string(),
                fence: 9,
                verdict: WriteVerdict::Allowed,
                at_ms: 1_700_010,
            })
        );
        // An ack that names another owner as its sender is dropped.
        assert_eq!(parse_ack_wire(A, &bytes), None);
        // An unknown verdict word is dropped.
        let unknown = AckWire {
            verdict: "maybe".to_string(),
            ..ack
        };
        assert_eq!(
            parse_ack_wire(
                B,
                &serde_json::to_vec(&unknown).expect("the ack wire encodes")
            ),
            None
        );
        assert_eq!(parse_ack_wire(B, b"not json"), None);
    }

    #[test]
    fn clu16_build_state_carries_via_and_the_stale_fresh_rule() {
        let mut table = table_of_two();
        table.apply(
            4,
            &SessionRequest::Peripheral(peripheral("h1", B, "read", 3)),
        );
        let heard = BTreeMap::from([(A.to_string(), 1_000i64), (B.to_string(), 1_000i64)]);
        let derived = view(&table, A, &heard, 1_000);
        let reading = ProxiedReading {
            peripheral_id: "h1".to_string(),
            metric: "heart_rate".to_string(),
            value: 140,
            owner_receipt_ms: 9_990,
            via_device_id: B.to_string(),
        };
        let mut proxied = BTreeMap::new();
        proxied.insert(
            ("h1".to_string(), "heart_rate".to_string()),
            ProxiedReadingEntry {
                reading,
                received_epoch_ms: 10_000,
            },
        );
        // A fresh reading (age 400 ms): `via Pixel 8` and a permit row.
        let fresh = build_state(
            &table,
            &derived,
            A,
            "b41c",
            SessionRole::Mirrored,
            StateExtras {
                reconnecting: false,
                notice: None,
                proxied: &proxied,
                now_epoch_ms: 10_400,
            },
        )
        .expect("the session exists");
        let lease = &fresh.leases[0];
        assert_eq!(lease.via_device_id.as_deref(), Some(B));
        assert_eq!(lease.via_device_name.as_deref(), Some("Pixel 8"));
        assert_eq!(lease.received_age_ms, Some(400));
        assert_eq!(lease.state, PeripheralState::Permit);
        // At 2 s the same reading reads stale and leaves the live stream.
        let stale = build_state(
            &table,
            &derived,
            A,
            "b41c",
            SessionRole::Mirrored,
            StateExtras {
                reconnecting: false,
                notice: None,
                proxied: &proxied,
                now_epoch_ms: 12_000,
            },
        )
        .expect("the session exists");
        assert_eq!(stale.leases[0].state, PeripheralState::Stale);
        assert_eq!(stale.leases[0].received_age_ms, Some(2_000));
        assert_eq!(stale.leases[0].via_device_id.as_deref(), Some(B));
        // Without a proxied reading there is no via path at all.
        let empty = BTreeMap::new();
        let none = build_state(
            &table,
            &derived,
            A,
            "b41c",
            SessionRole::Mirrored,
            StateExtras {
                reconnecting: false,
                notice: None,
                proxied: &empty,
                now_epoch_ms: 12_000,
            },
        )
        .expect("the session exists");
        assert_eq!(none.leases[0].via_device_id, None);
        assert_eq!(none.leases[0].via_device_name, None);
        assert_eq!(none.leases[0].received_age_ms, None);
        assert_eq!(none.leases[0].state, PeripheralState::Permit);
    }

    /// Issue 738: every permit answer maps to its state word and the
    /// `<peripheral>, <detail>` reason; `Unchanged` records nothing.
    #[test]
    fn issue738_every_permit_outcome_maps_to_its_log_event() {
        let permit = PermitRow {
            holder_device_id: "a".to_string(),
            fence: 7,
            issued_at_ms: 1_000,
            expires_at_ms: 4_000,
        };
        assert_eq!(permit_log_event("Kickr", &PermitOutcome::Unchanged), None);
        assert_eq!(
            permit_log_event("Kickr", &PermitOutcome::Granted(permit.clone())),
            Some(("granted", "Kickr, fence 7".to_string()))
        );
        assert_eq!(
            permit_log_event("Kickr", &PermitOutcome::Renewed(permit)),
            Some(("renewed", "Kickr, fence 7".to_string()))
        );
        assert_eq!(
            permit_log_event("Kickr", &PermitOutcome::Refused(GrantRefusal::NoQuorum)),
            Some(("refused", "Kickr, no quorum".to_string()))
        );
        assert_eq!(
            permit_log_event("Kickr", &PermitOutcome::Refused(GrantRefusal::NotPermitted)),
            Some(("refused", "Kickr, not permitted".to_string()))
        );
        assert_eq!(
            permit_log_event("Kickr", &PermitOutcome::NoPermit),
            Some(("refused", "Kickr, no permit".to_string()))
        );
        assert_eq!(
            permit_log_event("Kickr", &PermitOutcome::FailedRenewal("x".to_string())),
            Some(("failed", "Kickr, no quorum".to_string()))
        );
        assert_eq!(
            permit_log_event("Kickr", &PermitOutcome::Failed("x".to_string())),
            Some(("failed", "Kickr, not committed".to_string()))
        );
        assert_eq!(
            permit_log_event("Kickr", &PermitOutcome::Released),
            Some(("released", "Kickr".to_string()))
        );
    }
}
