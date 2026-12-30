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
    ClusterLogEntry, ClusterLogKind, ClusterPlatform, ClusterServicePort, ClusterTransportKind,
    ClusterTrustStorePort, PeerAdvert, ThisDevice, TrustedPeer, short_id,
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
    let clock = Arc::new(StepClock::new(2_000_000));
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
        Box::new(InMemoryClusterReplication::new()),
        clock.clone(),
    )
    .expect("cluster service opens on loopback");
    Node {
        service,
        discovery,
        id: id.to_string(),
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
    // Before the silence the only sync word ever recorded is `syncing`: the
    // first observation only seeds the word (a startup snapshot may seed
    // `degraded` and then record the one `syncing` transition on connect).
    let before: Vec<String> = node
        .cluster_log()
        .iter()
        .filter(|entry| entry.kind == ClusterLogKind::SyncState)
        .filter_map(|entry| entry.state.clone())
        .collect();
    assert!(
        before.iter().all(|word| word == "syncing"),
        "no sync transition before the silence: {before:?}"
    );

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
    let degraded = log
        .iter()
        .find(|entry| entry.kind == ClusterLogKind::SyncState && entry.at_ms == 3_006_000)
        .expect("the sync-state change is recorded");
    assert_eq!(degraded.device_name, "Scripted");
    assert_eq!(degraded.state.as_deref(), Some("degraded"));
    assert_eq!(degraded.at_ms, 3_006_000);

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
                        && entry.at_ms == 3_006_000
                })
        }),
        "restored link and syncing word are recorded: {:?}",
        node.cluster_log()
    );
    let _ = ping_tx.send(());
    drop(ping_tx);
    host.join().unwrap();
}
