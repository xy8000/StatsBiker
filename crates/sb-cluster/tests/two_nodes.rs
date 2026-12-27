//! Two `ClusterService` nodes on loopback (`127.0.0.1:0`), discovery injected
//! instead of real mDNS, an injected clock (Cluster-Sync-MVP plan §6.1).
//!
//! Covered: pairing happy path (both pin, both connected), wrong code ×5
//! invalidates the session, code expiry after 120 s, rejoin without a code,
//! unpaired refused with nothing after `Refuse`, protocol/data version
//! mismatch with reason, unpair disconnects immediately and leaves the other
//! side's store intact, restart reloads identity and trust.

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::protocol::{Frame, HelloIntent};
use sb_cluster::test_support::StepClock;
use sb_cluster::transport::{TlsConn, generate_device_certificate};
use sb_cluster::{ClusterConfig, ClusterService};
use sb_ports::{
    ClockPort, ClusterIdentityPort, ClusterPlatform, ClusterServicePort, ClusterSnapshot,
    ClusterTransportKind, ClusterTrustStorePort, PeerAdvert, RefusalReason,
};
use sb_testkit::{InMemoryClusterDiscovery, InMemoryClusterTrust, InMemorySecrets};

struct Node {
    service: ClusterService,
    trust: InMemoryClusterTrust,
    discovery: InMemoryClusterDiscovery,
    secrets: InMemorySecrets,
    clock: Arc<StepClock>,
    data_version: u32,
    proto_version: u16,
}

fn clock_at(epoch_ms: u64) -> Arc<StepClock> {
    Arc::new(StepClock::new(epoch_ms))
}

fn node_with(
    name: &str,
    platform: ClusterPlatform,
    clock: Arc<StepClock>,
    data_version: u32,
) -> Node {
    node_with_store(
        name,
        platform,
        clock,
        data_version,
        1,
        InMemoryClusterTrust::new(),
        InMemoryClusterDiscovery::new(),
        InMemorySecrets::new(),
    )
}

#[allow(clippy::too_many_arguments)]
fn node_with_store(
    name: &str,
    platform: ClusterPlatform,
    clock: Arc<StepClock>,
    data_version: u32,
    proto_version: u16,
    trust: InMemoryClusterTrust,
    discovery: InMemoryClusterDiscovery,
    mut secrets: InMemorySecrets,
) -> Node {
    let mut config = ClusterConfig::new(name, platform, data_version)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    config.proto_version = proto_version;
    let service = ClusterService::open(
        config,
        Box::new(trust.clone()),
        &mut secrets,
        Box::new(discovery.clone()),
        clock.clone(),
    )
    .expect("cluster service opens on loopback");
    Node {
        service,
        trust,
        discovery,
        secrets,
        clock,
        data_version,
        proto_version,
    }
}

impl Node {
    fn device_id(&self) -> String {
        self.service.snapshot().this_device.id
    }

    fn snapshot(&self) -> ClusterSnapshot {
        self.service.snapshot()
    }

    fn advert(&self) -> sb_ports::PeerAdvert {
        self.service.local_advert()
    }

    /// Let both nodes see each other (the fake discovery, not multicast).
    fn discover(&self, other: &Node) {
        self.discovery.inject(other.advert());
        other.discovery.inject(self.advert());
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
    let state = host.service.start_pairing();
    let code = state.pairing.expect("host shows a code").code;
    let host_id = host.device_id();
    let result = joiner.service.pair_with_code(&host_id, &code);
    assert_eq!(
        result.paired.len(),
        1,
        "joiner pins the host; refused: {:?}, refused rows: {:?}",
        result.refused,
        result.refused,
    );
    assert!(wait_until(2_000, || {
        let snapshot = host.snapshot();
        snapshot.paired.len() == 1 && snapshot.link_of(&joiner.device_id()).0
    }));
}

#[test]
fn pairing_happy_path_pins_both_certificates_and_connects_both_sides() {
    let clock = clock_at(1_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    host.discover(&joiner);
    let state = host.service.start_pairing();
    let pairing = state.pairing.expect("a pairing code is shown");
    assert_eq!(pairing.code.len(), 6);
    assert!(pairing.code.bytes().all(|b| b.is_ascii_digit()));

    let host_id = host.device_id();
    let joined = joiner.service.pair_with_code(&host_id, &pairing.code);
    assert_eq!(joined.paired.len(), 1);
    assert_eq!(joined.paired[0].device_id, host_id);
    assert_eq!(
        joined.paired[0].cert_fingerprint,
        host.service.fingerprint(),
        "the joiner pinned the host's certificate"
    );
    assert!(joined.paired[0].cert_pem.contains("BEGIN CERTIFICATE"));
    assert!(joined.link_of(&host_id).0);
    assert!(joined.pairing.is_none());

    let host_snapshot_after = std::sync::Mutex::new(host.snapshot());
    assert!(wait_until(2_000, || {
        *host_snapshot_after.lock().unwrap() = host.snapshot();
        let snapshot = host_snapshot_after.lock().unwrap();
        snapshot.paired.len() == 1
            && snapshot.paired[0].cert_fingerprint == joiner.service.fingerprint()
            && snapshot.link_of(&joiner.device_id()).0
    }));
    let host_snapshot = host_snapshot_after.lock().unwrap().clone();
    assert_eq!(host_snapshot.paired[0].device_id, joiner.device_id());
    assert!(
        host_snapshot.paired[0]
            .cert_pem
            .contains("BEGIN CERTIFICATE")
    );
    assert!(
        host_snapshot.pairing.is_none(),
        "the pairing session closes after one device paired"
    );
    // Both trust stores persist the paired rows.
    assert_eq!(host.trust.peers().unwrap().len(), 1);
    assert_eq!(joiner.trust.peers().unwrap().len(), 1);
}

#[test]
fn five_wrong_codes_invalidate_the_session_and_then_no_pairing_happens() {
    let clock = clock_at(2_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    host.discover(&joiner);
    let state = host.service.start_pairing();
    let code = state.pairing.expect("code shown").code;
    let host_id = host.device_id();

    for attempt in 1..=4 {
        let result = joiner.service.pair_with_code(&host_id, "000000");
        assert!(result.paired.is_empty(), "attempt {attempt} pins nothing");
        let host_snapshot = host.snapshot();
        assert!(
            host_snapshot.pairing.is_some(),
            "attempt {attempt} keeps the session"
        );
    }
    let fifth = joiner.service.pair_with_code(&host_id, "000000");
    assert!(fifth.paired.is_empty());
    assert_eq!(
        fifth
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::CodeCancelled),
        "the fifth wrong code cancels the code on the joiner side"
    );
    let host_after = host.snapshot();
    assert!(host_after.pairing.is_none(), "pairing is null on the host");
    assert_eq!(
        host_after
            .refused
            .iter()
            .find(|row| row.device_id == joiner.device_id())
            .map(|row| row.reason),
        Some(RefusalReason::CodeCancelled)
    );

    // A sixth attempt with the former code cannot pair: the session is gone.
    let sixth = joiner.service.pair_with_code(&host_id, &code);
    assert!(sixth.paired.is_empty());
    assert!(host.snapshot().paired.is_empty());
    assert!(joiner.trust.peers().unwrap().is_empty());
}

#[test]
fn the_code_expires_after_120_seconds_with_the_injected_clock() {
    let clock = clock_at(3_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock_at(3_000_000), 35);
    host.discover(&joiner);
    let state = host.service.start_pairing();
    let code = state.pairing.expect("code shown").code;
    clock.advance(121_000);
    let host_id = host.device_id();
    let result = joiner.service.pair_with_code(&host_id, &code);
    assert!(result.paired.is_empty(), "an expired code pins nothing");
    assert_eq!(
        result
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::CodeExpired)
    );
    let host_after = host.snapshot();
    assert!(host_after.pairing.is_none());
    assert!(host_after.paired.is_empty());
    assert_eq!(
        host_after
            .refused
            .iter()
            .find(|row| row.device_id == joiner.device_id())
            .map(|row| row.reason),
        Some(RefusalReason::CodeExpired)
    );
}

#[test]
fn a_paired_device_rejoins_without_a_code_using_only_the_pin() {
    let clock = clock_at(4_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();

    let state = joiner.service.disconnect(&host_id);
    assert!(!state.link_of(&host_id).0);
    assert!(wait_until(2_000, || !host.snapshot().link_of(&joiner_id).0));

    // No pairing session runs anywhere; the rejoin uses the pinned
    // certificate.
    assert!(host.snapshot().pairing.is_none());
    assert!(joiner.snapshot().pairing.is_none());
    let rejoined = joiner.service.connect(&host_id);
    assert!(
        rejoined.link_of(&host_id).0,
        "rejoin connects without a code"
    );
    // The rejoin uses the pinned certificate and the connection is live.
    assert!(wait_until(2_000, || host.snapshot().link_of(&joiner_id).0));
    assert_eq!(host.snapshot().paired.len(), 1);
    assert_eq!(joiner.snapshot().paired.len(), 1);
    // Connecting while already connected replaces the link (the old stream is
    // closed and the new one stays live).
    let again = joiner.service.connect(&host_id);
    assert!(again.link_of(&host_id).0);
    assert!(wait_until(2_000, || host.snapshot().link_of(&joiner_id).0));
}

#[test]
fn an_unpaired_peer_is_refused_with_nothing_after_the_refuse_frame() {
    let clock = clock_at(5_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    host.discover(&joiner);
    let host_id = host.device_id();
    // No pairing session runs on the host.
    let result = joiner.service.pair_with_code(&host_id, "123456");
    assert!(result.paired.is_empty());
    assert_eq!(
        result
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::NotInTrustList)
    );
    let host_log = host.service.frame_log();
    let refuse_index = host_log
        .iter()
        .position(|entry| entry == "tx>Refuse")
        .unwrap_or_else(|| panic!("the host refused: {host_log:?}"));
    assert_eq!(
        refuse_index + 1,
        host_log.len(),
        "no frame follows Refuse on the refused connection: {host_log:?}"
    );
    assert!(
        !host_log.iter().any(|entry| entry.contains("PairOffer")),
        "the host never offered a pairing exchange: {host_log:?}"
    );
    // No records moved: both stores hold no paired row.
    assert!(host.trust.peers().unwrap().is_empty());
    assert!(joiner.trust.peers().unwrap().is_empty());
    assert!(wait_until(2_000, || !host
        .snapshot()
        .link_of(&joiner.device_id())
        .0));
}

#[test]
fn a_data_version_mismatch_is_refused_with_the_reason_and_pairs_nothing() {
    let clock = clock_at(6_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 34);
    host.discover(&joiner);
    let host_id = host.device_id();
    let result = joiner.service.pair_with_code(&host_id, "123456");
    assert!(result.paired.is_empty());
    assert_eq!(
        result
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::DataVersion)
    );
    let host_after = host.snapshot();
    assert!(host_after.paired.is_empty());
    assert_eq!(
        host_after
            .refused
            .iter()
            .find(|row| row.device_id == joiner.device_id())
            .map(|row| row.reason),
        Some(RefusalReason::DataVersion)
    );
    // Neither store gained a paired row and both stay readable.
    assert!(host.trust.peers().unwrap().is_empty());
    assert!(joiner.trust.peers().unwrap().is_empty());
    assert!(host.snapshot().this_device.id == host_id);
}

#[test]
fn a_protocol_version_mismatch_is_refused_with_the_reason() {
    let clock = clock_at(7_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with_store(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock.clone(),
        35,
        2,
        InMemoryClusterTrust::new(),
        InMemoryClusterDiscovery::new(),
        InMemorySecrets::new(),
    );
    host.discover(&joiner);
    let host_id = host.device_id();
    let result = joiner.service.pair_with_code(&host_id, "123456");
    assert!(result.paired.is_empty());
    assert_eq!(
        result
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::ProtocolVersion)
    );
    assert!(host.trust.peers().unwrap().is_empty());
    assert!(joiner.trust.peers().unwrap().is_empty());
}

#[test]
fn unpair_disconnects_immediately_and_the_other_side_marks_refused_without_a_wipe() {
    let clock = clock_at(8_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();

    let host_after = host.service.unpair(&joiner_id);
    assert!(host_after.paired.is_empty(), "unpair removes the trust row");
    assert!(!host_after.link_of(&joiner_id).0);
    assert!(host.trust.peers().unwrap().is_empty());

    assert!(
        wait_until(2_000, || {
            let snapshot = joiner.snapshot();
            snapshot.paired.is_empty()
                && snapshot.refused.iter().any(|row| {
                    row.device_id == host_id && row.reason == RefusalReason::NotInTrustList
                })
                && !snapshot.link_of(&host_id).0
        }),
        "the other side marks refused and disconnects within 2 s: {:?}",
        joiner.snapshot()
    );
    // The joiner kept its own store; it just no longer trusts the host.
    assert!(
        joiner
            .trust
            .refused()
            .unwrap()
            .iter()
            .any(|row| row.device_id == host_id)
    );
}

#[test]
fn a_restart_reloads_the_identity_and_the_trust_list_from_the_store() {
    let clock = clock_at(9_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    pair(&host, &joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    let joiner_fingerprint = joiner.service.fingerprint();
    let Node {
        service,
        trust,
        discovery,
        secrets,
        clock: joiner_clock,
        data_version,
        proto_version,
    } = joiner;
    drop(service);

    let restarted = node_with_store(
        "Pixel 8",
        ClusterPlatform::Phone,
        joiner_clock,
        data_version,
        proto_version,
        trust,
        discovery,
        secrets,
    );
    let _ = &clock;
    let snapshot = restarted.snapshot();
    assert_eq!(
        snapshot.this_device.id, joiner_id,
        "the device id survives the restart"
    );
    assert_eq!(
        restarted.service.fingerprint(),
        joiner_fingerprint,
        "the certificate and key survive the restart"
    );
    assert_eq!(snapshot.paired.len(), 1);
    assert_eq!(snapshot.paired[0].device_id, host_id);

    restarted.discover(&host);
    let rejoined = restarted.service.connect(&host_id);
    assert!(
        rejoined.link_of(&host_id).0,
        "the restarted device rejoins with the stored pin"
    );
    assert!(wait_until(2_000, || host.snapshot().link_of(&joiner_id).0));
}

#[test]
fn the_snapshot_reports_the_local_pairing_window_against_the_injected_clock() {
    let clock = clock_at(10_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let state = host.service.start_pairing();
    let _pairing = state.pairing.expect("code shown");
    clock.advance(31_000);
    let snapshot = host.snapshot();
    let pairing = snapshot.pairing.as_ref().expect("still inside the window");
    assert_ne!(pairing.code, "");
    let view = sb_ports::pairing_view(&snapshot, clock.as_ref()).expect("window view");
    assert_eq!(view.1, 89_000);
    assert_eq!(view.2, 29_000);
    assert_eq!(pairing.issued_at_ms, 10_000_000);
    // The use case reads the same numbers through the port.
    let clock_port: &dyn ClockPort = clock.as_ref();
    assert_eq!(clock_port.epoch_millis(), 10_031_000);
    assert_eq!(state.protocol_version, 1);
    assert_eq!(state.this_device.platform, ClusterPlatform::Laptop);
}

#[test]
fn cancel_pairing_ends_the_session_immediately() {
    let clock = clock_at(11_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    assert!(host.service.start_pairing().pairing.is_some());
    assert!(host.service.cancel_pairing().pairing.is_none());
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    host.discover(&joiner);
    let host_id = host.device_id();
    let result = joiner.service.pair_with_code(&host_id, "123456");
    assert!(result.paired.is_empty());
    assert_eq!(
        result
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::NotInTrustList)
    );
}

#[test]
fn an_untrusted_rejoin_a_listen_intent_and_a_bad_pairing_frame_are_refused_with_a_reason() {
    let clock = clock_at(12_000_000);
    let mut host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let intruder = generate_device_certificate("intruder-device").unwrap();
    let intruder_id = "ffffffffffffffffffffffffffffffff";
    let port = host.service.port();

    // A rejoin from a device that is not in the trust list is refused with
    // `not in the trust list` and leaves a refused row.
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        port,
        &intruder.cert_der,
        &intruder.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Hello {
        proto: 1,
        data: 35,
        device_id: intruder_id.to_string(),
        name: "Intruder".to_string(),
        platform: "laptop".to_string(),
        port: 1111,
        intent: HelloIntent::Rejoin,
    })
    .unwrap();
    assert_eq!(
        conn.read_frame().unwrap(),
        Frame::Refuse {
            reason: "not in the trust list".to_string()
        }
    );
    conn.shutdown();
    assert!(wait_until(2_000, || {
        host.snapshot()
            .refused
            .iter()
            .any(|row| row.device_id == intruder_id && row.reason == RefusalReason::NotInTrustList)
    }));

    // A listen intent is refused the same way.
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        port,
        &intruder.cert_der,
        &intruder.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Hello {
        proto: 1,
        data: 35,
        device_id: intruder_id.to_string(),
        name: "Intruder".to_string(),
        platform: "laptop".to_string(),
        port: 1111,
        intent: HelloIntent::Listen,
    })
    .unwrap();
    assert!(matches!(conn.read_frame().unwrap(), Frame::Refuse { .. }));
    conn.shutdown();

    // A pair intent with a running session is answered with the SPAKE2 offer;
    // a frame that is not `PairMsg` closes the connection and the session
    // stays alive.
    assert!(host.service.start_pairing().pairing.is_some());
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        port,
        &intruder.cert_der,
        &intruder.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Hello {
        proto: 1,
        data: 35,
        device_id: intruder_id.to_string(),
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
    conn.write_frame(&Frame::Ping).unwrap();
    assert!(conn.read_frame().is_err(), "the bad frame closes the link");
    conn.shutdown();
    assert!(
        host.snapshot().pairing.is_some(),
        "the bad frame does not consume the pairing session"
    );
    assert_eq!(host.service.ensure_identity().unwrap().id, host.device_id());
}

#[test]
fn a_non_hello_first_frame_and_an_unknown_platform_are_handled_without_a_store_write() {
    let clock = clock_at(12_500_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let intruder = generate_device_certificate("garbage-device").unwrap();
    let port = host.service.port();

    // A first frame that is not Hello closes the connection silently.
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        port,
        &intruder.cert_der,
        &intruder.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Ping).unwrap();
    assert!(conn.read_frame().is_err());
    conn.shutdown();

    // An unknown platform word falls back to this device's platform and the
    // rejoin of the untrusted peer is refused with a reason.
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        port,
        &intruder.cert_der,
        &intruder.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Hello {
        proto: 1,
        data: 35,
        device_id: "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee".to_string(),
        name: "Mystery".to_string(),
        platform: "tv".to_string(),
        port: 1111,
        intent: HelloIntent::Rejoin,
    })
    .unwrap();
    let reply = conn.read_frame().unwrap();
    assert!(matches!(reply, Frame::Refuse { .. }), "{reply:?}");
    conn.shutdown();
    assert!(wait_until(2_000, || {
        host.snapshot().refused.iter().any(|row| {
            row.device_id == "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"
                && row.platform == ClusterPlatform::Laptop
                && row.reason == RefusalReason::NotInTrustList
        })
    }));
}

#[test]
fn invalid_inputs_and_unreachable_or_missing_peers_leave_the_state_unchanged() {
    let clock = clock_at(13_000_000);
    let host = node_with("LP-XPS 15", ClusterPlatform::Laptop, clock.clone(), 35);
    let joiner = node_with("Pixel 8", ClusterPlatform::Phone, clock.clone(), 35);
    host.discover(&joiner);
    let host_id = host.device_id();
    let joiner_id = joiner.device_id();
    // Wrong code shapes and unknown devices change nothing.
    assert!(
        joiner
            .service
            .pair_with_code(&host_id, "12345")
            .paired
            .is_empty()
    );
    assert!(
        joiner
            .service
            .pair_with_code(&host_id, "12a456")
            .paired
            .is_empty()
    );
    assert!(
        joiner
            .service
            .pair_with_code("nope", "123456")
            .paired
            .is_empty()
    );
    assert!(joiner.service.connect("nope").paired.is_empty());
    assert!(joiner.service.disconnect("nope").paired.is_empty());
    assert!(joiner.service.unpair("nope").paired.is_empty());
    joiner.service.refresh_discovery();

    // A discovered device whose port refuses connections is simply not
    // paired (the dial failure is swallowed into the snapshot).
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_port = closed.local_addr().unwrap().port();
    drop(closed);
    joiner.discovery.inject(PeerAdvert {
        id: "dead-device".to_string(),
        name: "Dead".to_string(),
        platform: ClusterPlatform::Laptop,
        proto_version: 1,
        data_version: 35,
        port: closed_port,
        addresses: vec!["127.0.0.1".to_string()],
        transport: ClusterTransportKind::Unknown,
    });
    let state = joiner.service.pair_with_code("dead-device", "123456");
    assert!(state.paired.is_empty());
    joiner.discovery.remove("dead-device");

    // Pair the two nodes for real.
    let code = host.service.start_pairing().pairing.unwrap().code;
    let state = joiner.service.pair_with_code(&host_id, &code);
    assert_eq!(state.paired.len(), 1);
    assert!(wait_until(2_000, || host.snapshot().link_of(&joiner_id).0));

    // A paired device that is no longer discovered is not dialed.
    joiner.service.disconnect(&host_id);
    joiner.discovery.remove(&host_id);
    let state = joiner.service.connect(&host_id);
    assert_eq!(state.paired.len(), 1);
    assert!(!state.link_of(&host_id).0);

    // A peer advert without an address cannot be dialed: the connect records
    // the refusal instead of pairing or connecting.
    joiner.discovery.inject(PeerAdvert {
        id: host_id.clone(),
        name: "LP-XPS 15".to_string(),
        platform: ClusterPlatform::Laptop,
        proto_version: 1,
        data_version: 35,
        port: host.service.port(),
        addresses: Vec::new(),
        transport: ClusterTransportKind::Unknown,
    });
    let state = joiner.service.connect(&host_id);
    assert!(!state.link_of(&host_id).0);
    assert_eq!(
        state
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::NotInTrustList)
    );

    // The host drops the trust row; a rejoin from the still-paired joiner is
    // refused with the reason and recorded on the joiner side.
    joiner.discovery.inject(host.advert());
    host.service.unpair(&joiner_id);
    let state = joiner.service.connect(&host_id);
    assert!(!state.link_of(&host_id).0);
    assert_eq!(
        state
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::NotInTrustList)
    );
}
