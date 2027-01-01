//! Two-node link scenarios of the cluster screen (CLU-01, CLU-04, CLU-19
//! amended 2026-12-30, issue 633): the automatic connect and redial of a
//! paired peer, the manual-disconnect block, the debounced presence across a
//! single missed keepalive window and the three-bar link level on the
//! snapshot.
//!
//! Two `ClusterService` nodes on `127.0.0.1:0`, discovery injected instead of
//! real mDNS, an injected clock; the scripted host speaks the real TLS
//! handshake so the keepalive silence can be stepped by hand.

use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use sb_cluster::protocol::{Frame, FrameReader, HelloIntent, encode_frame};
use sb_cluster::test_support::StepClock;
use sb_cluster::transport::{TlsConn, generate_device_certificate};
use sb_cluster::trust::{der_to_pem, sha256_hex};
use sb_cluster::{ClusterConfig, ClusterService};
use sb_ports::{
    CLUSTER_IDENTITY_KEY_REF, ClockPort, ClusterPlatform, ClusterServicePort, ClusterTransportKind,
    ClusterTrustStorePort, EntityKind, Hlc, PeerAdvert, REP_VERSION, SecretPort, ThisDevice,
    TrustedPeer, short_id,
};
use sb_testkit::{
    InMemoryClusterDiscovery, InMemoryClusterReplication, InMemoryClusterTrust, InMemorySecrets,
};

const DATA_VERSION: u32 = 40;
const ONE: &str = "00000000000000000000000000000011";
const TWO: &str = "00000000000000000000000000000012";

struct Node {
    service: ClusterService,
    trust: InMemoryClusterTrust,
    discovery: InMemoryClusterDiscovery,
    secrets: InMemorySecrets,
    clock: Arc<StepClock>,
    id: String,
    name: String,
    platform: ClusterPlatform,
}

fn open_node(
    id: &str,
    name: &str,
    platform: ClusterPlatform,
    clock: Arc<StepClock>,
    trust: InMemoryClusterTrust,
    discovery: InMemoryClusterDiscovery,
    secrets: InMemorySecrets,
) -> Node {
    let config = ClusterConfig::new(name, platform, DATA_VERSION)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    let service = ClusterService::open(
        config,
        Box::new(trust.clone()),
        Box::new(secrets.clone()),
        Box::new(discovery.clone()),
        Box::new(InMemoryClusterReplication::new()),
        clock.clone(),
    )
    .expect("cluster service opens on loopback");
    Node {
        service,
        trust,
        discovery,
        secrets,
        clock,
        id: id.to_string(),
        name: name.to_string(),
        platform,
    }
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
    open_node(
        id,
        name,
        platform,
        clock,
        trust,
        InMemoryClusterDiscovery::new(),
        InMemorySecrets::new(),
    )
}

impl Node {
    fn device_id(&self) -> String {
        self.service.snapshot().this_device.id
    }

    fn advert(&self) -> PeerAdvert {
        self.service.local_advert()
    }

    fn discover(&self, other: &Node) {
        self.discovery.inject(other.advert());
        other.discovery.inject(self.advert());
    }

    /// Reopen this node's service on the same trust store and keystore (a
    /// process restart or a reopened connection attempt): identity and
    /// pairing survive, the links do not.
    fn reopen(self) -> Node {
        let Node {
            service,
            trust,
            discovery,
            secrets,
            clock,
            id,
            name,
            platform,
        } = self;
        drop(service);
        let mut fresh_secrets = InMemorySecrets::new();
        if let Ok(Some(secret)) = secrets.read(CLUSTER_IDENTITY_KEY_REF) {
            fresh_secrets
                .store(CLUSTER_IDENTITY_KEY_REF, &secret)
                .expect("the identity key copies");
        }
        open_node(&id, &name, platform, clock, trust, discovery, fresh_secrets)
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

fn pair(host: &Node, joiner: &Node) {
    host.discover(joiner);
    let host_id = host.device_id();
    let code = host.service.start_pairing().pairing.expect("code").code;
    let state = joiner.service.pair_with_code(&host_id, &code);
    assert!(state.paired.iter().any(|peer| peer.device_id == host_id));
    assert!(
        wait_until(3_000, || {
            host.device_id() == host_id && host.service.snapshot().link_of(&joiner.device_id()).0
        }),
        "the host link to the joiner is up"
    );
}

/// CLU-01 (issue 633): a paired peer that is reachable on the local network
/// connects without a `connect` call, and a dropped link is redialled by the
/// core within the bounded backoff — the one reconnect of the 5 min window
/// keeps the three-bar level below 3 (CLU-04).
#[test]
fn clu01_a_paired_peer_connects_without_a_button_and_redials_after_a_drop() {
    let host = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let joiner = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    assert!(host.service.snapshot().link_of(&joiner_id).0);

    // Drop the joiner's service: its links and its listener go with it, the
    // host sees the connection close and loses the link.
    let joiner = joiner.reopen();
    assert!(
        wait_until(3_000, || !host.service.snapshot().link_of(&joiner_id).0),
        "the host sees the dropped link"
    );
    // The joiner is back on the network under a new listener port; the host
    // has its advert. No `connect` is called anywhere: the redial driver
    // establishes the link again on its own.
    host.discovery.inject(joiner.advert());
    assert!(
        wait_until(8_000, || {
            host.service.snapshot().link_of(&joiner_id).0
                && joiner.service.snapshot().link_of(&host_id).0
        }),
        "the core redials the dropped peer: host={:?} joiner={:?}",
        host.service.snapshot().links,
        joiner.service.snapshot().links
    );
    // After one reconnect the level is capped at 2 (CLU-04: 3 needs no
    // reconnect in the last 5 min), and never below the live-link floor of 1.
    assert!(
        wait_until(4_000, || {
            let level = host.service.snapshot().link_level_of(&joiner_id);
            (1..=2).contains(&level)
        }),
        "one reconnect keeps the level between 1 and 2: {}",
        host.service.snapshot().link_level_of(&joiner_id)
    );
}

/// Issue 698 (NFR-55 exception): the internal link diagnostics carry this
/// device's identity and one measurement per linked peer with the same
/// three-bar level the snapshot shows and the raw window behind it.
#[test]
fn issue698_link_diagnostics_lists_the_linked_peer_measurements() {
    let host = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let joiner = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    assert!(
        wait_until(5_000, || host
            .service
            .link_diagnostics()
            .links
            .contains_key(&joiner_id)),
        "the host publishes a link measurement for the paired peer"
    );
    let diagnostics = host.service.link_diagnostics();
    assert_eq!(diagnostics.device_id, host_id);
    assert_eq!(diagnostics.device_name, "LP-XPS 15");
    let link = &diagnostics.links[&joiner_id];
    assert_eq!(link.peer_name, "Pixel 8");
    assert_eq!(
        link.link_level,
        host.service.snapshot().link_level_of(&joiner_id),
        "the measurement carries the same three-bar level as the snapshot"
    );
    assert!(
        (1..=3).contains(&link.link_level),
        "a live link shows a level: {}",
        link.link_level
    );
    assert!(
        link.window.answered <= link.window.total,
        "answers never exceed the probes of the window"
    );
    if let Some(window) = diagnostics.reach_window {
        assert!(window.answered <= window.total);
    }
}

/// CLU-01 / CLU-19 amendment / NFR-53 (issue 633): a single missed keepalive
/// window (3 s of silence, the old 3 s timeout) does not flip the presented
/// presence, the link level or the row's state word; 5 s without an answered
/// keepalive turns the link lost (level 0), and the first answered keepalive
/// connects it again at once.
#[test]
fn clu01_a_single_missed_keepalive_window_keeps_presence_level_and_state() {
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
    let node = open_node(
        ONE,
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        clock.clone(),
        trust,
        discovery,
        InMemorySecrets::new(),
    );
    assert!(
        wait_until(3_000, || node.service.snapshot().link_of(peer_id).0),
        "the paired peer connects without a button"
    );
    let before = node.service.snapshot();
    assert!(before.link_of(peer_id).0);
    let level_before = before.link_level_of(peer_id);
    assert!(
        (1..=3).contains(&level_before),
        "a live link shows a level: {level_before}"
    );
    let state_before = sb_app_state_word(&node, peer_id);
    assert_eq!(state_before, "syncing");

    // One missed keepalive window: 3 s of silence is inside the 5 s rule.
    clock.advance(3_000);
    let missed = node.service.snapshot();
    assert!(
        missed.link_of(peer_id).0,
        "3 s without a keepalive must not flip the presence"
    );
    assert_eq!(
        missed.link_level_of(peer_id),
        level_before,
        "the debounced level does not move on a single missed window"
    );
    assert_eq!(
        sb_app_state_word(&node, peer_id),
        state_before,
        "the row's state word does not flip on a single missed window"
    );

    // 5 s without an answered keepalive: lost, level 0, degraded.
    clock.advance(2_000);
    let lost = node.service.snapshot();
    assert!(
        !lost.link_of(peer_id).0,
        "5 s of silence marks the link lost"
    );
    assert_eq!(lost.link_level_of(peer_id), 0);
    assert_eq!(sb_app_state_word(&node, peer_id), "degraded");

    // The first answered keepalive connects the link again at once.
    let _ = ping_tx.send(());
    assert!(
        wait_until(2_000, || {
            let snapshot = node.service.snapshot();
            snapshot.link_of(peer_id).0 && snapshot.link_level_of(peer_id) >= 1
        }),
        "the first answered keepalive restores presence and the level"
    );
    let _ = ping_tx.send(());
    drop(ping_tx);
    host.join().unwrap();
}

/// The state word as the DTO would carry it, derived through the same
/// snapshot fields the `sb-app` view reads (the mapping matrix itself is
/// tested in `sb-app` and `sb-ipc`).
fn sb_app_state_word(node: &Node, peer_id: &str) -> &'static str {
    let snapshot = node.service.snapshot();
    let connected = snapshot.link_of(peer_id).0;
    let replication = snapshot.replication_of(peer_id);
    let blocked = replication.is_some_and(|r| r.state == sb_ports::ReplicationState::Blocked);
    let stale = replication.is_some_and(|r| r.state == sb_ports::ReplicationState::Stale);
    let pending = replication
        .is_some_and(|r| r.state == sb_ports::ReplicationState::Pending || r.pending_count > 0);
    if blocked {
        "error"
    } else if !connected || stale {
        "degraded"
    } else if pending {
        "syncing"
    } else {
        "synced"
    }
}

/// CLU-01 (issue 633): `cluster_disconnect` is a deliberate block — the
/// blocked peer is not dialled by the automatic connect, even though it is
/// paired and on the network; `cluster_connect` clears the block and dials
/// again.
#[test]
fn clu01_a_manual_disconnect_blocks_auto_connect_and_connect_clears_the_block() {
    let peer_id = TWO;
    let cert = generate_device_certificate("scripted-host").unwrap();
    let fingerprint = sha256_hex(&cert.cert_der);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepted = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let accepted_reader = accepted.clone();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_thread = stop.clone();
    let host = std::thread::spawn(move || {
        while !stop_thread.load(std::sync::atomic::Ordering::SeqCst) {
            match listener.accept() {
                Ok((tcp, _)) => {
                    accepted_reader.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    drop(tcp);
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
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
            cert_pem: der_to_pem(&cert.cert_der),
            paired_at_ms: 2_990_000,
        })
        .unwrap();
    let discovery = InMemoryClusterDiscovery::new();
    let peer_advert = PeerAdvert {
        id: peer_id.to_string(),
        name: "Scripted".to_string(),
        platform: ClusterPlatform::Phone,
        proto_version: sb_ports::CLUSTER_PROTOCOL_VERSION,
        data_version: DATA_VERSION,
        port,
        addresses: vec!["127.0.0.1".to_string()],
        transport: ClusterTransportKind::Unknown,
    };
    // The advert is injected only after the deliberate disconnect below: no
    // startup dial can race the block (the driver dials right at open).
    let node = open_node(
        ONE,
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        Arc::new(StepClock::new(4_000_000)),
        trust,
        discovery.clone(),
        InMemorySecrets::new(),
    );
    // A deliberate disconnect before the peer is on the network blocks it.
    let state = node.service.disconnect(peer_id);
    assert!(!state.link_of(peer_id).0);
    discovery.inject(peer_advert);
    std::thread::sleep(Duration::from_millis(2_400));
    assert_eq!(
        accepted.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "a manually disconnected peer is not dialled by the automatic connect"
    );

    // `connect` clears the block: the command dials the peer again.
    let _ = node.service.connect(peer_id);
    assert!(
        wait_until(3_000, || {
            accepted.load(std::sync::atomic::Ordering::SeqCst) >= 1
        }),
        "the block is cleared and the peer is dialled"
    );
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    host.join().unwrap();
}

/// CLU-19 amendment (issue 633): the snapshot carries the three-bar level on
/// every live paired link (1–3) and 0 without a link — the fields the DTO
/// then carries as `linkLevel`.
#[test]
fn clu19_the_snapshot_carries_the_link_level_of_a_live_link() {
    let host = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let joiner = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    pair(&host, &joiner);
    let joiner_id = joiner.device_id();
    let host_id = host.device_id();
    assert!(
        wait_until(4_000, || {
            let level = host.service.snapshot().link_level_of(&joiner_id);
            let other = joiner.service.snapshot().link_level_of(&host_id);
            (1..=3).contains(&level) && (1..=3).contains(&other)
        }),
        "both sides read a live level: {} / {}",
        host.service.snapshot().link_level_of(&joiner_id),
        joiner.service.snapshot().link_level_of(&host_id)
    );
    assert_eq!(
        host.service.snapshot().link_level_of("not-a-peer"),
        0,
        "a device without a link has level 0"
    );
}

/// A clock that advances with wall time (issue 669): the debounced presence
/// must age out for real when no keepalive arrives, unlike a `StepClock`.
struct WallClock {
    epoch_ms: u64,
    start: Instant,
}

impl WallClock {
    fn new() -> Self {
        Self {
            epoch_ms: 1_700_000_000_000,
            start: Instant::now(),
        }
    }
}

impl ClockPort for WallClock {
    fn epoch_millis(&self) -> u64 {
        self.epoch_ms + self.start.elapsed().as_millis() as u64
    }

    fn monotonic_millis(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
}

/// Send one frame on the scripted peer without `Stream::write`'s read
/// coupling: feeding plaintext and flushing are separate steps, so a backlog
/// of undrained frames on the peer's reader never blocks its keepalive.
fn peer_send(conn: &mut TlsConn, frame: &Frame) {
    let Ok(bytes) = encode_frame(frame) else {
        return;
    };
    let mut offset = 0;
    let deadline = Instant::now() + Duration::from_secs(2);
    while offset < bytes.len() && Instant::now() < deadline {
        match conn.write_plain(&bytes[offset..]) {
            Ok(written) => offset += written,
            Err(_) => return,
        }
        if let Err(error) = conn.flush_out()
            && error.kind() != std::io::ErrorKind::WouldBlock
            && error.kind() != std::io::ErrorKind::TimedOut
        {
            return;
        }
        if offset < bytes.len() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let _ = conn.flush_out();
}

/// A scripted peer that answers the rejoin, sends its 1 s keepalive and
/// drains the node's catch-up one frame per 10 ms (issue 669): the node's
/// socket window fills while the pending set is still being pushed.
fn slow_draining_peer(
    tcp: std::net::TcpStream,
    cert_der: &[u8],
    key_der: &[u8],
    pings_seen: Arc<std::sync::atomic::AtomicUsize>,
) {
    let Ok((mut conn, _)) = TlsConn::accept(tcp, cert_der, key_der) else {
        return;
    };
    let Ok(Frame::Hello { intent, .. }) = conn.read_frame() else {
        return;
    };
    assert_eq!(intent, HelloIntent::Rejoin);
    peer_send(&mut conn, &Frame::Accepted);
    conn.set_read_timeout(Some(Duration::from_millis(20)));
    let mut reader = FrameReader::new();
    let mut buffer = [0u8; 4_100];
    let mut rep_hello = false;
    let mut last_ping = Instant::now();
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        if last_ping.elapsed() >= Duration::from_secs(1) {
            peer_send(&mut conn, &Frame::Ping);
            last_ping = Instant::now();
        }
        match conn.read_bytes(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                let mut next = match reader.push(&buffer[..read]) {
                    Ok(frame) => frame,
                    Err(_) => return,
                };
                while let Some(frame) = next {
                    if matches!(frame, Frame::Ping) {
                        pings_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    }
                    if let Frame::RepHello { .. } = &frame
                        && !rep_hello
                    {
                        rep_hello = true;
                        peer_send(
                            &mut conn,
                            &Frame::RepHello {
                                rep: REP_VERSION,
                                applied_seq: 0,
                            },
                        );
                    }
                    // Drain slowly: the node's send window fills.
                    std::thread::sleep(Duration::from_millis(10));
                    next = match reader.next_frame() {
                        Ok(frame) => frame,
                        Err(_) => return,
                    };
                }
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut => {}
            Err(_) => break,
        }
    }
}

/// CLU-01 / CLU-23 (issue 669): a large first-contact catch-up on a link whose
/// peer drains slowly keeps the 1 s keepalive and the debounced presence alive
/// and is never replaced by a redial. Before the fix the whole pending set
/// went out in one locked write burst: the loop read nothing, presence aged
/// out at 5 s, the reconnect driver dialled again 1 s later and `install_link`
/// replaced the live link — the 6 s flap of the device log.
#[test]
fn clu01_issue669_a_large_catch_up_keeps_the_keepalive_and_the_link_without_a_redial() {
    let cert = generate_device_certificate("scripted-slow-peer").unwrap();
    let fingerprint = sha256_hex(&cert.cert_der);
    let pem = der_to_pem(&cert.cert_der);
    let cert_der = cert.cert_der.clone();
    let key_der = cert.key_der.clone();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let accepted = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let accepted_thread = accepted.clone();
    let stop_thread = stop.clone();
    let peer_pings = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let peer_pings_thread = peer_pings.clone();
    let host = std::thread::spawn(move || {
        while !stop_thread.load(std::sync::atomic::Ordering::SeqCst) {
            match listener.accept() {
                Ok((tcp, _)) => {
                    let count = accepted_thread.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    if count > 0 {
                        // A redial while the catch-up is in flight: drop it.
                        continue;
                    }
                    tcp.set_nonblocking(false).ok();
                    let cert_der = cert_der.clone();
                    let key_der = key_der.clone();
                    let pings = peer_pings_thread.clone();
                    std::thread::spawn(move || slow_draining_peer(tcp, &cert_der, &key_der, pings));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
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
            paired_at_ms: 1_699_999_000_000,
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
    let replication = InMemoryClusterReplication::new();
    // A first-contact set far larger than the socket buffers: 300 records of
    // 25 KB each (14 `RepChunk` frames per record).
    for index in 0..300u64 {
        let hlc = Hlc {
            phys_ms: 1_700_000_000_000 + index,
            logical: 0,
            device_id: ONE.to_string(),
        };
        replication.write_local(
            EntityKind::Ride,
            &format!("ride-{index:04}"),
            &[b'x'; 25_000],
            &hlc,
        );
    }
    let config = ClusterConfig::new("LP-XPS 15", ClusterPlatform::Laptop, DATA_VERSION)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(WallClock::new());
    let node = ClusterService::open(
        config,
        Box::new(trust),
        Box::new(InMemorySecrets::new()),
        Box::new(discovery),
        Box::new(replication),
        clock,
    )
    .unwrap();
    assert!(
        wait_until(3_000, || node.snapshot().link_of(TWO).0),
        "the paired peer connects without a button"
    );
    let started = Instant::now();
    let mut seen_rep_frames = false;
    let mut lost_samples = 0usize;
    let mut samples = 0usize;
    while started.elapsed() < Duration::from_millis(6_000) {
        let snapshot = node.snapshot();
        if !snapshot.link_of(TWO).0 {
            lost_samples += 1;
        }
        samples += 1;
        // Issue 779 pins the replication frames in the 256-entry trace, so
        // the keepalive `Ping` entries are evicted during the catch-up; the
        // trace instead shows the `Rep*` exchange, and the debounced presence
        // staying alive below is the proof that the peer's keepalive was read.
        let log = node.frame_log();
        if log.iter().any(|entry| entry.starts_with("tx>Rep")) {
            seen_rep_frames = true;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    let connections = accepted.load(std::sync::atomic::Ordering::SeqCst);
    let _ = host.join();
    assert_eq!(
        lost_samples, 0,
        "the debounced presence never aged out during the catch-up ({samples} samples) — \
         the peer's 1 s keepalive was read while the catch-up drained"
    );
    assert!(
        peer_pings.load(std::sync::atomic::Ordering::SeqCst) > 0,
        "the 1 s keepalive was sent while the catch-up drained"
    );
    assert!(
        seen_rep_frames,
        "the pinned replication frames stay in the frame trace during the catch-up (#779)"
    );
    assert_eq!(
        connections, 1,
        "no redial replaced the link that was still installed and writing"
    );
}
