//! Issue 730: cluster sync converges and stays converged — a stalled
//! replication store must not age the link presence or flap the sync word
//! between `syncing` and `degraded`, and a real link loss must still read
//! `degraded` and recover to `synced`.
//!
//! Two `ClusterService` nodes on loopback with a real clock, injected
//! discovery and a deterministic store-stall gate (a `digest`/`cursors` call
//! blocks on a condvar — no sleep-timed assertion; real time only runs long
//! enough to exceed the specified 5 s silence window).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use sb_cluster::{ClusterConfig, ClusterService};
use sb_domain::cluster_status::ClusterStatus;
use sb_ports::{
    ApplyOutcome, ChangeOp, ClockPort, ClusterLogKind, ClusterPlatform,
    ClusterReplicationStorePort, ClusterServicePort, ClusterSnapshot, ClusterTransportKind,
    EntityKind, Hlc, KindDigest, LinkRecord, PeerCursor, PortError, RepChange, ReplicatedRecord,
    ReplicationState,
};
use sb_testkit::{
    InMemoryClusterDiscovery, InMemoryClusterReplication, InMemoryClusterTrust, InMemorySecrets,
};

/// Issue 782: the real-time two-node tests of this binary take turns, so one
/// test's snapshot polling cannot slow another test's pairing handshake.
static TWO_NODE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A real clock: `now_ms` follows wall time so the 5 s silence rule can age.
struct RealClock {
    base_epoch_ms: u64,
    start: Instant,
}

impl RealClock {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            base_epoch_ms: 100_000_000,
            start: Instant::now(),
        })
    }
}

impl ClockPort for RealClock {
    fn epoch_millis(&self) -> u64 {
        self.base_epoch_ms + self.start.elapsed().as_millis() as u64
    }

    fn monotonic_millis(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
}

#[derive(Debug, Default)]
struct GateState {
    armed: bool,
    entered: usize,
    released: bool,
}

/// The store-stall gate: while armed, every `pass()` blocks until `release()`.
#[derive(Clone, Default)]
struct StallGate {
    state: Arc<(Mutex<GateState>, Condvar)>,
}

impl StallGate {
    fn arm(&self) {
        let (lock, condvar) = &*self.state;
        let mut state = lock.lock().expect("gate lock");
        state.armed = true;
        state.released = false;
        state.entered = 0;
        condvar.notify_all();
    }

    /// Block a store call while the gate is armed; answers once released.
    fn pass(&self) {
        let (lock, condvar) = &*self.state;
        let mut state = lock.lock().expect("gate lock");
        if !state.armed || state.released {
            return;
        }
        state.entered += 1;
        condvar.notify_all();
        while !state.released {
            state = condvar.wait(state).expect("gate wait");
        }
    }

    /// Wait until a store call reached the armed gate.
    fn wait_entered(&self, timeout: Duration) -> bool {
        let (lock, condvar) = &*self.state;
        let deadline = Instant::now() + timeout;
        let mut state = lock.lock().expect("gate lock");
        while state.entered == 0 {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let (guard, _) = condvar
                .wait_timeout(state, deadline - now)
                .expect("gate wait");
            state = guard;
        }
        true
    }

    fn release(&self) {
        let (lock, condvar) = &*self.state;
        let mut state = lock.lock().expect("gate lock");
        state.released = true;
        state.armed = false;
        condvar.notify_all();
    }
}

/// The in-memory store with a stall gate on the two snapshot-path reads
/// (`digest` and `cursors`), which the replication worker also calls on tick.
struct StallStore {
    inner: InMemoryClusterReplication,
    gate: StallGate,
}

impl ClusterReplicationStorePort for StallStore {
    fn seed_missing_meta(&mut self, device_id: &str) -> Result<u32, PortError> {
        self.inner.seed_missing_meta(device_id)
    }

    fn changes_after(&self, seq: u64) -> Result<Vec<RepChange>, PortError> {
        self.inner.changes_after(seq)
    }

    fn record_for(
        &self,
        kind: EntityKind,
        entity_id: &str,
    ) -> Result<Option<ReplicatedRecord>, PortError> {
        self.inner.record_for(kind, entity_id)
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
        self.inner.apply_remote(record, own_device_id, now_ms)
    }

    fn apply_remote_delete(
        &mut self,
        change: &RepChange,
        own_device_id: &str,
        now_ms: i64,
    ) -> Result<ApplyOutcome, PortError> {
        self.inner
            .apply_remote_delete(change, own_device_id, now_ms)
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
        self.gate.pass();
        self.inner.cursors()
    }

    fn save_cursor(&mut self, cursor: &PeerCursor) -> Result<(), PortError> {
        self.inner.save_cursor(cursor)
    }

    fn pending_count(&self, peer_acked_local_seq: u64) -> Result<u32, PortError> {
        self.inner.pending_count(peer_acked_local_seq)
    }

    fn digest(&self, kind: EntityKind) -> Result<KindDigest, PortError> {
        self.gate.pass();
        self.inner.digest(kind)
    }

    fn link_record(&self, destination: &str) -> Result<Option<LinkRecord>, PortError> {
        self.inner.link_record(destination)
    }

    fn link_records(&self) -> Result<Vec<LinkRecord>, PortError> {
        self.inner.link_records()
    }

    fn links_to_release(&self, own_device_id: &str) -> Result<Vec<String>, PortError> {
        self.inner.links_to_release(own_device_id)
    }

    fn release_link_destination(&mut self, destination: &str) -> Result<(), PortError> {
        self.inner.release_link_destination(destination)
    }
}

/// Issue 764: a replication store whose `seed_missing_meta` always fails —
/// the lane stops in `begin()` exactly like the phone's store did.
struct SeedFailStore {
    inner: InMemoryClusterReplication,
}

impl ClusterReplicationStorePort for SeedFailStore {
    fn seed_missing_meta(&mut self, _device_id: &str) -> Result<u32, PortError> {
        Err(PortError::Store("seeded failure".to_string()))
    }

    fn changes_after(&self, seq: u64) -> Result<Vec<RepChange>, PortError> {
        self.inner.changes_after(seq)
    }

    fn record_for(
        &self,
        kind: EntityKind,
        entity_id: &str,
    ) -> Result<Option<ReplicatedRecord>, PortError> {
        self.inner.record_for(kind, entity_id)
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
        self.inner.apply_remote(record, own_device_id, now_ms)
    }

    fn apply_remote_delete(
        &mut self,
        change: &RepChange,
        own_device_id: &str,
        now_ms: i64,
    ) -> Result<ApplyOutcome, PortError> {
        self.inner
            .apply_remote_delete(change, own_device_id, now_ms)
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
        self.inner.digest(kind)
    }

    fn link_record(&self, destination: &str) -> Result<Option<LinkRecord>, PortError> {
        self.inner.link_record(destination)
    }

    fn link_records(&self) -> Result<Vec<LinkRecord>, PortError> {
        self.inner.link_records()
    }

    fn links_to_release(&self, own_device_id: &str) -> Result<Vec<String>, PortError> {
        self.inner.links_to_release(own_device_id)
    }

    fn release_link_destination(&mut self, destination: &str) -> Result<(), PortError> {
        self.inner.release_link_destination(destination)
    }
}

struct Node {
    service: ClusterService,
    discovery: InMemoryClusterDiscovery,
}

fn node(
    name: &str,
    platform: ClusterPlatform,
    clock: Arc<RealClock>,
    replication: Box<dyn ClusterReplicationStorePort + Send>,
) -> Node {
    let config = ClusterConfig::new(name, platform, 40)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    let discovery = InMemoryClusterDiscovery::new();
    let service = ClusterService::open(
        config,
        Box::new(InMemoryClusterTrust::new()),
        Box::new(InMemorySecrets::new()),
        Box::new(discovery.clone()),
        replication,
        clock,
    )
    .expect("cluster service opens on loopback");
    Node { service, discovery }
}

impl Node {
    fn device_id(&self) -> String {
        self.service.snapshot().this_device.id
    }

    fn snapshot(&self) -> ClusterSnapshot {
        self.service.snapshot()
    }

    fn discover(&self, other: &Node) {
        self.discovery.inject(other.service.local_advert());
        other.discovery.inject(self.service.local_advert());
    }

    fn log(&self) -> Vec<sb_ports::ClusterLogEntry> {
        self.service.cluster_log()
    }
}

fn wait_until(timeout_ms: u64, mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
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

fn pair(host: &Node, joiner: &Node) {
    host.discover(joiner);
    let host_id = host.device_id();
    let code = host
        .service
        .start_pairing()
        .pairing
        .expect("host shows a code")
        .code;
    let state = joiner.service.pair_with_code(&host_id, &code);
    assert_eq!(state.paired.len(), 1);
    assert!(wait_until(3_000, || host
        .snapshot()
        .link_of(&joiner.device_id())
        .0));
}

#[test]
fn issue730_a_store_stall_keeps_presence_and_sync_green_and_a_link_loss_still_degrades() {
    let _serial = TWO_NODE_TEST_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let clock = RealClock::new();
    let gate = StallGate::default();
    let host = node(
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        clock.clone(),
        Box::new(StallStore {
            inner: InMemoryClusterReplication::new(),
            gate: gate.clone(),
        }),
    );
    let joiner = node(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        Box::new(InMemoryClusterReplication::new()),
    );
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    let both_current = |a: &Node, b: &Node, a_id: &str, b_id: &str| {
        a.snapshot().replication_of(b_id).map(|row| row.state) == Some(ReplicationState::Current)
            && b.snapshot().replication_of(a_id).map(|row| row.state)
                == Some(ReplicationState::Current)
    };
    assert!(
        wait_until(5_000, || both_current(&host, &joiner, &host_id, &joiner_id)),
        "both peers converge before the stall"
    );
    assert!(
        wait_until(15_000, || host.snapshot().cluster_status
            == ClusterStatus::Synced),
        "the head reads synced before the stall: {:?}",
        host.snapshot().cluster_status
    );

    // Hold the host's replication store for longer than the 5 s silence
    // window while a snapshot keeps polling (the UI cadence) and both links
    // keep pinging.
    let stop_poll = Arc::new(AtomicBool::new(false));
    std::thread::scope(|scope| {
        let stop = &stop_poll;
        let host_ref = &host;
        let handle = scope.spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                let _ = host_ref.service.snapshot();
            }
        });
        gate.arm();
        assert!(
            gate.wait_entered(Duration::from_secs(3)),
            "a snapshot reached the stalled store"
        );
        std::thread::sleep(Duration::from_millis(5_600));
        // The healthy peer (its store is not stalled) must still see the host
        // connected with fresh frames and must log no link loss or degraded
        // word: the host's reader keeps answering pings while its store stalls.
        let peer = joiner.snapshot();
        let row = peer
            .replication_of(&host_id)
            .expect("host replication row on the peer");
        assert_eq!(
            row.state,
            ReplicationState::Current,
            "the peer's row stays current during the host's store stall"
        );
        let link = peer.link_of(&host_id);
        assert!(link.0, "the host link stays present on the peer");
        assert!(
            link.1.is_some_and(|age| age < 2_000),
            "the host's frames keep the peer's presence fresh: {:?} ms",
            link.1
        );
        let peer_log = joiner.log();
        assert!(
            !peer_log
                .iter()
                .any(|entry| entry.kind == ClusterLogKind::LinkLost
                    || (entry.kind == ClusterLogKind::SyncState
                        && entry.state.as_deref() == Some("degraded"))),
            "no link loss or degraded word during the stall: {peer_log:?}"
        );
        gate.release();
        stop.store(true, Ordering::SeqCst);
        handle.join().expect("the polling thread joins");
    });

    // After the stall the host is still converged, the head never left
    // `synced` and no degraded/link-lost entry was recorded.
    let after = host.snapshot();
    let row = after
        .replication_of(&joiner_id)
        .expect("joiner replication row on the host");
    assert_eq!(row.state, ReplicationState::Current);
    assert!(after.link_of(&joiner_id).0);
    assert_eq!(
        after.cluster_status,
        ClusterStatus::Synced,
        "the head stays synced after the stall"
    );
    let host_log = host.log();
    assert!(
        !host_log
            .iter()
            .any(|entry| entry.kind == ClusterLogKind::LinkLost
                || (entry.kind == ClusterLogKind::SyncState
                    && entry.state.as_deref() == Some("degraded"))),
        "no link loss or degraded word on the stalled node: {host_log:?}"
    );

    // A real link loss still reads degraded: drop the link from the joiner's
    // side (a deliberate disconnect) and watch the host's row turn stale.
    let _ = joiner.service.disconnect(&host_id);
    assert!(
        wait_until(2_000, || {
            host.snapshot()
                .replication_of(&joiner_id)
                .map(|row| row.state)
                == Some(ReplicationState::Stale)
        }),
        "disconnect reads stale on the host"
    );
    let lost = host.log();
    let degraded = lost
        .iter()
        .find(|entry| {
            entry.kind == ClusterLogKind::SyncState
                && entry.device_name == "Pixel 8"
                && entry.state.as_deref() == Some("degraded")
        })
        .expect("a degraded syncState entry with its cause");
    assert!(
        degraded
            .reason
            .as_deref()
            .is_some_and(|reason| reason.starts_with("no link")),
        "issue 730 + 738: the degraded entry names its cause: {degraded:?}"
    );
    let link_lost = lost
        .iter()
        .find(|entry| entry.kind == ClusterLogKind::LinkLost && entry.device_name == "Pixel 8")
        .expect("a linkLost entry with its cause");
    assert!(
        link_lost.reason.as_deref().is_some_and(|r| !r.is_empty()),
        "the linkLost entry names a cause: {link_lost:?}"
    );

    // Reconnect: both peers converge again and the row word recovers to synced.
    let _ = joiner.service.connect(&host_id);
    assert!(
        wait_until(5_000, || both_current(&host, &joiner, &host_id, &joiner_id)),
        "both peers converge again after the reconnect"
    );
    assert!(
        wait_until(15_000, || host.snapshot().cluster_status
            == ClusterStatus::Synced),
        "the head recovers to synced: {:?}",
        host.snapshot().cluster_status
    );
    let recovered = host.log();
    assert!(
        recovered.iter().any(|entry| {
            entry.kind == ClusterLogKind::SyncState
                && entry.device_name == "Pixel 8"
                && entry.state.as_deref() == Some("synced")
        }),
        "the recovery records syncState synced: {recovered:?}"
    );
}

/// Issue 764: a failed replication lane must not silence the channel's
/// keepalive. The host's store fails `seed_missing_meta`, so its lane stops
/// in `begin()`; the link must stay up for more than 10 s with the 1 s pings
/// still flowing and no `linkLost` entry on either node. Before the fix the
/// host stopped sending every frame, the peer closed the link after the 5 s
/// silence window and the reconnect repeated it every ~7 s.
#[test]
fn issue764_a_failed_lane_keeps_the_link_keepalive_and_the_link_stays_up() {
    let _serial = TWO_NODE_TEST_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let clock = RealClock::new();
    let host = node(
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        clock.clone(),
        Box::new(SeedFailStore {
            inner: InMemoryClusterReplication::new(),
        }),
    );
    let joiner = node(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        Box::new(InMemoryClusterReplication::new()),
    );
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    assert!(
        wait_until(5_000, || host
            .snapshot()
            .replication_of(&joiner_id)
            .map(|row| row.state)
            == Some(ReplicationState::Blocked)),
        "the host's lane stopped in blocked: {:?}",
        host.snapshot().replication_of(&joiner_id)
    );

    // Watch the link for more than 10 s: it must stay present on both sides.
    let started = Instant::now();
    let mut lost_samples = 0usize;
    let mut samples = 0usize;
    while started.elapsed() < Duration::from_millis(11_000) {
        if !host.snapshot().link_of(&joiner_id).0 || !joiner.snapshot().link_of(&host_id).0 {
            lost_samples += 1;
        }
        samples += 1;
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(
        lost_samples, 0,
        "the link stayed up for > 10 s of the failed lane ({samples} samples)"
    );
    let host_pings = host
        .service
        .frame_log()
        .iter()
        .filter(|entry| *entry == "tx>Ping")
        .count();
    let joiner_rx_pings = joiner
        .service
        .frame_log()
        .iter()
        .filter(|entry| *entry == "rx>Ping")
        .count();
    assert!(
        host_pings >= 8,
        "the failed lane's node kept sending its 1 s pings: {host_pings}"
    );
    assert!(
        joiner_rx_pings >= 8,
        "the peer kept reading the host's pings: {joiner_rx_pings}"
    );
    for (name, log) in [("host", host.log()), ("joiner", joiner.log())] {
        assert!(
            !log.iter()
                .any(|entry| entry.kind == ClusterLogKind::LinkLost),
            "{name} recorded a linkLost entry during the failed lane: {log:?}"
        );
    }
    let host_snapshot = host.snapshot();
    assert!(
        host_snapshot.link_of(&joiner_id).0,
        "the link is still present on the failed lane's node"
    );
    assert!(
        joiner.snapshot().link_of(&host_id).0,
        "the link is still present on the peer"
    );
}

/// Issue 782: a replication store whose seed and apply calls can be switched
/// to fail, so a lane fails once or forever and then answers again.
struct SwitchableStore {
    inner: InMemoryClusterReplication,
    fail_seed: Arc<AtomicBool>,
    fail_seed_once: Arc<AtomicBool>,
    fail_apply: Arc<AtomicBool>,
    digest_gate: Arc<AtomicBool>,
}

impl SwitchableStore {
    fn new(
        fail_seed: Arc<AtomicBool>,
        fail_seed_once: Arc<AtomicBool>,
        fail_apply: Arc<AtomicBool>,
    ) -> Self {
        Self {
            inner: InMemoryClusterReplication::new(),
            fail_seed,
            fail_seed_once,
            fail_apply,
            digest_gate: Arc::new(AtomicBool::new(false)),
        }
    }

    fn with_digest_gate(mut self, gate: Arc<AtomicBool>) -> Self {
        self.digest_gate = gate;
        self
    }
}

impl ClusterReplicationStorePort for SwitchableStore {
    fn seed_missing_meta(&mut self, device_id: &str) -> Result<u32, PortError> {
        if self.fail_seed.load(Ordering::SeqCst)
            || self.fail_seed_once.swap(false, Ordering::SeqCst)
        {
            return Err(PortError::Store("store busy".to_string()));
        }
        self.inner.seed_missing_meta(device_id)
    }

    fn changes_after(&self, seq: u64) -> Result<Vec<RepChange>, PortError> {
        self.inner.changes_after(seq)
    }

    fn record_for(
        &self,
        kind: EntityKind,
        entity_id: &str,
    ) -> Result<Option<ReplicatedRecord>, PortError> {
        self.inner.record_for(kind, entity_id)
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
        if self.fail_apply.load(Ordering::SeqCst) {
            // A contended store answers slowly before it reports the error;
            // the pause widens the observable pending window for the snapshot
            // poll without changing the outcome.
            std::thread::sleep(Duration::from_millis(25));
            return Err(PortError::Store("store busy".to_string()));
        }
        self.inner.apply_remote(record, own_device_id, now_ms)
    }

    fn apply_remote_delete(
        &mut self,
        change: &RepChange,
        own_device_id: &str,
        now_ms: i64,
    ) -> Result<ApplyOutcome, PortError> {
        self.inner
            .apply_remote_delete(change, own_device_id, now_ms)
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
        while self.digest_gate.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        self.inner.digest(kind)
    }
}

fn sync_state_words(log: &[sb_ports::ClusterLogEntry], device_name: &str) -> Vec<String> {
    log.iter()
        .rev()
        .filter(|entry| entry.kind == ClusterLogKind::SyncState && entry.device_name == device_name)
        .filter_map(|entry| entry.state.clone())
        .collect()
}

fn has_subsequence(sequence: &[String], wanted: &[&str]) -> bool {
    let mut index = 0;
    for word in sequence {
        if index < wanted.len() && word == wanted[index] {
            index += 1;
        }
    }
    index == wanted.len()
}

fn statuses_in_order(statuses: &[ClusterStatus], wanted: &[ClusterStatus]) -> bool {
    let mut index = 0;
    for status in statuses {
        if index < wanted.len() && *status == wanted[index] {
            index += 1;
        }
    }
    index == wanted.len()
}

/// Issue 782: a store that fails once heals on the SAME link with no
/// `linkLost`, and the head goes error → syncing → synced without a restart.
#[test]
fn issue782_a_store_that_fails_once_heals_on_the_same_link() {
    let _serial = TWO_NODE_TEST_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let clock = RealClock::new();
    let host = node(
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        clock.clone(),
        Box::new(SwitchableStore::new(
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(true)),
            Arc::new(AtomicBool::new(false)),
        )),
    );
    let digest_gate = Arc::new(AtomicBool::new(false));
    let joiner = node(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        Box::new(
            SwitchableStore::new(
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(false)),
            )
            .with_digest_gate(digest_gate.clone()),
        ),
    );
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    // Hold the joiner's digest reply so the host's reopened lane stays
    // `pending` until the test has observed the `syncing` head — the
    // observation is deterministic instead of racing the settle step.
    digest_gate.store(true, Ordering::SeqCst);

    let mut statuses: Vec<ClusterStatus> = Vec::new();
    let mut saw_blocked = false;
    let mut lost_samples = 0usize;
    let mut samples = 0usize;
    let mut done = false;
    let mut released = false;
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        let host_snap = host.snapshot();
        if statuses.last() != Some(&host_snap.cluster_status) {
            statuses.push(host_snap.cluster_status);
        }
        let host_row = host_snap.replication_of(&joiner_id).map(|row| row.state);
        if host_row == Some(ReplicationState::Blocked) {
            saw_blocked = true;
        }
        if !host_snap.link_of(&joiner_id).0 {
            lost_samples += 1;
        }
        samples += 1;
        if !released
            && host_snap.cluster_status == ClusterStatus::Syncing
            && host_row == Some(ReplicationState::Pending)
        {
            released = true;
            digest_gate.store(false, Ordering::SeqCst);
        }
        if released {
            let joiner_snap = joiner.snapshot();
            let joiner_row = joiner_snap.replication_of(&host_id).map(|row| row.state);
            if !joiner_snap.link_of(&host_id).0 {
                lost_samples += 1;
            }
            if host_row == Some(ReplicationState::Current)
                && joiner_row == Some(ReplicationState::Current)
                && host_snap.cluster_status == ClusterStatus::Synced
            {
                done = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        done,
        "both rows converge and the head settles to synced: {statuses:?}"
    );
    assert!(released, "the syncing head was observed: {statuses:?}");
    assert!(saw_blocked, "the failed lane was observed blocked");
    assert_eq!(
        lost_samples, 0,
        "the link stayed present in every sample ({samples} samples)"
    );
    assert!(
        statuses_in_order(
            &statuses,
            &[
                ClusterStatus::Error,
                ClusterStatus::Syncing,
                ClusterStatus::Synced
            ]
        ),
        "the head goes error → syncing → synced: {statuses:?}"
    );
    for (name, log) in [("host", host.log()), ("joiner", joiner.log())] {
        assert!(
            !log.iter()
                .any(|entry| entry.kind == ClusterLogKind::LinkLost),
            "{name} recorded a linkLost entry during the self-heal: {log:?}"
        );
    }
    let words = sync_state_words(&host.log(), "Pixel 8");
    assert!(
        has_subsequence(&words, &["error", "syncing", "synced"]),
        "the host's syncState entries: {words:?}"
    );
}

/// Issue 782: a store that fails forever keeps retrying on the bounded
/// schedule (1 s → 2 s → 4 s …) on the same live link and recovers the moment
/// it answers again.
#[test]
fn issue782_a_store_that_fails_forever_keeps_retrying_and_recovers_when_it_answers() {
    let _serial = TWO_NODE_TEST_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let clock = RealClock::new();
    let fail_seed = Arc::new(AtomicBool::new(true));
    let host = node(
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        clock.clone(),
        Box::new(SwitchableStore::new(
            fail_seed.clone(),
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        )),
    );
    let joiner = node(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        Box::new(InMemoryClusterReplication::new()),
    );
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    assert!(
        wait_until(5_000, || host
            .snapshot()
            .replication_of(&joiner_id)
            .map(|row| row.state)
            == Some(ReplicationState::Blocked)),
        "the host's lane stopped in blocked: {:?}",
        host.snapshot().replication_of(&joiner_id)
    );

    let started = Instant::now();
    let mut lost_samples = 0usize;
    let mut samples = 0usize;
    let mut saw_error = false;
    while started.elapsed() < Duration::from_millis(8_000) {
        let host_snap = host.snapshot();
        let joiner_snap = joiner.snapshot();
        if !host_snap.link_of(&joiner_id).0 || !joiner_snap.link_of(&host_id).0 {
            lost_samples += 1;
        }
        match host_snap.cluster_status {
            ClusterStatus::Error => saw_error = true,
            ClusterStatus::NoSession | ClusterStatus::Joining => {}
            other => panic!("the head left error while the store keeps refusing: {other:?}"),
        }
        samples += 1;
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(saw_error, "the head read error while the store refused");
    assert_eq!(
        lost_samples, 0,
        "the link stayed present in every sample ({samples} samples)"
    );
    let host_pings = host
        .service
        .frame_log()
        .iter()
        .filter(|entry| *entry == "tx>Ping")
        .count();
    assert!(
        host_pings >= 6,
        "the node kept sending its 1 s pings while retrying: {host_pings}"
    );
    let log = host.log();
    assert!(
        log.iter().any(|entry| {
            entry.kind == ClusterLogKind::SyncState
                && entry.device_name == "Pixel 8"
                && entry.state.as_deref() == Some("error")
                && entry
                    .reason
                    .as_deref()
                    .is_some_and(|reason| reason.starts_with("blocked: seed: store"))
        }),
        "the failure cause stays named: {log:?}"
    );
    let notes = host.service.lane_notes();
    let reopens = notes
        .iter()
        .find(|lane| lane.peer_device_id == joiner_id)
        .map(|lane| {
            lane.notes
                .iter()
                .filter(|note| note.contains("replication lane reopened"))
                .count()
        })
        .unwrap_or(0);
    assert!(
        (2..=5).contains(&reopens),
        "the bounded backoff retried 2..=5 times in 8 s: {reopens} ({notes:?})"
    );
    for (name, log) in [("host", host.log()), ("joiner", joiner.log())] {
        assert!(
            !log.iter()
                .any(|entry| entry.kind == ClusterLogKind::LinkLost),
            "{name} recorded a linkLost entry while retrying: {log:?}"
        );
    }

    // The store starts answering again: the next retry converges and the head
    // climbs back to synced without a restart or a link drop.
    fail_seed.store(false, Ordering::SeqCst);
    assert!(
        wait_until(20_000, || {
            let host_snap = host.snapshot();
            let joiner_snap = joiner.snapshot();
            host_snap.replication_of(&joiner_id).map(|row| row.state)
                == Some(ReplicationState::Current)
                && joiner_snap.replication_of(&host_id).map(|row| row.state)
                    == Some(ReplicationState::Current)
        }),
        "both rows converge after the store answers: host {:?} joiner {:?}",
        host.snapshot().replication_of(&joiner_id),
        joiner.snapshot().replication_of(&host_id)
    );
    assert!(
        wait_until(20_000, || {
            host.snapshot().cluster_status == ClusterStatus::Synced
        }),
        "the head settles to synced: {:?}",
        host.snapshot().cluster_status
    );
    let recovered = host.log();
    let words = sync_state_words(&recovered, "Pixel 8");
    assert!(
        words.iter().any(|word| word == "synced"),
        "the recovery records syncState synced: {words:?}"
    );
    for (name, log) in [("host", host.log()), ("joiner", joiner.log())] {
        assert!(
            !log.iter()
                .any(|entry| entry.kind == ClusterLogKind::LinkLost),
            "{name} recorded a linkLost entry across the whole recovery: {log:?}"
        );
    }
}

/// Issue 782: an apply failure on one record retries on the same link and
/// converges when the store answers; the row leaves error during the retry
/// (the reopen persists pending before the failure lands a step later).
#[test]
fn issue782_an_apply_failure_on_one_record_retries_and_converges() {
    let _serial = TWO_NODE_TEST_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let clock = RealClock::new();
    let host_rep = InMemoryClusterReplication::new();
    let host = node(
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        clock.clone(),
        Box::new(host_rep.clone()),
    );
    let fail_apply = Arc::new(AtomicBool::new(false));
    let joiner = node(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        Box::new(SwitchableStore::new(
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            fail_apply.clone(),
        )),
    );
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    let converged = || {
        host.snapshot()
            .replication_of(&joiner_id)
            .map(|row| row.state)
            == Some(ReplicationState::Current)
            && joiner
                .snapshot()
                .replication_of(&host_id)
                .map(|row| row.state)
                == Some(ReplicationState::Current)
            && joiner.snapshot().cluster_status == ClusterStatus::Synced
    };
    assert!(
        wait_until(15_000, converged),
        "both peers converge and the joiner head reads synced before the apply failure: {:?}",
        joiner.snapshot().cluster_status
    );

    fail_apply.store(true, Ordering::SeqCst);
    host_rep.write_local(
        EntityKind::Setting,
        "ftp_w",
        b"292",
        &Hlc {
            phys_ms: 5_000,
            logical: 0,
            device_id: host_id.clone(),
        },
    );
    host.service.notify_local_change();
    assert!(
        wait_until(5_000, || joiner
            .snapshot()
            .replication_of(&host_id)
            .map(|row| row.state)
            == Some(ReplicationState::Blocked)),
        "the joiner's lane stopped blocked: {:?}",
        joiner.snapshot().replication_of(&host_id)
    );
    let log = joiner.log();
    assert!(
        wait_until(3_000, || {
            joiner.log().iter().any(|entry| {
                entry.kind == ClusterLogKind::SyncState
                    && entry.device_name == "LP-XPS 15"
                    && entry.state.as_deref() == Some("error")
                    && entry
                        .reason
                        .as_deref()
                        .is_some_and(|reason| reason.starts_with("blocked: apply: store"))
            })
        }),
        "a syncState error entry naming the failing step: {log:?}"
    );
    assert!(
        wait_until(2_000, || joiner.snapshot().cluster_status
            == ClusterStatus::Error),
        "the joiner's head reads error while the apply keeps failing: {:?}",
        joiner.snapshot().cluster_status
    );

    // Hold the store broken for ~4 s: the link stays up, the lane retries on
    // the backoff and the row leaves error during each reopen.
    let started = Instant::now();
    let mut lost_samples = 0usize;
    let mut samples = 0usize;
    while started.elapsed() < Duration::from_millis(4_000) {
        let joiner_snap = joiner.snapshot();
        let host_snap = host.snapshot();
        if !joiner_snap.link_of(&host_id).0 || !host_snap.link_of(&joiner_id).0 {
            lost_samples += 1;
        }
        samples += 1;
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(
        lost_samples, 0,
        "the link stayed present in every sample ({samples} samples)"
    );
    let notes = joiner.service.lane_notes();
    let reopens = notes
        .iter()
        .find(|lane| lane.peer_device_id == host_id)
        .map(|lane| {
            lane.notes
                .iter()
                .filter(|note| note.contains("replication lane reopened"))
                .count()
        })
        .unwrap_or(0);
    assert!(
        reopens >= 1,
        "the lane retried while the store refused: {notes:?}"
    );
    let words = sync_state_words(&joiner.log(), "LP-XPS 15");
    assert!(
        words.iter().any(|word| word == "syncing") && words.iter().any(|word| word == "error"),
        "the retries are observable as syncing and error entries: {words:?}"
    );
    for (name, log) in [("host", host.log()), ("joiner", joiner.log())] {
        assert!(
            !log.iter()
                .any(|entry| entry.kind == ClusterLogKind::LinkLost),
            "{name} recorded a linkLost entry while retrying: {log:?}"
        );
    }

    fail_apply.store(false, Ordering::SeqCst);
    let recovered = wait_until(25_000, || {
        let joiner_snap = joiner.snapshot();
        let host_snap = host.snapshot();
        joiner_snap.replication_of(&host_id).map(|row| row.state) == Some(ReplicationState::Current)
            && host_snap.replication_of(&joiner_id).map(|row| row.state)
                == Some(ReplicationState::Current)
            && joiner_snap.cluster_status == ClusterStatus::Synced
    });
    assert!(
        recovered,
        "both rows converge and the joiner head settles to synced: joiner {:?} head {:?}",
        joiner.snapshot().replication_of(&host_id),
        joiner.snapshot().cluster_status
    );
    let words = sync_state_words(&joiner.log(), "LP-XPS 15");
    assert!(
        has_subsequence(&words, &["syncing", "synced"]),
        "the recovery records syncing then synced: {words:?}"
    );
    for (name, log) in [("host", host.log()), ("joiner", joiner.log())] {
        assert!(
            !log.iter()
                .any(|entry| entry.kind == ClusterLogKind::LinkLost),
            "{name} recorded a linkLost entry across the whole recovery: {log:?}"
        );
    }
}
