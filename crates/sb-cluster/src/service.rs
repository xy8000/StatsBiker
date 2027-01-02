//! The cluster service: the runtime behind [`ClusterServicePort`]
//! (Cluster-Sync-MVP, CLU-01, CLU-02, CLU-22, PLT-07, PLT-08, PLT-13).
//!
//! One `ClusterService` per device holds the identity, the listener, the
//! discovery adapter, the trust store and the pairing session. It is
//! synchronous and blocking on purpose: no async runtime is linked into the
//! `sim` graph (plan §5.1, architecture gate). The accept loop, the
//! per-connection reader (keepalive `Ping` every second, three seconds without
//! one ⇒ `connected = false`) and the mDNS receiver run on plain threads; the
//! use cases read a snapshot through the port.
//!
//! Handshake rules (plan §5.3):
//! * `Hello` carries `proto`, `data`, the identity, name, platform and the
//!   sender's listener port. A version mismatch is refused with `protocol
//!   version` / `data version` before any store access beyond the refused row.
//! * `rejoin` needs a paired device and a matching certificate pin.
//! * `pair` needs a running pairing session on the accepting side; the joiner
//!   sends the six-digit code through SPAKE2 against up to four offered roll
//!   messages; ten wrong codes invalidate the session.
//! * `unpair` removes the trust row, sends `Refuse { not in the trust list }`
//!   on the open connection and closes it. It is never a remote wipe.
//! * **replication** (replication plan §4.4): every installed link (only
//!   after `Accepted` or `PairConfirm`) runs its own replication lane on the
//!   same connection reader — `RepHello`, `RepRecord`/`RepChunk`, `RepAck`,
//!   `RepDigest` — never on the ride lane (PLT-05). The replication engine of
//!   a link runs on its own worker thread fed by a channel (issue 730): it
//!   reads the replication store at its own tick and after each frame, while
//!   the connection reader only reads, stamps presence and writes; a slow
//!   store can never stall the keepalive. A link that is not in the trust
//!   list never gets that far.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sb_domain::cluster_link::{link_present, link_redial_due, link_silence_ended, redial_delay_ms};
use sb_domain::cluster_status::{
    ClusterStatus, ClusterStatusLatch, SessionHead, aggregate_cluster_state, cluster_status_head,
    peer_cluster_state,
};
use sb_ports::{
    CLUSTER_LOG_LIMIT, CLUSTER_PROTOCOL_VERSION, ClockPort, ClusterDiscoveryPort,
    ClusterDiscoveryState, ClusterFrameDirection, ClusterFrameTraceEntry, ClusterIdentityPort,
    ClusterLaneNotes, ClusterLogEntry, ClusterLogKind, ClusterPeerLink, ClusterPlatform,
    ClusterReplicationStorePort, ClusterServicePort, ClusterSnapshot, ClusterTransportKind,
    ClusterTrustStorePort, DISCOVERY_REFRESH_INTERVAL_MS, EntityKind, PairingCode, PairingFailure,
    PairingOutcome, PeerAdvert, PeerReplicationState, PortError, RefusalReason, RefusedPeer,
    ReplicationState, SecretPort, ThisDevice, TrustedPeer, is_pairing_code,
};
use socket2::{Domain, Protocol, Socket, Type};
use spake2::{Ed25519Group, Identity, Password, Spake2};

use crate::identity::ensure_device_identity;
use crate::protocol::{
    Frame, FrameReader, HelloIntent, PairResponse, ReadFrameError, encode_frame,
};
use crate::replication::{EngineOutput, ReplicationEngine};
use crate::transport::{
    LINK_WRITE_TIMEOUT, TlsConn, cert_der_from_pem, detect_local_transport, ensure_provider,
};
use crate::trust::{
    Confirmation, PairingSession, confirm_hash, der_to_pem, hex_decode, hex_encode, sha256_hex,
};

/// How often the accept loop looks at the stop flag while no connection
/// arrives.
const ACCEPT_POLL: Duration = Duration::from_millis(25);
/// The socket read timeout of a connection reader: the polled tick. A short
/// tick (CS-07) keeps the connection lock free for an outbound frame: the
/// reader holds the TLS connection while it waits for bytes, so a frame the
/// session lane queued — a Raft RPC, a reach probe — would otherwise wait up
/// to the tick per hop, and the probe round trip would measure the poll
/// instead of the link (reach 4 needs a p95 of 30 ms or less, reach 6 five).
/// A half-read frame keeps its bytes in the link's `FrameReader`, so a short
/// tick never loses a frame or desynchronises the stream.
const LINK_READ_TICK: Duration = Duration::from_millis(3);
/// The idle tick of a connection reader: the replication pump and keepalive
/// cadence (a received frame pumps at once).
const LINK_POLL: Duration = Duration::from_millis(200);
/// The keepalive interval of an open trust channel (plan §5.3.6).
const PING_INTERVAL: Duration = Duration::from_secs(1);
/// CLU-04 (issue 698): the link-level reach probe. The link loop sends one
/// `Frame::LinkProbe` per linked peer on this cadence while the session is
/// open, and the peer's link loop answers it at once — the round trip measures
/// the link, never the session lane, its outbox or the single-thread
/// executor.
#[cfg(feature = "session")]
const LINK_PROBE_INTERVAL: Duration = Duration::from_millis(250);
/// CLU-04 (issue 698): how long one link-level probe waits for its reply. One
/// probe in flight per link; a probe without a reply inside this window is one
/// lost message of the reach measurement.
#[cfg(feature = "session")]
const LINK_PROBE_TTL: Duration = Duration::from_millis(1_000);
/// Three seconds without a `Ping` mark the link not connected.
const PING_TIMEOUT: Duration = Duration::from_secs(3);
/// CLU-01 (issue 633): how often the reconnect driver looks at the paired
/// peers — the existing 1 s lane cadence, never faster.
const RECONNECT_TICK: Duration = Duration::from_secs(1);
/// The frame log keeps the newest entries for tests and diagnostics; the
/// newest 256 replication (`Rep*`) frames are pinned — only the oldest
/// non-replication entry is evicted while one exists (issue 779).
const FRAME_LOG_LIMIT: usize = 256;

/// Whether a frame-kind word names a replication frame (#779): the five
/// `RepHello`/`RepRecord`/`RepChunk`/`RepAck`/`RepDigest` words of the closed
/// frame list are the only ones starting with `Rep`.
fn is_replication_kind(kind: &str) -> bool {
    kind.starts_with("Rep")
}
/// The plaintext one outbound pump step hands to the TLS layer at most, so
/// one loop turn never holds the connection lock for a whole catch-up
/// (issue 669).
const OUTBOUND_PUMP_BYTES: usize = 32 * 1024;

/// Configuration of one service (the identity comes from the store and the
/// keystore).
#[derive(Debug, Clone)]
pub struct ClusterConfig {
    /// The device name on first start (later starts keep the stored name).
    pub name: String,
    pub platform: ClusterPlatform,
    pub proto_version: u16,
    /// The store schema version this build reads (`CURRENT_SCHEMA_VERSION`).
    pub data_version: u32,
    /// The address the TCP listener binds (`0.0.0.0` in production). The
    /// wildcard IPv4 address also opens the IPv6 wildcard `[::]` on the same
    /// port, so both address families the advert publishes are served
    /// (issue 780 Card B); any other address keeps its single-family meaning.
    pub bind_addr: String,
    /// The preferred listener port (47820; a busy port falls back to an OS
    /// port and the SRV record carries the real one).
    pub preferred_port: u16,
    /// Override the detected local link class (`None` = best-effort detect).
    pub transport: Option<ClusterTransportKind>,
    /// How long one handshake frame may wait for the peer's answer (tests
    /// shrink it; the production value is `HANDSHAKE_TIMEOUT`).
    pub handshake_timeout: Duration,
    /// How long one candidate's TCP connect may take (issue 780 Card C; the
    /// production value is `CONNECT_TIMEOUT`, 1 s).
    pub connect_timeout: Duration,
    /// The total time one outbound dial may spend on its candidate list
    /// (issue 780 Card C; the production value is `DIAL_BUDGET`, 4 s).
    pub dial_budget: Duration,
    /// Test seam of the reach measurement (issue 698): when set, the link
    /// loop sleeps the armed delays when it answers a `Frame::LinkProbe`.
    /// `None` in production.
    pub probe_stall: Option<ProbeStall>,
}

/// The test seam of the link-level reach probe (issue 698): the reach rig
/// arms a delay the responder's link thread sleeps when it answers a
/// `Frame::LinkProbe`, so the loopback test can prove the reach hysteresis
/// (one 120 ms stall holds the reach, sustained 120 ms drops it to reach 1)
/// without a real radio. Never armed in production.
#[derive(Debug, Clone, Default)]
pub struct ProbeStall {
    state: Arc<Mutex<ProbeStallState>>,
}

#[derive(Debug, Default)]
struct ProbeStallState {
    next: VecDeque<u64>,
    forever: Option<u64>,
}

impl ProbeStall {
    /// A stall seam with nothing armed.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stall the next `count` probe replies by `delay_ms`.
    pub fn stall_next(&self, delay_ms: u64, count: usize) {
        if let Ok(mut state) = self.state.lock() {
            for _ in 0..count {
                state.next.push_back(delay_ms);
            }
        }
    }

    /// Stall every probe reply by `delay_ms` until [`ProbeStall::clear`].
    pub fn stall_forever(&self, delay_ms: u64) {
        if let Ok(mut state) = self.state.lock() {
            state.forever = Some(delay_ms);
        }
    }

    /// Disarm the seam: replies are answered at once again.
    pub fn clear(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.next.clear();
            state.forever = None;
        }
    }

    /// Sleep the next armed delay (if any) on the calling link thread.
    fn apply(&self) {
        let delay = self
            .state
            .lock()
            .ok()
            .and_then(|mut state| state.next.pop_front().or_else(|| state.forever));
        if let Some(delay_ms) = delay {
            std::thread::sleep(Duration::from_millis(delay_ms));
        }
    }
}

impl ClusterConfig {
    /// The production defaults for `name`/`platform`: the build's wire
    /// protocol (2), bind `0.0.0.0`, preferred port 47820.
    pub fn new(name: &str, platform: ClusterPlatform, data_version: u32) -> Self {
        Self {
            name: name.to_string(),
            platform,
            proto_version: CLUSTER_PROTOCOL_VERSION,
            data_version,
            bind_addr: "0.0.0.0".to_string(),
            preferred_port: sb_ports::CLUSTER_PREFERRED_PORT,
            transport: None,
            handshake_timeout: crate::transport::HANDSHAKE_TIMEOUT,
            connect_timeout: crate::transport::CONNECT_TIMEOUT,
            dial_budget: crate::transport::DIAL_BUDGET,
            probe_stall: None,
        }
    }

    /// Arm the test seam of the link-level reach probe (issue 698).
    pub fn with_probe_stall(mut self, stall: ProbeStall) -> Self {
        self.probe_stall = Some(stall);
        self
    }

    /// Bind another address and port (tests: `127.0.0.1`, `0`).
    pub fn with_bind(mut self, bind_addr: &str, preferred_port: u16) -> Self {
        self.bind_addr = bind_addr.to_string();
        self.preferred_port = preferred_port;
        self
    }

    /// Override the local link class (tests and the shell).
    pub fn with_transport(mut self, transport: ClusterTransportKind) -> Self {
        self.transport = Some(transport);
        self
    }

    /// Shrink (or widen) the handshake answer window (tests, CLU-02 issue
    /// 542: one fail path per reason without waiting five seconds).
    pub fn with_handshake_timeout(mut self, timeout: Duration) -> Self {
        self.handshake_timeout = timeout;
        self
    }

    /// Shrink (or widen) the per-candidate connect window (tests, issue 780
    /// Card C).
    pub fn with_connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// Shrink (or widen) the total per-dial candidate budget (tests, issue
    /// 780 Card C).
    pub fn with_dial_budget(mut self, budget: Duration) -> Self {
        self.dial_budget = budget;
        self
    }
}

struct LinkHandle {
    link_id: u64,
    conn: Arc<Mutex<TlsConn>>,
    closed: Arc<AtomicBool>,
    name: String,
    platform: ClusterPlatform,
    /// Issue 730: the instant of the last handled frame on this link, stamped
    /// by the link reader without the state lock (`note_link_seen`); the
    /// snapshot reads the age from it while the link is installed.
    last_seen_ms: Arc<AtomicI64>,
    /// Where this link came from (issue 670): `paired` | `dial` | `inbound`.
    origin: &'static str,
}

/// The redial backoff state of one paired peer (CLU-01, issue 633): the
/// consecutive failed attempts since the last successful connection and the
/// earliest instant of the next dial (`None` = dial at once).
#[derive(Debug, Clone, Copy, Default)]
struct RedialState {
    failed_attempts: u32,
    next_at: Option<Instant>,
}

/// The wake handshake of the reconnect driver: dropping the service ends the
/// wait at once instead of after the next tick.
#[derive(Default)]
struct DriverWake {
    stopped: Mutex<bool>,
    wake: Condvar,
}

impl DriverWake {
    fn wait(&self, timeout: Duration) {
        let Ok(guard) = self.stopped.lock() else {
            std::thread::sleep(timeout);
            return;
        };
        if *guard {
            return;
        }
        let _ = self.wake.wait_timeout(guard, timeout);
    }

    fn stop(&self) {
        if let Ok(mut stopped) = self.stopped.lock() {
            *stopped = true;
        }
        self.wake.notify_all();
    }
}

struct ServiceState {
    device: ThisDevice,
    pairing: Option<PairingSession>,
    /// How the last pairing attempt ended (CLU-02, issue 515); the snapshot
    /// carries it as the contract's `pairing_outcome`.
    pairing_outcome: Option<PairingOutcome>,
    /// The honest diagnostic detail of the last `failed` outcome (CLU-02,
    /// issue 542): kept for the diagnostics, never part of the snapshot or
    /// the contract.
    pairing_failure_detail: Option<String>,
    /// Refusals of paired devices, carried beside the pairing (CLU-02, issue
    /// 544): a refusal never demotes the paired row in the trust list, so the
    /// reason and instant of the last refusal live here and the snapshot lists
    /// them next to the paired row.
    refusals: HashMap<String, RefusedPeer>,
    links: HashMap<String, LinkHandle>,
    last_seen: HashMap<String, i64>,
    manual_blocks: HashSet<String>,
    /// CLU-01 (issue 633): the redial backoff of every peer that is waiting
    /// for its next automatic dial; cleared on a successful connection.
    redial: HashMap<String, RedialState>,
    /// The peers with an automatic dial running right now.
    dialing: HashSet<String>,
    frames: VecDeque<ClusterFrameTraceEntry>,
    /// Issue 766: the replication lane notes per peer device id (sorted by
    /// id), the newest lane's texts, oldest first — diagnostics export only.
    lane_notes: BTreeMap<String, Vec<String>>,
    /// Issue 639 (PLT-20, CLU-01): the cluster event log — the newest
    /// `CLUSTER_LOG_LIMIT` named events with their timestamps, newest last.
    events: VecDeque<ClusterLogEntry>,
    /// The display name of every device seen on this service, so an event
    /// after the device left the trust list keeps its name.
    names: HashMap<String, String>,
    /// The debounced presence last observed per device (the snapshot records
    /// one `linkRestored` / `linkLost` entry per change).
    presence: HashMap<String, bool>,
    /// The CLU-23 cluster-state word last observed per paired device, the
    /// bounded failure word of its blocked lane (#764) and the closed-
    /// vocabulary kinds whose digest still differed (#801); a change of any
    /// records a `syncState` entry.
    sync_states: HashMap<String, (&'static str, Option<String>, Vec<String>)>,
    /// The bounded, payload-free failure word of the newest replication lane
    /// per peer (`seed: store`, `chunk`, `key release`, #764); removed when a
    /// fresh lane reports no failure.
    replication_failures: HashMap<String, String>,
    /// Issue 801: the closed-vocabulary entity kinds whose digest still
    /// differs from the peer's per peer device (`ride`, `setting`, …),
    /// published by the newest replication lane; removed when it converges or
    /// starts fresh.
    replication_diverging: HashMap<String, Vec<String>>,
    /// Issue 670: the cause word of the last link loss per device — the
    /// `linkLost` entry that the next presence transition records carries it.
    link_lost_reasons: HashMap<String, String>,
    /// Issue 764 (Card 4): the endpoint this service last reached the peer on
    /// — the source address of an accepted inbound link or the endpoint of
    /// the last successful dial. The outbound redial prefers it over a
    /// discovery advert's address list, which can name a stale interface
    /// address.
    last_working: HashMap<String, Endpoint>,
    /// Issue 668 (design comment §3.3, NFR-53): the settle latch of the
    /// cluster status head. Every snapshot observes the precedence word of the
    /// session block and the replication aggregate; the latch keeps the 2 s
    /// recompute cadence itself, so the 1 Hz read of the screen never counts
    /// twice and the head never flickers on a single sample.
    cluster_status: ClusterStatusLatch,
}

struct Inner {
    trust: Mutex<Box<dyn ClusterTrustStorePort + Send>>,
    discovery: Mutex<Box<dyn ClusterDiscoveryPort + Send>>,
    /// The replication store of this device (rides, settings, templates,
    /// planned entries, meta, tombstones, cursors).
    replication: Mutex<Box<dyn ClusterReplicationStorePort + Send>>,
    /// The OS keystore: the identity key at start-up and the credential key a
    /// displaced link record releases (plan §10.6 point 2).
    secrets: Mutex<Box<dyn SecretPort + Send>>,
    clock: Arc<dyn ClockPort + Send + Sync>,
    config: ClusterConfig,
    cert_der: Vec<u8>,
    key_der: Vec<u8>,
    fingerprint: String,
    state: Mutex<ServiceState>,
    /// Issue 730: one snapshot at a time, so two polls cannot interleave the
    /// presence bookkeeping or observe the status latch twice.
    snapshot_lock: Mutex<()>,
    port: u16,
    stop: AtomicBool,
    next_link_id: AtomicU64,
    /// When the discovery look last started or was renewed (service start,
    /// `scan_discovery`, or the `refresh_discovery` look tick once the look is
    /// [`DISCOVERY_REFRESH_INTERVAL_MS`] old); the snapshot reads `scanning`
    /// while the look is younger than the interval.
    discovery_look_at_ms: AtomicI64,
    /// The session lane of this device (CS-04, plan §4.3): its own thread
    /// with the private current-thread `tokio` runtime driving the openraft
    /// node. The link lane hands inbound session frames over and drains the
    /// lane's outbox; the ride lane never touches it (PLT-05).
    #[cfg(feature = "session")]
    session: crate::session::SessionLane,
    /// The shell's receiver of committed remote applies (issue 692): called
    /// from the link loop after the store transaction, never held across it.
    apply_sink: Mutex<Option<Arc<dyn sb_ports::ClusterApplySink>>>,
    /// Generation of local store changes (issue 692): `notify_local_change`
    /// bumps it after the commit; each link loop pumps its replication engine
    /// when it sees a generation it has not pumped yet, so a local save does
    /// not wait for `LINK_POLL` (200 ms) before the first frame leaves.
    local_gen: AtomicU64,
}

impl Inner {
    fn now_ms(&self) -> i64 {
        self.clock.epoch_millis() as i64
    }
    /// The synchronous side of the session lane.
    #[cfg(feature = "session")]
    fn session(&self) -> crate::session::SessionLaneHandle {
        self.session.handle()
    }

    /// The contract's discovery word at `now_ms`: `scanning` while the look is
    /// younger than [`DISCOVERY_REFRESH_INTERVAL_MS`] (the always-on scan
    /// renews it on that interval), `settled` when the look has not been
    /// refreshed for an interval.
    fn discovery_state(&self, now_ms: i64) -> ClusterDiscoveryState {
        let look_at_ms = self.discovery_look_at_ms.load(Ordering::SeqCst);
        if now_ms - look_at_ms < DISCOVERY_REFRESH_INTERVAL_MS {
            ClusterDiscoveryState::Scanning
        } else {
            ClusterDiscoveryState::Settled
        }
    }

    /// The always-on look tick (issue 509): renew the discovery look when it
    /// is older than [`DISCOVERY_REFRESH_INTERVAL_MS`]. Returns true when the
    /// look was renewed. `refresh_discovery` calls this on every pass, so the
    /// shell's 1 Hz `sb-cluster` lane renews the look every interval and the
    /// contract reads `scanning` for the whole lifetime of the service.
    fn renew_discovery_look_if_due(&self) -> bool {
        let now_ms = self.now_ms();
        let look_at_ms = self.discovery_look_at_ms.load(Ordering::SeqCst);
        if now_ms - look_at_ms < DISCOVERY_REFRESH_INTERVAL_MS {
            return false;
        }
        self.discovery_look_at_ms.store(now_ms, Ordering::SeqCst);
        true
    }

    /// Append one payload-free frame to the in-memory trace (issue 766).
    /// The ring keeps at most [`FRAME_LOG_LIMIT`] entries, oldest first; when
    /// it is full a replication frame (`Rep*`) is evicted only when every
    /// slot holds a replication frame — otherwise the oldest non-replication
    /// entry goes first, so a keepalive / `SessMsg` flood cannot overwrite the
    /// exchange around a failing apply (issue 779). Traffic with no replication
    /// frame behaves as a plain ring (index 0 is popped).
    fn log_frame(&self, direction: ClusterFrameDirection, frame: &Frame) {
        if let Ok(mut state) = self.state.lock() {
            if state.frames.len() == FRAME_LOG_LIMIT {
                // Issue 779: a replication frame is evicted only when every
                // slot is a replication frame; otherwise the oldest
                // non-replication entry goes first, so a keepalive/SessMsg
                // flood cannot overwrite the exchange around a failing apply.
                match state
                    .frames
                    .iter()
                    .position(|entry| !is_replication_kind(&entry.kind))
                {
                    Some(index) => {
                        let _ = state.frames.remove(index);
                    }
                    None => {
                        state.frames.pop_front();
                    }
                }
            }
            state.frames.push_back(ClusterFrameTraceEntry {
                direction,
                kind: frame.kind().to_string(),
            });
        }
    }

    /// One cluster-log entry stamped with the injected clock (issue 639,
    /// PLT-20, CLU-01).
    fn log_entry(
        &self,
        kind: ClusterLogKind,
        device_name: &str,
        state_word: Option<&str>,
        reason: Option<&str>,
    ) -> ClusterLogEntry {
        ClusterLogEntry {
            at_ms: self.now_ms(),
            kind,
            device_name: device_name.to_string(),
            state: state_word.map(str::to_owned),
            reason: reason.map(str::to_owned),
        }
    }

    /// Append one entry to the ring, dropping the oldest at
    /// `CLUSTER_LOG_LIMIT` (issue 639, PLT-20). A consecutive repeat of the
    /// identical event — same kind, device, state and reason — collapses into
    /// the newest one instead of taking a second slot (issue 670): the entry
    /// keeps the newest instant, so a repeating cycle cannot bury the newest
    /// cause under copies of itself.
    fn push_event(state: &mut ServiceState, entry: ClusterLogEntry) {
        if let Some(last) = state.events.back_mut()
            && last.kind == entry.kind
            && last.device_name == entry.device_name
            && last.state == entry.state
            && last.reason == entry.reason
        {
            *last = entry;
            return;
        }
        while state.events.len() >= CLUSTER_LOG_LIMIT {
            state.events.pop_front();
        }
        state.events.push_back(entry);
    }

    /// Record one named cluster event under the state lock (issue 639,
    /// PLT-20, CLU-01). An empty device name records nothing (a pairing
    /// failure before the peer had a name).
    fn record_event(
        &self,
        kind: ClusterLogKind,
        device_name: &str,
        state_word: Option<&str>,
        reason: Option<&str>,
    ) {
        if device_name.is_empty() {
            return;
        }
        let entry = self.log_entry(kind, device_name, state_word, reason);
        if let Ok(mut state) = self.state.lock() {
            Self::push_event(&mut state, entry);
        }
    }

    /// Record one `linkRestored` / `linkLost` entry per debounced presence
    /// change (issue 639, PLT-20, CLU-01): the first observation of a live
    /// link is a restore, an offline peer that was never connected records
    /// nothing. Issue 670: the entry carries the link's cause — the origin
    /// (`paired` | `dial` | `inbound`) on a restore, the recorded loss cause
    /// on a loss.
    fn note_link_transitions(state: &mut ServiceState, links: &[ClusterPeerLink], now_ms: i64) {
        for link in links {
            let previous = state
                .presence
                .get(&link.device_id)
                .copied()
                .unwrap_or(false);
            if previous == link.connected {
                continue;
            }
            state
                .presence
                .insert(link.device_id.clone(), link.connected);
            let kind = if link.connected {
                ClusterLogKind::LinkRestored
            } else {
                ClusterLogKind::LinkLost
            };
            let reason = if link.connected {
                state
                    .links
                    .get(&link.device_id)
                    .map(|handle| handle.origin.to_string())
            } else {
                state.link_lost_reasons.remove(&link.device_id).or_else(|| {
                    // No link end was seen: the debounced presence aged out
                    // while the link is still installed — the silence window
                    // is the cause (CLU-01).
                    state
                        .links
                        .contains_key(&link.device_id)
                        .then(|| "keepalive silence".to_string())
                })
            };
            // Issue 738: a lost link names how old the peer's last frame is.
            let reason = match (link.connected, reason, link.last_seen_age_ms) {
                (false, Some(cause), Some(age)) => {
                    Some(format!("{cause}, last seen {} ago", age_phrase(age)))
                }
                (_, reason, _) => reason,
            };
            let device_name = state
                .names
                .get(&link.device_id)
                .cloned()
                .unwrap_or_else(|| link.device_id.clone());
            Self::push_event(
                state,
                ClusterLogEntry {
                    at_ms: now_ms,
                    kind,
                    device_name,
                    state: None,
                    reason,
                },
            );
        }
    }

    /// Record the session lane's lifecycle events in the cluster log (issue
    /// 670): formed, adopted, leader changed, the quorum and membership
    /// changes and the permit answers (issue 738). The lane stamps none
    /// itself — the service stamps them with the injected clock when it moves
    /// them out of the lane's queue.
    #[cfg(feature = "session")]
    fn note_session_events(
        state: &mut ServiceState,
        events: Vec<crate::session::SessionLogEvent>,
        now_ms: i64,
    ) {
        for event in events {
            Self::push_event(
                state,
                ClusterLogEntry {
                    at_ms: now_ms,
                    kind: event.kind,
                    device_name: event.device_name,
                    state: event.state,
                    reason: event.reason,
                },
            );
        }
    }

    /// Keep the bounded, payload-free failure word of one peer's newest
    /// replication lane (#764): a `None` from a fresh healthy lane clears the
    /// previous word; a word outside the closed vocabulary is reduced to its
    /// step or dropped (`closed_failure_word`).
    fn record_replication_failure(&self, device_id: &str, failure: Option<&str>) {
        let word = failure.and_then(closed_failure_word);
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        match word {
            Some(word) => {
                state
                    .replication_failures
                    .insert(device_id.to_string(), word);
            }
            None => {
                state.replication_failures.remove(device_id);
            }
        }
    }

    /// Issue 801: keep the closed-vocabulary words of the kinds whose digest
    /// still differs from the peer's; a converged or fresh lane clears it.
    fn record_replication_diverging(&self, device_id: &str, kinds: &[String]) {
        let words = closed_diverging_kinds(kinds);
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if words.is_empty() {
            state.replication_diverging.remove(device_id);
        } else {
            state
                .replication_diverging
                .insert(device_id.to_string(), words);
        }
    }

    /// Record one `syncState` entry per CLU-23 word of a paired peer (issue
    /// 639, PLT-20, CLU-23): blocked → `error`, stale → `degraded`, pending →
    /// `syncing`, current → `synced`. Issue 738: the first observation is
    /// logged too, and the reason names the cause with the pending count and
    /// the last convergence instant. Issue 801: a pending lane names the
    /// kinds that block convergence.
    fn note_sync_transitions(
        state: &mut ServiceState,
        replication: &[PeerReplicationState],
        now_ms: i64,
    ) {
        for row in replication {
            let word = sync_state_word(row.state);
            // Issue 764: a blocked cursor names the failing step of its lane
            // when the lane reported one (payload-free, closed vocabulary).
            let failure = (row.state == ReplicationState::Blocked)
                .then(|| state.replication_failures.get(&row.device_id).cloned())
                .flatten();
            // Issue 801: a pending lane names the kinds whose digest differs.
            let diverging = (row.state == ReplicationState::Pending)
                .then(|| state.replication_diverging.get(&row.device_id).cloned())
                .flatten()
                .unwrap_or_default();
            let current = (word, failure.clone(), diverging.clone());
            let previous = state.sync_states.get(&row.device_id).cloned();
            if previous == Some(current.clone()) {
                continue;
            }
            state.sync_states.insert(row.device_id.clone(), current);
            let device_name = state
                .names
                .get(&row.device_id)
                .cloned()
                .unwrap_or_else(|| row.device_id.clone());
            Self::push_event(
                state,
                ClusterLogEntry {
                    at_ms: now_ms,
                    kind: ClusterLogKind::SyncState,
                    device_name,
                    state: Some(word.to_string()),
                    reason: sync_state_reason(row, failure.as_deref(), &diverging, now_ms),
                },
            );
        }
    }

    fn send_frame(&self, conn: &mut TlsConn, frame: &Frame) -> bool {
        // Log before the write: the peer's frame log is read right after it
        // receives the frame, so the entry must exist by then.
        self.log_frame(ClusterFrameDirection::Tx, frame);
        conn.write_frame(frame).is_ok()
    }

    fn record_refused(
        &self,
        device_id: &str,
        name: &str,
        platform: ClusterPlatform,
        reason: RefusalReason,
    ) {
        let asked_at_ms = self.now_ms();
        let refused = RefusedPeer {
            device_id: device_id.to_string(),
            name: name.to_string(),
            platform,
            asked_at_ms,
            reason,
        };
        // CLU-02 (issue 544): a refusal beside a pairing never demotes the
        // paired row. The pairing keeps its pin and the refusal is carried
        // separately — the snapshot lists it beside the paired row, the trust
        // list is left untouched.
        if self.paired_peer(device_id).is_some() {
            let _ = self.state.lock().map(|mut state| {
                state.names.insert(device_id.to_string(), name.to_string());
                state.refusals.insert(device_id.to_string(), refused)
            });
            return;
        }
        if let Ok(mut state) = self.state.lock() {
            state.names.insert(device_id.to_string(), name.to_string());
        }
        if let Ok(mut trust) = self.trust.lock() {
            let _ = trust.upsert_refused(&refused);
        }
    }

    /// Undo a pairing row this handshake wrote (CLU-02, issue 544): the
    /// previous row (a re-pairing of an already trusted peer) comes back, or
    /// the row is removed when there was none — so a failure leaves neither
    /// side paired.
    fn restore_pairing(&self, device_id: &str, previous: Option<&TrustedPeer>) {
        let _ = self.trust.lock().map(|mut trust| match previous {
            Some(previous) => trust.upsert_paired(previous),
            None => trust.remove_peer(device_id),
        });
        let _ = self
            .state
            .lock()
            .map(|mut state| state.refusals.remove(device_id));
    }

    fn refuse(&self, conn: &mut TlsConn, peer: &PeerAdvert, reason: RefusalReason) {
        // Record the refusal before the wire answer: the peer's snapshot is
        // read right after it receives `Refuse`, so the row must already be
        // persisted (no race between the accepting thread and the snapshot).
        self.record_refused(&peer.id, &peer.name, peer.platform, reason);
        self.send_frame(
            conn,
            &Frame::Refuse {
                reason: reason.word().to_string(),
            },
        );
    }

    /// Record how the last pairing attempt ended (CLU-02, issue 515): the
    /// snapshot carries it as the contract's `pairing_outcome` — set by the
    /// joining side after a code attempt and by the admitting side while a
    /// session runs and when it ends.
    fn note_pairing_outcome(&self, outcome: PairingOutcome, device_name: &str) {
        // Issue 639 (PLT-20, CLU-01): a pairing outcome is one of the named
        // cluster-log events — `paired` on success, `pairing refused` with its
        // reason word on a refusal or a failed attempt.
        // Issue 738: a wrong code, an expired window and a cancel are named
        // events too (the wrong code carries its attempt count, never the
        // code itself).
        let event: Option<(ClusterLogKind, Option<String>)> = match outcome {
            PairingOutcome::Paired => Some((ClusterLogKind::Paired, None)),
            PairingOutcome::Refused { reason } => Some((
                ClusterLogKind::PairingRefused,
                Some(reason.word().to_string()),
            )),
            PairingOutcome::Failed { reason } => Some((
                ClusterLogKind::PairingRefused,
                Some(reason.word().to_string()),
            )),
            PairingOutcome::WrongCode { attempts_left } => Some((
                ClusterLogKind::PairingCodeRejected,
                Some(format!("wrong code, {attempts_left} attempts left")),
            )),
            PairingOutcome::Expired => Some((
                ClusterLogKind::PairingRefused,
                Some("code expired".to_string()),
            )),
            PairingOutcome::Cancelled => Some((
                ClusterLogKind::PairingRefused,
                Some("code cancelled".to_string()),
            )),
        };
        let entry = event
            .filter(|_| !device_name.is_empty())
            .map(|(kind, reason)| self.log_entry(kind, device_name, None, reason.as_deref()));
        if let Ok(mut state) = self.state.lock() {
            state.pairing_outcome = Some(outcome);
            state.pairing_failure_detail = None;
            if let Some(entry) = entry {
                Self::push_event(&mut state, entry);
            }
        }
    }

    /// CLU-02 (issue 542): record a defined pairing failure together with its
    /// honest diagnostic detail. The snapshot carries only the reason word;
    /// the detail is readable through [`ClusterService::pairing_failure_detail`]
    /// for the diagnostics report and never enters the contract.
    fn note_pairing_failure(
        &self,
        reason: PairingFailure,
        detail: &str,
        device_name: &str,
        device_id: &str,
    ) {
        self.note_pairing_failure_with_log_reason(
            reason,
            detail,
            reason.word(),
            device_name,
            device_id,
        );
    }

    /// Same as [`Self::note_pairing_failure`], with an explicit `pairingRefused`
    /// log reason (issue 780, Card D): the failed pairing dial names the
    /// dialled candidates (`unreachable via <address:port>, …`) in the log and
    /// the diagnostics export, while the contract word stays `unreachable` and
    /// `detail` stays the diagnostics text (the OS error with the candidates
    /// appended).
    fn note_pairing_failure_with_log_reason(
        &self,
        reason: PairingFailure,
        detail: &str,
        log_reason: &str,
        device_name: &str,
        device_id: &str,
    ) {
        sb_ports::record_failure(
            sb_ports::FailureRecord::new(
                sb_ports::FailureScope::Cluster,
                sb_ports::FailureOperation::Pair,
                reason.word(),
            )
            .detail(detail)
            .entity("device", device_id),
        );
        let entry = if device_name.is_empty() {
            None
        } else {
            Some(self.log_entry(
                ClusterLogKind::PairingRefused,
                device_name,
                None,
                Some(log_reason),
            ))
        };
        if let Ok(mut state) = self.state.lock() {
            state.pairing_outcome = Some(PairingOutcome::Failed { reason });
            state.pairing_failure_detail = Some(detail.to_string());
            if let Some(entry) = entry {
                Self::push_event(&mut state, entry);
            }
        }
    }

    /// The failure reason of a failed read/write on the handshake link: a
    /// timeout is `no answer`, every other I/O failure is `link dropped`.
    fn frame_failure(error: &crate::protocol::ReadFrameError) -> PairingFailure {
        if error.is_timeout() {
            PairingFailure::NoAnswer
        } else {
            PairingFailure::LinkDropped
        }
    }

    fn device(&self) -> ThisDevice {
        self.state
            .lock()
            .map(|state| state.device.clone())
            .unwrap_or_else(|_| ThisDevice {
                id: String::new(),
                short_id: String::new(),
                name: self.config.name.clone(),
                platform: self.config.platform,
                transport: ClusterTransportKind::Unknown,
            })
    }

    /// Run one step against the replication store under its lock.
    fn with_replication<R>(
        &self,
        step: impl FnOnce(&mut dyn ClusterReplicationStorePort) -> R,
    ) -> Option<R> {
        let mut guard = self.replication.lock().ok()?;
        Some(step(guard.as_mut()))
    }

    /// Tell the shell's apply sink about the remote records this step
    /// committed to the store (issue 692). The sink is cloned under the lock
    /// and called outside it, so a shell job queue never blocks a link step.
    fn notify_applied(&self, output: &EngineOutput) {
        if output.applied.is_empty() {
            return;
        }
        let sink = self.apply_sink.lock().ok().and_then(|guard| guard.clone());
        if let Some(sink) = sink {
            sink.applied(&output.applied);
        }
    }

    /// Queue an engine step's frames on the link and log them. A `Refuse`
    /// frame is queued ahead of the bulk queue; the caller closes the channel
    /// after a refusal (issue 764). `urgent` puts the step ahead of the bulk
    /// queue, which the lane's
    /// opening `RepHello` uses to stay the channel's first replication frame
    /// even when the session outbox already holds its `SessHello`.
    ///
    /// The frames are logged **before** anything is written and the queue is
    /// filled without the connection lock, so no caller holds `conn` across a
    /// step (issue 669: a whole catch-up in one locked write burst starved
    /// the loop's own reader and its keepalive).
    fn queue_engine_output(&self, outbound: &mut Outbound, output: EngineOutput, urgent: bool) {
        let mut frames = output.frames;
        if let Some(reason) = output.refuse {
            frames.push(Frame::Refuse {
                reason: reason.word().to_string(),
            });
        }
        for frame in &frames {
            self.log_frame(ClusterFrameDirection::Tx, frame);
            if urgent || matches!(frame, Frame::Refuse { .. }) {
                outbound.push_urgent(frame);
            } else {
                outbound.push_bulk(frame);
            }
        }
    }

    /// The replication state of every paired peer (replication plan §4.6):
    /// `blocked` beats `stale`, `stale` is a peer that is not connected,
    /// `pending` means the peer has not confirmed everything, `current` is
    /// the converged connected peer.
    fn replication_states(
        &self,
        paired: &[TrustedPeer],
        links: &[ClusterPeerLink],
    ) -> Vec<PeerReplicationState> {
        self.with_replication(|store| {
            let cursors = store.cursors().unwrap_or_default();
            let last_hlc = EntityKind::ALL
                .iter()
                .filter_map(|kind| store.digest(*kind).ok())
                .filter_map(|digest| digest.newest_hlc)
                .max_by(|a, b| a.order(b));
            paired
                .iter()
                .map(|peer| {
                    let cursor = cursors
                        .iter()
                        .find(|cursor| cursor.device_id == peer.device_id);
                    let (peer_acked, last_converged_at_ms, stored_state) = match cursor {
                        Some(cursor) => (
                            cursor.peer_acked_local_seq,
                            cursor.last_converged_at_ms,
                            cursor.state,
                        ),
                        None => (0, None, ReplicationState::Pending),
                    };
                    let pending_count = store.pending_count(peer_acked).unwrap_or(0);
                    let connected = links
                        .iter()
                        .find(|link| link.device_id == peer.device_id)
                        .map(|link| link.connected)
                        .unwrap_or(false);
                    let state = if stored_state == ReplicationState::Blocked {
                        ReplicationState::Blocked
                    } else if !connected {
                        ReplicationState::Stale
                    } else if stored_state == ReplicationState::Current && pending_count == 0 {
                        ReplicationState::Current
                    } else {
                        ReplicationState::Pending
                    };
                    PeerReplicationState {
                        device_id: peer.device_id.clone(),
                        state,
                        pending_count,
                        last_converged_at_ms,
                        last_hlc: last_hlc.clone(),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
    }

    fn snapshot(&self) -> ClusterSnapshot {
        // Issue 730: one snapshot at a time. The state lock is never held
        // across the replication store or the session lane: the link reader
        // stamps presence without it (atomic `last_seen_ms`), so a slow store
        // stalls only this snapshot and never the keepalive.
        let _serialized = self.snapshot_lock.lock();
        let now_ms = self.now_ms();
        // Issue 670: the session lane reports its lifecycle transitions (formed,
        // adopted, leader changed); drain them before the state lock and record
        // them with the injected clock below.
        #[cfg(feature = "session")]
        let session_events = self.session().drain_log_events();
        let discovery = self.discovery_state(now_ms);
        let this_device = self.device();
        let mut nearby: Vec<PeerAdvert> = self
            .discovery
            .lock()
            .map(|discovery| discovery.peers())
            .unwrap_or_default();
        nearby.retain(|peer| peer.id != this_device.id);
        let (paired, mut refused) = match self.trust.lock() {
            Ok(trust) => (
                trust.peers().unwrap_or_default(),
                trust.refused().unwrap_or_default(),
            ),
            Err(_) => (Vec::new(), Vec::new()),
        };
        // First state lock: read the in-memory bookkeeping only — the refusal
        // notes, the pairing window and the per-peer link seeds (the atomic
        // presence instant of an installed link, the stored instant otherwise).
        let (notes, pairing, pairing_outcome, link_seeds) = {
            let Ok(mut state) = self.state.lock() else {
                return ClusterSnapshot {
                    this_device,
                    nearby,
                    paired,
                    refused,
                    links: Vec::new(),
                    pairing: None,
                    pairing_outcome: None,
                    protocol_version: self.config.proto_version,
                    data_version: self.config.data_version,
                    replication: Vec::new(),
                    discovery,
                    cluster_status: ClusterStatus::NoSession,
                    session: self.session_block(),
                };
            };
            // CLU-02 (issue 544): a refusal beside a pairing is carried
            // separately and listed next to the paired row (the trust list
            // never demotes it).
            let mut notes: Vec<RefusedPeer> = state
                .refusals
                .values()
                .filter(|note| paired.iter().any(|peer| peer.device_id == note.device_id))
                .cloned()
                .collect();
            notes.sort_by_key(|note| (note.asked_at_ms, note.device_id.clone()));
            let pairing = state
                .pairing
                .as_ref()
                .filter(|session| !session.is_expired(now_ms))
                .map(|session| PairingCode {
                    code: session.shown_code(now_ms),
                    issued_at_ms: session.issued_at_ms(),
                });
            // A session whose 120 s window closed reads as `expired`, whatever
            // the last attempt recorded (CLU-02, issue 515).
            let pairing_outcome = if state
                .pairing
                .as_ref()
                .is_some_and(|session| session.is_expired(now_ms))
            {
                Some(PairingOutcome::Expired)
            } else {
                state.pairing_outcome
            };
            for peer in &paired {
                state
                    .names
                    .insert(peer.device_id.clone(), peer.name.clone());
            }
            let mut device_ids: BTreeSet<String> = BTreeSet::new();
            for peer in &paired {
                device_ids.insert(peer.device_id.clone());
            }
            for device_id in state.links.keys() {
                device_ids.insert(device_id.clone());
            }
            for device_id in state.last_seen.keys() {
                device_ids.insert(device_id.clone());
            }
            let seeds: Vec<(String, Option<Arc<AtomicI64>>, Option<i64>)> = device_ids
                .into_iter()
                .map(|device_id| {
                    let live = state
                        .links
                        .get(&device_id)
                        .map(|link| link.last_seen_ms.clone());
                    let stored = state.last_seen.get(&device_id).copied();
                    (device_id, live, stored)
                })
                .collect();
            (notes, pairing, pairing_outcome, seeds)
        };
        refused.extend(notes);
        // Outside the state lock: the debounced presence, the live link level,
        // the replication rows (store) and the session block (lane).
        let links: Vec<ClusterPeerLink> = link_seeds
            .into_iter()
            .map(|(device_id, live, stored)| {
                let (connected, last_seen_ms) = match live {
                    Some(last_seen) => {
                        // CLU-01 (issue 633): the debounced presence — lost
                        // only after 5 s without an answered keepalive, and
                        // connected again on the first answered one.
                        let last = last_seen.load(Ordering::SeqCst);
                        let age_ms = (now_ms - last).max(0) as u64;
                        (link_present(Some(age_ms)), Some(last))
                    }
                    None => (false, stored),
                };
                let link_level = if connected {
                    self.live_link_level(this_device.transport, &device_id, &nearby)
                } else {
                    0
                };
                ClusterPeerLink {
                    device_id,
                    connected,
                    last_seen_age_ms: last_seen_ms.map(|ms| (now_ms - ms).max(0) as u64),
                    link_level,
                }
            })
            .collect();
        let replication = self.replication_states(&paired, &links);
        // Issue 668 (design comment §3.1/§3.3, NFR-53): the cluster status head
        // the Cluster screen prints big at the top — the precedence word of the
        // session block and the replication aggregate, settled by the latch on
        // the 2 s recompute (the same place as the issue 633 debounces). The
        // aggregate (`clusterState`) is the worst of the paired rows, unchanged,
        // and stays for the Diagnostics cluster log.
        let session = self.session_block();
        // Second state lock: the pure in-memory bookkeeping — latch observe,
        // presence/sync transition entries and session events.
        let Ok(mut state) = self.state.lock() else {
            return ClusterSnapshot {
                this_device,
                nearby,
                paired,
                refused,
                links,
                pairing,
                pairing_outcome,
                protocol_version: self.config.proto_version,
                data_version: self.config.data_version,
                replication,
                discovery,
                cluster_status: ClusterStatus::NoSession,
                session,
            };
        };
        let cluster_status = observe_cluster_status(
            &mut state.cluster_status,
            now_ms,
            session.as_ref(),
            &replication,
            &links,
        );
        // Issue 639 (PLT-20, CLU-01): observe the debounced presence and the
        // CLU-23 sync state of every peer and record the transitions as named
        // cluster-log events.
        Inner::note_link_transitions(&mut state, &links, now_ms);
        Inner::note_sync_transitions(&mut state, &replication, now_ms);
        #[cfg(feature = "session")]
        Inner::note_session_events(&mut state, session_events, now_ms);
        ClusterSnapshot {
            this_device,
            nearby,
            paired,
            refused,
            links,
            pairing,
            pairing_outcome,
            protocol_version: self.config.proto_version,
            data_version: self.config.data_version,
            replication,
            discovery,
            cluster_status,
            session,
        }
    }

    /// The session block of the snapshot (CLU-03): what the session lane
    /// published from the replicated membership table, `None` while no session
    /// exists. Without the `session` feature this build has no session.
    fn session_block(&self) -> Option<sb_ports::ClusterSessionState> {
        #[cfg(feature = "session")]
        {
            self.session().session_state()
        }
        #[cfg(not(feature = "session"))]
        {
            None
        }
    }

    /// CLU-19 amendment (issue 633): the debounced three-bar level of a live
    /// link. The session lane's per-peer link meter (CS-07's probe round
    /// trips, the 2 s recompute and the level hysteresis) is the one
    /// measurement; without that lane (or before its first sample) the link
    /// reads 1 — level 3 only for a wired link end to end.
    fn live_link_level(
        &self,
        own_transport: ClusterTransportKind,
        device_id: &str,
        nearby: &[PeerAdvert],
    ) -> u8 {
        #[cfg(feature = "session")]
        if let Some(level) = self.session().link_level(device_id) {
            return level.clamp(1, 3);
        }
        #[cfg(not(feature = "session"))]
        let _ = device_id;
        let peer_wired = nearby
            .iter()
            .find(|peer| peer.id == device_id)
            .is_some_and(|peer| peer.transport == ClusterTransportKind::Wired);
        if own_transport == ClusterTransportKind::Wired && peer_wired {
            3
        } else {
            1
        }
    }

    /// CLU-01 (issue 633): one pass of the reconnect driver — dial every
    /// paired peer that is on the local network right now, has no installed
    /// link, is not held closed by a deliberate `disconnect` and not waiting
    /// out its backoff, at most one dial in flight per peer. Each dial runs
    /// on its own thread so the 1 s tick never blocks on an unreachable peer.
    fn reconnect_pass(self: &Arc<Self>) {
        let paired = self
            .trust
            .lock()
            .map(|trust| trust.peers().unwrap_or_default())
            .unwrap_or_default();
        let nearby = self
            .discovery
            .lock()
            .map(|discovery| discovery.peers())
            .unwrap_or_default();
        let now = Instant::now();
        let mut to_dial: Vec<String> = Vec::new();
        {
            let Ok(mut state) = self.state.lock() else {
                return;
            };
            for peer in &paired {
                let device_id = &peer.device_id;
                if state.manual_blocks.contains(device_id) {
                    continue;
                }
                // CLU-01 (issue 669): only a peer without an installed link
                // is dialled. An installed link is owned by its loop, which
                // ends it on the lost-silence window; the debounced presence
                // aging out during a long catch-up is not a redial signal.
                if !link_redial_due(state.links.contains_key(device_id)) {
                    state.redial.remove(device_id);
                    continue;
                }
                if state.dialing.contains(device_id) {
                    continue;
                }
                if !nearby.iter().any(|nearby| &nearby.id == device_id) {
                    continue;
                }
                let entry = state.redial.entry(device_id.clone()).or_default();
                if let Some(next_at) = entry.next_at
                    && now < next_at
                {
                    continue;
                }
                state.dialing.insert(device_id.clone());
                to_dial.push(device_id.clone());
            }
        }
        for device_id in to_dial {
            let inner = Arc::clone(self);
            std::thread::spawn(move || {
                let connected = inner.dial_paired(&device_id);
                inner.note_dial_finished(&device_id, connected);
            });
        }
    }

    /// One automatic dial finished. A failed dial counts one more backoff step
    /// (1 s → 2 s → 4 s → 8 s → 15 s cap); a successful one was already reset
    /// by `install_link`.
    fn note_dial_finished(&self, device_id: &str, connected: bool) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if connected {
            return;
        }
        state.dialing.remove(device_id);
        if state.manual_blocks.contains(device_id) {
            return;
        }
        let entry = state.redial.entry(device_id.to_string()).or_default();
        entry.failed_attempts = entry.failed_attempts.saturating_add(1).max(1);
        let delay = redial_delay_ms(entry.failed_attempts);
        entry.next_at = Some(Instant::now() + Duration::from_millis(delay));
    }

    /// The captured display name of a device (issue 670): the name the
    /// service last saw for it, this device's own name for its own id, the id
    /// itself when nothing was ever captured.
    #[cfg(feature = "session")]
    fn device_label(&self, device_id: &str) -> String {
        let state = self.state.lock();
        match state.ok() {
            Some(state) => state.names.get(device_id).cloned().unwrap_or_else(|| {
                if state.device.id == device_id {
                    state.device.name.clone()
                } else {
                    device_id.to_string()
                }
            }),
            None => device_id.to_string(),
        }
    }

    fn nearby_peer(&self, device_id: &str) -> Option<PeerAdvert> {
        self.discovery
            .lock()
            .ok()
            .map(|discovery| {
                discovery
                    .peers()
                    .into_iter()
                    .find(|peer| peer.id == device_id)
            })
            .unwrap_or(None)
    }

    fn paired_peer(&self, device_id: &str) -> Option<TrustedPeer> {
        self.trust
            .lock()
            .ok()
            .and_then(|trust| trust.peers().ok())
            .and_then(|peers| peers.into_iter().find(|peer| peer.device_id == device_id))
    }

    #[allow(clippy::too_many_arguments)]
    fn install_link(
        self: &Arc<Self>,
        device_id: String,
        name: String,
        platform: ClusterPlatform,
        transport: ClusterTransportKind,
        mut conn: TlsConn,
        reachable: Endpoint,
        origin: &'static str,
    ) {
        // CLU-01 (issue 669): a link write blocks at most one short write
        // tick on a full socket window; the link never inherits the 5 s
        // handshake timeout, so a slow peer cannot stall the reader and the
        // keepalive.
        conn.set_write_timeout(Some(LINK_WRITE_TIMEOUT));
        let conn = Arc::new(Mutex::new(conn));
        let closed = Arc::new(AtomicBool::new(false));
        let link_id = self.next_link_id.fetch_add(1, Ordering::SeqCst);
        let last_seen = Arc::new(AtomicI64::new(0));
        let (previous, replaced) = {
            let Ok(mut state) = self.state.lock() else {
                return;
            };
            let now_ms = self.now_ms();
            last_seen.store(now_ms, Ordering::SeqCst);
            state.manual_blocks.remove(&device_id);
            // CLU-01 (issue 633): a successful connection resets the redial
            // backoff of the peer.
            state.redial.remove(&device_id);
            state.dialing.remove(&device_id);
            // A successful link makes an earlier refusal stale (CLU-02, issue
            // 544): the refusal carried beside the pairing goes away.
            state.refusals.remove(&device_id);
            state.last_seen.insert(device_id.clone(), now_ms);
            state.names.insert(device_id.clone(), name.clone());
            state.last_working.insert(device_id.clone(), reachable);
            // Issue 670: the next `linkRestored` entry names where the link
            // came from; a pending loss cause of an older link is stale.
            state.link_lost_reasons.remove(&device_id);
            let replaced = state.links.contains_key(&device_id);
            if replaced {
                // Issue 730: a link installed over a live link replaces it
                // silently for the presence map (still connected) — record
                // the replacement so the cluster log shows why the peer's
                // exchange restarted.
                Self::push_event(
                    &mut state,
                    ClusterLogEntry {
                        at_ms: now_ms,
                        kind: ClusterLogKind::LinkLost,
                        device_name: name.clone(),
                        state: None,
                        reason: Some("replaced".to_string()),
                    },
                );
            }
            let previous = state.links.insert(
                device_id.clone(),
                LinkHandle {
                    link_id,
                    conn: conn.clone(),
                    closed: closed.clone(),
                    name: name.clone(),
                    platform,
                    last_seen_ms: last_seen.clone(),
                    origin,
                },
            );
            (previous, replaced)
        };
        if let Some(previous) = previous {
            previous.closed.store(true, Ordering::SeqCst);
            if let Ok(mut old) = previous.conn.lock() {
                old.shutdown();
            }
        }
        let (session_tx, session_rx) = std::sync::mpsc::channel::<Frame>();
        #[cfg(feature = "session")]
        {
            // A replaced link releases its session outbox first; the new link
            // registers and sends its `SessHello` (the first session frame,
            // plan §4.2).
            if replaced {
                self.session().link_down(&device_id);
            }
            self.session()
                .link_up(&device_id, &name, platform, transport, session_tx);
        }
        #[cfg(not(feature = "session"))]
        {
            let _ = (replaced, session_tx, transport);
        }
        let inner = self.clone();
        std::thread::spawn(move || {
            inner.run_link_loop(device_id, link_id, conn, closed, last_seen, session_rx)
        });
    }

    fn run_link_loop(
        self: Arc<Self>,
        device_id: String,
        link_id: u64,
        conn: Arc<Mutex<TlsConn>>,
        closed: Arc<AtomicBool>,
        last_seen: Arc<AtomicI64>,
        session_rx: std::sync::mpsc::Receiver<Frame>,
    ) {
        let mut last_ping = Instant::now();
        let mut last_rx = Instant::now();
        let mut last_pump = Instant::now();
        // Issue 692: the local-change generation last pumped on this link.
        let mut seen_gen = self.local_gen.load(Ordering::SeqCst);
        #[cfg(feature = "session")]
        let mut last_probe = Instant::now();
        #[cfg(feature = "session")]
        let mut probe_in_flight: Option<(u64, Instant)> = None;
        #[cfg(feature = "session")]
        let mut probe_seq: u64 = 0;
        let mut reader = FrameReader::new();
        #[cfg(feature = "session")]
        let mut session_ready = false;
        #[cfg(not(feature = "session"))]
        let _ = &session_rx;
        // The replication lane of this channel (replication plan §4.4): its
        // engine runs on its own worker thread (issue 730) so the connection
        // reader never blocks on the replication store. It starts with
        // `RepHello` only because this link was installed after `Accepted` /
        // `PairConfirm` — never before trust (CLU-22).
        let own_id = self.device().id;
        let (engine_tx, engine_rx) = std::sync::mpsc::channel::<EngineInput>();
        let (reply_tx, reply_rx) = std::sync::mpsc::channel::<EngineReply>();
        let worker = Arc::clone(&self);
        let worker_device = device_id.clone();
        std::thread::spawn(move || {
            worker.run_replication_worker(own_id, worker_device, engine_rx, reply_tx)
        });
        // A failed write does not end the reader at once: the peer may have
        // sent `Refuse` just before closing, and that frame still has to be
        // read (the refused row would otherwise never be recorded).
        let mut outbound = Outbound::default();
        // `can_send` is the channel's writability: a failed write or a refused
        // sub-version ends it. `lane_open` is the replication lane of this
        // channel (issue 764): a lane that stopped in an error keeps the
        // channel's keepalive, session and probe frames flowing.
        let mut can_send = true;
        let mut lane_open = true;
        // Issue 782: the bounded backoff of a failed replication lane on this
        // live channel (same `redial_delay_ms` table, reset on convergence).
        let mut lane_attempt: u32 = 0;
        let mut lane_retry_at: Option<Instant> = None;
        let mut engine_inflight: usize = 0;
        let mut want_tick = false;
        let mut end_cause: Option<String> = None;
        // Issue 670: every exit of the loop names why the link ended — the
        // `linkLost` entry that the next presence transition records carries
        // this cause word. An empty cause means the service is shutting down.
        let cause: String = loop {
            if closed.load(Ordering::SeqCst) || self.stop.load(Ordering::SeqCst) {
                break if self.stop.load(Ordering::SeqCst) {
                    String::new()
                } else if self
                    .state
                    .lock()
                    .map(|state| state.manual_blocks.contains(&device_id))
                    .unwrap_or(false)
                {
                    "disconnect".to_string()
                } else {
                    "replaced".to_string()
                };
            }
            match read_link_step(&conn, &mut reader) {
                LinkStep::Closed(end) => break end.word().to_string(),
                LinkStep::Frame(frame) => {
                    let mut lane = LinkLane {
                        device_id: &device_id,
                        last_seen: &last_seen,
                        conn: &conn,
                        engine_tx: &engine_tx,
                        lane_open,
                        can_send: &mut can_send,
                        outbound: &mut outbound,
                        last_rx: &mut last_rx,
                        end_cause: &mut end_cause,
                        #[cfg(feature = "session")]
                        session_ready: &mut session_ready,
                        #[cfg(feature = "session")]
                        probe_in_flight: &mut probe_in_flight,
                    };
                    let keep = self.handle_link_frame(&mut lane, frame);
                    let frame_cause = end_cause
                        .take()
                        .unwrap_or_else(|| "frame error".to_string());
                    if !keep {
                        break frame_cause;
                    }
                    // A frame received: the replication lane pumps at once.
                    last_pump = Instant::now();
                    seen_gen = self.local_gen.load(Ordering::SeqCst);
                    self.pump_link(
                        &engine_tx,
                        &mut engine_inflight,
                        &mut want_tick,
                        &mut outbound,
                        &mut can_send,
                        lane_open,
                        &mut last_ping,
                    );
                }
                LinkStep::Idle => {
                    // Issue 692: a local store change pumps at once (the loop
                    // already turns every `LINK_READ_TICK`), so a save does not
                    // wait up to `LINK_POLL` before the first frame leaves. The
                    // `LINK_POLL` tick stays the fallback for keepalive/digest
                    // settle.
                    let generation = self.local_gen.load(Ordering::SeqCst);
                    if generation != seen_gen || last_pump.elapsed() >= LINK_POLL {
                        seen_gen = generation;
                        last_pump = Instant::now();
                        self.pump_link(
                            &engine_tx,
                            &mut engine_inflight,
                            &mut want_tick,
                            &mut outbound,
                            &mut can_send,
                            lane_open,
                            &mut last_ping,
                        );
                    }
                }
            }
            // Issue 730: queue what the replication worker produced, then the
            // session frames and the bounded outbound pump.
            while let Ok(reply) = reply_rx.try_recv() {
                engine_inflight = engine_inflight.saturating_sub(1);
                // Issue 764: keep the bounded failure word of the lane so the
                // next `syncState` entry names the failing step; a healthy
                // reply clears it.
                self.record_replication_failure(&device_id, reply.failure.as_deref());
                // Issue 801: keep the closed-vocabulary kinds whose digest
                // still differs so the next `syncState` names the blocker.
                self.record_replication_diverging(&device_id, &reply.diverging);
                // Issue 764: a refused replication sub-version still ends the
                // channel — its `Refuse` frame goes out, then nothing more is
                // sent on it.
                let refuses = reply.output.refuse.is_some();
                // Issue 764: a lane that stopped in an error ends only this
                // lane's `Rep*` frames. The channel's keepalive, session and
                // probe frames keep flowing, so the peer does not see a
                // silent link and close it after the 5 s silence window.
                let failed = !refuses && (reply.failed || reply.output.close);
                // Issue 782: a failed open lane is reopened on this same
                // channel after the bounded backoff; a failed reply of a
                // lane already closed (a frame the dead engine saw before it
                // closed) is ignored for the backoff accounting.
                if failed && lane_open {
                    lane_open = false;
                    lane_attempt = lane_attempt.saturating_add(1);
                    lane_retry_at =
                        Some(Instant::now() + Duration::from_millis(redial_delay_ms(lane_attempt)));
                    engine_inflight = 0;
                } else if !failed && reply.converged {
                    lane_attempt = 0;
                }
                if lane_open && can_send {
                    self.queue_engine_output(&mut outbound, reply.output, reply.urgent);
                }
                if refuses {
                    can_send = false;
                }
            }
            // Issue 782: reopen a failed lane on the same live channel once
            // its backoff elapsed, only between lanes (no old lane frame or
            // step in flight). The reopen's `RepHello` is urgent.
            if !lane_open
                && can_send
                && engine_inflight == 0
                && outbound.is_empty()
                && lane_retry_at.is_some_and(|at| Instant::now() >= at)
            {
                lane_retry_at = None;
                if engine_tx
                    .send(EngineInput::Reopen {
                        attempt: lane_attempt,
                    })
                    .is_ok()
                {
                    engine_inflight = 1;
                    lane_open = true;
                }
            }
            if want_tick && lane_open && can_send && outbound.is_empty() && engine_inflight == 0 {
                want_tick = false;
                if engine_tx.send(EngineInput::Tick).is_ok() {
                    engine_inflight += 1;
                }
            } else if !outbound.is_empty() || !can_send || !lane_open {
                want_tick = false;
            }
            #[cfg(feature = "session")]
            self.pump_session(&session_rx, &mut outbound, &mut can_send);
            #[cfg(feature = "session")]
            if session_ready {
                self.pump_reach_probe(
                    &device_id,
                    &mut outbound,
                    can_send,
                    &mut last_probe,
                    &mut probe_in_flight,
                    &mut probe_seq,
                );
            }
            // Issue 669: the queue drains between the reads, a bounded slice
            // per turn and never past the short link write timeout.
            if !outbound.is_empty() && !outbound.pump(&conn) {
                can_send = false;
                outbound.clear();
            }
            if link_silence_ended(last_rx.elapsed().as_millis() as u64) {
                // CLU-01 (issue 669): the loop owns the teardown — a channel
                // that heard nothing for the lost-silence window ends here
                // (which removes the link and arms the redial).
                break if can_send {
                    "keepalive silence".to_string()
                } else {
                    "write error".to_string()
                };
            }
            if last_rx.elapsed() > PING_TIMEOUT && !can_send {
                // A reader that can no longer send gives the peer's `Refuse` a
                // few seconds, then ends the lane.
                break "write error".to_string();
            }
        };
        let was_current = {
            let mut removed = false;
            if let Ok(mut state) = self.state.lock()
                && state
                    .links
                    .get(&device_id)
                    .map(|link| link.link_id == link_id)
                    .unwrap_or(false)
            {
                state
                    .last_seen
                    .insert(device_id.clone(), last_seen.load(Ordering::SeqCst));
                state.links.remove(&device_id);
                // Issue 670: the cause word the next `linkLost` entry carries.
                if !self.stop.load(Ordering::SeqCst) && !cause.is_empty() {
                    state.link_lost_reasons.insert(device_id.clone(), cause);
                }
                // CLU-01 (issue 633): a dropped link is redialled after 1 s
                // (the first step of the bounded backoff).
                if !self.stop.load(Ordering::SeqCst) {
                    state.redial.insert(
                        device_id.clone(),
                        RedialState {
                            failed_attempts: 1,
                            next_at: Some(
                                Instant::now() + Duration::from_millis(redial_delay_ms(1)),
                            ),
                        },
                    );
                }
                removed = true;
            }
            removed
        };
        #[cfg(feature = "session")]
        if was_current {
            self.session().link_down(&device_id);
        }
        #[cfg(not(feature = "session"))]
        let _ = was_current;
    }

    /// One received frame on the replication lane: answers whether the loop
    /// keeps running.
    fn handle_link_frame(&self, lane: &mut LinkLane<'_>, frame: Frame) -> bool {
        self.log_frame(ClusterFrameDirection::Rx, &frame);
        *lane.last_rx = Instant::now();
        match frame {
            Frame::Ping => {
                self.note_link_seen(lane.last_seen);
                // The keepalive is the session's 500 ms heartbeat (CLU-11):
                // the lane stamps the sender's presence from every frame it
                // hears.
                #[cfg(feature = "session")]
                self.session().inbound_frame(lane.device_id, Frame::Ping);
                true
            }
            Frame::Refuse { reason } => {
                let word = RefusalReason::parse(&reason)
                    .unwrap_or(RefusalReason::NotInTrustList)
                    .word();
                *lane.end_cause = Some(format!("refused: {word}"));
                self.handle_link_refusal(lane.device_id, &reason);
                false
            }
            #[cfg(feature = "session")]
            Frame::SessHello { sess, session_id } => {
                self.note_link_seen(lane.last_seen);
                if let Err(reason) = crate::protocol::check_session_version(sess) {
                    // Plan §4.2: another session sub-version is refused with
                    // the contract word `protocol version`, nothing else is
                    // written and the channel closes.
                    // Issue 670: the refusal is recorded with its word.
                    self.record_event(
                        ClusterLogKind::JoinRefused,
                        &self.device_label(lane.device_id),
                        None,
                        Some(reason.word()),
                    );
                    *lane.end_cause = Some(format!("refused: {}", reason.word()));
                    let refuse = Frame::Refuse {
                        reason: reason.word().to_string(),
                    };
                    if let Ok(mut guard) = lane.conn.lock() {
                        let _ = guard.write_frame(&refuse);
                        self.log_frame(ClusterFrameDirection::Tx, &refuse);
                        guard.drain_pending();
                    }
                    return false;
                }
                *lane.session_ready = true;
                self.session()
                    .inbound_frame(lane.device_id, Frame::SessHello { sess, session_id });
                true
            }
            #[cfg(feature = "session")]
            Frame::SessMsg {
                kind,
                index,
                total,
                hex,
            } => {
                self.note_link_seen(lane.last_seen);
                if !*lane.session_ready {
                    // `SessHello` is the first session frame of a channel
                    // (plan §4.2); a chunk before it ends the link.
                    *lane.end_cause = Some("frame error".to_string());
                    return false;
                }
                self.session().inbound_frame(
                    lane.device_id,
                    Frame::SessMsg {
                        kind,
                        index,
                        total,
                        hex,
                    },
                );
                true
            }
            Frame::LinkProbe { id } => {
                // CLU-04 (issue 698): the peer's reach echo. Answered here on
                // the link loop before the loop's outbound pump — the probe
                // never touches the session lane or its executor.
                self.note_link_seen(lane.last_seen);
                if let Some(stall) = &self.config.probe_stall {
                    stall.apply();
                }
                if *lane.can_send {
                    let reply = Frame::LinkProbeReply { id };
                    self.log_frame(ClusterFrameDirection::Tx, &reply);
                    lane.outbound.push_urgent(&reply);
                }
                true
            }
            Frame::LinkProbeReply { id } => {
                self.note_link_seen(lane.last_seen);
                #[cfg(feature = "session")]
                if let Some((sent, started)) = *lane.probe_in_flight
                    && sent == id
                {
                    *lane.probe_in_flight = None;
                    let rtt = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
                    self.session().note_link_probe(lane.device_id, Some(rtt));
                }
                #[cfg(not(feature = "session"))]
                let _ = id;
                true
            }
            frame @ (Frame::RepHello { .. }
            | Frame::RepRecord { .. }
            | Frame::RepChunk { .. }
            | Frame::RepAck { .. }
            | Frame::RepDigest { .. }) => {
                self.note_link_seen(lane.last_seen);
                // Issue 782: a closed lane drops inbound `Rep*` frames; the
                // reopened lane's `RepHello` makes the peer re-send them.
                if !lane.lane_open {
                    return true;
                }
                // Issue 730: the replication engine runs on its worker thread;
                // the reader only hands the frame over and keeps reading.
                let _ = lane.engine_tx.send(EngineInput::Frame(frame));
                true
            }
            _ => false,
        }
    }

    /// A `Refuse` on the replication lane: record the refusal beside the
    /// link's name and platform and end the lane.
    fn handle_link_refusal(&self, device_id: &str, reason: &str) {
        let reason = RefusalReason::parse(reason).unwrap_or(RefusalReason::NotInTrustList);
        let (name, platform) = self
            .state
            .lock()
            .ok()
            .and_then(|state| {
                state
                    .links
                    .get(device_id)
                    .map(|link| (link.name.clone(), link.platform))
            })
            .unwrap_or_else(|| (device_id.to_string(), self.config.platform));
        self.record_refused(device_id, &name, platform, reason);
    }

    /// The lane's periodic tick: ask the replication worker for what the
    /// engine produces (one bounded replication batch at a time, issue 669)
    /// and queue the keepalive once its interval elapsed. A failed
    /// replication lane (issue 764) stops only its own `Rep*` pump; the
    /// channel's keepalive keeps flowing while the writer works. A broken
    /// writer keeps reading (for the peer's `Refuse`) but stops sending.
    #[allow(clippy::too_many_arguments)]
    fn pump_link(
        &self,
        engine_tx: &std::sync::mpsc::Sender<EngineInput>,
        engine_inflight: &mut usize,
        want_tick: &mut bool,
        outbound: &mut Outbound,
        can_send: &mut bool,
        lane_open: bool,
        last_ping: &mut Instant,
    ) {
        if *can_send && lane_open && outbound.is_empty() {
            if *engine_inflight == 0 {
                if engine_tx.send(EngineInput::Tick).is_ok() {
                    *engine_inflight += 1;
                }
            } else {
                // The worker is busy with a frame: tick once its reply is in
                // and the outbound queue is still empty.
                *want_tick = true;
            }
        }
        if *can_send && last_ping.elapsed() >= PING_INTERVAL {
            self.log_frame(ClusterFrameDirection::Tx, &Frame::Ping);
            outbound.push_urgent(&Frame::Ping);
            *last_ping = Instant::now();
        }
    }

    /// The replication worker of one link (issue 730): owns the per-link
    /// `ReplicationEngine` and is the only thread that touches the replication
    /// store for this link. Inputs are received `Rep*` frames and the periodic
    /// `Tick`; every step's output goes back to the connection reader, which
    /// queues it on the outbound and writes it. A slow store stalls this
    /// worker, never the keepalive or the link's reader.
    fn run_replication_worker(
        self: Arc<Self>,
        own_id: String,
        device_id: String,
        inputs: std::sync::mpsc::Receiver<EngineInput>,
        replies: std::sync::mpsc::Sender<EngineReply>,
    ) {
        let mut engine = ReplicationEngine::new(&own_id, &device_id);
        let mut published: Vec<String> = Vec::new();
        let began = self
            .with_replication(|store| engine.begin(store, self.now_ms()))
            .unwrap_or_default();
        self.release_keys(&began, &mut engine);
        self.notify_applied(&began);
        if engine.notes() != published.as_slice() {
            published = engine.notes().to_vec();
            self.record_lane_notes(&device_id, &published);
        }
        if replies
            .send(EngineReply {
                output: began,
                failed: engine.is_failed(),
                urgent: true,
                failure: engine.failure().map(str::to_owned),
                converged: engine.cursor_state() == ReplicationState::Current,
                diverging: engine
                    .diverging_kinds()
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
            })
            .is_err()
        {
            return;
        }
        while let Ok(input) = inputs.recv() {
            let urgent = matches!(input, EngineInput::Reopen { .. });
            let output = match input {
                EngineInput::Frame(frame) => self
                    .with_replication(|store| engine.on_frame(&frame, store, self.now_ms()))
                    .unwrap_or_default(),
                EngineInput::Tick => self
                    .with_replication(|store| engine.tick(store, self.now_ms()))
                    .unwrap_or_default(),
                EngineInput::Reopen { attempt } => self
                    .with_replication(|store| engine.resume(store, self.now_ms(), attempt))
                    .unwrap_or_default(),
            };
            // Plan §10.6 point 2: the key of a displaced link record goes
            // before this step sends or applies anything else.
            self.release_keys(&output, &mut engine);
            self.notify_applied(&output);
            if engine.notes() != published.as_slice() {
                published = engine.notes().to_vec();
                self.record_lane_notes(&device_id, &published);
            }
            if replies
                .send(EngineReply {
                    output,
                    failed: engine.is_failed(),
                    urgent,
                    failure: engine.failure().map(str::to_owned),
                    converged: engine.cursor_state() == ReplicationState::Current,
                    diverging: engine
                        .diverging_kinds()
                        .into_iter()
                        .map(str::to_owned)
                        .collect(),
                })
                .is_err()
            {
                break;
            }
        }
    }

    /// The link-level reach probe (CLU-04, issue 698): while the session of
    /// this channel is open, one `Frame::LinkProbe` every
    /// `LINK_PROBE_INTERVAL` on the link loop's own timer (never through the
    /// session lane or its outbox). A probe without a reply inside
    /// `LINK_PROBE_TTL` settles as one lost message; one probe in flight per
    /// link.
    #[cfg(feature = "session")]
    fn pump_reach_probe(
        &self,
        device_id: &str,
        outbound: &mut Outbound,
        can_send: bool,
        last_probe: &mut Instant,
        in_flight: &mut Option<(u64, Instant)>,
        seq: &mut u64,
    ) {
        if let Some((_, started)) = *in_flight
            && started.elapsed() >= LINK_PROBE_TTL
        {
            *in_flight = None;
            self.session().note_link_probe(device_id, None);
        }
        if in_flight.is_none() && can_send && last_probe.elapsed() >= LINK_PROBE_INTERVAL {
            *seq += 1;
            let frame = Frame::LinkProbe { id: *seq };
            self.log_frame(ClusterFrameDirection::Tx, &frame);
            outbound.push_urgent(&frame);
            *last_probe = Instant::now();
            *in_flight = Some((*seq, Instant::now()));
        }
    }

    /// Queue the session lane's outbox onto this link: every `SessHello` /
    /// `SessMsg` frame the lane queued for this peer goes to the front of the
    /// outbound queue, ahead of a replication batch (issue 669).
    #[cfg(feature = "session")]
    fn pump_session(
        &self,
        session_rx: &std::sync::mpsc::Receiver<Frame>,
        outbound: &mut Outbound,
        can_send: &mut bool,
    ) {
        for frame in session_rx.try_iter() {
            if !*can_send {
                continue;
            }
            self.log_frame(ClusterFrameDirection::Tx, &frame);
            outbound.push_urgent(&frame);
        }
    }

    /// Delete the OS-keystore credential of every destination a just-applied
    /// `link` record released (plan §10.6 point 2): `statsbiker.sync.<dest>`
    /// leaves the keystore before any further record, frame or request of this
    /// lane. A refused delete is loud — the lane stops in an error and keeps
    /// its cursor for the next run.
    fn release_keys(&self, output: &EngineOutput, engine: &mut ReplicationEngine) {
        for destination in &output.key_releases {
            let reference = sb_ports::credential_reference(destination);
            let deleted = match self.secrets.lock() {
                Ok(mut guard) => guard.delete(&reference),
                Err(_) => Err(PortError::Cluster("secrets lock".to_string())),
            };
            if deleted.is_err() {
                let _ = self.with_replication(|store| engine.mark_key_release_failed(store));
                return;
            }
        }
    }

    /// Record that a frame of this lane arrived: the instant of the last
    /// answered keepalive (CLU-01, issue 633 — the snapshot derives the
    /// debounced presence from it). Issue 730: stored in the link's atomic
    /// without the state lock, so a snapshot in flight never delays it.
    fn note_link_seen(&self, last_seen: &AtomicI64) {
        last_seen.store(self.now_ms(), Ordering::SeqCst);
    }

    fn handle_incoming(self: &Arc<Self>, tcp: TcpStream, peer_addr: SocketAddr) {
        // CLU-02 (issue 542): before the peer's `Hello` declares `intent:
        // pair`, the connection is not a pairing attempt — a TLS failure, an
        // unreadable first frame or a non-`Hello` frame is a stray peer (a
        // port scan, a plain HTTP probe) and must not overwrite the last
        // pairing outcome. From the `Hello` on, every pairing path sets one of
        // the defined outcomes or reasons.
        let (mut conn, peer_der) = match TlsConn::accept(tcp, &self.cert_der, &self.key_der) {
            Ok(pair) => pair,
            Err(_) => return,
        };
        conn.set_read_timeout(Some(self.config.handshake_timeout));
        let peer_fingerprint = sha256_hex(&peer_der);
        let frame = match conn.read_frame() {
            Ok(frame) => {
                self.log_frame(ClusterFrameDirection::Rx, &frame);
                frame
            }
            Err(_) => return,
        };
        let Frame::Hello {
            proto,
            data,
            device_id,
            name,
            platform,
            port,
            intent,
        } = frame
        else {
            return;
        };
        let peer_platform = ClusterPlatform::parse(&platform).unwrap_or(self.config.platform);
        let peer = PeerAdvert {
            id: device_id,
            name,
            platform: peer_platform,
            proto_version: proto,
            data_version: data,
            port,
            addresses: vec![canonical_peer_ip(peer_addr.ip()).to_string()],
            transport: ClusterTransportKind::Unknown,
        };
        if peer.proto_version != self.config.proto_version {
            if intent == HelloIntent::Pair {
                self.note_pairing_outcome(
                    PairingOutcome::Refused {
                        reason: RefusalReason::ProtocolVersion,
                    },
                    &peer.name,
                );
            }
            self.refuse(&mut conn, &peer, RefusalReason::ProtocolVersion);
            return;
        }
        if peer.data_version != self.config.data_version {
            if intent == HelloIntent::Pair {
                self.note_pairing_outcome(
                    PairingOutcome::Refused {
                        reason: RefusalReason::DataVersion,
                    },
                    &peer.name,
                );
            }
            self.refuse(&mut conn, &peer, RefusalReason::DataVersion);
            return;
        }
        match intent {
            HelloIntent::Rejoin => self.handle_rejoin(conn, peer, peer_fingerprint, peer_der),
            HelloIntent::Pair => self.handle_pair(conn, peer, peer_fingerprint, peer_der),
            HelloIntent::Listen => self.refuse(&mut conn, &peer, RefusalReason::NotInTrustList),
        }
    }

    fn handle_rejoin(
        self: &Arc<Self>,
        mut conn: TlsConn,
        peer: PeerAdvert,
        peer_fingerprint: String,
        _peer_der: Vec<u8>,
    ) {
        let trusted = self
            .trust
            .lock()
            .ok()
            .and_then(|trust| trust.peers().ok())
            .map(|peers| {
                peers.iter().any(|trusted| {
                    trusted.device_id == peer.id && trusted.cert_fingerprint == peer_fingerprint
                })
            })
            .unwrap_or(false);
        if !trusted {
            self.refuse(&mut conn, &peer, RefusalReason::NotInTrustList);
            return;
        }
        // CLU-01 (issue 633): a deliberate `disconnect` holds the peer closed
        // in both directions until `connect` or a restart — an inbound rejoin
        // while blocked is dropped without `Accepted` (a dial failure on the
        // other side, never a refusal row: the trust stays paired).
        let blocked = self
            .state
            .lock()
            .ok()
            .is_some_and(|state| state.manual_blocks.contains(&peer.id));
        if blocked {
            return;
        }
        if !self.send_frame(&mut conn, &Frame::Accepted) {
            return;
        }
        let name = peer.name.clone();
        let platform = peer.platform;
        let transport = peer.transport;
        // Issue 764 (Card 4): the source address of the accepted inbound link
        // is the peer's last working address.
        let reachable = Endpoint {
            address: peer
                .addresses
                .first()
                .cloned()
                .unwrap_or_else(|| "unknown".to_string()),
            port: peer.port,
        };
        self.install_link(
            peer.id, name, platform, transport, conn, reachable, "inbound",
        );
    }

    fn handle_pair(
        self: &Arc<Self>,
        mut conn: TlsConn,
        peer: PeerAdvert,
        peer_fingerprint: String,
        peer_der: Vec<u8>,
    ) {
        let now_ms = self.now_ms();
        let session = {
            let Ok(mut state) = self.state.lock() else {
                // The state lock is poisoned: the outcome lives under the
                // same lock, so nothing can be recorded on this path.
                return;
            };
            match state.pairing.clone() {
                None => None,
                Some(current) if current.is_expired(now_ms) => {
                    state.pairing = None;
                    Some(current)
                }
                Some(current) => Some(current),
            }
        };
        let Some(session) = session else {
            // CLU-02 (issue 542): no running session is a refusal the wire
            // names (`not in the trust list`) and the admitting side notes it
            // too instead of returning silently.
            self.refuse(&mut conn, &peer, RefusalReason::NotInTrustList);
            self.note_pairing_outcome(
                PairingOutcome::Refused {
                    reason: RefusalReason::NotInTrustList,
                },
                &peer.name,
            );
            return;
        };
        if session.is_expired(now_ms) {
            self.note_pairing_outcome(PairingOutcome::Expired, &peer.name);
            self.refuse(&mut conn, &peer, RefusalReason::CodeExpired);
            return;
        }
        let own_id = self.device().id;
        let own_fingerprint = self.fingerprint.clone();
        let codes = session.valid_codes(now_ms);
        let mut states = Vec::with_capacity(codes.len());
        let mut offers = Vec::with_capacity(codes.len());
        for code in codes {
            let (state_a, msg_a) = Spake2::<Ed25519Group>::start_a(
                &Password::new(code.as_bytes()),
                &Identity::new(own_id.as_bytes()),
                &Identity::new(peer.id.as_bytes()),
            );
            states.push(state_a);
            offers.push(hex_encode(&msg_a));
        }
        if !self.send_frame(&mut conn, &Frame::PairOffer { msgs: offers }) {
            self.note_pairing_failure(
                PairingFailure::LinkDropped,
                "pair offer could not be sent",
                &peer.name,
                &peer.id,
            );
            return;
        }
        let frame = match conn.read_frame() {
            Ok(frame) => {
                self.log_frame(ClusterFrameDirection::Rx, &frame);
                frame
            }
            Err(error) => {
                let reason = Self::frame_failure(&error);
                self.note_pairing_failure(
                    reason,
                    "no pair message from the joining device",
                    &peer.name,
                    &peer.id,
                );
                return;
            }
        };
        let Frame::PairMsg { responses } = frame else {
            self.note_pairing_failure(
                PairingFailure::BadReply,
                "expected pair msg",
                &peer.name,
                &peer.id,
            );
            return;
        };
        let confirmation = Confirmation {
            host_id: &own_id,
            joiner_id: &peer.id,
            host_fingerprint: &own_fingerprint,
            joiner_fingerprint: &peer_fingerprint,
            proto_version: self.config.proto_version,
            data_version: self.config.data_version,
        };
        let mut matched: Option<Vec<u8>> = None;
        for (index, state_a) in states.into_iter().enumerate() {
            let Some(response) = responses.get(index) else {
                continue;
            };
            let Some(msg_b) = hex_decode(&response.msg) else {
                continue;
            };
            let Ok(key) = state_a.finish(&msg_b) else {
                continue;
            };
            if confirm_hash(&key, &confirmation, "joiner") == response.confirm {
                matched = Some(key);
                break;
            }
        }
        if let Some(key) = matched {
            let still_current = self
                .state
                .lock()
                .ok()
                .and_then(|state| state.pairing.as_ref().map(|current| current.issued_at_ms()))
                == Some(session.issued_at_ms());
            if !still_current {
                self.note_pairing_outcome(PairingOutcome::Cancelled, &peer.name);
                self.refuse(&mut conn, &peer, RefusalReason::CodeCancelled);
                return;
            }
            let host_confirm = confirm_hash(&key, &confirmation, "host");
            let previous = self.paired_peer(&peer.id);
            let trusted = TrustedPeer {
                device_id: peer.id.clone(),
                name: peer.name.clone(),
                platform: peer.platform,
                cert_fingerprint: peer_fingerprint,
                cert_pem: der_to_pem(&peer_der),
                paired_at_ms: self.now_ms(),
            };
            // CLU-02 (issue 544): the admitting side writes its row before the
            // confirmation and keeps it only once the joiner acknowledged it;
            // without the ack the row is rolled back, so a link drop between
            // the two trust writes leaves neither side paired.
            let written = self
                .trust
                .lock()
                .map(|mut trust| trust.upsert_paired(&trusted).is_ok())
                .unwrap_or(false);
            if !written {
                self.note_pairing_failure(
                    PairingFailure::Unknown,
                    "trust store write failed (admitting)",
                    &peer.name,
                    &peer.id,
                );
                return;
            }
            if let Ok(mut state) = self.state.lock() {
                state.pairing = None;
                state.refusals.remove(&peer.id);
            }
            // The confirmation goes out, the joiner's `PairAck` comes back on the
            // same link, and `Accepted` answers it. Without the ack — or on a
            // dead link — the row is rolled back (CLU-02, issue 544); every
            // failing step names its reason (CLU-02, issue 542).
            if !self.send_frame(
                &mut conn,
                &Frame::PairConfirm {
                    confirm: host_confirm,
                },
            ) {
                self.restore_pairing(&peer.id, previous.as_ref());
                self.note_pairing_failure(
                    PairingFailure::LinkDropped,
                    "pair confirm could not be sent",
                    &peer.name,
                    &peer.id,
                );
                return;
            }
            let frame = match conn.read_frame() {
                Ok(frame) => {
                    self.log_frame(ClusterFrameDirection::Rx, &frame);
                    frame
                }
                Err(error) => {
                    self.restore_pairing(&peer.id, previous.as_ref());
                    let reason = Self::frame_failure(&error);
                    self.note_pairing_failure(
                        reason,
                        "no pair ack from the joining device",
                        &peer.name,
                        &peer.id,
                    );
                    return;
                }
            };
            if !matches!(frame, Frame::PairAck) {
                self.restore_pairing(&peer.id, previous.as_ref());
                self.note_pairing_failure(
                    PairingFailure::BadReply,
                    "expected pair ack",
                    &peer.name,
                    &peer.id,
                );
                return;
            }
            if !self.send_frame(&mut conn, &Frame::Accepted) {
                self.restore_pairing(&peer.id, previous.as_ref());
                self.note_pairing_failure(
                    PairingFailure::LinkDropped,
                    "accepted could not be sent",
                    &peer.name,
                    &peer.id,
                );
                return;
            }
            self.note_pairing_outcome(PairingOutcome::Paired, &peer.name);
            let name = peer.name.clone();
            let platform = peer.platform;
            let transport = peer.transport;
            let reachable = Endpoint {
                address: peer
                    .addresses
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "unknown".to_string()),
                port: peer.port,
            };
            self.install_link(
                peer.id, name, platform, transport, conn, reachable, "paired",
            );
            return;
        }
        let attempts_left = {
            let Ok(mut state) = self.state.lock() else {
                return;
            };
            match state.pairing.as_mut() {
                Some(current) if current.issued_at_ms() == session.issued_at_ms() => {
                    current.record_wrong_attempt()
                }
                _ => {
                    drop(state);
                    self.note_pairing_outcome(PairingOutcome::Cancelled, &peer.name);
                    self.refuse(&mut conn, &peer, RefusalReason::CodeCancelled);
                    return;
                }
            }
        };
        // The admitting side reads the outcome too: `wrong code` with the
        // remaining attempts while the session runs, `cancelled` at zero.
        self.note_pairing_outcome(PairingOutcome::wrong_code(attempts_left), &peer.name);
        if attempts_left == 0 {
            if let Ok(mut state) = self.state.lock() {
                state.pairing = None;
            }
            // Persist the cancellation before the wire answer so the joiner's
            // snapshot read right after `Refuse` already sees the row.
            self.record_refused(
                &peer.id,
                &peer.name,
                peer.platform,
                RefusalReason::CodeCancelled,
            );
            if !self.send_frame(&mut conn, &Frame::WrongCode { attempts_left }) {
                return;
            }
            self.send_frame(
                &mut conn,
                &Frame::Refuse {
                    reason: RefusalReason::CodeCancelled.word().to_string(),
                },
            );
        } else {
            self.send_frame(&mut conn, &Frame::WrongCode { attempts_left });
        }
    }

    /// The address this service last reached `device_id` on, if any (issue
    /// 764, Card 4).
    fn last_working(&self, device_id: &str) -> Option<Endpoint> {
        self.state
            .lock()
            .ok()
            .and_then(|state| state.last_working.get(device_id).cloned())
    }

    /// The candidate endpoints of one outbound dial (issue 764, Card 4): the
    /// peer's last working address first (the source address of the accepted
    /// inbound link or the address of the last successful dial), then the
    /// discovery advert's address list — deduplicated, in order. A stale
    /// advert names every interface of the peer while only the last working
    /// one answers.
    fn dial_candidates(&self, peer: &PeerAdvert) -> Vec<Endpoint> {
        // No advertised address at all: the peer is not advertised as
        // reachable (unchanged contract — `no address`).
        if peer.addresses.is_empty() {
            return Vec::new();
        }
        let mut candidates: Vec<Endpoint> = Vec::new();
        if let Some(preferred) = self.last_working(&peer.id) {
            candidates.push(preferred);
        }
        for address in &peer.addresses {
            let candidate = Endpoint {
                address: address.clone(),
                port: peer.port,
            };
            if !candidates.contains(&candidate) {
                candidates.push(candidate);
            }
        }
        candidates
    }

    fn dial_peer(
        &self,
        peer: &PeerAdvert,
        intent: HelloIntent,
        pin: Option<&str>,
    ) -> Result<DialedLink, DialError> {
        let candidates = self.dial_candidates(peer);
        if candidates.is_empty() {
            return Err(DialError {
                failure: DialFailure::Unreachable("no address".to_string()),
                candidates: Vec::new(),
                timed_out: false,
            });
        }
        let budgets = dial_budgets(
            &candidates,
            self.config.connect_timeout,
            self.config.dial_budget,
        );
        let mut dialled: Vec<String> = Vec::new();
        let mut last_error = String::from("no address answered");
        let mut all_timed_out = true;
        let mut dialed = None;
        for (endpoint, timeout) in &budgets {
            dialled.push(endpoint.name());
            match TlsConn::dial_with_timeout(
                &endpoint.address,
                endpoint.port,
                &self.cert_der,
                &self.key_der,
                pin,
                *timeout,
            ) {
                Ok(pair) => {
                    dialed = Some((pair, endpoint.clone()));
                    break;
                }
                Err(error) => {
                    let text = error.to_string();
                    if !is_timeout_detail(&text) {
                        all_timed_out = false;
                    }
                    last_error = text;
                }
            }
        }
        let Some(((mut conn, peer_der), endpoint)) = dialed else {
            return Err(DialError {
                failure: DialFailure::classify(last_error),
                candidates: dialled,
                timed_out: all_timed_out,
            });
        };
        // The handshake answer window of this service (5 s in production).
        conn.set_read_timeout(Some(self.config.handshake_timeout));
        let device = self.device();
        let hello = Frame::Hello {
            proto: self.config.proto_version,
            data: self.config.data_version,
            device_id: device.id,
            name: device.name,
            platform: device.platform.word().to_string(),
            port: self.port,
            intent,
        };
        let sent = conn.write_frame(&hello).is_ok();
        self.log_frame(ClusterFrameDirection::Tx, &hello);
        if !sent {
            return Err(DialError {
                failure: DialFailure::Hello("hello could not be sent".to_string()),
                candidates: vec![endpoint.name()],
                timed_out: false,
            });
        }
        Ok(DialedLink {
            conn,
            peer_der,
            endpoint,
        })
    }

    fn pair_with_code(self: &Arc<Self>, device_id: &str, code: &str) -> ClusterSnapshot {
        if !is_pairing_code(code) {
            self.note_pairing_failure(
                PairingFailure::InvalidCode,
                "code is not six digits",
                "",
                "",
            );
            return self.snapshot();
        }
        let Some(peer) = self.nearby_peer(device_id) else {
            self.note_pairing_failure(
                PairingFailure::HostNotFound,
                "host not in the nearby list",
                "",
                "",
            );
            return self.snapshot();
        };
        let DialedLink {
            mut conn,
            peer_der,
            endpoint,
        } = match self.dial_peer(&peer, HelloIntent::Pair, None) {
            Ok(dialed) => dialed,
            Err(error) => {
                // Issue 780 Card D: the pairingRefused log/diagnostics reason
                // names the dialled candidates; the detail keeps the OS error
                // text with the candidates appended.
                self.note_pairing_failure_with_log_reason(
                    PairingFailure::Unreachable,
                    &error.detail(),
                    &error.dialled(),
                    &peer.name,
                    &peer.id,
                );
                return self.snapshot();
            }
        };
        let host_fingerprint = sha256_hex(&peer_der);
        let host_pem = der_to_pem(&peer_der);
        match self.joiner_pairing(&mut conn, &peer, &host_fingerprint, &host_pem, code) {
            JoinerPair::Paired => {
                let name = peer.name.clone();
                let platform = peer.platform;
                let transport = peer.transport;
                self.install_link(
                    peer.id.clone(),
                    name,
                    platform,
                    transport,
                    conn,
                    endpoint,
                    "paired",
                );
                self.note_pairing_outcome(PairingOutcome::Paired, &peer.name);
            }
            JoinerPair::Refused(reason) => {
                self.record_refused(&peer.id, &peer.name, peer.platform, reason);
                self.note_pairing_outcome(PairingOutcome::from_refusal(reason), &peer.name);
            }
            JoinerPair::WrongCode(attempts_left) => {
                if attempts_left == 0 {
                    self.record_refused(
                        &peer.id,
                        &peer.name,
                        peer.platform,
                        RefusalReason::CodeCancelled,
                    );
                }
                self.note_pairing_outcome(PairingOutcome::wrong_code(attempts_left), &peer.name);
            }
            JoinerPair::Failed(reason, detail) => {
                self.note_pairing_failure(reason, detail, &peer.name, &peer.id)
            }
        }
        self.snapshot()
    }

    fn joiner_pairing(
        self: &Arc<Self>,
        conn: &mut TlsConn,
        peer: &PeerAdvert,
        host_fingerprint: &str,
        host_pem: &str,
        code: &str,
    ) -> JoinerPair {
        let frame = match self.read_logged_frame(conn) {
            Ok(frame) => frame,
            Err(error) => {
                return JoinerPair::Failed(
                    Self::frame_failure(&error),
                    "no pair offer from the host",
                );
            }
        };
        let msgs = match frame {
            Frame::PairOffer { msgs } => msgs,
            other => return Self::joiner_reply_failure(other),
        };
        let own_id = self.device().id;
        let own_fingerprint = self.fingerprint.clone();
        let confirmation = Confirmation {
            host_id: &peer.id,
            joiner_id: &own_id,
            host_fingerprint,
            joiner_fingerprint: &own_fingerprint,
            proto_version: self.config.proto_version,
            data_version: self.config.data_version,
        };
        let (responses, keys) =
            match self.joiner_challenge_responses(peer, &own_id, &msgs, code, &confirmation) {
                Ok(pair) => pair,
                Err(outcome) => return outcome,
            };
        let frame = Frame::PairMsg { responses };
        if !self.send_frame(conn, &frame) {
            return JoinerPair::Failed(
                PairingFailure::LinkDropped,
                "pair message could not be sent",
            );
        }
        loop {
            let frame = match self.read_logged_frame(conn) {
                Ok(frame) => frame,
                Err(error) => {
                    return JoinerPair::Failed(
                        Self::frame_failure(&error),
                        "no answer from the host",
                    );
                }
            };
            match frame {
                Frame::PairConfirm { confirm } => {
                    let target = JoinerTarget {
                        peer,
                        host_fingerprint,
                        host_pem,
                        keys: &keys,
                    };
                    return self.joiner_confirm(conn, &target, &confirmation, &confirm);
                }
                Frame::WrongCode { attempts_left } => {
                    if attempts_left == 0 {
                        continue;
                    }
                    return JoinerPair::WrongCode(attempts_left);
                }
                Frame::Refuse { reason } => return Self::joiner_refusal(&reason),
                _ => {
                    return JoinerPair::Failed(
                        PairingFailure::BadReply,
                        "unexpected answer to the pair message",
                    );
                }
            }
        }
    }

    /// Read one frame on the pairing link and log it as received.
    fn read_logged_frame(&self, conn: &mut TlsConn) -> Result<Frame, ReadFrameError> {
        let frame = conn.read_frame()?;
        self.log_frame(ClusterFrameDirection::Rx, &frame);
        Ok(frame)
    }

    /// The joiner's answer to a frame that is not a `PairOffer`: a `Refuse`
    /// keeps its reason, anything else is a bad reply.
    fn joiner_reply_failure(frame: Frame) -> JoinerPair {
        match frame {
            Frame::Refuse { reason } => Self::joiner_refusal(&reason),
            _ => JoinerPair::Failed(PairingFailure::BadReply, "expected a pair offer"),
        }
    }

    /// A host refusal word as the joiner's outcome; an unknown word is a
    /// refusal with a failure reason.
    fn joiner_refusal(reason: &str) -> JoinerPair {
        match RefusalReason::parse(reason) {
            Some(reason) => JoinerPair::Refused(reason),
            None => JoinerPair::Failed(
                PairingFailure::Refused,
                "the host refused with a reason word this build does not know",
            ),
        }
    }

    /// Answer every offered SPAKE2 A-message with the joiner's B-message and
    /// key confirmation; unusable messages are skipped.
    fn joiner_challenge_responses(
        &self,
        peer: &PeerAdvert,
        own_id: &str,
        msgs: &[String],
        code: &str,
        confirmation: &Confirmation<'_>,
    ) -> Result<(Vec<PairResponse>, Vec<Vec<u8>>), JoinerPair> {
        let mut responses = Vec::with_capacity(msgs.len());
        let mut keys = Vec::with_capacity(msgs.len());
        for msg_hex in msgs {
            let Some(msg_a) = hex_decode(msg_hex) else {
                return Err(JoinerPair::Failed(
                    PairingFailure::BadReply,
                    "pair offer message is not hex",
                ));
            };
            let (state_b, msg_b) = Spake2::<Ed25519Group>::start_b(
                &Password::new(code.as_bytes()),
                &Identity::new(peer.id.as_bytes()),
                &Identity::new(own_id.as_bytes()),
            );
            let Ok(key) = state_b.finish(&msg_a) else {
                continue;
            };
            let confirm = confirm_hash(&key, confirmation, "joiner");
            responses.push(PairResponse {
                msg: hex_encode(&msg_b),
                confirm,
            });
            keys.push(key);
        }
        if keys.is_empty() {
            return Err(JoinerPair::Failed(
                PairingFailure::BadReply,
                "the host offered no usable pair message",
            ));
        }
        Ok((responses, keys))
    }

    /// The host confirmed the code: write the trust row, acknowledge with
    /// `PairAck` and keep the row only when the admitting side answers
    /// `Accepted`.
    fn joiner_confirm(
        self: &Arc<Self>,
        conn: &mut TlsConn,
        target: &JoinerTarget<'_>,
        confirmation: &Confirmation<'_>,
        confirm: &str,
    ) -> JoinerPair {
        let JoinerTarget {
            peer,
            host_fingerprint,
            host_pem,
            keys,
        } = *target;
        let verified = keys
            .iter()
            .any(|key| confirm_hash(key, confirmation, "host") == confirm);
        if !verified {
            return JoinerPair::Failed(
                PairingFailure::BadReply,
                "the host confirmation does not match the code",
            );
        }
        // CLU-02 (issue 544): the code matched on both sides. The joiner
        // writes its row, acknowledges with `PairAck`, and keeps the row only
        // when the admitting side answers `Accepted`; without it the row is
        // rolled back, so a drop between the two trust writes leaves neither
        // side paired.
        let previous = self.paired_peer(&peer.id);
        let trusted = TrustedPeer {
            device_id: peer.id.clone(),
            name: peer.name.clone(),
            platform: peer.platform,
            cert_fingerprint: host_fingerprint.to_string(),
            cert_pem: host_pem.to_string(),
            paired_at_ms: self.now_ms(),
        };
        let written = self
            .trust
            .lock()
            .map(|mut trust| trust.upsert_paired(&trusted).is_ok())
            .unwrap_or(false);
        if !written {
            return JoinerPair::Failed(
                PairingFailure::Unknown,
                "trust store write failed (joiner)",
            );
        }
        let _ = self
            .state
            .lock()
            .map(|mut state| state.refusals.remove(&peer.id));
        // `PairAck` goes out on the link the confirmation arrived on; a dead
        // link sends nothing and falls into the same rollback as a missing
        // `Accepted`.
        if !self.send_frame(conn, &Frame::PairAck) {
            self.restore_pairing(&peer.id, previous.as_ref());
            return JoinerPair::Failed(PairingFailure::LinkDropped, "pair ack could not be sent");
        }
        let frame = match self.read_logged_frame(conn) {
            Ok(frame) => frame,
            Err(error) => {
                self.restore_pairing(&peer.id, previous.as_ref());
                return JoinerPair::Failed(
                    Self::frame_failure(&error),
                    "no answer after the pair ack",
                );
            }
        };
        self.joiner_after_ack(peer, previous.as_ref(), frame)
    }

    /// The final answer after `PairAck`; every failure rolls the trust row
    /// back to `previous`.
    fn joiner_after_ack(
        &self,
        peer: &PeerAdvert,
        previous: Option<&TrustedPeer>,
        frame: Frame,
    ) -> JoinerPair {
        match frame {
            Frame::Accepted => JoinerPair::Paired,
            Frame::Refuse { reason } => {
                self.restore_pairing(&peer.id, previous);
                Self::joiner_refusal(&reason)
            }
            _ => {
                self.restore_pairing(&peer.id, previous);
                JoinerPair::Failed(
                    PairingFailure::BadReply,
                    "expected accepted after the pair ack",
                )
            }
        }
    }

    fn connect(self: &Arc<Self>, device_id: &str) -> ClusterSnapshot {
        if let Ok(mut state) = self.state.lock() {
            state.manual_blocks.remove(device_id);
        }
        let _ = self.dial_paired(device_id);
        self.snapshot()
    }

    /// One rejoin dial to a paired peer over discovery (CLU-01, issue 633):
    /// the same path the command and the automatic redial use. Answers whether
    /// a link was installed; a failed dial installs nothing and invents no
    /// refusal row. Issue 670: every failed dial records a `dialFailed` entry
    /// with its cause word.
    fn dial_paired(self: &Arc<Self>, device_id: &str) -> bool {
        let Some(trusted) = self.paired_peer(device_id) else {
            return false;
        };
        // Issue 738: every failed dial names the attempt number (the counter
        // `note_dial_finished` increments after a failed automatic pass and
        // `install_link` clears on success).
        let attempt = self.dial_attempt(device_id);
        let Some(peer) = self.nearby_peer(device_id) else {
            self.record_event(
                ClusterLogKind::DialFailed,
                &trusted.name,
                None,
                Some(&format!("not nearby, attempt {attempt}")),
            );
            sb_ports::record_failure(
                sb_ports::FailureRecord::new(
                    sb_ports::FailureScope::Cluster,
                    sb_ports::FailureOperation::Dial,
                    "unknown",
                )
                .detail(&format!("not nearby, attempt {attempt}"))
                .entity("device", device_id),
            );
            return false;
        };
        let pin = trusted.cert_fingerprint.clone();
        let DialedLink {
            mut conn,
            peer_der: _peer_der,
            endpoint,
        } = match self.dial_peer(&peer, HelloIntent::Rejoin, Some(&pin)) {
            Ok(dialed) => dialed,
            Err(failure) => {
                // A dial that fails is not a refusal: the pairing stays and no
                // refused row is invented for an unreachable peer (CLU-02,
                // issue 544). Issue 670: the failure word goes to the log;
                // issue 764: the dialled candidates too.
                self.record_event(
                    ClusterLogKind::DialFailed,
                    &peer.name,
                    None,
                    Some(&failure.reason(attempt)),
                );
                sb_ports::record_failure(
                    sb_ports::FailureRecord::new(
                        sb_ports::FailureScope::Cluster,
                        sb_ports::FailureOperation::Dial,
                        failure.failure.word(),
                    )
                    .detail(&failure.detail())
                    .entity("device", &peer.id),
                );
                return false;
            }
        };
        let frame = match conn.read_frame() {
            Ok(frame) => {
                self.log_frame(ClusterFrameDirection::Rx, &frame);
                frame
            }
            Err(_) => {
                self.record_event(
                    ClusterLogKind::DialFailed,
                    &peer.name,
                    None,
                    Some(&format!("no reply, attempt {attempt}")),
                );
                sb_ports::record_failure(
                    sb_ports::FailureRecord::new(
                        sb_ports::FailureScope::Cluster,
                        sb_ports::FailureOperation::Dial,
                        "unknown",
                    )
                    .detail(&format!("no reply, attempt {attempt}"))
                    .entity("device", &peer.id),
                );
                return false;
            }
        };
        match frame {
            Frame::Accepted => {
                self.install_link(
                    peer.id.clone(),
                    peer.name.clone(),
                    peer.platform,
                    peer.transport,
                    conn,
                    endpoint,
                    "dial",
                );
                true
            }
            Frame::Refuse { reason } => {
                let reason = RefusalReason::parse(&reason).unwrap_or(RefusalReason::NotInTrustList);
                self.record_refused(&peer.id, &peer.name, peer.platform, reason);
                self.record_event(
                    ClusterLogKind::DialFailed,
                    &peer.name,
                    None,
                    Some(&format!("refused: {}, attempt {attempt}", reason.word())),
                );
                sb_ports::record_failure(
                    sb_ports::FailureRecord::new(
                        sb_ports::FailureScope::Cluster,
                        sb_ports::FailureOperation::Dial,
                        reason.word(),
                    )
                    .detail(&format!("refused: {}, attempt {attempt}", reason.word()))
                    .entity("device", &peer.id),
                );
                false
            }
            _ => {
                self.record_event(
                    ClusterLogKind::DialFailed,
                    &peer.name,
                    None,
                    Some(&format!("unexpected frame, attempt {attempt}")),
                );
                sb_ports::record_failure(
                    sb_ports::FailureRecord::new(
                        sb_ports::FailureScope::Cluster,
                        sb_ports::FailureOperation::Dial,
                        "unknown",
                    )
                    .detail(&format!("unexpected frame, attempt {attempt}"))
                    .entity("device", &peer.id),
                );
                false
            }
        }
    }

    /// The attempt number of the next dial to a paired peer (issue 738): the
    /// failed attempts so far plus one, `1` when no backoff row exists yet.
    fn dial_attempt(&self, device_id: &str) -> u32 {
        self.state
            .lock()
            .ok()
            .and_then(|state| {
                state
                    .redial
                    .get(device_id)
                    .map(|redial| redial.failed_attempts.saturating_add(1))
            })
            .unwrap_or(1)
    }

    fn close_link(&self, device_id: &str, refuse: Option<RefusalReason>) {
        let handle = self.state.lock().ok().and_then(|mut state| {
            state.manual_blocks.insert(device_id.to_string());
            let removed = state.links.remove(device_id);
            // Issue 670: a deliberate `disconnect` is the cause the next
            // `linkLost` entry carries (an unpair drops the presence itself).
            if removed.is_some() && refuse.is_none() {
                state
                    .link_lost_reasons
                    .insert(device_id.to_string(), "disconnect".to_string());
            }
            removed
        });
        let Some(link) = handle else {
            return;
        };
        link.closed.store(true, Ordering::SeqCst);
        if let Ok(mut conn) = link.conn.lock() {
            if let Some(reason) = refuse {
                let frame = Frame::Refuse {
                    reason: reason.word().to_string(),
                };
                let _ = conn.write_frame(&frame);
                self.log_frame(ClusterFrameDirection::Tx, &frame);
                // Drain the peer's in-flight frames before the close so the
                // Refuse is read instead of a RST discarding it.
                conn.drain_pending();
            }
            conn.shutdown();
        }
    }

    fn disconnect(&self, device_id: &str) -> ClusterSnapshot {
        self.close_link(device_id, None);
        self.snapshot()
    }

    fn unpair(&self, device_id: &str) -> ClusterSnapshot {
        // Issue 639 (PLT-20, CLU-01): the `unpaired` entry keeps the name the
        // device had while it was known here.
        let name = self
            .paired_peer(device_id)
            .map(|peer| peer.name)
            .or_else(|| {
                self.state
                    .lock()
                    .ok()
                    .and_then(|state| state.names.get(device_id).cloned())
            })
            .unwrap_or_else(|| device_id.to_string());
        if let Ok(mut trust) = self.trust.lock() {
            let _ = trust.remove_peer(device_id);
        }
        if let Ok(mut state) = self.state.lock() {
            state.refusals.remove(device_id);
            // The device is gone: drop its presence and sync word so the next
            // snapshot records no link-lost / sync entry for it; its name stays
            // in the log.
            state.presence.remove(device_id);
            state.sync_states.remove(device_id);
            state.replication_failures.remove(device_id);
            state.replication_diverging.remove(device_id);
            state.link_lost_reasons.remove(device_id);
            // Issue 764 (Card 4): the unpaired device's last working address
            // goes with the pairing.
            state.last_working.remove(device_id);
        }
        self.close_link(device_id, Some(RefusalReason::NotInTrustList));
        self.record_event(ClusterLogKind::Unpaired, &name, None, None);
        self.snapshot()
    }

    fn start_pairing(&self) -> ClusterSnapshot {
        let issued_at_ms = self.now_ms();
        let mut started = None;
        if let Ok(session) = PairingSession::start(issued_at_ms)
            && let Ok(mut state) = self.state.lock()
        {
            state.pairing = Some(session);
            // A fresh session starts without a previous outcome.
            state.pairing_outcome = None;
            state.pairing_failure_detail = None;
            started = Some(state.device.name.clone());
        }
        // Issue 738: the opened pairing window is a named event of this device.
        if let Some(name) = started {
            self.record_event(ClusterLogKind::PairingStarted, &name, None, None);
        }
        self.snapshot()
    }

    fn cancel_pairing(&self) -> ClusterSnapshot {
        let now_ms = self.now_ms();
        let mut ended = None;
        if let Ok(mut state) = self.state.lock()
            && let Some(session) = state.pairing.take()
        {
            // A session that already passed its 120 s window ended `expired`;
            // a cancel never turns that into `cancelled`.
            let expired = session.is_expired(now_ms);
            state.pairing_outcome = Some(if expired {
                PairingOutcome::Expired
            } else {
                PairingOutcome::Cancelled
            });
            state.pairing_failure_detail = None;
            // Issue 738: no peer is connected at that moment, so the entry
            // names this device and the reason of the stored outcome.
            let reason = if expired {
                "code expired"
            } else {
                "code cancelled"
            };
            ended = Some((state.device.name.clone(), reason));
        }
        if let Some((name, reason)) = ended {
            self.record_event(ClusterLogKind::PairingRefused, &name, None, Some(reason));
        }
        self.snapshot()
    }

    fn frame_log(&self) -> Vec<String> {
        self.state
            .lock()
            .map(|state| {
                state
                    .frames
                    .iter()
                    .map(|entry| format!("{}>{}", entry.direction.word(), entry.kind))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The in-memory frame trace, oldest first (issue 766), at most 256
    /// entries: replication (`Rep*`) frames are pinned, so the newest 256
    /// replication frames survive any keepalive flood (issue 779).
    fn frame_trace(&self) -> Vec<ClusterFrameTraceEntry> {
        self.state
            .lock()
            .map(|state| state.frames.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Publish the newest lane's notes for one peer (issue 766): an empty
    /// list clears the previous lane's notes.
    fn record_lane_notes(&self, peer_device_id: &str, notes: &[String]) {
        if let Ok(mut state) = self.state.lock() {
            state
                .lane_notes
                .insert(peer_device_id.to_string(), notes.to_vec());
        }
    }

    /// The per-peer replication lane notes, sorted by peer device id (issue
    /// 766), the peer's newest lane only.
    fn lane_notes(&self) -> Vec<ClusterLaneNotes> {
        let Ok(state) = self.state.lock() else {
            return Vec::new();
        };
        state
            .lane_notes
            .iter()
            .map(|(peer_id, notes)| {
                let peer_name = state.names.get(peer_id).cloned().unwrap_or_else(|| {
                    if state.device.id == *peer_id {
                        state.device.name.clone()
                    } else {
                        peer_id.clone()
                    }
                });
                ClusterLaneNotes {
                    peer_device_id: peer_id.clone(),
                    peer_name,
                    notes: notes.clone(),
                }
            })
            .collect()
    }

    /// The cluster event log, newest first (issue 639, PLT-20, CLU-01).
    /// Reading it observes the current presence and sync state first, so the
    /// transitions since the last snapshot are in the ring.
    fn cluster_log(&self) -> Vec<ClusterLogEntry> {
        let _ = self.snapshot();
        self.state
            .lock()
            .map(|state| state.events.iter().rev().cloned().collect())
            .unwrap_or_default()
    }
}

enum LinkStep {
    Frame(Frame),
    Idle,
    Closed(LinkEnd),
}

/// Why a read found the link closed (issue 670): the cause word the `linkLost`
/// entry carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LinkEnd {
    /// The peer closed its side (the read returned zero bytes).
    PeerClosed,
    /// The read failed (a socket or TLS error).
    ReadError,
    /// A frame could not be decoded (framing or TLS error).
    FrameError,
}

impl LinkEnd {
    /// The cause word of the cluster log.
    fn word(self) -> &'static str {
        match self {
            LinkEnd::PeerClosed => "peer closed",
            LinkEnd::ReadError => "read error",
            LinkEnd::FrameError => "frame error",
        }
    }
}

/// One outbound frame of a link: its encoded bytes and how many of them the
/// TLS layer already accepted.
struct OutFrame {
    bytes: Vec<u8>,
    offset: usize,
}

/// The bounded outbound queue of one link (issue 669).
///
/// The link loop queues frames and writes them in slices between its reads:
/// at most [`OUTBOUND_PUMP_BYTES`] of plaintext per loop turn, and a full
/// socket window ends the turn at the short [`LINK_WRITE_TIMEOUT`] instead of
/// holding the connection for the 5 s handshake timeout. The keepalive and
/// the session outbox (`urgent`) go ahead of a replication batch (`bulk`) as
/// soon as the frame in flight is complete, so a first-contact catch-up never
/// buries `SessHello`/`SessMsg` or the 1 s `Ping`.
#[derive(Default)]
struct Outbound {
    urgent: VecDeque<OutFrame>,
    bulk: VecDeque<OutFrame>,
    in_flight: Option<OutFrame>,
}

impl Outbound {
    fn push_urgent(&mut self, frame: &Frame) {
        if let Ok(bytes) = encode_frame(frame) {
            self.urgent.push_back(OutFrame { bytes, offset: 0 });
        }
    }

    fn push_bulk(&mut self, frame: &Frame) {
        if let Ok(bytes) = encode_frame(frame) {
            self.bulk.push_back(OutFrame { bytes, offset: 0 });
        }
    }

    fn is_empty(&self) -> bool {
        self.in_flight.is_none() && self.urgent.is_empty() && self.bulk.is_empty()
    }

    fn clear(&mut self) {
        self.urgent.clear();
        self.bulk.clear();
        self.in_flight = None;
    }

    /// Write as much of the queue as the socket takes right now: at most
    /// [`OUTBOUND_PUMP_BYTES`] of plaintext, never blocking past the link
    /// write timeout. Answers `false` when the channel is broken.
    fn pump(&mut self, conn: &Mutex<TlsConn>) -> bool {
        let Ok(mut guard) = conn.lock() else {
            return false;
        };
        let mut budget = OUTBOUND_PUMP_BYTES;
        loop {
            if self.in_flight.is_none() {
                let next = self.urgent.pop_front().or_else(|| self.bulk.pop_front());
                let Some(next) = next else {
                    break;
                };
                self.in_flight = Some(next);
            }
            let Some(frame) = self.in_flight.as_mut() else {
                break;
            };
            while frame.offset < frame.bytes.len() && budget > 0 {
                match guard.write_plain(&frame.bytes[frame.offset..]) {
                    Ok(0) => break,
                    Ok(written) => {
                        frame.offset += written;
                        budget = budget.saturating_sub(written);
                    }
                    Err(_) => return false,
                }
            }
            match guard.flush_out() {
                Ok(true) => {}
                Ok(false) => return true,
                Err(_) => return false,
            }
            if frame.offset >= frame.bytes.len() {
                self.in_flight = None;
            } else {
                // The TLS layer's buffer is full: flush made room but no
                // plaintext was accepted this turn — retry on the next one.
                return true;
            }
            if budget == 0 {
                return true;
            }
        }
        true
    }
}

/// The CLU-23 cluster-state word of one replication row (issue 639): the
/// service's `blocked` → `error` (a share that cannot proceed), `stale` →
/// `degraded` (no live link or a stale cursor), `pending` → `syncing`,
/// `current` → `synced`.
fn sync_state_word(state: ReplicationState) -> &'static str {
    match state {
        ReplicationState::Blocked => "error",
        ReplicationState::Stale => "degraded",
        ReplicationState::Pending => "syncing",
        ReplicationState::Current => "synced",
    }
}

/// Issue 730: the cause word a `syncState` entry carries for the new CLU-23
/// word — the pending count while cursors still differ (`syncing`), no link
/// while the peer is not present (`degraded`), a blocked cursor (`error`);
/// `synced` needs no cause. Issue 764: a blocked cursor names the failing
/// step of its lane when one was reported (`blocked: seed: store`).
/// Issue 801: a connected pending lane with nothing left to acknowledge names
/// the kinds whose digest still differs (`not converged (ride)`).
fn sync_state_reason(
    row: &PeerReplicationState,
    failure: Option<&str>,
    diverging: &[String],
    now_ms: i64,
) -> Option<String> {
    let mut parts = Vec::new();
    match row.state {
        ReplicationState::Blocked => match failure {
            Some(word) => parts.push(format!("blocked: {word}")),
            None => parts.push("blocked".to_string()),
        },
        ReplicationState::Stale => parts.push("no link".to_string()),
        ReplicationState::Pending if row.pending_count > 0 => {
            parts.push(format!("pending {}", row.pending_count));
        }
        ReplicationState::Pending if !diverging.is_empty() => {
            parts.push(format!("not converged ({})", diverging.join(", ")));
        }
        ReplicationState::Pending => parts.push("not converged".to_string()),
        ReplicationState::Current => return None,
    }
    if row.pending_count > 0 && row.state != ReplicationState::Pending {
        parts.push(format!("pending {}", row.pending_count));
    }
    // CLU-23: the last successful convergence stays visible beside the cause.
    parts.push(match row.last_converged_at_ms {
        Some(at) => format!("converged {} ago", age_phrase((now_ms - at).max(0) as u64)),
        None => "never converged".to_string(),
    });
    Some(parts.join(", "))
}

/// Issue 801: the closed vocabulary of the kinds that block convergence — only
/// the contract words of `EntityKind::ALL` in their fixed order survive, so a
/// cluster-log line can never carry text outside that vocabulary.
fn closed_diverging_kinds(raw: &[String]) -> Vec<String> {
    EntityKind::ALL
        .iter()
        .filter(|kind| raw.iter().any(|word| word == kind.word()))
        .map(|kind| kind.word().to_string())
        .collect()
}

/// The closed vocabulary of a failed replication lane (#764): the step word
/// of `ReplicationEngine::failure()` and, after `: `, the store word of
/// `PortError::short_word()`. Anything outside the vocabulary is reduced to
/// its step word or dropped, so a cluster-log line can never carry store
/// error text (payload, path, SQL) and never grows beyond a fixed bound.
fn closed_failure_word(raw: &str) -> Option<String> {
    const STEPS: [&str; 8] = [
        "seed",
        "changes",
        "record",
        "apply",
        "chunk",
        "digest",
        "version",
        "key release",
    ];
    const CAUSES: [&str; 14] = [
        "unavailable",
        "not found",
        "timeout",
        "rejected",
        "disconnected",
        "unsupported",
        "busy",
        "device",
        "store",
        "secret unavailable",
        "export write",
        "backup file",
        "remote read",
        "cluster",
    ];
    let trimmed = raw.trim();
    let (step, cause) = match trimmed.split_once(':') {
        Some((step, cause)) => (step.trim(), Some(cause.trim())),
        None => (trimmed, None),
    };
    if !STEPS.contains(&step) {
        return None;
    }
    match cause {
        Some(cause) if CAUSES.contains(&cause) => Some(format!("{step}: {cause}")),
        _ => Some(step.to_string()),
    }
}

/// A compact age phrase for one cluster-log detail (issue 738): whole
/// milliseconds under one second, whole seconds (floored) from there on.
fn age_phrase(age_ms: u64) -> String {
    if age_ms < 1_000 {
        format!("{age_ms} ms")
    } else {
        format!("{} s", age_ms / 1_000)
    }
}

/// Issue 668 (design comment §3.1/§3.3, NFR-53): the cluster status head of
/// one snapshot. The precedence word of the session block and the replication
/// aggregate (`clusterState` — the worst of the paired rows, unchanged, and
/// still the word the Diagnostics cluster log reads) is observed on the latch,
/// which keeps the 2 s recompute cadence itself.
fn observe_cluster_status(
    latch: &mut ClusterStatusLatch,
    now_ms: i64,
    session: Option<&sb_ports::ClusterSessionState>,
    replication: &[PeerReplicationState],
    links: &[ClusterPeerLink],
) -> ClusterStatus {
    let aggregate = aggregate_cluster_state(replication.iter().map(|row| {
        let connected = links
            .iter()
            .find(|link| link.device_id == row.device_id)
            .is_some_and(|link| link.connected);
        peer_cluster_state(connected, row.state, row.pending_count)
    }));
    let head = session.map(|block| SessionHead {
        joining: block.role == sb_ports::SessionMemberRole::Joining,
        reconnecting: block.reconnecting,
        quorum_held: block.quorum.held,
    });
    latch.observe(now_ms.max(0) as u64, cluster_status_head(head, aggregate))
}

/// One read attempt on an established replication link: a frame (from the
/// bytes buffered so far or from one polled read), an idle poll timeout or a
/// closed connection. The read polls at `LINK_READ_TICK` and keeps the bytes
/// of a half-read frame in `reader`, so a short tick neither loses a frame nor
/// desynchronises the stream (CS-07).
fn read_link_step(conn: &Mutex<TlsConn>, reader: &mut FrameReader) -> LinkStep {
    match reader.next_frame() {
        Ok(Some(frame)) => return LinkStep::Frame(frame),
        Ok(None) => {}
        Err(_) => return LinkStep::Closed(LinkEnd::FrameError),
    }
    match conn.lock() {
        Ok(mut guard) => {
            guard.set_read_timeout(Some(LINK_READ_TICK));
            let mut chunk = [0u8; 4_100];
            match guard.read_bytes(&mut chunk) {
                Ok(0) => LinkStep::Closed(LinkEnd::PeerClosed),
                Ok(read) => match reader.push(&chunk[..read]) {
                    Ok(Some(frame)) => LinkStep::Frame(frame),
                    Ok(None) => LinkStep::Idle,
                    Err(_) => LinkStep::Closed(LinkEnd::FrameError),
                },
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        || error.kind() == std::io::ErrorKind::TimedOut
                        || error.kind() == std::io::ErrorKind::Interrupted =>
                {
                    LinkStep::Idle
                }
                Err(_) => LinkStep::Closed(LinkEnd::ReadError),
            }
        }
        Err(_) => LinkStep::Closed(LinkEnd::ReadError),
    }
}

/// Why one dial to a peer did not install a link (issue 670): the cause word
/// the `dialFailed` cluster-log entry carries.
#[derive(Debug, Clone, PartialEq, Eq)]
enum DialFailure {
    /// No address was dialled or none answered (a connect error).
    Unreachable(String),
    /// The mutual-TLS handshake failed (a pin mismatch, no certificate, a
    /// TLS error).
    Tls(String),
    /// The `Hello` frame could not be sent.
    Hello(String),
}

impl DialFailure {
    /// The cause word of the cluster log.
    fn word(&self) -> &'static str {
        match self {
            DialFailure::Unreachable(_) => "unreachable",
            DialFailure::Tls(_) => "tls error",
            DialFailure::Hello(_) => "hello failed",
        }
    }

    /// The inner text of the failure (the dial error, the TLS reason, the
    /// hello write failure).
    fn detail(&self) -> &str {
        match self {
            DialFailure::Unreachable(detail)
            | DialFailure::Tls(detail)
            | DialFailure::Hello(detail) => detail,
        }
    }

    /// Classify a dial error detail (the text `TlsConn::dial` builds in
    /// `transport.rs`) into the cause.
    fn classify(detail: String) -> Self {
        if detail.contains("tls")
            || detail.contains("certificate")
            || detail.contains("server name")
        {
            DialFailure::Tls(detail)
        } else {
            DialFailure::Unreachable(detail)
        }
    }
}

/// Whether one candidate's connect error is a timeout (no RST — the peer's
/// firewall drops incoming TCP, issue 808) rather than a refusal. The OS texts
/// are `Connection timed out (os error 110)` on Linux, `operation timed out`
/// on macOS and `timed out` in the transport's own wording.
fn is_timeout_detail(detail: &str) -> bool {
    let lower = detail.to_ascii_lowercase();
    lower.contains("timed out") || lower.contains("timeout")
}

impl std::fmt::Display for DialFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DialFailure::Unreachable(detail)
            | DialFailure::Tls(detail)
            | DialFailure::Hello(detail) => f.write_str(detail),
        }
    }
}

/// One failed dial with the candidate endpoints it tried (issue 764, Card 4):
/// the `dialFailed` reason names the cause word and the dialled addresses, so
/// a stale advert address is visible in the cluster log instead of a bare
/// `unreachable`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DialError {
    failure: DialFailure,
    candidates: Vec<String>,
    /// Every candidate dial ended in a connect timeout (no RST), the signature
    /// of a firewall dropping incoming TCP on the peer (issue 808): the
    /// diagnostics wording appends ` · timed out`, the contract word stays
    /// `unreachable`.
    timed_out: bool,
}

impl DialError {
    /// The cause word and the dialled candidates (`address:port`, IPv6 in
    /// brackets) without an attempt number (issue 780, Card D): the pairing
    /// failure reason mirrors the `dialFailed` wording; no candidate dialled
    /// leaves the bare cause word (`unreachable`).
    fn dialled(&self) -> String {
        format!("{}{}", self.dialled_base(), self.timed_suffix())
    }

    /// Cause word plus the dialled candidates, without the timeout marker.
    fn dialled_base(&self) -> String {
        if self.candidates.is_empty() {
            self.failure.word().to_string()
        } else {
            format!("{} via {}", self.failure.word(), self.candidates.join(", "))
        }
    }

    /// Whether the error counts as the firewall case: a connect timeout on every
    /// candidate of an `unreachable` dial (issue 808).
    fn is_timeout(&self) -> bool {
        self.timed_out && matches!(self.failure, DialFailure::Unreachable(_))
    }

    /// ` · timed out` for a timeout-only dial, else `""` (issue 808).
    fn timed_suffix(&self) -> &'static str {
        if self.is_timeout() {
            " · timed out"
        } else {
            ""
        }
    }

    /// The `dialFailed` reason: cause word, the dialled candidates
    /// (`address:port`, IPv6 in brackets) and the attempt number.
    fn reason(&self, attempt: u32) -> String {
        if self.candidates.is_empty() {
            format!(
                "{}, attempt {attempt}{}",
                self.failure.word(),
                self.timed_suffix()
            )
        } else {
            format!(
                "{}, attempt {attempt}{}",
                self.dialled_base(),
                self.timed_suffix()
            )
        }
    }

    /// The failure-ring detail (issue 781): cause word, the inner dial error
    /// text and the dialled candidates, so a stale advert address is visible.
    fn detail(&self) -> String {
        if self.candidates.is_empty() {
            format!("{}: {}", self.failure.word(), self.failure.detail())
        } else {
            format!(
                "{}: {} via {}",
                self.failure.word(),
                self.failure.detail(),
                self.candidates.join(", ")
            )
        }
    }
}

impl std::fmt::Display for DialError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.failure.fmt(f)
    }
}

/// The per-candidate connect windows of one outbound dial (issue 780 Card C):
/// each candidate gets `min(connect_timeout, remaining budget)`, and the list
/// stops once the budget is spent. Worst case the sum of the windows is the
/// budget, so N stale advert addresses never block the pairing command for
/// N × connect_timeout.
fn dial_budgets(
    candidates: &[Endpoint],
    connect_timeout: Duration,
    budget: Duration,
) -> Vec<(Endpoint, Duration)> {
    let mut remaining = budget;
    let mut plan = Vec::new();
    for endpoint in candidates {
        if remaining.is_zero() {
            break;
        }
        let window = connect_timeout.min(remaining);
        if window.is_zero() {
            break;
        }
        plan.push((endpoint.clone(), window));
        remaining = remaining.saturating_sub(window);
    }
    plan
}

/// One candidate endpoint of a dial (issue 764, Card 4).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Endpoint {
    address: String,
    port: u16,
}

impl Endpoint {
    /// The endpoint spelled `address:port` (IPv6 addresses bracketed).
    fn name(&self) -> String {
        if self.address.contains(':') {
            format!("[{}]:{}", self.address, self.port)
        } else {
            format!("{}:{}", self.address, self.port)
        }
    }
}

/// A dial that reached the peer: the connection, its certificate and the
/// endpoint that accepted it (issue 764, Card 4).
struct DialedLink {
    conn: TlsConn,
    peer_der: Vec<u8>,
    endpoint: Endpoint,
}

enum JoinerPair {
    Paired,
    Refused(RefusalReason),
    WrongCode(u8),
    /// The attempt failed with a defined reason and the honest diagnostic
    /// detail that never enters the contract (CLU-02, issue 542).
    Failed(PairingFailure, &'static str),
}

/// What the joiner's confirmation step reads: the peer, its pinned
/// certificate values and the keys of the offered pair messages.
struct JoinerTarget<'a> {
    peer: &'a PeerAdvert,
    host_fingerprint: &'a str,
    host_pem: &'a str,
    keys: &'a [Vec<u8>],
}

/// The mutable state of one replication lane while a frame is handled.
struct LinkLane<'a> {
    device_id: &'a str,
    /// The link's presence atomic (issue 730): stamped per handled frame
    /// without the state lock.
    last_seen: &'a AtomicI64,
    conn: &'a Arc<Mutex<TlsConn>>,
    /// Where received replication frames go (issue 730): the per-link
    /// replication worker.
    engine_tx: &'a std::sync::mpsc::Sender<EngineInput>,
    /// Whether the replication lane of this channel is open (issue 782):
    /// `Rep*` frames are dropped while a failed lane waits out its backoff.
    lane_open: bool,
    can_send: &'a mut bool,
    outbound: &'a mut Outbound,
    last_rx: &'a mut Instant,
    /// The cause word set when a frame ends the link (issue 670).
    end_cause: &'a mut Option<String>,
    /// Whether the peer's `SessHello` of this channel was accepted (the
    /// session sub-version matched); `SessMsg` before it ends the link.
    #[cfg(feature = "session")]
    session_ready: &'a mut bool,
    /// The link-level reach probe of this link still waiting for its reply:
    /// its id and the instant it was sent (issue 698).
    #[cfg(feature = "session")]
    probe_in_flight: &'a mut Option<(u64, Instant)>,
}

/// One input of a link's replication worker (issue 730).
enum EngineInput {
    Frame(Frame),
    Tick,
    /// Reopen a failed lane on the same channel after the backoff (issue 782).
    Reopen {
        attempt: u32,
    },
}

/// One output of a link's replication worker (issue 730): the produced frames
/// back to the connection reader, whether the lane is failed (stop this
/// lane's `Rep*` frames, issue 764), whether the output is the opening
/// `RepHello` (urgent) and the bounded payload-free failure word of the lane
/// (#764). `converged` reports a `Current` cursor so the retry counter of the
/// lane resets (#782). `diverging` names the closed-vocabulary entity kinds
/// whose digest still differs from the peer's (#801).
struct EngineReply {
    output: EngineOutput,
    failed: bool,
    urgent: bool,
    failure: Option<String>,
    converged: bool,
    diverging: Vec<String>,
}

/// The cluster service of this device (plan §5.1). Construct with
/// [`ClusterService::open`]; drive through [`ClusterServicePort`].
pub struct ClusterService {
    inner: Arc<Inner>,
    /// One accept loop per bound listener: IPv4 and, when the host has IPv6,
    /// IPv6 on the same port (issue 780 Card B).
    accept_threads: Vec<JoinHandle<()>>,
    /// The reconnect driver (CLU-01, issue 633): one pass per second dials
    /// every paired peer that is on the network, not present, not manually
    /// blocked and not waiting out its backoff.
    reconnect_thread: Option<JoinHandle<()>>,
    driver_wake: Arc<DriverWake>,
}

impl ClusterService {
    /// Open the service: load or create the identity (private key in the OS
    /// keystore), start the listener (preferred port 47820, else an OS port)
    /// and start discovery advertising the real port.
    pub fn open(
        config: ClusterConfig,
        mut trust: Box<dyn ClusterTrustStorePort + Send>,
        mut secrets: Box<dyn SecretPort + Send>,
        discovery: Box<dyn ClusterDiscoveryPort + Send>,
        replication: Box<dyn ClusterReplicationStorePort + Send>,
        clock: Arc<dyn ClockPort + Send + Sync>,
    ) -> Result<Self, PortError> {
        ensure_provider();
        let identity = ensure_device_identity(
            trust.as_mut(),
            secrets.as_mut(),
            clock.as_ref(),
            config.platform,
            &config.name,
        )?;
        let transport = config.transport.unwrap_or_else(detect_local_transport);
        let device = ThisDevice {
            transport,
            ..identity.device.clone()
        };
        let cert_der = cert_der_from_pem(&identity.cert_pem)?;
        let listeners = bind_listener(&config.bind_addr, config.preferred_port)?;
        let port = listeners[0]
            .local_addr()
            .map_err(|error| PortError::Cluster(format!("listener address: {error}")))?
            .port();
        let discovery_look_at_ms = clock.epoch_millis() as i64;
        #[cfg(feature = "session")]
        let session = crate::session::SessionLane::start(&device, clock.epoch_millis() as i64);
        // CS-07: this device's own link class for the reach table of the
        // session (`wired` is the Ethernet class, the radio otherwise).
        #[cfg(feature = "session")]
        session.handle().set_transport(transport);
        let inner = Arc::new(Inner {
            trust: Mutex::new(trust),
            discovery: Mutex::new(discovery),
            replication: Mutex::new(replication),
            secrets: Mutex::new(secrets),
            clock,
            config,
            cert_der: cert_der.clone(),
            key_der: identity.key_der.clone(),
            fingerprint: identity.fingerprint.clone(),
            snapshot_lock: Mutex::new(()),
            state: Mutex::new(ServiceState {
                device: device.clone(),
                pairing: None,
                pairing_outcome: None,
                pairing_failure_detail: None,
                refusals: HashMap::new(),
                links: HashMap::new(),
                last_seen: HashMap::new(),
                manual_blocks: HashSet::new(),
                redial: HashMap::new(),
                dialing: HashSet::new(),
                frames: VecDeque::new(),
                lane_notes: BTreeMap::new(),
                events: VecDeque::new(),
                names: HashMap::new(),
                presence: HashMap::new(),
                sync_states: HashMap::new(),
                replication_failures: HashMap::new(),
                replication_diverging: HashMap::new(),
                link_lost_reasons: HashMap::new(),
                last_working: HashMap::new(),
                cluster_status: ClusterStatusLatch::new(),
            }),
            port,
            stop: AtomicBool::new(false),
            next_link_id: AtomicU64::new(1),
            discovery_look_at_ms: AtomicI64::new(discovery_look_at_ms),
            #[cfg(feature = "session")]
            session,
            apply_sink: Mutex::new(None),
            local_gen: AtomicU64::new(0),
        });
        let advert = PeerAdvert {
            id: device.id.clone(),
            name: device.name.clone(),
            platform: device.platform,
            proto_version: inner.config.proto_version,
            data_version: inner.config.data_version,
            port,
            addresses: Vec::new(),
            transport: device.transport,
        };
        {
            let mut discovery_guard = inner
                .discovery
                .lock()
                .map_err(|_| PortError::Cluster("discovery lock".to_string()))?;
            discovery_guard.start(advert)?;
        }
        let mut accept_threads = Vec::with_capacity(listeners.len());
        for listener in listeners {
            listener
                .set_nonblocking(true)
                .map_err(|error| PortError::Cluster(format!("listener nonblocking: {error}")))?;
            let accept_inner = inner.clone();
            accept_threads.push(std::thread::spawn(move || {
                accept_loop(accept_inner, listener)
            }));
        }
        let driver_wake = Arc::new(DriverWake::default());
        let driver_inner = inner.clone();
        let driver_wake_thread = driver_wake.clone();
        let reconnect_thread = std::thread::Builder::new()
            .name("sb-cluster-reconnect".to_string())
            .spawn(move || reconnect_loop(driver_inner, driver_wake_thread))
            .ok();
        Ok(Self {
            inner,
            accept_threads,
            reconnect_thread,
            driver_wake,
        })
    }

    /// The real TCP port of the listener (in the SRV record of the advert).
    pub fn port(&self) -> u16 {
        self.inner.port
    }

    /// This device's own advert, as discovery advertises it (tests inject it
    /// into the other node's fake discovery).
    pub fn local_advert(&self) -> PeerAdvert {
        let device = self.inner.device();
        PeerAdvert {
            id: device.id,
            name: device.name,
            platform: device.platform,
            proto_version: self.inner.config.proto_version,
            data_version: self.inner.config.data_version,
            port: self.inner.port,
            addresses: vec!["127.0.0.1".to_string()],
            transport: device.transport,
        }
    }

    /// The newest frames sent (`tx>`) and received (`rx>`) by this service,
    /// payload-free — the frame log the PLT-08 "nothing after Refuse" test
    /// asserts on.
    pub fn frame_log(&self) -> Vec<String> {
        self.inner.frame_log()
    }

    /// The in-memory frame trace, oldest first (issue 766): direction word
    /// and closed frame-kind word, payload-free, at most 256 entries.
    /// Replication (`Rep*`) frames are pinned: a replication frame is evicted
    /// only when every slot holds one, so the newest 256 replication frames
    /// survive any keepalive/`SessMsg` flood (issue 779). Diagnostics export
    /// only.
    pub fn frame_trace(&self) -> Vec<ClusterFrameTraceEntry> {
        self.inner.frame_trace()
    }

    /// The per-peer replication lane notes (issue 766), sorted by peer device
    /// id, notes oldest first — diagnostics export only.
    pub fn lane_notes(&self) -> Vec<ClusterLaneNotes> {
        self.inner.lane_notes()
    }

    /// The cluster event log, newest first (issue 639, PLT-20, CLU-01): the
    /// named events with their timestamps (link restored/lost, paired, pairing
    /// refused, unpaired, sync state), at most `CLUSTER_LOG_LIMIT` entries of
    /// the in-memory ring. Read-only diagnostics, local only.
    pub fn cluster_log(&self) -> Vec<ClusterLogEntry> {
        self.inner.cluster_log()
    }

    /// CLU-02 (issue 542): the honest diagnostic detail of the last failed
    /// pairing attempt (an OS error, a trust-store failure, …) for the
    /// diagnostics report. The contract carries the reason word only.
    pub fn pairing_failure_detail(&self) -> Option<String> {
        self.inner
            .state
            .lock()
            .ok()
            .and_then(|state| state.pairing_failure_detail.clone())
    }

    /// This device's own certificate fingerprint (SHA-256 hex of the DER).
    pub fn fingerprint(&self) -> String {
        self.inner.fingerprint.clone()
    }

    /// The synchronous handle of the session lane (CS-04/CS-05): link frames,
    /// entries and the published session state go through it.
    #[cfg(feature = "session")]
    pub fn session_handle(&self) -> crate::session::SessionLaneHandle {
        self.inner.session()
    }

    /// Leave the session cleanly (§8.7.2 rule 4, CLU-06): the `Leave` entry
    /// goes to the session leader and the survivors continue under the next
    /// row of the quorum table (3 → 2 pair, 2 → 1 single device).
    #[cfg(feature = "session")]
    pub fn leave_session(&self) {
        self.inner.session().leave();
    }
}

impl Drop for ClusterService {
    fn drop(&mut self) {
        self.inner.stop.store(true, Ordering::SeqCst);
        self.driver_wake.stop();
        if let Ok(mut state) = self.inner.state.lock() {
            for link in state.links.drain().map(|(_, link)| link) {
                link.closed.store(true, Ordering::SeqCst);
                if let Ok(mut conn) = link.conn.lock() {
                    conn.shutdown();
                }
            }
        }
        if let Ok(mut discovery) = self.inner.discovery.lock() {
            discovery.stop();
        }
        if let Some(handle) = self.reconnect_thread.take() {
            let _ = handle.join();
        }
        for handle in self.accept_threads.drain(..) {
            let _ = handle.join();
        }
    }
}

/// The reconnect driver of the service (CLU-01, issue 633): the 1 s pass that
/// dials paired peers on the local network, honours a deliberate `disconnect`
/// and spaces failed redials with the bounded backoff.
fn reconnect_loop(inner: Arc<Inner>, wake: Arc<DriverWake>) {
    while !inner.stop.load(Ordering::SeqCst) {
        inner.reconnect_pass();
        // Issue 639 (PLT-20, CLU-01): one snapshot per tick observes the
        // debounced presence and the sync state, so the cluster log records
        // the transitions even when no screen reads the cluster.
        let _ = inner.snapshot();
        wake.wait(RECONNECT_TICK);
    }
}

impl ClusterServicePort for ClusterService {
    fn snapshot(&self) -> ClusterSnapshot {
        self.inner.snapshot()
    }

    fn cluster_log(&self) -> Vec<ClusterLogEntry> {
        self.inner.cluster_log()
    }

    fn frame_trace(&self) -> Vec<ClusterFrameTraceEntry> {
        self.inner.frame_trace()
    }

    fn lane_notes(&self) -> Vec<ClusterLaneNotes> {
        self.inner.lane_notes()
    }

    /// The internal cluster link measurements for the diagnostics report
    /// export only (issue 698, NFR-55 exception): this device's own reach and
    /// its raw measurement window plus one measurement per linked peer. No
    /// screen DTO maps these fields.
    fn link_diagnostics(&self) -> sb_ports::ClusterLinkDiagnostics {
        let device = self.inner.device();
        let mut diagnostics = sb_ports::ClusterLinkDiagnostics {
            device_id: device.id,
            device_name: device.name,
            transport: device.transport,
            ..sb_ports::ClusterLinkDiagnostics::default()
        };
        #[cfg(feature = "session")]
        {
            let status = self.inner.session().status();
            diagnostics.reach = status.reach.points();
            diagnostics.reach_window = status.reach_window;
            diagnostics.links = status.link_measurements;
        }
        diagnostics
    }

    fn refresh_discovery(&self) {
        // The always-on look tick (issue 509): the list is refreshed on every
        // pass and the look is renewed once it is a refresh interval old.
        self.inner.renew_discovery_look_if_due();
        if let Ok(discovery) = self.inner.discovery.lock() {
            let _ = discovery.peers();
        }
    }

    fn scan_discovery(&self) {
        self.inner
            .discovery_look_at_ms
            .store(self.inner.now_ms(), Ordering::SeqCst);
    }

    fn ignored_adverts(&self) -> Vec<sb_ports::IgnoredAdvert> {
        self.inner
            .discovery
            .lock()
            .map(|discovery| discovery.ignored_adverts())
            .unwrap_or_default()
    }

    fn start_pairing(&self) -> ClusterSnapshot {
        self.inner.start_pairing()
    }

    fn cancel_pairing(&self) -> ClusterSnapshot {
        self.inner.cancel_pairing()
    }

    fn pair_with_code(&self, device_id: &str, code: &str) -> ClusterSnapshot {
        self.inner.pair_with_code(device_id, code)
    }

    fn connect(&self, device_id: &str) -> ClusterSnapshot {
        self.inner.connect(device_id)
    }

    fn disconnect(&self, device_id: &str) -> ClusterSnapshot {
        self.inner.disconnect(device_id)
    }

    fn unpair(&self, device_id: &str) -> ClusterSnapshot {
        self.inner.unpair(device_id)
    }

    /// Feed the peripherals this device holds into the session inventory
    /// (CLU-15, plan §4.1): the session lane commits the owner rows of the
    /// inventory and the rows that left with their links.
    fn publish_peripherals(&self, peripherals: &[sb_ports::PublishedPeripheral]) {
        #[cfg(feature = "session")]
        self.inner.session().publish_peripherals(peripherals);
        #[cfg(not(feature = "session"))]
        let _ = peripherals;
    }

    /// Install the shell's receiver of applied remote changes (issue 692).
    fn set_apply_sink(&self, sink: Arc<dyn sb_ports::ClusterApplySink>) {
        if let Ok(mut guard) = self.inner.apply_sink.lock() {
            *guard = Some(sink);
        }
    }

    /// Wake the replication pump of every link (issue 692): the shell's
    /// session lane calls this after a job grew this device's own chain.
    fn notify_local_change(&self) {
        self.inner.local_gen.fetch_add(1, Ordering::SeqCst);
    }

    /// Feed this member's remembered device list into the read-only `KNOWN`
    /// section (Q66 = b, CLU-15): names, roles and priority only.
    fn publish_known_devices(&self, devices: &[sb_ports::KnownDevice]) {
        #[cfg(feature = "session")]
        self.inner.session().publish_known_devices(devices);
        #[cfg(not(feature = "session"))]
        let _ = devices;
    }

    /// Feed one live reading of a peripheral this device owns (CLU-16): the
    /// session lane streams it to every consumer with the owner receipt
    /// timestamp and the `via <device>` label.
    fn publish_reading(&self, reading: &sb_ports::ProxiedReading) {
        #[cfg(feature = "session")]
        self.inner.session().publish_reading(reading);
        #[cfg(not(feature = "session"))]
        let _ = reading;
    }

    /// Send one command for a peripheral (CLU-16): routed to the owner,
    /// written by the owner under its on-demand permit and acknowledged back
    /// to this controller (`command_acks`).
    fn send_command(&self, command: &sb_ports::SessionCommand) {
        #[cfg(feature = "session")]
        self.inner.session().send_command(command);
        #[cfg(not(feature = "session"))]
        let _ = command;
    }

    /// CLU-16 (issue 734): install the shell sink performing a routed command
    /// accepted at this member's owner door.
    fn set_command_sink(&self, sink: Arc<dyn sb_ports::ClusterCommandSink>) {
        #[cfg(feature = "session")]
        self.inner.session().set_command_sink(sink);
        #[cfg(not(feature = "session"))]
        let _ = sink;
    }

    /// CLU-16 (issue 734): the owner's shell reports whether the trainer write
    /// of one accepted routed command completed.
    fn complete_command(&self, command_id: &str, wrote: bool) {
        #[cfg(feature = "session")]
        self.inner.session().complete_command(command_id, wrote);
        #[cfg(not(feature = "session"))]
        let _ = (command_id, wrote);
    }

    /// Record one named event in the Diagnostics cluster log (issue 734).
    fn note_event(
        &self,
        kind: ClusterLogKind,
        device_name: &str,
        state_word: Option<&str>,
        reason: Option<&str>,
    ) {
        self.inner
            .record_event(kind, device_name, state_word, reason);
    }

    /// The fresh readings proxied from other members' peripherals (CLU-16,
    /// LIVE-06).
    #[cfg(feature = "session")]
    fn proxied_readings(&self) -> Vec<sb_ports::ProxiedReading> {
        self.inner.session().proxied_readings()
    }

    /// The fresh readings proxied from other members' peripherals (CLU-16,
    /// LIVE-06); without the session feature there are none.
    #[cfg(not(feature = "session"))]
    fn proxied_readings(&self) -> Vec<sb_ports::ProxiedReading> {
        Vec::new()
    }

    /// The recent acknowledgements of routed commands (CLU-16).
    #[cfg(feature = "session")]
    fn command_acks(&self) -> Vec<sb_ports::SessionCommandAck> {
        self.inner.session().command_acks()
    }

    /// The recent acknowledgements of routed commands (CLU-16); without the
    /// session feature there are none.
    #[cfg(not(feature = "session"))]
    fn command_acks(&self) -> Vec<sb_ports::SessionCommandAck> {
        Vec::new()
    }

    /// Publish the session's one ride id (CLU-08, issue 695).
    #[cfg(feature = "session")]
    fn session_ride(&self, ride_id: &str) {
        self.inner.session().set_ride(ride_id);
    }

    #[cfg(not(feature = "session"))]
    fn session_ride(&self, _ride_id: &str) {}

    /// Publish the adjusted plan object being executed (CLU-09, issue 695).
    #[cfg(feature = "session")]
    fn session_plan(&self, plan_id: &str, plan: &str, at_ms: i64) {
        self.inner.session().write_plan(plan_id, plan, at_ms);
    }

    #[cfg(not(feature = "session"))]
    fn session_plan(&self, _plan_id: &str, _plan: &str, _at_ms: i64) {}

    /// Publish one plain desired value (CLU-08, issue 695).
    #[cfg(feature = "session")]
    fn session_desired(&self, key: &str, value: &str, at_ms: i64, ride_id: &str) {
        self.inner.session().desired_for(key, value, at_ms, ride_id);
    }

    #[cfg(not(feature = "session"))]
    fn session_desired(&self, _key: &str, _value: &str, _at_ms: i64, _ride_id: &str) {}

    /// Submit one one-shot action event (CLU-10, issue 695).
    #[cfg(feature = "session")]
    fn session_event(
        &self,
        id: &str,
        action: sb_domain::cluster_session::SessionAction,
        requested_at_ms: i64,
        ride_id: &str,
    ) {
        self.inner
            .session()
            .submit_event_for(id, action, requested_at_ms, ride_id);
    }

    #[cfg(not(feature = "session"))]
    fn session_event(
        &self,
        _id: &str,
        _action: sb_domain::cluster_session::SessionAction,
        _requested_at_ms: i64,
        _ride_id: &str,
    ) {
    }

    /// Publish the host's ride position words (CLU-08, CLU-09, issue 695).
    #[cfg(feature = "session")]
    fn session_position(&self, position: &sb_ports::ClusterRidePosition) {
        self.inner.session().position(position);
    }

    #[cfg(not(feature = "session"))]
    fn session_position(&self, _position: &sb_ports::ClusterRidePosition) {}

    /// Publish one 1 Hz sample of an owner-published metric series (CLU-08,
    /// issue 695).
    #[cfg(feature = "session")]
    fn session_metric(
        &self,
        peripheral_id: &str,
        metric: &str,
        value: i64,
        at_ms: i64,
        ride_id: &str,
    ) {
        self.inner
            .session()
            .publish_metric_for(peripheral_id, metric, value, at_ms, ride_id);
    }

    #[cfg(not(feature = "session"))]
    fn session_metric(
        &self,
        _peripheral_id: &str,
        _metric: &str,
        _value: i64,
        _at_ms: i64,
        _ride_id: &str,
    ) {
    }

    /// The read of the replicated session document (CLU-08, CLU-09, issue
    /// 695): the same view the session lane publishes to its callers.
    #[cfg(feature = "session")]
    fn session_document(&self) -> Option<sb_ports::ClusterRideRead> {
        let view = self.inner.session().document_view();
        Some(sb_ports::ClusterRideRead {
            joined: view.joined,
            reconnecting: view.reconnecting,
            session: view.session.clone(),
            plan_id: view.plan_id.clone(),
            plan: view.plan.clone(),
            block_label: block_label_of(view.plan.as_deref(), &view.session),
            desired: view.desired.clone(),
            events: view
                .events
                .iter()
                .map(|event| sb_ports::ClusterRideEvent {
                    id: event.id.clone(),
                    action: event.action,
                    requested_at_ms: event.requested_at_ms,
                    applied: event.applied,
                })
                .collect(),
            metrics: view
                .metrics
                .values()
                .map(|series| sb_ports::ClusterRideSample {
                    device_id: series.device_id.clone(),
                    peripheral_id: series.peripheral_id.clone(),
                    metric: series.metric.clone(),
                    samples: series.samples.clone(),
                    at_ms: series.at_ms,
                })
                .collect(),
            seq: view.seq(),
            tick: view.tick(),
            now_ms: view.now_ms(),
        })
    }

    #[cfg(not(feature = "session"))]
    fn session_document(&self) -> Option<sb_ports::ClusterRideRead> {
        None
    }
}

impl ClusterIdentityPort for ClusterService {
    fn ensure_identity(&mut self) -> Result<ThisDevice, PortError> {
        Ok(self.inner.device())
    }
}

/// The executing block's label of the replicated ride (issue 699): the plan
/// JSON's `blocks[interval_index].label`, never on a free ride and `None`
/// when the plan or the block carries no label. Read-only for the live
/// notification title — no DTO change.
#[cfg(feature = "session")]
fn block_label_of(
    plan: Option<&str>,
    session: &std::collections::BTreeMap<String, String>,
) -> Option<String> {
    if session.get("free_ride").is_some_and(|word| word == "true") {
        return None;
    }
    let plan = plan?;
    let value: serde_json::Value = serde_json::from_str(plan).ok()?;
    let index: usize = session.get("interval_index")?.parse().ok()?;
    let label = value.get("blocks")?.get(index)?.get("label")?.as_str()?;
    let label = label.trim();
    if label.is_empty() {
        None
    } else {
        Some(label.to_owned())
    }
}

/// Canonical peer address for the Hello-derived advert (issue 780 Card B):
/// an IPv4-mapped IPv6 source (`::ffff:192.168.0.36`) becomes the IPv4
/// address, so the accepted-link endpoint, `last_working` and the advert all
/// carry `192.168.0.36`.
fn canonical_peer_ip(ip: IpAddr) -> IpAddr {
    ip.to_canonical()
}

/// Bind the cluster listener(s) for `bind_addr` on `preferred_port` (an OS
/// port when it is `0` or taken). The wildcard IPv4 address (`0.0.0.0`,
/// production) serves both address families the advert publishes (issue 780
/// Card B): `0.0.0.0:P` and `[::]:P` on the port chosen for IPv4, the IPv6
/// socket with `IPV6_V6ONLY` so the two do not compete for the port (Windows
/// defaults to v6-only, Linux does not). A failed IPv6 bind (a host without
/// IPv6) keeps the IPv4 listener only — such a host advertises no AAAA
/// either. Any other bind address keeps its single-family meaning (loopback
/// tests).
fn bind_listener(bind_addr: &str, preferred_port: u16) -> Result<Vec<TcpListener>, PortError> {
    let ip: IpAddr = bind_addr
        .parse()
        .map_err(|_| PortError::Cluster(format!("bind address {bind_addr:?} is not an IP")))?;
    let v4 = if preferred_port != 0
        && let Ok(listener) = TcpListener::bind(SocketAddr::new(ip, preferred_port))
    {
        listener
    } else {
        TcpListener::bind(SocketAddr::new(ip, 0))
            .map_err(|error| PortError::Cluster(format!("cluster listener: {error}")))?
    };
    if ip != IpAddr::V4(Ipv4Addr::UNSPECIFIED) {
        return Ok(vec![v4]);
    }
    let port = v4
        .local_addr()
        .map_err(|error| PortError::Cluster(format!("listener address: {error}")))?
        .port();
    let mut listeners = vec![v4];
    if let Ok(v6) = bind_ipv6_wildcard(port) {
        listeners.push(v6);
    }
    Ok(listeners)
}

/// `[::]:port` with `IPV6_V6ONLY` set before the bind, so the IPv4 wildcard
/// listener on the same port keeps its accept queue (issue 780 Card B).
fn bind_ipv6_wildcard(port: u16) -> std::io::Result<TcpListener> {
    let socket = Socket::new(Domain::IPV6, Type::STREAM, Some(Protocol::TCP))?;
    socket.set_only_v6(true)?;
    socket.bind(&SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), port).into())?;
    socket.listen(128)?;
    Ok(socket.into())
}

fn accept_loop(inner: Arc<Inner>, listener: TcpListener) {
    while !inner.stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, peer_addr)) => {
                let inner = inner.clone();
                std::thread::spawn(move || inner.handle_incoming(stream, peer_addr));
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(ACCEPT_POLL);
            }
            Err(_) => std::thread::sleep(ACCEPT_POLL),
        }
    }
}

/// The local link class as the service advertises it (`None` = detect).
pub fn local_transport(override_value: Option<ClusterTransportKind>) -> ClusterTransportKind {
    override_value.unwrap_or_else(detect_local_transport)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::transport_from_route;

    #[test]
    fn the_route_parser_is_reused_for_the_local_transport() {
        assert_eq!(
            local_transport(Some(ClusterTransportKind::Wifi)),
            ClusterTransportKind::Wifi
        );
        assert_eq!(
            transport_from_route("Iface\tDestination\n", |_| None),
            ClusterTransportKind::Unknown
        );
    }

    #[test]
    fn the_listener_prefers_the_requested_port_and_falls_back_to_an_os_port() {
        let probe = bind_listener("127.0.0.1", 0).unwrap().remove(0);
        assert_eq!(
            bind_listener("127.0.0.1", 0).unwrap().len(),
            1,
            "a specific bind address keeps its single-family meaning"
        );
        let preferred = probe.local_addr().unwrap().port();
        // The port is taken: the listener falls back to an OS port.
        let fallback = bind_listener("127.0.0.1", preferred).unwrap().remove(0);
        assert_ne!(fallback.local_addr().unwrap().port(), preferred);
        drop(fallback);
        drop(probe);
        // Free again: the preferred port is used.
        let exact = bind_listener("127.0.0.1", preferred).unwrap().remove(0);
        assert_eq!(exact.local_addr().unwrap().port(), preferred);
        assert!(bind_listener("not-an-ip", 0).is_err());
    }

    /// Issue 780 Card B: the peer address from an accepted socket is
    /// canonicalised — an IPv4-mapped IPv6 source becomes the IPv4 address
    /// the advert and `last_working` carry, a real IPv6 address is unchanged.
    #[test]
    fn issue780_card_b_the_ipv4_mapped_peer_address_canonicalises_to_v4() {
        assert_eq!(
            canonical_peer_ip("::ffff:192.168.0.36".parse().unwrap()),
            "192.168.0.36".parse::<IpAddr>().unwrap()
        );
        assert_eq!(
            canonical_peer_ip("fd50:d274:7b55::1".parse().unwrap()),
            "fd50:d274:7b55::1".parse::<IpAddr>().unwrap()
        );
        assert_eq!(
            canonical_peer_ip("192.168.0.36".parse().unwrap()),
            "192.168.0.36".parse::<IpAddr>().unwrap()
        );
    }

    /// Issue 780 Card B: the wildcard bind (`0.0.0.0`, production) opens the
    /// IPv6 listener on the same port, so the address families the advert
    /// publishes both answer — the IPv4 and the IPv6 loopback connect.
    #[test]
    fn issue780_card_b_the_default_bind_serves_ipv4_and_ipv6_on_one_port() {
        let clock: Arc<dyn ClockPort + Send + Sync> =
            Arc::new(crate::test_support::StepClock::new(70_000));
        let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35)
            .with_bind("0.0.0.0", 0)
            .with_transport(ClusterTransportKind::Wifi);
        let service = ClusterService::open(
            config,
            Box::new(sb_testkit::InMemoryClusterTrust::new()),
            Box::new(sb_testkit::InMemorySecrets::new()),
            Box::new(sb_testkit::InMemoryClusterDiscovery::new()),
            Box::new(sb_testkit::InMemoryClusterReplication::new()),
            clock,
        )
        .expect("the service opens on the wildcard bind");
        let port = service.port();
        assert!(
            TcpStream::connect(SocketAddr::new("127.0.0.1".parse().unwrap(), port)).is_ok(),
            "the IPv4 listener answers on 127.0.0.1:{port}"
        );
        assert!(
            TcpStream::connect(SocketAddr::new("::1".parse().unwrap(), port)).is_ok(),
            "the IPv6 listener answers on [::1]:{port}"
        );
        drop(service);
    }

    /// PLT-20, CLU-01 (issue 639): the cluster log ring keeps the newest 256
    /// events, drops the oldest, answers newest first and records nothing for
    /// an entry without a device name.
    #[test]
    fn plt20_clu01_the_cluster_log_ring_keeps_the_newest_256_events() {
        let clock: Arc<dyn ClockPort + Send + Sync> =
            Arc::new(crate::test_support::StepClock::new(50_000));
        let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Wifi);
        let service = ClusterService::open(
            config,
            Box::new(sb_testkit::InMemoryClusterTrust::new()),
            Box::new(sb_testkit::InMemorySecrets::new()),
            Box::new(sb_testkit::InMemoryClusterDiscovery::new()),
            Box::new(sb_testkit::InMemoryClusterReplication::new()),
            clock,
        )
        .expect("the service opens on loopback");
        assert!(
            service.cluster_log().is_empty(),
            "an empty ring answers empty"
        );
        for index in 0..300 {
            service.inner.record_event(
                ClusterLogKind::SyncState,
                "Pixel 8",
                Some("synced"),
                Some(&format!("event-{index}")),
            );
        }
        let log = service.cluster_log();
        assert_eq!(log.len(), CLUSTER_LOG_LIMIT);
        assert_eq!(log.len(), 256);
        assert_eq!(log[0].reason.as_deref(), Some("event-299"));
        assert_eq!(log[255].reason.as_deref(), Some("event-44"));
        assert_eq!(log[0].device_name, "Pixel 8");
        assert_eq!(log[0].kind, ClusterLogKind::SyncState);
        assert_eq!(log[0].state.as_deref(), Some("synced"));
        assert_eq!(log[0].at_ms, 50_000);
        // An empty device name records nothing (a failure before a name).
        service
            .inner
            .record_event(ClusterLogKind::Paired, "", None, None);
        assert_eq!(service.cluster_log().len(), CLUSTER_LOG_LIMIT);
    }

    /// Issue 670: a consecutive repeat of the identical event collapses into
    /// the newest one (the newest instant wins, no second slot), while a
    /// different event in between starts a new run; the ring still caps at 256.
    #[test]
    fn issue670_consecutive_identical_events_collapse_and_keep_the_newest_instant() {
        let clock = Arc::new(crate::test_support::StepClock::new(60_000));
        let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Wifi);
        let service = ClusterService::open(
            config,
            Box::new(sb_testkit::InMemoryClusterTrust::new()),
            Box::new(sb_testkit::InMemorySecrets::new()),
            Box::new(sb_testkit::InMemoryClusterDiscovery::new()),
            Box::new(sb_testkit::InMemoryClusterReplication::new()),
            clock.clone(),
        )
        .expect("the service opens on loopback");
        for _ in 0..40 {
            clock.advance(1_000);
            service.inner.record_event(
                ClusterLogKind::LinkLost,
                "Pixel 8",
                None,
                Some("keepalive silence"),
            );
        }
        let log = service.cluster_log();
        assert_eq!(log.len(), 1, "40 identical repeats collapse into one entry");
        assert_eq!(
            log[0].at_ms, 100_000,
            "the collapsed entry keeps the newest instant"
        );
        assert_eq!(log[0].reason.as_deref(), Some("keepalive silence"));
        // An alternating cycle whose consecutive entries differ keeps its
        // entries and still caps at CLUSTER_LOG_LIMIT: the first entry
        // collapses with the collapsed run above, the rest take slots.
        for index in 0..300 {
            let (kind, reason) = if index % 2 == 0 {
                (ClusterLogKind::LinkLost, "keepalive silence")
            } else {
                (ClusterLogKind::LinkRestored, "dial")
            };
            service
                .inner
                .record_event(kind, "Pixel 8", None, Some(reason));
        }
        let log = service.cluster_log();
        assert_eq!(log.len(), CLUSTER_LOG_LIMIT);
        assert_eq!(log[0].kind, ClusterLogKind::LinkRestored);
        assert_eq!(log[0].reason.as_deref(), Some("dial"));
        assert_eq!(log[1].kind, ClusterLogKind::LinkLost);
        assert_eq!(log[1].reason.as_deref(), Some("keepalive silence"));
    }

    /// Issue 670: the cause words of the link end and of a failed dial are the
    /// closed vocabulary the `linkLost` and `dialFailed` entries carry.
    #[test]
    fn issue670_the_link_end_and_dial_failure_words_are_the_contract_words() {
        assert_eq!(LinkEnd::PeerClosed.word(), "peer closed");
        assert_eq!(LinkEnd::ReadError.word(), "read error");
        assert_eq!(LinkEnd::FrameError.word(), "frame error");
        assert_eq!(
            DialFailure::Unreachable("connect refused".into()).word(),
            "unreachable"
        );
        assert_eq!(
            DialFailure::Tls("tls handshake: pin mismatch".into()).word(),
            "tls error"
        );
        assert_eq!(
            DialFailure::Hello("hello could not be sent".into()).word(),
            "hello failed"
        );
        assert_eq!(
            DialFailure::classify("tls handshake: bad record".into()).word(),
            "tls error"
        );
        assert_eq!(
            DialFailure::classify("peer sent no certificate".into()).word(),
            "tls error"
        );
        assert_eq!(
            DialFailure::classify("connect 127.0.0.1:1: refused".into()).word(),
            "unreachable"
        );
        assert_eq!(
            DialFailure::classify("address \"x\" is not an IP address".into()).word(),
            "unreachable"
        );
    }

    /// Issue 764 (Card 4): the twin advert — the peer's last working address
    /// plus the discovery advert's address list — puts the last working
    /// address first and keeps every advert address as a fallback, deduped.
    #[test]
    fn issue764_the_dial_candidates_put_the_last_working_address_first() {
        let clock: Arc<dyn ClockPort + Send + Sync> =
            Arc::new(crate::test_support::StepClock::new(1_000));
        let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Wifi);
        let service = ClusterService::open(
            config,
            Box::new(sb_testkit::InMemoryClusterTrust::new()),
            Box::new(sb_testkit::InMemorySecrets::new()),
            Box::new(sb_testkit::InMemoryClusterDiscovery::new()),
            Box::new(sb_testkit::InMemoryClusterReplication::new()),
            clock,
        )
        .expect("the service opens on loopback");
        let mut advert = service.local_advert();
        advert.id = "peer".to_string();
        advert.addresses = vec!["192.168.0.99".to_string(), "192.168.0.36".to_string()];
        advert.port = 47_820;
        // No last working address yet: the advert order stands.
        let endpoint = |address: &str, port: u16| Endpoint {
            address: address.to_string(),
            port,
        };
        assert_eq!(
            service.inner.dial_candidates(&advert),
            vec![
                endpoint("192.168.0.99", 47_820),
                endpoint("192.168.0.36", 47_820),
            ]
        );
        service
            .inner
            .state
            .lock()
            .unwrap()
            .last_working
            .insert("peer".to_string(), endpoint("192.168.0.36", 47_820));
        // The twin advert: the last working address is dialled first, the
        // stale advert list stays behind it and its duplicate is dropped.
        assert_eq!(
            service.inner.dial_candidates(&advert),
            vec![
                endpoint("192.168.0.36", 47_820),
                endpoint("192.168.0.99", 47_820),
            ]
        );
        // A last working port that differs from the advert port is kept.
        service
            .inner
            .state
            .lock()
            .unwrap()
            .last_working
            .insert("peer".to_string(), endpoint("192.168.0.36", 47_900));
        assert_eq!(
            service.inner.dial_candidates(&advert)[0],
            endpoint("192.168.0.36", 47_900)
        );
        // The dialFailed reason names the cause word, the candidates and the
        // attempt; an IPv6 candidate is bracketed.
        let error = DialError {
            failure: DialFailure::Unreachable("connect refused".to_string()),
            candidates: vec![endpoint("192.168.0.36", 47_820).name()],
            timed_out: false,
        };
        assert_eq!(
            error.reason(2),
            "unreachable via 192.168.0.36:47820, attempt 2"
        );
        // Issue 780 Card D: the pairing failure reason carries the same
        // wording without the attempt number; no candidate stays plain.
        assert_eq!(error.dialled(), "unreachable via 192.168.0.36:47820");
        let addressless = DialError {
            failure: DialFailure::Unreachable("no address".to_string()),
            candidates: Vec::new(),
            timed_out: false,
        };
        assert_eq!(addressless.dialled(), "unreachable");
        assert_eq!(addressless.reason(1), "unreachable, attempt 1");
        // Issue 808: a timeout on every candidate (the firewall drop, no RST)
        // appends the marker to the diagnostics wording; the contract word
        // stays `unreachable` and a mixed dial (a refused candidate) is not
        // marked.
        let timed_out = DialError {
            failure: DialFailure::Unreachable(
                "connect 192.168.0.36:47820: connection timed out".to_string(),
            ),
            candidates: vec![endpoint("192.168.0.36", 47_820).name()],
            timed_out: true,
        };
        assert_eq!(timed_out.failure.word(), "unreachable");
        assert_eq!(
            timed_out.dialled(),
            "unreachable via 192.168.0.36:47820 · timed out"
        );
        assert_eq!(
            timed_out.reason(1),
            "unreachable via 192.168.0.36:47820, attempt 1 · timed out"
        );
        let refused_then_timeout = DialError {
            failure: timed_out.failure.clone(),
            candidates: timed_out.candidates.clone(),
            timed_out: false,
        };
        assert_eq!(
            refused_then_timeout.dialled(),
            "unreachable via 192.168.0.36:47820"
        );
        let tls_timeout = DialError {
            failure: DialFailure::Tls("tls handshake timed out".to_string()),
            candidates: vec![endpoint("192.168.0.36", 47_820).name()],
            timed_out: true,
        };
        assert_eq!(tls_timeout.dialled(), "tls error via 192.168.0.36:47820");
        assert!(is_timeout_detail(
            "connect 127.0.0.1:1: Connection timed out (os error 110)"
        ));
        assert!(is_timeout_detail("operation TIMEOUT"));
        assert!(!is_timeout_detail(
            "connect 127.0.0.1:1: Connection refused"
        ));
        assert_eq!(
            endpoint("fd50:d274:7b55:0::1", 47_820).name(),
            "[fd50:d274:7b55:0::1]:47820"
        );
    }

    /// CLU-01, issue 514: the adverts the discovery adapter dropped, with the
    /// reason, are readable from the service for the diagnostics report.
    #[test]
    fn the_service_answers_the_dropped_adverts_of_its_discovery() {
        let clock: Arc<dyn ClockPort + Send + Sync> =
            Arc::new(crate::test_support::StepClock::new(1_000));
        let secrets = sb_testkit::InMemorySecrets::new();
        let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Wifi);
        let discovery = sb_testkit::InMemoryClusterDiscovery::new();
        discovery.inject_ignored(sb_ports::IgnoredAdvert {
            fullname: "sb-bad1._statsbiker._tcp.local.".to_string(),
            reason: sb_ports::AdvertIgnoreReason::UnknownPlatform,
            seen_at_ms: 1_000,
        });
        let service = ClusterService::open(
            config,
            Box::new(sb_testkit::InMemoryClusterTrust::new()),
            Box::new(secrets.clone()),
            Box::new(discovery),
            Box::new(sb_testkit::InMemoryClusterReplication::new()),
            clock,
        )
        .expect("the service opens on loopback");
        let rows = service.ignored_adverts();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].fullname, "sb-bad1._statsbiker._tcp.local.");
        assert_eq!(
            rows[0].reason,
            sb_ports::AdvertIgnoreReason::UnknownPlatform
        );
        assert_eq!(rows[0].seen_at_ms, 1_000);
    }

    #[test]
    fn a_poisoned_inner_lock_falls_back_to_a_minimal_snapshot_and_a_clean_drop() {
        let clock: Arc<dyn ClockPort + Send + Sync> =
            Arc::new(crate::test_support::StepClock::new(1_000));
        let secrets = sb_testkit::InMemorySecrets::new();
        let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Wifi);
        let mut service = ClusterService::open(
            config,
            Box::new(sb_testkit::InMemoryClusterTrust::new()),
            Box::new(secrets.clone()),
            Box::new(sb_testkit::InMemoryClusterDiscovery::new()),
            Box::new(sb_testkit::InMemoryClusterReplication::new()),
            clock,
        )
        .expect("the service opens on loopback");
        let inner = service.inner.clone();
        for _ in 0..3 {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _trust = inner.trust.lock().unwrap();
                panic!("poison trust");
            }));
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _discovery = inner.discovery.lock().unwrap();
                panic!("poison discovery");
            }));
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _state = inner.state.lock().unwrap();
                panic!("poison state");
            }));
        }
        let snapshot = service.snapshot();
        assert_eq!(snapshot.this_device.name, "LP-XPS 15");
        assert!(
            snapshot.this_device.id.is_empty(),
            "the fallback identity has no id"
        );
        assert_eq!(snapshot.this_device.platform, ClusterPlatform::Laptop);
        assert_eq!(
            snapshot.this_device.transport,
            ClusterTransportKind::Unknown
        );
        assert!(snapshot.nearby.is_empty());
        assert!(snapshot.paired.is_empty());
        assert!(snapshot.refused.is_empty());
        assert!(snapshot.links.is_empty());
        assert!(snapshot.pairing.is_none());
        assert_eq!(snapshot.protocol_version, CLUSTER_PROTOCOL_VERSION);
        assert_eq!(snapshot.data_version, 35);
        service.refresh_discovery();
        assert!(service.start_pairing().pairing.is_none());
        assert!(service.cancel_pairing().pairing.is_none());
        assert!(service.pair_with_code("p1", "123456").paired.is_empty());
        assert!(service.connect("p1").paired.is_empty());
        assert!(service.disconnect("p1").links.is_empty());
        assert!(service.unpair("p1").paired.is_empty());
        assert!(service.frame_log().is_empty());
        assert_eq!(service.ensure_identity().unwrap().name, "LP-XPS 15");
        drop(service);
    }

    #[test]
    fn the_always_on_look_is_renewed_by_the_hz_lane_and_the_snapshot_stays_scanning() {
        let step = crate::test_support::StepClock::new(1_000_000);
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(step.clone());
        let secrets = sb_testkit::InMemorySecrets::new();
        let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Wifi);
        let service = ClusterService::open(
            config,
            Box::new(sb_testkit::InMemoryClusterTrust::new()),
            Box::new(secrets.clone()),
            Box::new(sb_testkit::InMemoryClusterDiscovery::new()),
            Box::new(sb_testkit::InMemoryClusterReplication::new()),
            clock,
        )
        .expect("the service opens on loopback");
        assert_eq!(
            service.snapshot().discovery,
            ClusterDiscoveryState::Scanning,
            "the look starts with the service"
        );
        // 30 s of the 1 Hz `sb-cluster` lane against the manual clock: every
        // pass refreshes discovery, the look is renewed once it is a refresh
        // interval old, and the word never settles (issue 509).
        let mut renewals = 0;
        for second in 1..=30i64 {
            step.advance(1_000);
            service.refresh_discovery();
            assert_eq!(
                service.snapshot().discovery,
                ClusterDiscoveryState::Scanning,
                "second {second}"
            );
            let look_at_ms = service.inner.discovery_look_at_ms.load(Ordering::SeqCst);
            if second % 5 == 0 {
                assert_eq!(look_at_ms, 1_000_000 + second * 1_000);
                renewals += 1;
            } else {
                assert_eq!(look_at_ms, 1_000_000 + (second / 5) * 5_000);
            }
        }
        assert_eq!(renewals, 6);
    }

    #[test]
    fn the_look_settles_only_without_a_refresh_for_an_interval_and_scan_rearms_at_once() {
        let step = crate::test_support::StepClock::new(1_000_000);
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(step.clone());
        let secrets = sb_testkit::InMemorySecrets::new();
        let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Wifi);
        let service = ClusterService::open(
            config,
            Box::new(sb_testkit::InMemoryClusterTrust::new()),
            Box::new(secrets.clone()),
            Box::new(sb_testkit::InMemoryClusterDiscovery::new()),
            Box::new(sb_testkit::InMemoryClusterReplication::new()),
            clock,
        )
        .expect("the service opens on loopback");
        step.advance(DISCOVERY_REFRESH_INTERVAL_MS as u64 - 1);
        service.refresh_discovery();
        assert_eq!(
            service.snapshot().discovery,
            ClusterDiscoveryState::Scanning,
            "a refresh before the interval neither renews nor settles the look"
        );
        step.advance(1);
        assert_eq!(
            service.snapshot().discovery,
            ClusterDiscoveryState::Settled,
            "an interval without a refresh: the snapshot tells the truth"
        );
        service.refresh_discovery();
        assert_eq!(
            service.snapshot().discovery,
            ClusterDiscoveryState::Scanning,
            "the due refresh renews the look"
        );
        service.scan_discovery();
        step.advance(DISCOVERY_REFRESH_INTERVAL_MS as u64 - 1);
        assert_eq!(
            service.snapshot().discovery,
            ClusterDiscoveryState::Scanning,
            "scan_discovery restarts the interval from now"
        );
        step.advance(1);
        assert_eq!(service.snapshot().discovery, ClusterDiscoveryState::Settled);
    }

    #[test]
    fn a_session_cancelled_mid_pairing_refuses_both_the_matched_and_the_wrong_message() {
        use crate::protocol::{Frame, HelloIntent, PairResponse};
        use crate::transport::{TlsConn, generate_device_certificate};
        use crate::trust::{Confirmation, confirm_hash, hex_decode, hex_encode, sha256_hex};
        use spake2::{Ed25519Group, Identity, Password, Spake2};

        let clock: Arc<dyn ClockPort + Send + Sync> =
            Arc::new(crate::test_support::StepClock::new(5_000_000));
        let secrets = sb_testkit::InMemorySecrets::new();
        let host = ClusterService::open(
            ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35)
                .with_bind("127.0.0.1", 0)
                .with_transport(ClusterTransportKind::Unknown),
            Box::new(sb_testkit::InMemoryClusterTrust::new()),
            Box::new(secrets.clone()),
            Box::new(sb_testkit::InMemoryClusterDiscovery::new()),
            Box::new(sb_testkit::InMemoryClusterReplication::new()),
            clock,
        )
        .expect("the host opens on loopback");
        let host_id = host.snapshot().this_device.id;
        let host_fingerprint = host.fingerprint();
        let host_port = host.port();
        let client = generate_device_certificate("mid-pairing-client").unwrap();
        let client_id = "cccccccccccccccccccccccccccccccc";
        let client_fingerprint = sha256_hex(&client.cert_der);
        let code = host
            .start_pairing()
            .pairing
            .expect("a pairing session")
            .code;

        // A valid PairMsg, but the session was cancelled before it arrived.
        let (mut conn, _der) = TlsConn::dial(
            "127.0.0.1",
            host_port,
            &client.cert_der,
            &client.key_der,
            None,
        )
        .unwrap();
        conn.write_frame(&Frame::Hello {
            proto: sb_ports::CLUSTER_PROTOCOL_VERSION,
            data: 35,
            device_id: client_id.to_string(),
            name: "Intruder".to_string(),
            platform: "laptop".to_string(),
            port: 1111,
            intent: HelloIntent::Pair,
        })
        .unwrap();
        let Frame::PairOffer { msgs } = conn.read_frame().unwrap() else {
            panic!("the host answered with an offer");
        };
        let msg_a = hex_decode(&msgs[0]).unwrap();
        let (state_b, msg_b) = Spake2::<Ed25519Group>::start_b(
            &Password::new(code.as_bytes()),
            &Identity::new(host_id.as_bytes()),
            &Identity::new(client_id.as_bytes()),
        );
        let key = state_b.finish(&msg_a).unwrap();
        let confirmation = Confirmation {
            host_id: &host_id,
            joiner_id: client_id,
            host_fingerprint: &host_fingerprint,
            joiner_fingerprint: &client_fingerprint,
            proto_version: sb_ports::CLUSTER_PROTOCOL_VERSION,
            data_version: 35,
        };
        let response = PairResponse {
            msg: hex_encode(&msg_b),
            confirm: confirm_hash(&key, &confirmation, "joiner"),
        };
        host.cancel_pairing();
        conn.write_frame(&Frame::PairMsg {
            responses: vec![response],
        })
        .unwrap();
        let cancelled = Frame::Refuse {
            reason: RefusalReason::CodeCancelled.word().to_string(),
        };
        assert_eq!(conn.read_frame().unwrap(), cancelled);
        conn.shutdown();

        // A wrong response after the cancellation is refused the same way.
        let _ = host.start_pairing();
        let (mut conn, _der) = TlsConn::dial(
            "127.0.0.1",
            host_port,
            &client.cert_der,
            &client.key_der,
            None,
        )
        .unwrap();
        conn.write_frame(&Frame::Hello {
            proto: sb_ports::CLUSTER_PROTOCOL_VERSION,
            data: 35,
            device_id: client_id.to_string(),
            name: "Intruder".to_string(),
            platform: "laptop".to_string(),
            port: 1111,
            intent: HelloIntent::Pair,
        })
        .unwrap();
        assert!(matches!(
            conn.read_frame().unwrap(),
            Frame::PairOffer { .. }
        ));
        host.cancel_pairing();
        conn.write_frame(&Frame::PairMsg {
            responses: Vec::new(),
        })
        .unwrap();
        assert_eq!(conn.read_frame().unwrap(), cancelled);
        conn.shutdown();
        assert!(host.snapshot().paired.is_empty());
    }

    /// One session block for the head precedence: the fields the head reads
    /// (role, the drop-rule flag, quorum held) on an otherwise empty session.
    fn session_block(
        role: sb_ports::SessionMemberRole,
        reconnecting: bool,
        quorum_held: bool,
    ) -> sb_ports::ClusterSessionState {
        sb_ports::ClusterSessionState {
            session_id: "a".repeat(32),
            ride_id: None,
            role,
            fence: 1,
            quorum: sb_ports::ClusterSessionQuorum {
                members: 2,
                quorum: 1,
                held: quorum_held,
                pair: true,
            },
            members: Vec::new(),
            leases: Vec::new(),
            reconnecting,
            record_only: false,
            known: Vec::new(),
            notice: None,
        }
    }

    /// The replication rows and links of one paired peer in the state under
    /// test.
    fn peer_rows(
        state: ReplicationState,
        pending_count: u32,
        connected: bool,
    ) -> (Vec<PeerReplicationState>, Vec<ClusterPeerLink>) {
        (
            vec![PeerReplicationState {
                device_id: "peer".to_string(),
                state,
                pending_count,
                last_converged_at_ms: None,
                last_hlc: None,
            }],
            vec![ClusterPeerLink {
                device_id: "peer".to_string(),
                connected,
                last_seen_age_ms: connected.then_some(0),
                link_level: if connected { 3 } else { 0 },
            }],
        )
    }

    /// Issue 668 (design comment §3.3, NFR-53): the cluster status head of the
    /// snapshot settles on the 2 s recompute — a discrete word at once, a
    /// worse sample word after two consecutive recomputes (≥ 4 s), a better
    /// one after five consecutive recomputes and 10 s of dwell.
    #[test]
    fn nfr53_issue668_the_service_settles_the_cluster_status_head() {
        let mut latch = ClusterStatusLatch::new();
        let (replication, links) = peer_rows(ReplicationState::Current, 0, true);
        // No session: the resting word, whatever the replication rows say.
        assert_eq!(
            observe_cluster_status(&mut latch, 0, None, &replication, &links),
            ClusterStatus::NoSession
        );
        // The session forms with the peer converged: `synced` at once.
        let main = session_block(sb_ports::SessionMemberRole::Main, false, true);
        assert_eq!(
            observe_cluster_status(&mut latch, 1_000, Some(&main), &replication, &links),
            ClusterStatus::Synced
        );
        // The peer's link drops (replication `stale`): one 2 s recompute at the
        // worse word is not enough.
        let (stale, links_down) = peer_rows(ReplicationState::Stale, 0, false);
        assert_eq!(
            observe_cluster_status(&mut latch, 1_500, Some(&main), &stale, &links_down),
            ClusterStatus::Synced,
            "a read inside the 2 s recompute cadence counts nothing"
        );
        assert_eq!(
            observe_cluster_status(&mut latch, 3_000, Some(&main), &stale, &links_down),
            ClusterStatus::Synced
        );
        // The second consecutive recompute renders the worse word (≥ 4 s).
        assert_eq!(
            observe_cluster_status(&mut latch, 5_000, Some(&main), &stale, &links_down),
            ClusterStatus::Degraded
        );
        // A blocked replication is discrete: `error` at once.
        let (blocked, links_down) = peer_rows(ReplicationState::Blocked, 0, false);
        assert_eq!(
            observe_cluster_status(&mut latch, 5_100, Some(&main), &blocked, &links_down),
            ClusterStatus::Error
        );
        // The exchange resumes and the link is back: the sample regime starts
        // at once and the better word renders on the 5th recompute (10 s).
        assert_eq!(
            observe_cluster_status(&mut latch, 5_200, Some(&main), &replication, &links),
            ClusterStatus::Synced
        );
        assert_eq!(
            observe_cluster_status(&mut latch, 7_200, Some(&main), &blocked, &links_down),
            ClusterStatus::Error
        );
        assert_eq!(
            observe_cluster_status(&mut latch, 7_300, Some(&main), &replication, &links),
            ClusterStatus::Synced
        );
    }

    /// Issue 668 (design comment §3.1): the head reads the session facts
    /// before the replication aggregate — `no session`, `joining`,
    /// `reconnecting`, `no quorum`, then the aggregate word.
    #[test]
    fn nfr53_issue668_the_service_reads_the_session_head_before_the_aggregate() {
        let mut latch = ClusterStatusLatch::new();
        let (replication, links) = peer_rows(ReplicationState::Stale, 0, false);
        let joining = session_block(sb_ports::SessionMemberRole::Joining, true, false);
        assert_eq!(
            observe_cluster_status(&mut latch, 0, Some(&joining), &replication, &links),
            ClusterStatus::Joining
        );
        let reconnecting = session_block(sb_ports::SessionMemberRole::Main, true, true);
        assert_eq!(
            observe_cluster_status(&mut latch, 1, Some(&reconnecting), &replication, &links),
            ClusterStatus::Reconnecting
        );
        let no_quorum = session_block(sb_ports::SessionMemberRole::Mirrored, false, false);
        assert_eq!(
            observe_cluster_status(&mut latch, 2, Some(&no_quorum), &replication, &links),
            ClusterStatus::NoQuorum
        );
        let formed = session_block(sb_ports::SessionMemberRole::Main, false, true);
        assert_eq!(
            observe_cluster_status(&mut latch, 3, Some(&formed), &replication, &links),
            ClusterStatus::Degraded
        );
        assert_eq!(
            observe_cluster_status(&mut latch, 4, None, &replication, &links),
            ClusterStatus::NoSession
        );
    }

    /// Issue 738: the age phrase reads milliseconds under one second and
    /// floored seconds from there on.
    #[test]
    fn issue738_the_age_phrase_reads_milliseconds_then_floored_seconds() {
        assert_eq!(age_phrase(0), "0 ms");
        assert_eq!(age_phrase(999), "999 ms");
        assert_eq!(age_phrase(1_000), "1 s");
        assert_eq!(age_phrase(6_000), "6 s");
        assert_eq!(age_phrase(6_999), "6 s");
    }

    /// Issue 738, CLU-23: a sync reason names the cause, the pending count
    /// and the last convergence (or its absence); `synced` carries none.
    #[test]
    fn issue738_the_sync_reason_names_cause_pending_count_and_convergence() {
        let row =
            |state: ReplicationState, pending_count: u32, last_converged_at_ms: Option<i64>| {
                PeerReplicationState {
                    device_id: "peer".to_string(),
                    state,
                    pending_count,
                    last_converged_at_ms,
                    last_hlc: None,
                }
            };
        let now = 100_000;
        assert_eq!(
            sync_state_reason(
                &row(ReplicationState::Stale, 3, Some(now - 42_000)),
                None,
                &[],
                now
            )
            .as_deref(),
            Some("no link, pending 3, converged 42 s ago")
        );
        assert_eq!(
            sync_state_reason(
                &row(ReplicationState::Pending, 3, Some(now - 42_000)),
                None,
                &[],
                now
            )
            .as_deref(),
            Some("pending 3, converged 42 s ago")
        );
        assert_eq!(
            sync_state_reason(&row(ReplicationState::Pending, 0, None), None, &[], now).as_deref(),
            Some("not converged, never converged")
        );
        // Issue 801: a connected pending lane names the kinds whose digest
        // still differs, in the closed vocabulary.
        assert_eq!(
            sync_state_reason(
                &row(ReplicationState::Pending, 0, None),
                None,
                &["ride".to_string()],
                now
            )
            .as_deref(),
            Some("not converged (ride), never converged")
        );
        assert_eq!(
            sync_state_reason(
                &row(ReplicationState::Pending, 0, Some(now - 3_000)),
                None,
                &["ride".to_string(), "setting".to_string()],
                now
            )
            .as_deref(),
            Some("not converged (ride, setting), converged 3 s ago")
        );
        assert_eq!(
            sync_state_reason(
                &row(ReplicationState::Blocked, 1, Some(now - 2_000)),
                None,
                &[],
                now
            )
            .as_deref(),
            Some("blocked, pending 1, converged 2 s ago")
        );
        // Issue 764: a blocked cursor names the failing step of its lane.
        assert_eq!(
            sync_state_reason(
                &row(ReplicationState::Blocked, 38, None),
                Some("seed: store"),
                &[],
                now
            )
            .as_deref(),
            Some("blocked: seed: store, pending 38, never converged")
        );
        assert_eq!(
            sync_state_reason(
                &row(ReplicationState::Current, 0, Some(now)),
                None,
                &[],
                now
            ),
            None
        );
    }

    /// Issue 801: the diverging kind words are filtered through the closed
    /// vocabulary and kept in the fixed `EntityKind::ALL` order.
    #[test]
    fn issue801_closed_diverging_kinds_keeps_only_the_vocabulary_words() {
        assert_eq!(
            closed_diverging_kinds(&[
                "setting".to_string(),
                "bogus".to_string(),
                "ride".to_string(),
                "setting".to_string(),
            ]),
            vec!["ride".to_string(), "setting".to_string()]
        );
        assert!(closed_diverging_kinds(&["secret payload".to_string()]).is_empty());
        assert!(closed_diverging_kinds(&[]).is_empty());
    }

    /// Issue 764: the failure word reaching the cluster log is a closed
    /// vocabulary — a step word plus an optional store short word; anything
    /// else is reduced so no store error text or payload can leak.
    #[test]
    fn closed_failure_word_accepts_only_step_plus_short_store_word() {
        assert_eq!(
            closed_failure_word("seed: store").as_deref(),
            Some("seed: store")
        );
        assert_eq!(
            closed_failure_word("key release").as_deref(),
            Some("key release")
        );
        assert_eq!(
            closed_failure_word("apply: secret unavailable").as_deref(),
            Some("apply: secret unavailable")
        );
        assert_eq!(
            closed_failure_word("chunk: disk full at /home/x/secret.db").as_deref(),
            Some("chunk"),
            "an unknown cause word never reaches the log"
        );
        assert_eq!(
            closed_failure_word("SELECT * FROM rides; secret").as_deref(),
            None,
            "a non-step text is dropped entirely"
        );
        assert_eq!(closed_failure_word("   ").as_deref(), None);
    }

    fn issue766_service(name: &str) -> ClusterService {
        let clock: Arc<dyn ClockPort + Send + Sync> =
            Arc::new(crate::test_support::StepClock::new(1_000));
        let secrets = sb_testkit::InMemorySecrets::new();
        let config = ClusterConfig::new(name, ClusterPlatform::Laptop, 35)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Wifi);
        ClusterService::open(
            config,
            Box::new(sb_testkit::InMemoryClusterTrust::new()),
            Box::new(secrets.clone()),
            Box::new(sb_testkit::InMemoryClusterDiscovery::new()),
            Box::new(sb_testkit::InMemoryClusterReplication::new()),
            clock,
        )
        .expect("the service opens on loopback")
    }

    /// Issue 766: the frame trace keeps the newest 256 frames oldest first
    /// with their direction and kind words; `frame_log()` still answers the
    /// same `tx>Kind` strings.
    #[test]
    fn issue766_the_frame_trace_keeps_the_newest_256_frames_oldest_first() {
        let service = issue766_service("LP-XPS 15");
        assert!(service.frame_trace().is_empty());
        assert!(service.frame_log().is_empty());
        for index in 0..300u64 {
            if index % 2 == 0 {
                service
                    .inner
                    .log_frame(ClusterFrameDirection::Tx, &Frame::Ping);
            } else {
                service.inner.log_frame(
                    ClusterFrameDirection::Rx,
                    &Frame::LinkProbeReply { id: index },
                );
            }
        }
        let trace = service.frame_trace();
        assert_eq!(trace.len(), 256);
        assert_eq!(trace[0].direction, ClusterFrameDirection::Tx);
        assert_eq!(trace[0].kind, "Ping");
        assert_eq!(trace[255].direction, ClusterFrameDirection::Rx);
        assert_eq!(trace[255].kind, "LinkProbeReply");
        assert_eq!(
            trace
                .iter()
                .filter(|e| e.direction == ClusterFrameDirection::Tx)
                .count(),
            128
        );
        let log = service.frame_log();
        assert_eq!(log.len(), 256);
        assert_eq!(log[0], "tx>Ping");
        assert_eq!(log[255], "rx>LinkProbeReply");
        assert_eq!(ClusterFrameDirection::Tx.word(), "tx");
        assert_eq!(ClusterFrameDirection::Rx.word(), "rx");
    }

    /// Issue 779: replication frames survive a keepalive flood in the one
    /// 256-entry ring — the oldest non-replication entry is evicted first and
    /// arrival order is kept.
    #[test]
    fn issue779_rep_frames_survive_a_keepalive_flood() {
        let service = issue766_service("LP-XPS 15");
        service.inner.log_frame(
            ClusterFrameDirection::Tx,
            &Frame::RepHello {
                rep: sb_ports::REP_VERSION,
                applied_seq: 0,
            },
        );
        assert_eq!(service.frame_trace().len(), 1);
        service.inner.log_frame(
            ClusterFrameDirection::Rx,
            &Frame::RepRecord {
                seq: 1,
                kind: "ride".to_string(),
                entity_id: "r-1".to_string(),
                hlc: crate::protocol::RepHlc {
                    phys_ms: 1,
                    logical: 0,
                    device_id: "aa".to_string(),
                },
                op: "upsert".to_string(),
                byte_len: 0,
                reason: None,
            },
        );
        for index in 0..600u64 {
            match index % 4 {
                0 => service
                    .inner
                    .log_frame(ClusterFrameDirection::Tx, &Frame::Ping),
                1 => service
                    .inner
                    .log_frame(ClusterFrameDirection::Tx, &Frame::LinkProbe { id: index }),
                2 => service.inner.log_frame(
                    ClusterFrameDirection::Rx,
                    &Frame::LinkProbeReply { id: index },
                ),
                _ => service
                    .inner
                    .log_frame(ClusterFrameDirection::Rx, &Frame::Accepted),
            }
        }
        let trace = service.frame_trace();
        assert_eq!(trace.len(), 256);
        assert_eq!(trace[0].direction, ClusterFrameDirection::Tx);
        assert_eq!(trace[0].kind, "RepHello");
        assert_eq!(trace[1].direction, ClusterFrameDirection::Rx);
        assert_eq!(trace[1].kind, "RepRecord");
        assert_eq!(
            trace.iter().filter(|e| e.kind.starts_with("Rep")).count(),
            2,
            "both replication frames survived the flood"
        );
        // Index 599 (599 % 4 == 3) is the last flood frame: Rx Accepted.
        assert_eq!(trace[255].direction, ClusterFrameDirection::Rx);
        assert_eq!(trace[255].kind, "Accepted");
    }

    /// Issue 779: when every slot holds a replication frame the oldest one is
    /// evicted — a plain ring over `Rep*` frames, oldest first.
    #[test]
    fn issue779_all_rep_frames_overflow_oldest_first() {
        let service = issue766_service("LP-XPS 15");
        for index in 1..=300u64 {
            if index % 2 == 0 {
                service.inner.log_frame(
                    ClusterFrameDirection::Tx,
                    &Frame::RepAck { applied_seq: index },
                );
            } else {
                service.inner.log_frame(
                    ClusterFrameDirection::Rx,
                    &Frame::RepChunk {
                        seq: index,
                        index: 0,
                        total: 1,
                        hex: "00".to_string(),
                    },
                );
            }
        }
        let trace = service.frame_trace();
        assert_eq!(trace.len(), 256);
        // 1-based index 45 is the first kept entry (odd -> Rx RepChunk),
        // 300 is the last (even -> Tx RepAck).
        assert_eq!(trace[0].direction, ClusterFrameDirection::Rx);
        assert_eq!(trace[0].kind, "RepChunk");
        assert_eq!(trace[255].direction, ClusterFrameDirection::Tx);
        assert_eq!(trace[255].kind, "RepAck");
        assert_eq!(trace.iter().filter(|e| e.kind == "RepChunk").count(), 128);
    }

    /// Issue 779: the kind classification names exactly the five `Rep*` words
    /// of the closed frame list.
    #[test]
    fn issue779_is_replication_kind_pins_the_five_rep_words() {
        let rep = [
            Frame::RepHello {
                rep: sb_ports::REP_VERSION,
                applied_seq: 0,
            },
            Frame::RepRecord {
                seq: 1,
                kind: "ride".to_string(),
                entity_id: "r-1".to_string(),
                hlc: crate::protocol::RepHlc {
                    phys_ms: 1,
                    logical: 0,
                    device_id: "aa".to_string(),
                },
                op: "upsert".to_string(),
                byte_len: 0,
                reason: None,
            },
            Frame::RepChunk {
                seq: 1,
                index: 0,
                total: 1,
                hex: "00".to_string(),
            },
            Frame::RepAck { applied_seq: 1 },
            Frame::RepDigest {
                kind: "ride".to_string(),
                count: 0,
                newest_hlc: None,
            },
        ];
        for frame in &rep {
            assert!(is_replication_kind(frame.kind()), "{}", frame.kind());
        }
        let other = [
            Frame::Ping,
            Frame::LinkProbe { id: 1 },
            Frame::LinkProbeReply { id: 1 },
            Frame::SessMsg {
                kind: crate::protocol::SessKind::Raft,
                index: 0,
                total: 1,
                hex: "00".to_string(),
            },
            Frame::Hello {
                proto: 1,
                data: 0,
                device_id: "aa".to_string(),
                name: "A".to_string(),
                platform: "laptop".to_string(),
                port: 0,
                intent: crate::protocol::HelloIntent::Rejoin,
            },
            Frame::Accepted,
            Frame::Refuse {
                reason: "protocol version".to_string(),
            },
        ];
        for frame in &other {
            assert!(!is_replication_kind(frame.kind()), "{}", frame.kind());
        }
    }

    /// Issue 766: the lane notes are per peer, sorted by peer device id, the
    /// own device resolves its device name, an unknown peer falls back to its
    /// id, and an empty list replaces the previous lane's notes.
    #[test]
    fn issue766_the_lane_notes_are_per_peer_sorted_and_cleared_by_a_fresh_lane() {
        let service = issue766_service("LP-XPS 15");
        assert!(service.lane_notes().is_empty());
        let own_id = service.snapshot().this_device.id;
        service
            .inner
            .record_lane_notes("peer-b", &["first".to_string(), "second".to_string()]);
        service
            .inner
            .record_lane_notes("peer-a", &["older".to_string()]);
        let notes = service.lane_notes();
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].peer_device_id, "peer-a");
        assert_eq!(notes[0].peer_name, "peer-a");
        assert_eq!(notes[0].notes, vec!["older".to_string()]);
        assert_eq!(notes[1].peer_device_id, "peer-b");
        assert_eq!(
            notes[1].notes,
            vec!["first".to_string(), "second".to_string()],
            "oldest first"
        );
        service.inner.record_lane_notes("peer-b", &[]);
        let notes = service.lane_notes();
        assert_eq!(notes.len(), 2);
        assert!(
            notes
                .iter()
                .find(|n| n.peer_device_id == "peer-b")
                .expect("peer-b stays listed")
                .notes
                .is_empty(),
            "a fresh healthy lane clears the previous notes"
        );
        service
            .inner
            .record_lane_notes(&own_id, &["own".to_string()]);
        let own = service
            .lane_notes()
            .into_iter()
            .find(|n| n.peer_device_id == own_id)
            .expect("the own id is listed");
        assert_eq!(own.peer_name, "LP-XPS 15");
    }

    /// Issue 780 (Card C): the per-candidate windows are min(connect_timeout,
    /// remaining budget) and stop once the budget is spent.
    #[test]
    fn issue780_the_dial_budgets_cap_every_dial_at_the_budget() {
        let candidates: Vec<Endpoint> = (0..6)
            .map(|i| Endpoint {
                address: format!("192.168.0.{}", 10 + i),
                port: 47_820,
            })
            .collect();
        let window = Duration::from_secs(1);
        let budget = Duration::from_secs(4);
        for count in [1usize, 2, 4] {
            let planned = dial_budgets(&candidates[..count], window, budget);
            assert_eq!(
                planned,
                candidates[..count]
                    .iter()
                    .cloned()
                    .map(|c| (c, window))
                    .collect::<Vec<_>>(),
                "candidates {count} each get the 1 s window"
            );
        }
        let six = dial_budgets(&candidates, window, budget);
        assert_eq!(six.len(), 4, "the 6-candidate dial stops at the 4 s budget");
        assert_eq!(
            six,
            candidates[..4]
                .iter()
                .cloned()
                .map(|c| (c, window))
                .collect::<Vec<_>>()
        );
        // A partial last window never exceeds the remaining budget.
        let partial = dial_budgets(
            &candidates[..5],
            Duration::from_millis(1_500),
            Duration::from_secs(4),
        );
        assert_eq!(
            partial.iter().map(|(_, t)| *t).collect::<Vec<_>>(),
            vec![
                Duration::from_millis(1_500),
                Duration::from_millis(1_500),
                Duration::from_millis(1_000)
            ]
        );
    }

    /// Issue 780 (Card C): the defaults are 1 s per connect and a 4 s dial
    /// budget, both on the transport constants and on `ClusterConfig`.
    #[test]
    fn issue780_the_dial_defaults_are_one_second_and_a_four_second_budget() {
        assert_eq!(crate::transport::CONNECT_TIMEOUT, Duration::from_secs(1));
        assert_eq!(crate::transport::DIAL_BUDGET, Duration::from_secs(4));
        let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35);
        assert_eq!(config.connect_timeout, Duration::from_secs(1));
        assert_eq!(config.dial_budget, Duration::from_secs(4));
    }

    /// Issue 780 (Card C): a 6-candidate dial dials only the four candidates
    /// inside the 4 s budget and reports exactly those as the dialled ones.
    #[test]
    fn issue780_a_six_candidate_dial_reports_only_the_candidates_within_the_budget() {
        let clock: Arc<dyn ClockPort + Send + Sync> =
            Arc::new(crate::test_support::StepClock::new(1_000));
        let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, 35)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Wifi);
        let service = ClusterService::open(
            config,
            Box::new(sb_testkit::InMemoryClusterTrust::new()),
            Box::new(sb_testkit::InMemorySecrets::new()),
            Box::new(sb_testkit::InMemoryClusterDiscovery::new()),
            Box::new(sb_testkit::InMemoryClusterReplication::new()),
            clock,
        )
        .expect("the service opens on loopback");
        let mut advert = service.local_advert();
        advert.id = "peer".to_string();
        advert.port = 1;
        advert.addresses = (1..=6).map(|i| format!("127.0.0.{i}")).collect();
        let error = service
            .inner
            .dial_peer(&advert, HelloIntent::Pair, None)
            .err()
            .expect("every candidate is refused");
        assert_eq!(
            error.candidates,
            vec![
                "127.0.0.1:1".to_string(),
                "127.0.0.2:1".to_string(),
                "127.0.0.3:1".to_string(),
                "127.0.0.4:1".to_string()
            ],
            "only the four candidates inside the 4 s budget are dialled"
        );
    }
}
