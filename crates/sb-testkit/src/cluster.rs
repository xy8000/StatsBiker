//! The cluster port doubles (Cluster-Sync-MVP, CLU-01, CLU-02, CLU-22,
//! PLT-08, PLT-13): deterministic, no socket, no thread, no real clock.
//!
//! [`InMemoryClusterTrust`] is the trust store across a simulated restart (a
//! second service opened on the same double sees the same identity and pins),
//! [`InMemoryClusterDiscovery`] holds injected adverts, [`FakeClusterLink`] is
//! a scripted one-shot link and [`FakeClusterService`] drives the `sb-app` use
//! cases (start/cancel pairing, code redemption, connect/disconnect/unpair,
//! refused rows and pairing expiry).

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use sb_ports::{
    CLUSTER_PROTOCOL_VERSION, ClusterDiscoveryPort, ClusterDiscoveryState, ClusterIdentityPort,
    ClusterLinkPort, ClusterPeerLink, ClusterPlatform, ClusterRidePosition, ClusterRideRead,
    ClusterServicePort, ClusterSessionState, ClusterSnapshot, ClusterTransportKind,
    ClusterTrustStorePort, DISCOVERY_REFRESH_INTERVAL_MS, DialIntent, KnownDevice, LinkOutcome,
    PairingCode, PairingFailure, PairingOutcome, PeerAdvert, PeerReplicationState, PortError,
    ProxiedReading, PublishedPeripheral, RefusalReason, RefusedPeer, SessionCommand,
    SessionCommandAck, ThisDevice, TrustedPeer,
};

/// The six-digit code the fake service always shows.
pub const FAKE_PAIRING_CODE: &str = "418907";

/// A clock the fake service and the test share (milliseconds since epoch).
#[derive(Debug, Clone)]
pub struct FakeClock {
    now_ms: Arc<AtomicI64>,
}

impl FakeClock {
    pub fn new(now_ms: i64) -> Self {
        Self {
            now_ms: Arc::new(AtomicI64::new(now_ms)),
        }
    }

    pub fn now_ms(&self) -> i64 {
        self.now_ms.load(Ordering::SeqCst)
    }

    pub fn set_ms(&self, now_ms: i64) {
        self.now_ms.store(now_ms, Ordering::SeqCst);
    }

    pub fn advance_ms(&self, delta_ms: i64) {
        self.now_ms.fetch_add(delta_ms, Ordering::SeqCst);
    }
}

#[derive(Debug, Default)]
struct TrustData {
    identity: Option<ThisDevice>,
    certificate: Option<(String, String)>,
    peers: Vec<TrustedPeer>,
    refused: Vec<RefusedPeer>,
}

/// The in-memory trust store; cloneable so a "restarted" service shares the
/// same rows with the first instance.
#[derive(Debug, Clone, Default)]
pub struct InMemoryClusterTrust {
    data: Arc<Mutex<TrustData>>,
}

impl InMemoryClusterTrust {
    pub fn new() -> Self {
        Self::default()
    }

    /// Seed a paired peer (a device that paired in an earlier session).
    pub fn seed_paired(&self, peer: TrustedPeer) {
        if let Ok(mut data) = self.data.lock() {
            data.refused.retain(|p| p.device_id != peer.device_id);
            data.peers.retain(|p| p.device_id != peer.device_id);
            data.peers.push(peer);
        }
    }
}

impl sb_ports::ClockPort for FakeClock {
    fn epoch_millis(&self) -> u64 {
        self.now_ms().max(0) as u64
    }

    fn monotonic_millis(&self) -> u64 {
        self.now_ms().max(0) as u64
    }
}

impl ClusterTrustStorePort for InMemoryClusterTrust {
    fn self_identity(&self) -> Result<Option<ThisDevice>, PortError> {
        Ok(self
            .data
            .lock()
            .map_err(|_| PortError::Store("fake trust lock".to_string()))?
            .identity
            .clone())
    }

    fn save_self_identity(&mut self, device: &ThisDevice) -> Result<(), PortError> {
        self.data
            .lock()
            .map_err(|_| PortError::Store("fake trust lock".to_string()))?
            .identity = Some(ThisDevice {
            transport: ClusterTransportKind::Unknown,
            ..device.clone()
        });
        Ok(())
    }

    fn certificate(&self) -> Result<Option<(String, String)>, PortError> {
        Ok(self
            .data
            .lock()
            .map_err(|_| PortError::Store("fake trust lock".to_string()))?
            .certificate
            .clone())
    }

    fn save_certificate(&mut self, pem: &str, fingerprint: &str) -> Result<(), PortError> {
        self.data
            .lock()
            .map_err(|_| PortError::Store("fake trust lock".to_string()))?
            .certificate = Some((pem.to_string(), fingerprint.to_string()));
        Ok(())
    }

    fn peers(&self) -> Result<Vec<TrustedPeer>, PortError> {
        Ok(self
            .data
            .lock()
            .map_err(|_| PortError::Store("fake trust lock".to_string()))?
            .peers
            .clone())
    }

    fn refused(&self) -> Result<Vec<RefusedPeer>, PortError> {
        Ok(self
            .data
            .lock()
            .map_err(|_| PortError::Store("fake trust lock".to_string()))?
            .refused
            .clone())
    }

    fn upsert_paired(&mut self, peer: &TrustedPeer) -> Result<(), PortError> {
        let mut data = self
            .data
            .lock()
            .map_err(|_| PortError::Store("fake trust lock".to_string()))?;
        data.refused.retain(|p| p.device_id != peer.device_id);
        data.peers.retain(|p| p.device_id != peer.device_id);
        data.peers.push(peer.clone());
        Ok(())
    }

    fn upsert_refused(&mut self, peer: &RefusedPeer) -> Result<(), PortError> {
        let mut data = self
            .data
            .lock()
            .map_err(|_| PortError::Store("fake trust lock".to_string()))?;
        // CLU-02 (issue 544): a refusal never demotes a paired row — the
        // pairing keeps its pin and the refusal is not written as a row.
        if data.peers.iter().any(|p| p.device_id == peer.device_id) {
            return Ok(());
        }
        data.refused.retain(|p| p.device_id != peer.device_id);
        data.refused.push(peer.clone());
        Ok(())
    }

    fn remove_peer(&mut self, device_id: &str) -> Result<(), PortError> {
        let mut data = self
            .data
            .lock()
            .map_err(|_| PortError::Store("fake trust lock".to_string()))?;
        data.peers.retain(|p| p.device_id != device_id);
        data.refused.retain(|p| p.device_id != device_id);
        Ok(())
    }
}

#[derive(Debug, Default)]
struct DiscoveryData {
    advertised: Option<PeerAdvert>,
    peers: Vec<PeerAdvert>,
    ignored: Vec<sb_ports::IgnoredAdvert>,
}

/// The injected discovery: no multicast, the test pushes the adverts the
/// other node would have announced.
#[derive(Debug, Clone, Default)]
pub struct InMemoryClusterDiscovery {
    data: Arc<Mutex<DiscoveryData>>,
}

impl InMemoryClusterDiscovery {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inject a discovered peer.
    pub fn inject(&self, advert: PeerAdvert) {
        if let Ok(mut data) = self.data.lock() {
            data.peers.retain(|peer| peer.id != advert.id);
            data.peers.push(advert);
        }
    }

    /// Drop a discovered peer (it stopped advertising).
    pub fn remove(&self, device_id: &str) {
        if let Ok(mut data) = self.data.lock() {
            data.peers.retain(|peer| peer.id != device_id);
        }
    }

    /// Seed one advert the discovery dropped, with its reason (CLU-01,
    /// issue 514) — the diagnostics report carries these.
    pub fn inject_ignored(&self, ignored: sb_ports::IgnoredAdvert) {
        if let Ok(mut data) = self.data.lock() {
            data.ignored.retain(|row| row.fullname != ignored.fullname);
            data.ignored.insert(0, ignored);
        }
    }

    /// The advert this node registered (its SRV port is the real listener
    /// port).
    pub fn advertised(&self) -> Option<PeerAdvert> {
        self.data
            .lock()
            .ok()
            .and_then(|data| data.advertised.clone())
    }
}

impl ClusterDiscoveryPort for InMemoryClusterDiscovery {
    fn start(&mut self, advert: PeerAdvert) -> Result<(), PortError> {
        self.data
            .lock()
            .map_err(|_| PortError::Store("fake discovery lock".to_string()))?
            .advertised = Some(advert);
        Ok(())
    }

    fn stop(&mut self) {
        if let Ok(mut data) = self.data.lock() {
            data.advertised = None;
        }
    }

    fn peers(&self) -> Vec<PeerAdvert> {
        self.data
            .lock()
            .map(|data| data.peers.clone())
            .unwrap_or_default()
    }

    fn ignored_adverts(&self) -> Vec<sb_ports::IgnoredAdvert> {
        self.data
            .lock()
            .map(|data| data.ignored.clone())
            .unwrap_or_default()
    }
}

/// The scripted one-shot link double: queues of outcomes for `accept` and
/// `dial`, plus a record of the calls.
#[derive(Debug, Default)]
pub struct FakeClusterLink {
    port: u16,
    accept_queue: std::collections::VecDeque<LinkOutcome>,
    dial_queue: std::collections::VecDeque<LinkOutcome>,
    pub dials: Vec<(String, u16, DialIntent)>,
    pub refuses: Vec<RefusalReason>,
    pub closed: usize,
}

impl FakeClusterLink {
    pub fn new(port: u16) -> Self {
        Self {
            port,
            ..Self::default()
        }
    }

    pub fn push_accept(&mut self, outcome: LinkOutcome) {
        self.accept_queue.push_back(outcome);
    }

    pub fn push_dial(&mut self, outcome: LinkOutcome) {
        self.dial_queue.push_back(outcome);
    }
}

impl ClusterLinkPort for FakeClusterLink {
    fn listen(&mut self, _preferred_port: u16) -> Result<u16, PortError> {
        Ok(self.port)
    }

    fn accept_and_handshake(&mut self) -> Result<LinkOutcome, PortError> {
        self.accept_queue
            .pop_front()
            .ok_or(PortError::Timeout(1_000))
    }

    fn dial_and_handshake(
        &mut self,
        addr: &str,
        port: u16,
        intent: DialIntent,
    ) -> Result<LinkOutcome, PortError> {
        self.dials.push((addr.to_string(), port, intent));
        self.dial_queue.pop_front().ok_or(PortError::Timeout(1_000))
    }

    fn send_refuse(&mut self, reason: RefusalReason) -> Result<(), PortError> {
        self.refuses.push(reason);
        Ok(())
    }

    fn close(&mut self) {
        self.closed += 1;
    }
}

/// The fixed identity double.
#[derive(Debug, Clone)]
pub struct FakeClusterIdentity {
    pub device: ThisDevice,
}

impl FakeClusterIdentity {
    pub fn new(device: ThisDevice) -> Self {
        Self { device }
    }
}

impl ClusterIdentityPort for FakeClusterIdentity {
    fn ensure_identity(&mut self) -> Result<ThisDevice, PortError> {
        Ok(self.device.clone())
    }
}

#[derive(Debug, Clone)]
struct FakePairing {
    code: String,
    issued_at_ms: i64,
    attempts_left: u8,
}

#[derive(Debug)]
struct ServiceData {
    clock: FakeClock,
    /// When the discovery look last started or was renewed; `scan_discovery`
    /// re-arms it and `refresh_discovery` renews it once it is an interval old
    /// (the always-on scan, issue 509).
    discovery_look_at_ms: i64,
    nearby: Vec<PeerAdvert>,
    paired: Vec<TrustedPeer>,
    refused: Vec<RefusedPeer>,
    links: HashMap<String, ClusterPeerLink>,
    pairing: Option<FakePairing>,
    /// How the last pairing attempt ended (CLU-02, issue 515).
    pairing_outcome: Option<PairingOutcome>,
    replication: Vec<PeerReplicationState>,
    /// The session block a test seeds (Cluster-Session plan §4.6).
    session: Option<ClusterSessionState>,
    snapshots: usize,
    connect_calls: usize,
    connect_refused: bool,
    connect_delay: Option<std::time::Duration>,
    refresh_delay: Option<std::time::Duration>,
    refresh_calls: usize,
    /// The last inventory published (CLU-15) and how many calls came.
    published_peripherals: Vec<PublishedPeripheral>,
    peripheral_publish_calls: usize,
    /// The last remembered device list published (Q66 = b) and the call count.
    published_known: Vec<KnownDevice>,
    known_publish_calls: usize,
    /// CLU-16: the readings published by the shell (owner receipt timestamp)
    /// and the commands it sent for routed use.
    published_readings: Vec<ProxiedReading>,
    sent_commands: Vec<SessionCommand>,
    /// CLU-16: the readings proxied from other members and the command
    /// acknowledgements a test seeds.
    proxied_readings: Vec<ProxiedReading>,
    command_acks: Vec<SessionCommandAck>,
    /// Issue 668 (§3.3): the settle latch of the cluster status head, the way
    /// the cluster service holds one.
    cluster_status: sb_domain::cluster_status::ClusterStatusLatch,
    /// Issue 695: the scripted document read and the calls the shell made on
    /// the session ride feed.
    ride_read: Option<ClusterRideRead>,
    session_ride: Option<String>,
    session_plan: Option<(String, String, i64)>,
    session_desired: Vec<(String, String, i64, String)>,
    session_events: Vec<(
        String,
        sb_domain::cluster_session::SessionAction,
        i64,
        String,
    )>,
    session_positions: Vec<ClusterRidePosition>,
    session_metrics: Vec<(String, String, i64, i64, String)>,
    /// How often the service was woken after a local store change (issue 692).
    local_change_wakes: u64,
    /// Issue 698: the internal cluster link measurements the fake answers for
    /// the diagnostics export.
    link_diagnostics: sb_ports::ClusterLinkDiagnostics,
    /// Issue 766: the frame trace and lane notes the fake answers for the
    /// diagnostics export.
    frame_trace: Vec<sb_ports::ClusterFrameTraceEntry>,
    lane_notes: Vec<sb_ports::ClusterLaneNotes>,
    /// Issue 734: the `complete_command` reports and `note_event` entries.
    completed_commands: Vec<(String, bool)>,
    events: Vec<(
        sb_ports::ClusterLogKind,
        String,
        Option<String>,
        Option<String>,
    )>,
    /// Issue 734: a command a test injects into the owner's sink.
    injected_commands: Vec<(SessionCommand, u64)>,
}

/// Issue 734: the sink slot of the fake, Debug for the derived `Debug`.
#[derive(Clone, Default)]
struct CommandSinkSlot(Arc<Mutex<Option<Arc<dyn sb_ports::ClusterCommandSink>>>>);

impl std::fmt::Debug for CommandSinkSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CommandSinkSlot")
    }
}

/// The deterministic `ClusterServicePort` double for the use-case tests.
#[derive(Debug, Clone)]
pub struct FakeClusterService {
    this_device: ThisDevice,
    data: Arc<Mutex<ServiceData>>,
    command_sink: CommandSinkSlot,
}

impl FakeClusterService {
    /// A fresh fake at `now_ms` with no nearby or paired device.
    pub fn new(this_device: ThisDevice, now_ms: i64) -> Self {
        Self {
            this_device,
            data: Arc::new(Mutex::new(ServiceData {
                clock: FakeClock::new(now_ms),
                discovery_look_at_ms: now_ms,
                nearby: Vec::new(),
                paired: Vec::new(),
                refused: Vec::new(),
                links: HashMap::new(),
                pairing: None,
                pairing_outcome: None,
                replication: Vec::new(),
                session: None,
                snapshots: 0,
                connect_calls: 0,
                connect_refused: false,
                connect_delay: None,
                refresh_delay: None,
                refresh_calls: 0,
                published_peripherals: Vec::new(),
                peripheral_publish_calls: 0,
                published_known: Vec::new(),
                known_publish_calls: 0,
                published_readings: Vec::new(),
                sent_commands: Vec::new(),
                proxied_readings: Vec::new(),
                command_acks: Vec::new(),
                cluster_status: sb_domain::cluster_status::ClusterStatusLatch::new(),
                ride_read: None,
                session_ride: None,
                session_plan: None,
                session_desired: Vec::new(),
                session_events: Vec::new(),
                session_positions: Vec::new(),
                session_metrics: Vec::new(),
                local_change_wakes: 0,
                link_diagnostics: sb_ports::ClusterLinkDiagnostics::default(),
                frame_trace: Vec::new(),
                lane_notes: Vec::new(),
                completed_commands: Vec::new(),
                events: Vec::new(),
                injected_commands: Vec::new(),
            })),
            command_sink: CommandSinkSlot::default(),
        }
    }

    /// Issue 734: the `complete_command` calls the shell reported.
    pub fn completed_commands(&self) -> Vec<(String, bool)> {
        self.data
            .lock()
            .map(|data| data.completed_commands.clone())
            .unwrap_or_default()
    }

    /// Issue 734: the cluster-log events the shell recorded through
    /// `note_event`.
    pub fn noted_events(
        &self,
    ) -> Vec<(
        sb_ports::ClusterLogKind,
        String,
        Option<String>,
        Option<String>,
    )> {
        self.data
            .lock()
            .map(|data| data.events.clone())
            .unwrap_or_default()
    }

    /// Issue 734: hand one accepted routed command to the installed sink as
    /// the owner would; the shell writes it and calls `complete_command`.
    pub fn deliver_command(&self, command: &SessionCommand, fence: u64) -> bool {
        let sink = self
            .command_sink
            .0
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        if let Some(sink) = sink {
            if let Ok(mut data) = self.data.lock() {
                data.injected_commands.push((command.clone(), fence));
            }
            sink.command(command, fence);
            true
        } else {
            false
        }
    }

    /// The clock the fake reads (share it with the test's real `ClockPort`).
    pub fn clock(&self) -> FakeClock {
        self.data
            .lock()
            .map(|data| data.clock.clone())
            .unwrap_or_else(|_| FakeClock::new(0))
    }

    /// Issue 698: seed the internal cluster link measurements the fake answers
    /// for the diagnostics export.
    pub fn set_link_diagnostics(&self, diagnostics: sb_ports::ClusterLinkDiagnostics) {
        if let Ok(mut data) = self.data.lock() {
            data.link_diagnostics = diagnostics;
        }
    }

    /// Issue 766: seed the frame trace the fake answers for the diagnostics
    /// export.
    pub fn set_frame_trace(&self, frames: Vec<sb_ports::ClusterFrameTraceEntry>) {
        if let Ok(mut data) = self.data.lock() {
            data.frame_trace = frames;
        }
    }

    /// Issue 766: seed the lane notes the fake answers for the diagnostics
    /// export.
    pub fn set_lane_notes(&self, notes: Vec<sb_ports::ClusterLaneNotes>) {
        if let Ok(mut data) = self.data.lock() {
            data.lane_notes = notes;
        }
    }

    /// Inject a nearby peer.
    pub fn add_nearby(&self, peer: PeerAdvert) {
        if let Ok(mut data) = self.data.lock() {
            data.nearby.retain(|p| p.id != peer.id);
            data.nearby.push(peer);
        }
    }

    /// Seed a paired peer from an earlier session.
    pub fn add_paired(&self, peer: TrustedPeer) {
        if let Ok(mut data) = self.data.lock() {
            data.paired.retain(|p| p.device_id != peer.device_id);
            data.paired.push(peer);
        }
    }

    /// Let every `connect` answer without linking the peer — a peer that
    /// never completes the handshake; the shell's cluster lane keeps retrying.
    pub fn set_connect_refused(&self, refused: bool) {
        if let Ok(mut data) = self.data.lock() {
            data.connect_refused = refused;
        }
    }

    /// Make every `connect` call block for `delay` first — a dial stuck in
    /// the port timeout.
    pub fn set_connect_delay(&self, delay: std::time::Duration) {
        if let Ok(mut data) = self.data.lock() {
            data.connect_delay = Some(delay);
        }
    }

    /// Make every `refresh_discovery` call block for `delay` first — a lane
    /// stuck in a slow port call (the cluster lane shutdown grace test).
    pub fn set_refresh_delay(&self, delay: std::time::Duration) {
        if let Ok(mut data) = self.data.lock() {
            data.refresh_delay = Some(delay);
        }
    }

    /// How many times `refresh_discovery` was called (the shell lane pass).
    pub fn refresh_calls(&self) -> usize {
        self.data.lock().map(|data| data.refresh_calls).unwrap_or(0)
    }

    /// How often the shell woke the service's replication pump after a local
    /// store change (issue 692).
    pub fn local_change_wake_count(&self) -> u64 {
        self.data
            .lock()
            .map(|data| data.local_change_wakes)
            .unwrap_or(0)
    }

    /// Seed the replication state of one paired peer (the snapshot's
    /// `replication` list).
    pub fn set_replication_state(&self, state: PeerReplicationState) {
        if let Ok(mut data) = self.data.lock() {
            data.replication
                .retain(|row| row.device_id != state.device_id);
            data.replication.push(state);
        }
    }

    /// Seed the session block of the snapshot (the session contract of
    /// CS-03); `None` reads as no session.
    pub fn set_session(&self, session: Option<ClusterSessionState>) {
        if let Ok(mut data) = self.data.lock() {
            data.session = session;
        }
    }

    /// Seed a refused row.
    pub fn add_refused(&self, peer: RefusedPeer) {
        if let Ok(mut data) = self.data.lock() {
            data.refused.retain(|p| p.device_id != peer.device_id);
            data.refused.push(peer);
        }
    }

    /// How many times `connect` was called.
    pub fn connect_calls(&self) -> usize {
        self.data.lock().map(|data| data.connect_calls).unwrap_or(0)
    }

    /// How many times `snapshot` was read.
    pub fn snapshot_reads(&self) -> usize {
        self.data.lock().map(|data| data.snapshots).unwrap_or(0)
    }

    /// The last peripheral inventory `publish_peripherals` received (CLU-15).
    pub fn published_peripherals(&self) -> Vec<PublishedPeripheral> {
        self.data
            .lock()
            .map(|data| data.published_peripherals.clone())
            .unwrap_or_default()
    }

    /// How many times the shell published the inventory (CLU-15).
    pub fn peripheral_publish_calls(&self) -> usize {
        self.data
            .lock()
            .map(|data| data.peripheral_publish_calls)
            .unwrap_or(0)
    }

    /// The last remembered device list `publish_known_devices` received
    /// (Q66 = b).
    pub fn published_known_devices(&self) -> Vec<KnownDevice> {
        self.data
            .lock()
            .map(|data| data.published_known.clone())
            .unwrap_or_default()
    }

    /// How many times the shell published the remembered device list.
    pub fn known_publish_calls(&self) -> usize {
        self.data
            .lock()
            .map(|data| data.known_publish_calls)
            .unwrap_or(0)
    }

    /// The readings the shell published through `publish_reading` (CLU-16).
    pub fn published_readings(&self) -> Vec<ProxiedReading> {
        self.data
            .lock()
            .map(|data| data.published_readings.clone())
            .unwrap_or_default()
    }

    /// The commands the shell sent through `send_command` (CLU-16).
    pub fn sent_commands(&self) -> Vec<SessionCommand> {
        self.data
            .lock()
            .map(|data| data.sent_commands.clone())
            .unwrap_or_default()
    }

    /// Seed the proxied readings the service answers for `proxied_readings`
    /// (CLU-16) — the streams received from other members.
    pub fn set_proxied_readings(&self, readings: Vec<ProxiedReading>) {
        if let Ok(mut data) = self.data.lock() {
            data.proxied_readings = readings;
        }
    }

    /// Seed an acknowledgement for a routed command (CLU-16).
    pub fn push_command_ack(&self, ack: SessionCommandAck) {
        if let Ok(mut data) = self.data.lock() {
            data.command_acks.push(ack);
        }
    }

    /// Issue 695: seed the document read `session_document()` answers.
    pub fn set_ride_read(&self, read: Option<ClusterRideRead>) {
        if let Ok(mut data) = self.data.lock() {
            data.ride_read = read;
        }
    }

    /// Issue 695: the ride id the shell published last.
    pub fn session_ride(&self) -> Option<String> {
        self.data
            .lock()
            .ok()
            .and_then(|data| data.session_ride.clone())
    }

    /// Issue 695: the adjusted plan the shell published last.
    pub fn session_plan(&self) -> Option<(String, String, i64)> {
        self.data
            .lock()
            .ok()
            .and_then(|data| data.session_plan.clone())
    }

    /// Issue 695: every desired value the shell published.
    pub fn session_desired(&self) -> Vec<(String, String, i64, String)> {
        self.data
            .lock()
            .map(|data| data.session_desired.clone())
            .unwrap_or_default()
    }

    /// Issue 695: every action event the shell submitted.
    pub fn session_events(
        &self,
    ) -> Vec<(
        String,
        sb_domain::cluster_session::SessionAction,
        i64,
        String,
    )> {
        self.data
            .lock()
            .map(|data| data.session_events.clone())
            .unwrap_or_default()
    }

    /// Issue 695: every ride position the shell published.
    pub fn session_positions(&self) -> Vec<ClusterRidePosition> {
        self.data
            .lock()
            .map(|data| data.session_positions.clone())
            .unwrap_or_default()
    }

    /// Issue 695: every 1 Hz metric sample the shell published.
    pub fn session_metrics(&self) -> Vec<(String, String, i64, i64, String)> {
        self.data
            .lock()
            .map(|data| data.session_metrics.clone())
            .unwrap_or_default()
    }

    fn build(&self, data: &mut ServiceData) -> ClusterSnapshot {
        data.snapshots += 1;
        let now_ms = data.clock.now_ms();
        let discovery = if now_ms - data.discovery_look_at_ms < DISCOVERY_REFRESH_INTERVAL_MS {
            ClusterDiscoveryState::Scanning
        } else {
            ClusterDiscoveryState::Settled
        };
        let expired = data.pairing.as_ref().is_some_and(|pairing| {
            now_ms - pairing.issued_at_ms >= sb_ports::PAIRING_CODE_VALID_MS
        });
        let pairing = data
            .pairing
            .as_ref()
            .filter(|_| !expired)
            .map(|pairing| PairingCode {
                code: pairing.code.clone(),
                issued_at_ms: pairing.issued_at_ms,
            });
        let pairing_outcome = if expired {
            Some(PairingOutcome::Expired)
        } else {
            data.pairing_outcome
        };
        // Issue 668 (design comment §3.1/§3.3): the head word the way the
        // cluster service builds it — the precedence word of the seeded session
        // and replication rows, settled by the latch on the 2 s recompute.
        let aggregate = sb_domain::cluster_status::aggregate_cluster_state(
            data.replication.iter().map(|row| {
                let connected = data
                    .links
                    .get(&row.device_id)
                    .is_some_and(|link| link.connected);
                sb_domain::cluster_status::peer_cluster_state(
                    connected,
                    row.state,
                    row.pending_count,
                )
            }),
        );
        let head = data
            .session
            .as_ref()
            .map(|block| sb_domain::cluster_status::SessionHead {
                joining: block.role == sb_ports::SessionMemberRole::Joining,
                reconnecting: block.reconnecting,
                quorum_held: block.quorum.held,
            });
        let cluster_status = data.cluster_status.observe(
            now_ms.max(0) as u64,
            sb_domain::cluster_status::cluster_status_head(head, aggregate),
        );
        ClusterSnapshot {
            this_device: self.this_device.clone(),
            nearby: data.nearby.clone(),
            paired: data.paired.clone(),
            refused: data.refused.clone(),
            links: data.links.values().cloned().collect(),
            pairing,
            pairing_outcome,
            protocol_version: CLUSTER_PROTOCOL_VERSION,
            data_version: 37,
            replication: data.replication.clone(),
            discovery,
            cluster_status,
            session: data.session.clone(),
        }
    }

    fn record_wrong(&self, data: &mut ServiceData, peer: &PeerAdvert) {
        let Some(pairing) = data.pairing.as_mut() else {
            data.refused.push(RefusedPeer {
                device_id: peer.id.clone(),
                name: peer.name.clone(),
                platform: peer.platform,
                asked_at_ms: data.clock.now_ms(),
                reason: RefusalReason::NotInTrustList,
            });
            data.pairing_outcome =
                Some(PairingOutcome::from_refusal(RefusalReason::NotInTrustList));
            return;
        };
        pairing.attempts_left = pairing.attempts_left.saturating_sub(1);
        let attempts_left = pairing.attempts_left;
        if attempts_left == 0 {
            data.pairing = None;
            data.refused.retain(|p| p.device_id != peer.id);
            data.refused.push(RefusedPeer {
                device_id: peer.id.clone(),
                name: peer.name.clone(),
                platform: peer.platform,
                asked_at_ms: data.clock.now_ms(),
                reason: RefusalReason::CodeCancelled,
            });
        }
        data.pairing_outcome = Some(PairingOutcome::wrong_code(attempts_left));
    }
}

impl ClusterServicePort for FakeClusterService {
    fn notify_local_change(&self) {
        if let Ok(mut data) = self.data.lock() {
            data.local_change_wakes += 1;
        }
    }

    fn snapshot(&self) -> ClusterSnapshot {
        match self.data.lock() {
            Ok(mut data) => self.build(&mut data),
            Err(_) => ClusterSnapshot {
                this_device: self.this_device.clone(),
                nearby: Vec::new(),
                paired: Vec::new(),
                refused: Vec::new(),
                links: Vec::new(),
                pairing: None,
                pairing_outcome: None,
                protocol_version: CLUSTER_PROTOCOL_VERSION,
                data_version: 37,
                replication: Vec::new(),
                discovery: ClusterDiscoveryState::Settled,
                cluster_status: sb_ports::ClusterStatus::NoSession,
                session: None,
            },
        }
    }

    fn refresh_discovery(&self) {
        let delay = self.data.lock().ok().and_then(|data| data.refresh_delay);
        if let Some(delay) = delay {
            std::thread::sleep(delay);
        }
        if let Ok(mut data) = self.data.lock() {
            data.snapshots += 1;
            data.refresh_calls += 1;
            let now_ms = data.clock.now_ms();
            if now_ms - data.discovery_look_at_ms >= DISCOVERY_REFRESH_INTERVAL_MS {
                data.discovery_look_at_ms = now_ms;
            }
        }
    }

    fn scan_discovery(&self) {
        if let Ok(mut data) = self.data.lock() {
            data.discovery_look_at_ms = data.clock.now_ms();
        }
    }

    fn link_diagnostics(&self) -> sb_ports::ClusterLinkDiagnostics {
        self.data
            .lock()
            .map(|data| data.link_diagnostics.clone())
            .unwrap_or_default()
    }

    fn frame_trace(&self) -> Vec<sb_ports::ClusterFrameTraceEntry> {
        self.data
            .lock()
            .map(|data| data.frame_trace.clone())
            .unwrap_or_default()
    }

    fn lane_notes(&self) -> Vec<sb_ports::ClusterLaneNotes> {
        self.data
            .lock()
            .map(|data| data.lane_notes.clone())
            .unwrap_or_default()
    }

    fn start_pairing(&self) -> ClusterSnapshot {
        if let Ok(mut data) = self.data.lock() {
            let issued_at_ms = data.clock.now_ms();
            data.pairing = Some(FakePairing {
                code: FAKE_PAIRING_CODE.to_string(),
                issued_at_ms,
                attempts_left: sb_ports::PAIRING_MAX_ATTEMPTS,
            });
            data.pairing_outcome = None;
            return self.build(&mut data);
        }
        self.snapshot()
    }

    fn cancel_pairing(&self) -> ClusterSnapshot {
        if let Ok(mut data) = self.data.lock() {
            if data.pairing.take().is_some() {
                data.pairing_outcome = Some(PairingOutcome::Cancelled);
            }
            return self.build(&mut data);
        }
        self.snapshot()
    }

    fn pair_with_code(&self, device_id: &str, code: &str) -> ClusterSnapshot {
        let Ok(mut data) = self.data.lock() else {
            return self.snapshot();
        };
        let Some(peer) = data
            .nearby
            .iter()
            .find(|peer| peer.id == device_id)
            .cloned()
        else {
            data.pairing_outcome = Some(PairingOutcome::Failed {
                reason: PairingFailure::HostNotFound,
            });
            return self.build(&mut data);
        };
        let now_ms = data.clock.now_ms();
        let expired = data
            .pairing
            .as_ref()
            .map(|pairing| now_ms - pairing.issued_at_ms >= sb_ports::PAIRING_CODE_VALID_MS)
            .unwrap_or(false);
        if expired {
            data.pairing = None;
            data.pairing_outcome = Some(PairingOutcome::Expired);
            data.refused.retain(|p| p.device_id != peer.id);
            data.refused.push(RefusedPeer {
                device_id: peer.id.clone(),
                name: peer.name.clone(),
                platform: peer.platform,
                asked_at_ms: now_ms,
                reason: RefusalReason::CodeExpired,
            });
            return self.build(&mut data);
        }
        let active_code = data
            .pairing
            .as_ref()
            .map(|pairing| pairing.code.clone())
            .filter(|_| data.pairing.is_some());
        if active_code.as_deref() == Some(code) {
            data.pairing = None;
            data.pairing_outcome = Some(PairingOutcome::Paired);
            data.refused.retain(|p| p.device_id != peer.id);
            data.paired.retain(|p| p.device_id != peer.id);
            data.paired.push(TrustedPeer {
                device_id: peer.id.clone(),
                name: peer.name.clone(),
                platform: peer.platform,
                cert_fingerprint: fingerprint_for(&peer.id),
                cert_pem: "-----BEGIN CERTIFICATE-----\nfake\n-----END CERTIFICATE-----\n"
                    .to_string(),
                paired_at_ms: now_ms,
            });
            data.links.insert(
                peer.id.clone(),
                ClusterPeerLink {
                    device_id: peer.id.clone(),
                    connected: true,
                    last_seen_age_ms: Some(0),
                    link_level: 3,
                },
            );
            return self.build(&mut data);
        }
        self.record_wrong(&mut data, &peer);
        self.build(&mut data)
    }

    fn connect(&self, device_id: &str) -> ClusterSnapshot {
        let delay = self.data.lock().ok().and_then(|data| data.connect_delay);
        if let Some(delay) = delay {
            std::thread::sleep(delay);
        }
        let Ok(mut data) = self.data.lock() else {
            return self.snapshot();
        };
        data.connect_calls += 1;
        if data.connect_refused {
            return self.build(&mut data);
        }
        if let Some(trusted) = data
            .paired
            .iter()
            .find(|peer| peer.device_id == device_id)
            .cloned()
        {
            if data.nearby.iter().any(|peer| peer.id == device_id) {
                data.links.insert(
                    device_id.to_string(),
                    ClusterPeerLink {
                        device_id: device_id.to_string(),
                        connected: true,
                        last_seen_age_ms: Some(0),
                        link_level: 3,
                    },
                );
            } else {
                let asked_at_ms = data.clock.now_ms();
                data.refused.retain(|p| p.device_id != device_id);
                data.refused.push(RefusedPeer {
                    device_id: trusted.device_id,
                    name: trusted.name,
                    platform: trusted.platform,
                    asked_at_ms,
                    reason: RefusalReason::NotInTrustList,
                });
            }
        }
        self.build(&mut data)
    }

    fn disconnect(&self, device_id: &str) -> ClusterSnapshot {
        if let Ok(mut data) = self.data.lock() {
            data.links.remove(device_id);
            return self.build(&mut data);
        }
        self.snapshot()
    }

    fn unpair(&self, device_id: &str) -> ClusterSnapshot {
        if let Ok(mut data) = self.data.lock() {
            data.paired.retain(|peer| peer.device_id != device_id);
            // Forgetting a peer forgets the refusal carried beside it too
            // (CLU-02, issue 544).
            data.refused.retain(|peer| peer.device_id != device_id);
            data.links.remove(device_id);
            return self.build(&mut data);
        }
        self.snapshot()
    }

    fn publish_peripherals(&self, peripherals: &[PublishedPeripheral]) {
        if let Ok(mut data) = self.data.lock() {
            data.published_peripherals = peripherals.to_vec();
            data.peripheral_publish_calls += 1;
        }
    }

    fn publish_known_devices(&self, devices: &[KnownDevice]) {
        if let Ok(mut data) = self.data.lock() {
            data.published_known = devices.to_vec();
            data.known_publish_calls += 1;
        }
    }

    fn publish_reading(&self, reading: &ProxiedReading) {
        if let Ok(mut data) = self.data.lock() {
            data.published_readings.push(reading.clone());
        }
    }

    fn send_command(&self, command: &SessionCommand) {
        if let Ok(mut data) = self.data.lock() {
            data.sent_commands.push(command.clone());
        }
    }

    fn set_command_sink(&self, sink: Arc<dyn sb_ports::ClusterCommandSink>) {
        if let Ok(mut guard) = self.command_sink.0.lock() {
            *guard = Some(sink);
        }
    }

    fn complete_command(&self, command_id: &str, wrote: bool) {
        if let Ok(mut data) = self.data.lock() {
            data.completed_commands
                .push((command_id.to_string(), wrote));
        }
    }

    fn note_event(
        &self,
        kind: sb_ports::ClusterLogKind,
        device_name: &str,
        state: Option<&str>,
        reason: Option<&str>,
    ) {
        if let Ok(mut data) = self.data.lock() {
            data.events.push((
                kind,
                device_name.to_string(),
                state.map(str::to_owned),
                reason.map(str::to_owned),
            ));
        }
    }

    fn proxied_readings(&self) -> Vec<ProxiedReading> {
        self.data
            .lock()
            .map(|data| data.proxied_readings.clone())
            .unwrap_or_default()
    }

    fn command_acks(&self) -> Vec<SessionCommandAck> {
        self.data
            .lock()
            .map(|data| data.command_acks.clone())
            .unwrap_or_default()
    }

    fn session_ride(&self, ride_id: &str) {
        if let Ok(mut data) = self.data.lock() {
            data.session_ride = Some(ride_id.to_string());
        }
    }

    fn session_plan(&self, plan_id: &str, plan: &str, at_ms: i64) {
        if let Ok(mut data) = self.data.lock() {
            data.session_plan = Some((plan_id.to_string(), plan.to_string(), at_ms));
        }
    }

    fn session_desired(&self, key: &str, value: &str, at_ms: i64, ride_id: &str) {
        if let Ok(mut data) = self.data.lock() {
            data.session_desired.push((
                key.to_string(),
                value.to_string(),
                at_ms,
                ride_id.to_string(),
            ));
        }
    }

    fn session_event(
        &self,
        id: &str,
        action: sb_domain::cluster_session::SessionAction,
        requested_at_ms: i64,
        ride_id: &str,
    ) {
        if let Ok(mut data) = self.data.lock() {
            data.session_events.push((
                id.to_string(),
                action,
                requested_at_ms,
                ride_id.to_string(),
            ));
        }
    }

    fn session_position(&self, position: &ClusterRidePosition) {
        if let Ok(mut data) = self.data.lock() {
            data.session_positions.push(position.clone());
        }
    }

    fn session_metric(
        &self,
        peripheral_id: &str,
        metric: &str,
        value: i64,
        at_ms: i64,
        ride_id: &str,
    ) {
        if let Ok(mut data) = self.data.lock() {
            data.session_metrics.push((
                peripheral_id.to_string(),
                metric.to_string(),
                value,
                at_ms,
                ride_id.to_string(),
            ));
        }
    }

    fn session_document(&self) -> Option<ClusterRideRead> {
        self.data
            .lock()
            .ok()
            .and_then(|data| data.ride_read.clone())
    }
}

fn fingerprint_for(device_id: &str) -> String {
    let digest = format!("{:0>64}", device_id);
    digest[..64.min(digest.len())].to_string()
}

/// A laptop/phone identity for tests.
pub fn fake_this_device(id: &str, name: &str, platform: ClusterPlatform) -> ThisDevice {
    ThisDevice {
        id: id.to_string(),
        short_id: sb_ports::short_id(id),
        name: name.to_string(),
        platform,
        transport: ClusterTransportKind::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::{
        ClusterDiscoveryPort, ClusterIdentityPort, ClusterLinkPort, ClusterServicePort,
        ClusterTrustStorePort, DialIntent, LinkOutcome,
    };

    fn peer(id: &str, platform: ClusterPlatform) -> PeerAdvert {
        PeerAdvert {
            id: id.to_string(),
            name: "Peer".to_string(),
            platform,
            proto_version: 1,
            data_version: 37,
            port: 47820,
            addresses: vec!["192.168.0.20".to_string()],
            transport: ClusterTransportKind::Wifi,
        }
    }

    #[test]
    fn the_trust_double_stores_identity_certificate_peers_and_refusals() {
        let mut trust = InMemoryClusterTrust::new();
        assert!(trust.self_identity().unwrap().is_none());
        assert!(trust.certificate().unwrap().is_none());
        let device = fake_this_device("abc123", "LP", ClusterPlatform::Laptop);
        trust.save_self_identity(&device).unwrap();
        assert_eq!(trust.self_identity().unwrap().unwrap().id, "abc123");
        trust.save_certificate("pem", "fp").unwrap();
        assert_eq!(
            trust.certificate().unwrap(),
            Some(("pem".to_string(), "fp".to_string()))
        );

        let paired = TrustedPeer {
            device_id: "dev-1".to_string(),
            name: "Phone".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: "ab".to_string(),
            cert_pem: "pem".to_string(),
            paired_at_ms: 1_000,
        };
        trust.upsert_paired(&paired).unwrap();
        assert_eq!(trust.peers().unwrap().len(), 1);
        // CLU-02 (issue 544): a refused row never demotes the paired row of
        // the same device; the pairing keeps its pin.
        trust
            .upsert_refused(&RefusedPeer {
                device_id: "dev-1".to_string(),
                name: "Phone".to_string(),
                platform: ClusterPlatform::Phone,
                asked_at_ms: 2_000,
                reason: RefusalReason::CodeExpired,
            })
            .unwrap();
        assert_eq!(trust.peers().unwrap().len(), 1);
        assert!(trust.refused().unwrap().is_empty());
        // An unpaired device is refused as a row of its own; pairing again
        // clears that refusal; remove_peer clears both lists.
        trust
            .upsert_refused(&RefusedPeer {
                device_id: "dev-2".to_string(),
                name: "Tablet".to_string(),
                platform: ClusterPlatform::Phone,
                asked_at_ms: 2_000,
                reason: RefusalReason::CodeExpired,
            })
            .unwrap();
        assert_eq!(
            trust.refused().unwrap()[0].reason,
            RefusalReason::CodeExpired
        );
        trust
            .upsert_paired(&TrustedPeer {
                device_id: "dev-2".to_string(),
                ..paired.clone()
            })
            .unwrap();
        assert!(trust.refused().unwrap().is_empty());
        assert_eq!(trust.peers().unwrap().len(), 2);
        trust.seed_paired(paired.clone());
        trust.remove_peer("dev-1").unwrap();
        trust.remove_peer("dev-2").unwrap();
        assert!(trust.peers().unwrap().is_empty());
        assert!(trust.refused().unwrap().is_empty());
    }

    #[test]
    fn the_discovery_double_advertises_injects_and_removes() {
        let mut discovery = InMemoryClusterDiscovery::new();
        let advert = peer("h1", ClusterPlatform::Laptop);
        discovery.start(advert.clone()).unwrap();
        assert_eq!(discovery.advertised().unwrap().id, "h1");
        assert!(discovery.peers().is_empty());
        discovery.inject(peer("p1", ClusterPlatform::Phone));
        discovery.inject(peer("p1", ClusterPlatform::Phone));
        assert_eq!(discovery.peers().len(), 1, "injecting twice keeps one peer");
        discovery.remove("p1");
        assert!(discovery.peers().is_empty());
        discovery.stop();
        assert!(discovery.advertised().is_none());
    }

    #[test]
    fn the_link_double_scripts_outcomes_and_records_calls() {
        let mut link = FakeClusterLink::new(47820);
        assert_eq!(link.listen(47820).unwrap(), 47820);
        let outcome = LinkOutcome::Refused {
            peer: peer("p1", ClusterPlatform::Phone),
            reason: RefusalReason::NotInTrustList,
        };
        link.push_accept(outcome.clone());
        link.push_dial(LinkOutcome::WrongCode { attempts_left: 4 });
        assert_eq!(link.accept_and_handshake().unwrap(), outcome);
        assert!(link.accept_and_handshake().is_err());
        let dialed = link
            .dial_and_handshake(
                "192.168.0.20",
                47820,
                DialIntent::Pair {
                    code: "123456".into(),
                },
            )
            .unwrap();
        assert_eq!(dialed, LinkOutcome::WrongCode { attempts_left: 4 });
        assert_eq!(link.dials.len(), 1);
        assert!(
            link.dial_and_handshake("127.0.0.1", 1, DialIntent::Rejoin)
                .is_err()
        );
        link.send_refuse(RefusalReason::DataVersion).unwrap();
        assert_eq!(link.refuses, vec![RefusalReason::DataVersion]);
        link.close();
        assert_eq!(link.closed, 1);
    }

    #[test]
    fn the_identity_and_clock_doubles_answer_the_port_contract() {
        let mut identity =
            FakeClusterIdentity::new(fake_this_device("dev-abcd", "LP", ClusterPlatform::Laptop));
        assert_eq!(identity.ensure_identity().unwrap().short_id, "abcd");
        let clock = FakeClock::new(5_000);
        let port: &dyn sb_ports::ClockPort = &clock;
        assert_eq!(port.epoch_millis(), 5_000);
        clock.advance_ms(250);
        assert_eq!(clock.now_ms(), 5_250);
        clock.set_ms(6_000);
        assert_eq!(port.monotonic_millis(), 6_000);
    }

    #[test]
    fn the_service_double_connects_through_a_missing_nearby_peer_and_unpairs() {
        let service = FakeClusterService::new(
            fake_this_device("self", "LP", ClusterPlatform::Laptop),
            1_000,
        );
        let clock = service.clock();
        assert_eq!(service.snapshot().data_version, 37);
        service.refresh_discovery();
        assert_eq!(service.snapshot_reads(), 2);

        // Connect to a paired device that is not nearby: refused row.
        service.add_paired(TrustedPeer {
            device_id: "p1".to_string(),
            name: "Phone".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: "ab".to_string(),
            cert_pem: "pem".to_string(),
            paired_at_ms: 1_000,
        });
        let state = service.connect("p1");
        assert_eq!(state.refused.len(), 1);
        assert_eq!(state.refused[0].reason, RefusalReason::NotInTrustList);
        assert!(!state.links.iter().any(|link| link.connected));

        // Nearby again: connect succeeds, disconnect closes, unpair removes.
        service.add_nearby(peer("p1", ClusterPlatform::Phone));
        let state = service.connect("p1");
        assert!(state.links.iter().any(|link| link.connected));
        let state = service.disconnect("p1");
        assert!(state.links.is_empty());
        let state = service.unpair("p1");
        assert!(state.paired.is_empty());
        // A wrong code with no session is refused as not in the trust list.
        let state = service.pair_with_code("p1", "000000");
        assert!(state.paired.is_empty());
        assert_eq!(
            state.pairing_outcome,
            Some(PairingOutcome::Refused {
                reason: RefusalReason::NotInTrustList
            })
        );
        assert!(
            state
                .refused
                .iter()
                .any(|row| row.reason == RefusalReason::NotInTrustList)
        );
        assert_eq!(clock.now_ms(), 1_000);
        // Pairing unknown device leaves the state untouched.
        let state = service.pair_with_code("unknown-device", "000000");
        assert!(state.paired.is_empty());
    }

    #[test]
    fn the_service_double_seeds_one_replication_state_per_peer() {
        use sb_ports::{PeerReplicationState, ReplicationState};
        let service = FakeClusterService::new(
            fake_this_device("self", "LP", ClusterPlatform::Laptop),
            1_000,
        );
        let state = |pending: u32| PeerReplicationState {
            device_id: "p1".to_string(),
            state: ReplicationState::Pending,
            pending_count: pending,
            last_converged_at_ms: None,
            last_hlc: None,
        };
        service.set_replication_state(state(1));
        service.set_replication_state(state(4));
        let snapshot = service.snapshot();
        assert_eq!(snapshot.replication.len(), 1, "the peer keeps one row");
        assert_eq!(snapshot.replication[0].pending_count, 4);
    }

    #[test]
    fn a_poisoned_fake_lock_falls_back_without_panicking() {
        let service = FakeClusterService::new(
            fake_this_device("self", "LP", ClusterPlatform::Laptop),
            1_000,
        );
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = service.data.lock().unwrap();
            panic!("poison the fake");
        }));
        assert_eq!(service.clock().now_ms(), 0);
        assert_eq!(service.snapshot().data_version, 37);
        assert_eq!(service.snapshot_reads(), 0);
        service.refresh_discovery();
        assert!(service.start_pairing().pairing.is_none());
        assert!(service.cancel_pairing().pairing.is_none());
        assert!(service.pair_with_code("p1", "123456").paired.is_empty());
        assert!(service.connect("p1").paired.is_empty());
        assert!(service.disconnect("p1").links.is_empty());
        assert!(service.unpair("p1").paired.is_empty());
    }

    #[test]
    fn a_poisoned_trust_or_discovery_lock_answers_with_the_fake_error() {
        let mut trust = InMemoryClusterTrust::new();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = trust.data.lock().unwrap();
            panic!("poison trust");
        }));
        assert!(trust.self_identity().is_err());
        assert!(trust.certificate().is_err());
        assert!(trust.peers().is_err());
        assert!(trust.refused().is_err());
        let device = fake_this_device("x", "LP", ClusterPlatform::Laptop);
        assert!(trust.save_self_identity(&device).is_err());
        assert!(trust.save_certificate("pem", "fp").is_err());
        let peer_row = TrustedPeer {
            device_id: "p".to_string(),
            name: "P".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: "ab".to_string(),
            cert_pem: "pem".to_string(),
            paired_at_ms: 1,
        };
        assert!(trust.upsert_paired(&peer_row).is_err());
        let refused_row = RefusedPeer {
            device_id: "p".to_string(),
            name: "P".to_string(),
            platform: ClusterPlatform::Phone,
            asked_at_ms: 1,
            reason: RefusalReason::CodeExpired,
        };
        assert!(trust.upsert_refused(&refused_row).is_err());
        assert!(trust.remove_peer("p").is_err());
        trust.seed_paired(peer_row);

        let mut discovery = InMemoryClusterDiscovery::new();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = discovery.data.lock().unwrap();
            panic!("poison discovery");
        }));
        assert!(discovery.advertised().is_none());
        assert!(discovery.peers().is_empty());
        discovery.inject(peer("p1", ClusterPlatform::Phone));
        discovery.remove("p1");
        discovery.stop();
        assert!(discovery.start(peer("p1", ClusterPlatform::Phone)).is_err());
    }
}
