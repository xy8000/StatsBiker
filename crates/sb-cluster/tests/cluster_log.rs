//! The small cluster log of the Diagnostics screen (issue 639, PLT-20,
//! CLU-01): the in-memory named events with timestamps — link restored, link
//! lost, paired, pairing refused (with its reason word), unpaired and the
//! CLU-23 sync-state change — recorded by the cluster service and read newest
//! first. Two `ClusterService` nodes on `127.0.0.1:0`, discovery injected
//! instead of real mDNS, an injected clock; the scripted host steps the
//! keepalive silence by hand.

use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use sb_cluster::protocol::{Frame, HelloIntent};
use sb_cluster::test_support::StepClock;
use sb_cluster::transport::{TlsConn, generate_device_certificate};
use sb_cluster::trust::{der_to_pem, sha256_hex};
use sb_cluster::{ClusterConfig, ClusterService};
use sb_ports::{
    ApplyOutcome, ChangeOp, ClusterLogEntry, ClusterLogKind, ClusterPlatform,
    ClusterReplicationStorePort, ClusterServicePort, ClusterTransportKind, ClusterTrustStorePort,
    EntityKind, Hlc, KindDigest, LinkRecord, PeerAdvert, PeerCursor, PortError, RefusalReason,
    RepChange, ReplicatedRecord, ThisDevice, TrustedPeer, short_id,
};
use sb_testkit::{
    InMemoryClusterDiscovery, InMemoryClusterReplication, InMemoryClusterTrust, InMemorySecrets,
};

const DATA_VERSION: u32 = 40;
const ONE: &str = "00000000000000000000000000000011";
const TWO: &str = "00000000000000000000000000000012";

struct Node {
    service: ClusterService,
    discovery: InMemoryClusterDiscovery,
    id: String,
}

fn node_with(id: &str, name: &str, platform: ClusterPlatform) -> Node {
    node_with_clock(id, name, platform, Arc::new(StepClock::new(2_000_000)))
}

fn node_with_clock(id: &str, name: &str, platform: ClusterPlatform, clock: Arc<StepClock>) -> Node {
    node_with_store(
        id,
        name,
        platform,
        clock,
        Box::new(InMemoryClusterReplication::new()),
    )
}

fn node_with_store(
    id: &str,
    name: &str,
    platform: ClusterPlatform,
    clock: Arc<StepClock>,
    replication: Box<dyn ClusterReplicationStorePort + Send>,
) -> Node {
    let mut trust = InMemoryClusterTrust::new();
    trust
        .save_self_identity(&ThisDevice {
            id: id.to_string(),
            short_id: short_id(id),
            name: name.to_string(),
            platform,
            transport: ClusterTransportKind::Unknown,
        })
        .expect("the fixed identity is stored");
    let discovery = InMemoryClusterDiscovery::new();
    let config = ClusterConfig::new(name, platform, DATA_VERSION)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    let service = ClusterService::open(
        config,
        Box::new(trust),
        Box::new(InMemorySecrets::new()),
        Box::new(discovery.clone()),
        replication,
        clock.clone(),
    )
    .expect("cluster service opens on loopback");
    Node {
        service,
        discovery,
        id: id.to_string(),
    }
}

/// A store whose first step always fails (#764 Card 2): `seed_missing_meta`
/// answers `PortError::Store` with a sensitive-looking text that must never
/// reach the cluster log — only the closed `seed: store` word may.
struct SeedFailStore {
    inner: InMemoryClusterReplication,
}

impl ClusterReplicationStorePort for SeedFailStore {
    fn seed_missing_meta(&mut self, _device_id: &str) -> Result<u32, PortError> {
        Err(PortError::Store(
            "seed failed: SECRET PAYLOAD /home/phone/rides.db".to_string(),
        ))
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

impl Node {
    fn advert(&self) -> PeerAdvert {
        self.service.local_advert()
    }

    fn discover(&self, other: &Node) {
        self.discovery.inject(other.advert());
        other.discovery.inject(self.advert());
    }

    fn log(&self) -> Vec<ClusterLogEntry> {
        self.service.cluster_log()
    }

    fn has(&self, kind: ClusterLogKind) -> bool {
        self.log().iter().any(|entry| entry.kind == kind)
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
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn pair(host: &Node, joiner: &Node) -> String {
    host.discover(joiner);
    let host_id = host.id.clone();
    let code = host.service.start_pairing().pairing.expect("code").code;
    let state = joiner.service.pair_with_code(&host_id, &code);
    assert!(state.paired.iter().any(|peer| peer.device_id == host_id));
    assert!(
        wait_until(3_000, || { host.service.snapshot().link_of(&joiner.id).0 }),
        "the host link to the joiner is up"
    );
    host_id
}

/// PLT-20, CLU-01 (issue 639): a successful pairing records `paired` with the
/// captured device name on both sides, and the live link records
/// `linkRestored` newest first.
#[test]
fn plt20_clu01_pairing_logs_paired_and_link_restored_with_the_device_name() {
    let host = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let joiner = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    let host_id = pair(&host, &joiner);

    assert!(
        wait_until(3_000, || {
            host.log()
                .iter()
                .any(|entry| entry.kind == ClusterLogKind::LinkRestored)
                && joiner.has(ClusterLogKind::LinkRestored)
        }),
        "linkRestored is recorded once the link is observed: host={:?} joiner={:?}",
        host.log(),
        joiner.log()
    );
    let joiner_log = joiner.log();
    let paired = joiner_log
        .iter()
        .find(|entry| entry.kind == ClusterLogKind::Paired)
        .expect("the joiner recorded paired");
    assert_eq!(paired.device_name, "LP-XPS 15");
    assert_eq!(paired.state, None);
    assert_eq!(paired.reason, None);
    assert_eq!(paired.at_ms, 2_000_000);
    let host_log = host.log();
    let paired = host_log
        .iter()
        .find(|entry| entry.kind == ClusterLogKind::Paired)
        .expect("the host recorded paired");
    assert_eq!(paired.device_name, "Pixel 8");
    let restored = joiner_log
        .iter()
        .find(|entry| entry.kind == ClusterLogKind::LinkRestored)
        .expect("the joiner recorded linkRestored");
    assert_eq!(restored.device_name, "LP-XPS 15");
    assert_eq!(restored.at_ms, 2_000_000);
    let _ = host_id;
}

/// PLT-20, CLU-01 (issue 639): a pairing attempt the host refuses is recorded
/// as `pairingRefused` with the reason word and the device name.
#[test]
fn plt20_clu01_a_refused_pairing_is_logged_with_the_reason_word() {
    let host = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let joiner = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    host.discover(&joiner);
    // No pairing session is running on the host: the joiner is refused with
    // `not in the trust list`.
    let state = joiner.service.pair_with_code(&host.id, "123456");
    assert!(state.paired.is_empty());
    let log = joiner.log();
    let refused = log
        .iter()
        .find(|entry| entry.kind == ClusterLogKind::PairingRefused)
        .expect("the joiner recorded pairingRefused");
    assert_eq!(refused.device_name, "LP-XPS 15");
    assert_eq!(refused.reason.as_deref(), Some("not in the trust list"));
    assert_eq!(refused.state, None);
    assert!(!log.iter().any(|entry| entry.kind == ClusterLogKind::Paired));
}

/// Issue 780 Card D: a joiner dial that reaches no candidate records
/// `pairingRefused` with the dialled candidates in the reason — they are
/// diagnostics only, the contract word stays `unreachable`.
#[test]
fn issue780_a_failed_joiner_dial_names_the_dialled_candidates() {
    let joiner = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let dead_port = dead.local_addr().unwrap().port();
    drop(dead);
    joiner.discovery.inject(PeerAdvert {
        id: ONE.to_string(),
        name: "LP-XPS 15".to_string(),
        platform: ClusterPlatform::Laptop,
        proto_version: sb_ports::CLUSTER_PROTOCOL_VERSION,
        data_version: DATA_VERSION,
        port: dead_port,
        addresses: vec!["127.0.0.1".to_string()],
        transport: ClusterTransportKind::Unknown,
    });
    let state = joiner.service.pair_with_code(ONE, "123456");
    assert_eq!(
        state.pairing_outcome,
        Some(sb_ports::PairingOutcome::Failed {
            reason: sb_ports::PairingFailure::Unreachable
        }),
        "the contract word stays unreachable"
    );
    let refused = joiner
        .log()
        .into_iter()
        .find(|entry| entry.kind == ClusterLogKind::PairingRefused)
        .expect("the failed joiner dial is logged as pairingRefused");
    assert_eq!(refused.device_name, "LP-XPS 15");
    assert_eq!(refused.state, None);
    assert_eq!(
        refused.reason.as_deref(),
        Some(format!("unreachable via 127.0.0.1:{dead_port}").as_str()),
        "the pairingRefused reason names the dialled candidate"
    );
}

/// PLT-20, CLU-01 (issue 639): `cluster_unpair` records `unpaired` with the
/// device name the peer had while it was paired (a removed device keeps its
/// name), recorded before the link drops.
#[test]
fn plt20_clu01_unpairing_logs_unpaired_with_the_captured_device_name() {
    let host = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let joiner = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    let _host_id = pair(&host, &joiner);
    let after = host.service.unpair(&joiner.id);
    assert!(after.paired.is_empty(), "unpair removes the trust row");
    let log = host.log();
    let unpaired = log
        .iter()
        .find(|entry| entry.kind == ClusterLogKind::Unpaired)
        .expect("the host recorded unpaired");
    assert_eq!(unpaired.device_name, "Pixel 8");
    assert_eq!(unpaired.state, None);
    assert_eq!(unpaired.reason, None);
    // Newest first: the unpaired entry is the newest one.
    assert_eq!(log[0].kind, ClusterLogKind::Unpaired);
}

/// PLT-20, CLU-01, CLU-23 (issue 639): the debounced presence records
/// `linkLost` after the 5 s silence and `linkRestored` on the first answered
/// keepalive, and the sync-state word transition records `syncState` with the
/// CLU-23 word (`degraded` while lost, `syncing` again once restored) — the
/// first observation only seeds the word.
#[test]
fn plt20_clu01_link_lost_and_sync_state_transitions_are_logged() {
    let clock = Arc::new(StepClock::new(3_000_000));
    let peer_id = TWO;
    // The scripted host answers the rejoin with `Accepted` and then stays
    // silent until the test tells it to send one keepalive.
    let cert = generate_device_certificate("scripted-host").unwrap();
    let fingerprint = sha256_hex(&cert.cert_der);
    let pem = der_to_pem(&cert.cert_der);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (ping_tx, ping_rx) = mpsc::channel::<()>();
    let host = std::thread::spawn(move || {
        let Ok((tcp, _)) = listener.accept() else {
            return;
        };
        let Ok((mut conn, _der)) = TlsConn::accept(tcp, &cert.cert_der, &cert.key_der) else {
            return;
        };
        let Ok(Frame::Hello { intent, .. }) = conn.read_frame() else {
            return;
        };
        assert_eq!(intent, HelloIntent::Rejoin);
        let _ = conn.write_frame(&Frame::Accepted);
        while ping_rx.recv_timeout(Duration::from_secs(5)).is_ok() {
            if conn.write_frame(&Frame::Ping).is_err() {
                break;
            }
        }
        conn.shutdown();
    });

    let mut trust = InMemoryClusterTrust::new();
    trust
        .save_self_identity(&ThisDevice {
            id: ONE.to_string(),
            short_id: short_id(ONE),
            name: "LP-XPS 15".to_string(),
            platform: ClusterPlatform::Laptop,
            transport: ClusterTransportKind::Unknown,
        })
        .unwrap();
    trust
        .upsert_paired(&TrustedPeer {
            device_id: peer_id.to_string(),
            name: "Scripted".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: fingerprint.clone(),
            cert_pem: pem,
            paired_at_ms: 2_990_000,
        })
        .unwrap();
    let discovery = InMemoryClusterDiscovery::new();
    discovery.inject(PeerAdvert {
        id: peer_id.to_string(),
        name: "Scripted".to_string(),
        platform: ClusterPlatform::Phone,
        proto_version: sb_ports::CLUSTER_PROTOCOL_VERSION,
        data_version: DATA_VERSION,
        port,
        addresses: vec!["127.0.0.1".to_string()],
        transport: ClusterTransportKind::Unknown,
    });
    let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, DATA_VERSION)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    let node = ClusterService::open(
        config,
        Box::new(trust),
        Box::new(InMemorySecrets::new()),
        Box::new(discovery),
        Box::new(InMemoryClusterReplication::new()),
        clock.clone(),
    )
    .expect("the service opens on loopback");
    assert!(
        wait_until(3_000, || node.snapshot().link_of(peer_id).0),
        "the paired peer connects without a button"
    );
    assert!(
        wait_until(2_000, || {
            node.cluster_log()
                .iter()
                .any(|entry| entry.kind == ClusterLogKind::LinkRestored)
        }),
        "the live link is recorded as linkRestored"
    );
    // Issue 738: the first observation of a peer is logged too — the sync
    // sequence starts with the initial word (`degraded`, the peer is not
    // linked yet) and turns `syncing` once the link is up, never two identical
    // words in a row.
    let before: Vec<(String, Option<String>)> = node
        .cluster_log()
        .iter()
        .filter(|entry| entry.kind == ClusterLogKind::SyncState)
        .map(|entry| {
            (
                entry.state.clone().unwrap_or_default(),
                entry.reason.clone(),
            )
        })
        .collect();
    assert!(
        !before.is_empty(),
        "the first sync observation is logged: {before:?}"
    );
    assert!(
        before.windows(2).all(|pair| pair[0].0 != pair[1].0),
        "no sync word twice in a row: {before:?}"
    );
    let (first_word, first_reason) = before.last().expect("a sync entry");
    assert_eq!(first_word, "degraded");
    assert_eq!(
        first_reason.as_deref(),
        Some("no link, never converged"),
        "the first observation names its cause"
    );
    let (last_word, _) = before.first().expect("a sync entry");
    assert_eq!(last_word, "syncing", "the connected peer reads syncing");

    // 5 s without an answered keepalive: the link is lost and the sync word
    // turns `degraded`.
    clock.advance(6_000);
    let lost = node.snapshot();
    assert!(!lost.link_of(peer_id).0, "5 s of silence marks it lost");
    let log = node.cluster_log();
    let link_lost = log
        .iter()
        .find(|entry| entry.kind == ClusterLogKind::LinkLost)
        .expect("linkLost is recorded");
    assert_eq!(link_lost.device_name, "Scripted");
    assert_eq!(link_lost.at_ms, 3_006_000);
    // Issue 670 + 738: the link-lost entry names its cause and the age of the
    // peer's last frame (6 s of advanced silence).
    assert_eq!(
        link_lost.reason.as_deref(),
        Some("keepalive silence, last seen 6 s ago")
    );
    let degraded = log
        .iter()
        .find(|entry| entry.kind == ClusterLogKind::SyncState && entry.at_ms == 3_006_000)
        .expect("the sync-state change is recorded");
    assert_eq!(degraded.device_name, "Scripted");
    assert_eq!(degraded.state.as_deref(), Some("degraded"));
    assert_eq!(degraded.at_ms, 3_006_000);
    // Issue 730 + 738: the sync word names its cause — the link is gone, and
    // no convergence was seen yet.
    assert_eq!(degraded.reason.as_deref(), Some("no link, never converged"));

    // The first answered keepalive restores the link and the `syncing` word.
    let _ = ping_tx.send(());
    assert!(
        wait_until(2_000, || {
            let log = node.cluster_log();
            log.iter()
                .any(|entry| entry.kind == ClusterLogKind::LinkRestored && entry.at_ms == 3_006_000)
                && log.first().is_some_and(|entry| {
                    entry.kind == ClusterLogKind::SyncState
                        && entry.state.as_deref() == Some("syncing")
                        && entry
                            .reason
                            .as_deref()
                            .is_some_and(|reason| reason.starts_with("not converged"))
                        && entry.at_ms == 3_006_000
                })
        }),
        "restored link and syncing word are recorded: {:?}",
        node.cluster_log()
    );
    // Issue 670: the restore names where the link came from (the auto dial).
    let restored = node
        .cluster_log()
        .into_iter()
        .find(|entry| entry.kind == ClusterLogKind::LinkRestored)
        .expect("a linkRestored entry");
    assert_eq!(restored.reason.as_deref(), Some("dial"));
    let _ = ping_tx.send(());
    drop(ping_tx);
    host.join().unwrap();
}

/// Issue 730: a link installed over a live link replaces it silently for the
/// presence map — the cluster log records the replacement (`linkLost` with
/// reason `replaced`) so a rejoin over a live link is visible.
#[test]
fn issue730_replacing_a_live_link_records_link_lost_with_reason_replaced() {
    let host = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let joiner = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    let host_id = pair(&host, &joiner);
    assert!(
        !joiner.has(ClusterLogKind::LinkLost),
        "no link loss before the replacement: {:?}",
        joiner.log()
    );
    let _ = joiner.service.connect(&host_id);
    assert!(
        wait_until(3_000, || {
            joiner.log().iter().any(|entry| {
                entry.kind == ClusterLogKind::LinkLost
                    && entry.reason.as_deref() == Some("replaced")
            })
        }),
        "the replacement is recorded with its reason: {:?}",
        joiner.log()
    );
}

/// Issue 670: one node on loopback, paired with a scripted peer (trust row
/// pinned to the scripted certificate, discovery pointing at its listener).
/// The node dials the peer on its own; the script answers the accepted
/// connection after the `Rejoin` hello and the connection is shut down when
/// the script returns.
fn node_with_scripted_peer<F>(
    clock: Arc<StepClock>,
    script: F,
) -> (ClusterService, std::thread::JoinHandle<()>)
where
    F: FnOnce(&mut TlsConn) + Send + 'static,
{
    let cert = generate_device_certificate("scripted-peer").unwrap();
    let fingerprint = sha256_hex(&cert.cert_der);
    let pem = der_to_pem(&cert.cert_der);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let host = std::thread::spawn(move || {
        let Ok((tcp, _)) = listener.accept() else {
            return;
        };
        let Ok((mut conn, _der)) = TlsConn::accept(tcp, &cert.cert_der, &cert.key_der) else {
            return;
        };
        let Ok(Frame::Hello { intent, .. }) = conn.read_frame() else {
            return;
        };
        assert_eq!(intent, HelloIntent::Rejoin);
        script(&mut conn);
        conn.shutdown();
    });
    let mut trust = InMemoryClusterTrust::new();
    trust
        .save_self_identity(&ThisDevice {
            id: ONE.to_string(),
            short_id: short_id(ONE),
            name: "LP-XPS 15".to_string(),
            platform: ClusterPlatform::Laptop,
            transport: ClusterTransportKind::Unknown,
        })
        .unwrap();
    trust
        .upsert_paired(&TrustedPeer {
            device_id: TWO.to_string(),
            name: "Scripted".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: fingerprint,
            cert_pem: pem,
            paired_at_ms: 2_990_000,
        })
        .unwrap();
    let discovery = InMemoryClusterDiscovery::new();
    discovery.inject(PeerAdvert {
        id: TWO.to_string(),
        name: "Scripted".to_string(),
        platform: ClusterPlatform::Phone,
        proto_version: sb_ports::CLUSTER_PROTOCOL_VERSION,
        data_version: DATA_VERSION,
        port,
        addresses: vec!["127.0.0.1".to_string()],
        transport: ClusterTransportKind::Unknown,
    });
    let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, DATA_VERSION)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    let node = ClusterService::open(
        config,
        Box::new(trust),
        Box::new(InMemorySecrets::new()),
        Box::new(discovery),
        Box::new(InMemoryClusterReplication::new()),
        clock,
    )
    .expect("the service opens on loopback");
    (node, host)
}

/// Issue 670: a link the peer closes is recorded as `linkLost` with the cause
/// word `peer closed`; the restore names the dial as its origin.
#[test]
fn plt20_clu01_a_link_lost_names_the_peer_close() {
    let clock = Arc::new(StepClock::new(2_000_000));
    let (node, host) = node_with_scripted_peer(clock, |conn| {
        let _ = conn.write_frame(&Frame::Accepted);
        let _ = conn.write_frame(&Frame::Ping);
        std::thread::sleep(Duration::from_millis(60));
    });
    assert!(
        wait_until(3_000, || node.snapshot().link_of(TWO).0),
        "the scripted link is up"
    );
    assert!(
        wait_until(3_000, || {
            node.cluster_log().iter().any(|entry| {
                entry.kind == ClusterLogKind::LinkRestored
                    && entry.reason.as_deref() == Some("dial")
            })
        }),
        "the restore names the dial origin: {:?}",
        node.cluster_log()
    );
    host.join().unwrap();
    assert!(
        wait_until(3_000, || {
            node.cluster_log().iter().any(|entry| {
                entry.kind == ClusterLogKind::LinkLost
                    && entry.reason.as_deref() == Some("peer closed, last seen 0 ms ago")
            })
        }),
        "the link loss names the peer close: {:?}",
        node.cluster_log()
    );
}

/// Issue 670: a link a peer refuses is recorded as `linkLost` with the
/// refusal's reason word (`refused: <word>`).
#[test]
fn plt20_clu01_a_link_lost_names_the_refusal_word() {
    let clock = Arc::new(StepClock::new(2_000_000));
    let (node, host) = node_with_scripted_peer(clock, |conn| {
        let _ = conn.write_frame(&Frame::Accepted);
        let _ = conn.write_frame(&Frame::Ping);
        std::thread::sleep(Duration::from_millis(120));
        let _ = conn.write_frame(&Frame::Refuse {
            reason: RefusalReason::ProtocolVersion.word().to_string(),
        });
        std::thread::sleep(Duration::from_millis(120));
    });
    assert!(
        wait_until(3_000, || node.snapshot().link_of(TWO).0),
        "the scripted link is up"
    );
    host.join().unwrap();
    assert!(
        wait_until(3_000, || {
            node.cluster_log().iter().any(|entry| {
                entry.kind == ClusterLogKind::LinkLost
                    && entry.reason.as_deref()
                        == Some("refused: protocol version, last seen 0 ms ago")
            })
        }),
        "the link loss names the refusal word: {:?}",
        node.cluster_log()
    );
}

/// Issue 670: a link ended by an unreadable frame is recorded as `linkLost`
/// with the cause word `frame error`.
#[test]
fn plt20_clu01_a_link_lost_names_the_frame_error() {
    let clock = Arc::new(StepClock::new(2_000_000));
    let (node, host) = node_with_scripted_peer(clock, |conn| {
        let _ = conn.write_frame(&Frame::Accepted);
        let _ = conn.write_frame(&Frame::Ping);
        std::thread::sleep(Duration::from_millis(40));
        // A length prefix above the 4 KiB frame limit is undecodable.
        let _ = conn.write_plain(&[0xFF, 0xFF]);
        let _ = conn.flush_out();
        std::thread::sleep(Duration::from_millis(120));
    });
    assert!(
        wait_until(3_000, || node.snapshot().link_of(TWO).0),
        "the scripted link is up"
    );
    host.join().unwrap();
    assert!(
        wait_until(3_000, || {
            node.cluster_log().iter().any(|entry| {
                entry.kind == ClusterLogKind::LinkLost
                    && entry.reason.as_deref() == Some("frame error, last seen 0 ms ago")
            })
        }),
        "the link loss names the frame error: {:?}",
        node.cluster_log()
    );
}

/// Issue 670: a deliberate `disconnect` is recorded as `linkLost` with the
/// cause word `disconnect`.
#[test]
fn plt20_clu01_a_manual_disconnect_is_logged_as_the_link_lost_cause() {
    let host = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let joiner = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    let _host_id = pair(&host, &joiner);
    host.service.disconnect(&joiner.id);
    assert!(
        wait_until(3_000, || {
            host.log().iter().any(|entry| {
                entry.kind == ClusterLogKind::LinkLost
                    && entry.device_name == "Pixel 8"
                    && entry.reason.as_deref() == Some("disconnect, last seen 0 ms ago")
            })
        }),
        "the manual disconnect is the cause: {:?}",
        host.log()
    );
}

/// Issue 670: a dial that never starts or reaches nobody is recorded as
/// `dialFailed` with `not nearby` and `unreachable`.
#[test]
fn plt20_clu01_a_failed_dial_names_not_nearby_and_unreachable() {
    let clock = Arc::new(StepClock::new(2_000_000));
    let cert = generate_device_certificate("scripted-peer").unwrap();
    let mut trust = InMemoryClusterTrust::new();
    trust
        .save_self_identity(&ThisDevice {
            id: ONE.to_string(),
            short_id: short_id(ONE),
            name: "LP-XPS 15".to_string(),
            platform: ClusterPlatform::Laptop,
            transport: ClusterTransportKind::Unknown,
        })
        .unwrap();
    trust
        .upsert_paired(&TrustedPeer {
            device_id: TWO.to_string(),
            name: "Scripted".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: sha256_hex(&cert.cert_der),
            cert_pem: der_to_pem(&cert.cert_der),
            paired_at_ms: 2_990_000,
        })
        .unwrap();
    let discovery = InMemoryClusterDiscovery::new();
    let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, DATA_VERSION)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    let node = ClusterService::open(
        config,
        Box::new(trust),
        Box::new(InMemorySecrets::new()),
        Box::new(discovery.clone()),
        Box::new(InMemoryClusterReplication::new()),
        clock,
    )
    .expect("the service opens on loopback");
    // No advert of the paired peer: the command fails and says why.
    let _ = node.connect(TWO);
    assert!(
        wait_until(2_000, || {
            node.cluster_log().iter().any(|entry| {
                entry.kind == ClusterLogKind::DialFailed
                    && entry.device_name == "Scripted"
                    && entry.reason.as_deref() == Some("not nearby, attempt 1")
            })
        }),
        "a dial without an advert is named: {:?}",
        node.cluster_log()
    );
    // An advert whose port answers nothing: the dial is unreachable.
    let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let dead_port = dead.local_addr().unwrap().port();
    drop(dead);
    discovery.inject(PeerAdvert {
        id: TWO.to_string(),
        name: "Scripted".to_string(),
        platform: ClusterPlatform::Phone,
        proto_version: sb_ports::CLUSTER_PROTOCOL_VERSION,
        data_version: DATA_VERSION,
        port: dead_port,
        addresses: vec!["127.0.0.1".to_string()],
        transport: ClusterTransportKind::Unknown,
    });
    assert!(
        wait_until(10_000, || {
            node.cluster_log().iter().any(|entry| {
                entry.kind == ClusterLogKind::DialFailed
                    && entry.reason.as_deref()
                        == Some(&format!("unreachable via 127.0.0.1:{dead_port}, attempt 1"))
            })
        }),
        "the unreachable dial names its attempt and the dialled candidates: {:?}",
        node.cluster_log()
    );
    // Issue 781: the failure ring carries the dial failure with its candidates.
    let recorded = sb_ports::failure_snapshot();
    let expected_candidate = format!("127.0.0.1:{dead_port}");
    assert!(
        recorded.iter().any(|entry| {
            entry.scope == sb_ports::FailureScope::Cluster
                && entry.operation == sb_ports::FailureOperation::Dial
                && entry.error_class == "unreachable"
                && entry.entity_kind == "device"
                && entry.entity_id == TWO
                && entry.detail.contains(&expected_candidate)
        }),
        "the dial failure is in the ring with its candidate: {recorded:?}"
    );
    assert!(
        recorded.iter().any(|entry| {
            entry.scope == sb_ports::FailureScope::Cluster
                && entry.operation == sb_ports::FailureOperation::Dial
                && entry.error_class == "unknown"
                && entry.entity_id == TWO
                && entry.detail.starts_with("not nearby")
        }),
        "the not-nearby dial is in the ring: {recorded:?}"
    );
    // Issue 738: the next redial pass counts on.
    assert!(
        wait_until(10_000, || {
            node.cluster_log().iter().any(|entry| {
                entry.kind == ClusterLogKind::DialFailed
                    && entry.reason.as_deref()
                        == Some(&format!("unreachable via 127.0.0.1:{dead_port}, attempt 2"))
            })
        }),
        "the failed redial counts its attempts: {:?}",
        node.cluster_log()
    );
}

/// Issue 764 (Card 4): the outbound redial prefers the peer's last working
/// address (the source address of the accepted inbound link) over a stale
/// discovery advert. The host's advert the phone sees names a dead port;
/// the recorded last working address still answers, so the rejoin installs
/// a link and the phone logs no `dialFailed · unreachable` line.
#[test]
fn issue764_outbound_redial_prefers_the_last_working_address() {
    let host = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let joiner = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    pair(&host, &joiner);
    let host_id = host.id.clone();
    assert!(joiner.service.snapshot().link_of(&host_id).0);

    // The host's advert the phone now sees names a dead port (the stale
    // address of another interface).
    let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let dead_port = dead.local_addr().unwrap().port();
    drop(dead);
    let mut stale = host.advert();
    stale.port = dead_port;
    joiner.discovery.inject(stale);

    // The phone drops the link itself and dials again through the stale
    // advert: the last working address answers, the stale one is never
    // logged as a failure.
    joiner.service.disconnect(&host_id);
    assert!(
        wait_until(3_000, || !joiner.service.snapshot().link_of(&host_id).0),
        "the joiner dropped its link"
    );
    joiner.service.connect(&host_id);
    assert!(
        wait_until(5_000, || {
            joiner.service.snapshot().link_of(&host_id).0
                && joiner.log().iter().any(|entry| {
                    entry.kind == ClusterLogKind::LinkRestored
                        && entry.reason.as_deref() == Some("dial")
                })
        }),
        "the redial reached the host at its last working address: {:?}",
        joiner.log()
    );
    assert!(
        !joiner
            .log()
            .iter()
            .any(|entry| entry.kind == ClusterLogKind::DialFailed),
        "no dialFailed line for the stale advert: {:?}",
        joiner.log()
    );
}

/// Issue 670: a dial a peer answers with `Refuse` is recorded as `dialFailed`
/// with the refusal's reason word (`refused: <word>`).
#[test]
fn plt20_clu01_a_failed_dial_names_the_refusal_word() {
    let clock = Arc::new(StepClock::new(2_000_000));
    let cert = generate_device_certificate("scripted-peer").unwrap();
    let fingerprint = sha256_hex(&cert.cert_der);
    let pem = der_to_pem(&cert.cert_der);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let host = std::thread::spawn(move || {
        let Ok((tcp, _)) = listener.accept() else {
            return;
        };
        let Ok((mut conn, _der)) = TlsConn::accept(tcp, &cert.cert_der, &cert.key_der) else {
            return;
        };
        if let Ok(Frame::Hello {
            intent: HelloIntent::Rejoin,
            ..
        }) = conn.read_frame()
        {
            let _ = conn.write_frame(&Frame::Refuse {
                reason: RefusalReason::NotInTrustList.word().to_string(),
            });
        }
        std::thread::sleep(Duration::from_millis(80));
        conn.shutdown();
    });
    let mut trust = InMemoryClusterTrust::new();
    trust
        .save_self_identity(&ThisDevice {
            id: ONE.to_string(),
            short_id: short_id(ONE),
            name: "LP-XPS 15".to_string(),
            platform: ClusterPlatform::Laptop,
            transport: ClusterTransportKind::Unknown,
        })
        .unwrap();
    trust
        .upsert_paired(&TrustedPeer {
            device_id: TWO.to_string(),
            name: "Scripted".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: fingerprint,
            cert_pem: pem,
            paired_at_ms: 2_990_000,
        })
        .unwrap();
    let discovery = InMemoryClusterDiscovery::new();
    discovery.inject(PeerAdvert {
        id: TWO.to_string(),
        name: "Scripted".to_string(),
        platform: ClusterPlatform::Phone,
        proto_version: sb_ports::CLUSTER_PROTOCOL_VERSION,
        data_version: DATA_VERSION,
        port,
        addresses: vec!["127.0.0.1".to_string()],
        transport: ClusterTransportKind::Unknown,
    });
    let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, DATA_VERSION)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    let node = ClusterService::open(
        config,
        Box::new(trust),
        Box::new(InMemorySecrets::new()),
        Box::new(discovery),
        Box::new(InMemoryClusterReplication::new()),
        clock,
    )
    .expect("the service opens on loopback");
    assert!(
        wait_until(5_000, || {
            node.cluster_log().iter().any(|entry| {
                entry.kind == ClusterLogKind::DialFailed
                    && entry.reason.as_deref() == Some("refused: not in the trust list, attempt 1")
            })
        }),
        "the refused dial is named: {:?}",
        node.cluster_log()
    );
    host.join().unwrap();
}

/// Issue 670: a peer whose `SessHello` carries another session sub-version is
/// refused with the version word — `joinRefused` with the refusal word and a
/// `linkLost` with `refused: protocol version`.
#[cfg(feature = "session")]
#[test]
fn plt20_clu01_a_join_refusal_names_the_version_word() {
    let clock = Arc::new(StepClock::new(2_000_000));
    let (node, host) = node_with_scripted_peer(clock, |conn| {
        let _ = conn.write_frame(&Frame::Accepted);
        let _ = conn.write_frame(&Frame::Ping);
        let _ = conn.write_frame(&Frame::SessHello {
            sess: 99,
            session_id: "ab".repeat(16),
        });
        std::thread::sleep(Duration::from_millis(120));
    });
    assert!(
        wait_until(3_000, || node.snapshot().link_of(TWO).0),
        "the scripted link is up"
    );
    assert!(
        wait_until(3_000, || {
            let log = node.cluster_log();
            log.iter().any(|entry| {
                entry.kind == ClusterLogKind::JoinRefused
                    && entry.device_name == "Scripted"
                    && entry.reason.as_deref() == Some("protocol version")
            }) && log.iter().any(|entry| {
                entry.kind == ClusterLogKind::LinkLost
                    && entry.reason.as_deref()
                        == Some("refused: protocol version, last seen 0 ms ago")
            })
        }),
        "the join refusal and the link loss name the version word: {:?}",
        node.cluster_log()
    );
    host.join().unwrap();
}

/// Issue 670: the session lifecycle is logged — the creator records
/// `sessionFormed`, the joiner `sessionAdopted` (it adopted the smaller
/// peer's session id), and both record `leaderChanged` with the basis word.
#[cfg(feature = "session")]
#[test]
fn plt20_clu01_the_session_lifecycle_is_logged_formed_adopted_and_leader_changed() {
    let host = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let joiner = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    let _host_id = pair(&host, &joiner);
    assert!(
        wait_until(15_000, || {
            let host_log = host.log();
            let joiner_log = joiner.log();
            host_log.iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionFormed && entry.device_name == "LP-XPS 15"
            }) && joiner_log.iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionAdopted && entry.device_name == "LP-XPS 15"
            }) && host_log.iter().any(|entry| {
                entry.kind == ClusterLogKind::LeaderChanged
                    && entry.device_name == "LP-XPS 15"
                    && entry.reason.as_deref() == Some("weight_election")
            }) && joiner_log.iter().any(|entry| {
                entry.kind == ClusterLogKind::LeaderChanged
                    && entry.device_name == "LP-XPS 15"
                    && entry.reason.as_deref() == Some("weight_election")
            })
        }),
        "the session lifecycle is logged: host={:?} joiner={:?}",
        host.log(),
        joiner.log()
    );
}

/// Issue 738: opening a pairing window is a `pairingStarted` entry of this
/// device, and every wrong code is a `pairingCodeRejected` entry carrying the
/// remaining attempts (never the code itself) — down to zero on the tenth.
#[test]
fn issue738_pairing_started_and_a_wrong_code_are_logged() {
    let host = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let joiner = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    host.discover(&joiner);
    let host_id = host.id.clone();
    let code = host
        .service
        .start_pairing()
        .pairing
        .expect("the host shows a code")
        .code;
    let started = host
        .log()
        .into_iter()
        .find(|entry| entry.kind == ClusterLogKind::PairingStarted)
        .expect("the opened window is logged");
    assert_eq!(started.device_name, "LP-XPS 15");
    assert_eq!(started.state, None);
    assert_eq!(started.reason, None);
    let wrong = if code == "000000" { "111111" } else { "000000" };
    let state = joiner.service.pair_with_code(&host_id, wrong);
    assert_eq!(
        state.pairing_outcome,
        Some(sb_ports::PairingOutcome::WrongCode { attempts_left: 9 }),
        "the first wrong code leaves nine attempts"
    );
    assert!(
        wait_until(2_000, || {
            host.log().iter().any(|entry| {
                entry.kind == ClusterLogKind::PairingCodeRejected
                    && entry.device_name == "Pixel 8"
                    && entry.state.is_none()
                    && entry.reason.as_deref() == Some("wrong code, 9 attempts left")
            })
        }),
        "the host logs the rejected code: {:?}",
        host.log()
    );
    assert!(
        joiner.log().iter().any(|entry| {
            entry.kind == ClusterLogKind::PairingCodeRejected
                && entry.device_name == "LP-XPS 15"
                && entry.reason.as_deref() == Some("wrong code, 9 attempts left")
        }),
        "the joiner logs the rejected code: {:?}",
        joiner.log()
    );
    // The wrong code counts down to one remaining attempt; the tenth wrong
    // code closes the window (`PairingOutcome::wrong_code(0)` is the existing
    // contract's `Cancelled`, so both sides log `pairingRefused` with
    // `code cancelled`).
    for attempts_left in (1..=8u8).rev() {
        let state = joiner.service.pair_with_code(&host_id, wrong);
        assert_eq!(
            state.pairing_outcome,
            Some(sb_ports::PairingOutcome::WrongCode { attempts_left }),
            "each wrong code counts down"
        );
    }
    let last = joiner.service.pair_with_code(&host_id, wrong);
    assert_eq!(
        last.pairing_outcome,
        Some(sb_ports::PairingOutcome::Cancelled),
        "the tenth wrong code cancels the window"
    );
    assert!(
        wait_until(2_000, || {
            host.log().iter().any(|entry| {
                entry.kind == ClusterLogKind::PairingRefused
                    && entry.device_name == "Pixel 8"
                    && entry.reason.as_deref() == Some("code cancelled")
            })
        }),
        "the host logs the cancelled window: {:?}",
        host.log()
    );
    assert!(
        joiner.log().iter().any(|entry| {
            entry.kind == ClusterLogKind::PairingRefused
                && entry.device_name == "LP-XPS 15"
                && entry.reason.as_deref() == Some("code cancelled")
        }),
        "the joiner logs the cancelled window: {:?}",
        joiner.log()
    );
}

/// Issue 738: cancelling a pairing window records `pairingRefused` with this
/// device's name and the reason of the stored outcome — `code cancelled`
/// inside the 120 s window, `code expired` after it.
#[test]
fn issue738_a_cancelled_or_expired_pairing_window_is_logged() {
    let clock = Arc::new(StepClock::new(2_000_000));
    let host = node_with_clock(ONE, "LP-XPS 15", ClusterPlatform::Laptop, clock.clone());
    host.service.start_pairing();
    host.service.cancel_pairing();
    let cancelled = host
        .log()
        .into_iter()
        .find(|entry| {
            entry.kind == ClusterLogKind::PairingRefused
                && entry.reason.as_deref() == Some("code cancelled")
        })
        .expect("a cancelled pairing is logged");
    assert_eq!(cancelled.device_name, "LP-XPS 15");
    assert_eq!(cancelled.state, None);
    host.service.start_pairing();
    let started = host
        .log()
        .into_iter()
        .filter(|entry| entry.kind == ClusterLogKind::PairingStarted)
        .count();
    assert_eq!(started, 2, "a second opened window is logged too");
    clock.advance(121_000);
    host.service.cancel_pairing();
    let expired = host
        .log()
        .into_iter()
        .find(|entry| {
            entry.kind == ClusterLogKind::PairingRefused
                && entry.reason.as_deref() == Some("code expired")
        })
        .expect("an expired pairing window is logged");
    assert_eq!(expired.device_name, "LP-XPS 15");
}

/// Issue 764 Card 2: a lane that fails in `begin()` names its cause in the
/// cluster log — a `syncState` `error` line carries the bounded, payload-free
/// step word (`seed: store`) and never the store error text.
#[test]
fn issue764_a_seed_failing_store_logs_sync_state_error_naming_the_step() {
    let host = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let joiner = node_with_store(
        TWO,
        "Pixel 8",
        ClusterPlatform::Phone,
        Arc::new(StepClock::new(2_000_000)),
        Box::new(SeedFailStore {
            inner: InMemoryClusterReplication::new(),
        }),
    );
    let _ = pair(&host, &joiner);
    assert!(
        wait_until(3_000, || {
            joiner.log().iter().any(|entry| {
                entry.kind == ClusterLogKind::SyncState
                    && entry.state.as_deref() == Some("error")
                    && entry
                        .reason
                        .as_deref()
                        .is_some_and(|reason| reason.contains("seed: store"))
            })
        }),
        "a syncState error line names the failing seed step: {:?}",
        joiner.log()
    );
    let log = joiner.log();
    let failed = log
        .iter()
        .find(|entry| {
            entry.kind == ClusterLogKind::SyncState && entry.state.as_deref() == Some("error")
        })
        .expect("the blocked syncState entry exists");
    assert_eq!(failed.device_name, "LP-XPS 15");
    assert_eq!(
        failed.reason.as_deref(),
        Some("blocked: seed: store, never converged")
    );
    for entry in &log {
        if let Some(reason) = &entry.reason {
            assert!(
                !reason.contains("SECRET PAYLOAD") && !reason.contains("rides.db"),
                "store error text never reaches the cluster log: {reason}"
            );
        }
    }
}
