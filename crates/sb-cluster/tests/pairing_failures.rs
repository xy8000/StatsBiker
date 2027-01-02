//! CLU-02 (issue 542): every fail path of the pairing handshake answers one
//! defined failure reason (`PairingFailure`), and a cause that fits none
//! answers `unknown` with the honest detail kept for the diagnostics only.
//!
//! Fachliche Tests over the real `ClusterService` on loopback TLS: a node and
//! a scripted peer drive one fail path each and assert the outcome the
//! athlete's device carries (`pairing_outcome`) and its contract word.

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::protocol::{Frame, HelloIntent};
use sb_cluster::test_support::StepClock;
use sb_cluster::transport::{TlsConn, generate_device_certificate};
use sb_cluster::{ClusterConfig, ClusterService};
use sb_ports::{
    CLUSTER_PROTOCOL_VERSION, ClusterLogKind, ClusterPlatform, ClusterServicePort,
    ClusterTransportKind, PairingFailure, PairingOutcome, PeerAdvert, RefusalReason,
};
use sb_testkit::{
    InMemoryClusterDiscovery, InMemoryClusterReplication, InMemoryClusterTrust, InMemorySecrets,
};

struct Node {
    service: ClusterService,
    discovery: InMemoryClusterDiscovery,
}

fn clock_at(epoch_ms: u64) -> Arc<StepClock> {
    Arc::new(StepClock::new(epoch_ms))
}

fn node_with(
    name: &str,
    platform: ClusterPlatform,
    clock: Arc<StepClock>,
    data_version: u32,
    handshake_timeout: Duration,
) -> Node {
    let secrets = InMemorySecrets::new();
    let discovery = InMemoryClusterDiscovery::new();
    let config = ClusterConfig::new(name, platform, data_version)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown)
        .with_handshake_timeout(handshake_timeout);
    let service = ClusterService::open(
        config,
        Box::new(InMemoryClusterTrust::new()),
        Box::new(secrets.clone()),
        Box::new(discovery.clone()),
        Box::new(InMemoryClusterReplication::new()),
        clock,
    )
    .expect("the cluster service opens on loopback");
    Node { service, discovery }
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

/// A minimal TLS-speaking peer that answers the joiner's Hello with scripted
/// frames, to drive the joiner's failure branches without a real host.
fn scripted_host(
    reply: impl FnOnce(&mut TlsConn, Frame) + Send + 'static,
) -> (u16, std::thread::JoinHandle<()>) {
    let cert = generate_device_certificate("scripted-host").unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let (tcp, _) = listener.accept().unwrap();
        let (mut conn, _der) = TlsConn::accept(tcp, &cert.cert_der, &cert.key_der).unwrap();
        let hello = conn.read_frame().unwrap();
        reply(&mut conn, hello);
        conn.shutdown();
    });
    (port, handle)
}

fn scripted_advert(port: u16, id: &str) -> PeerAdvert {
    PeerAdvert {
        id: id.to_string(),
        name: "Scripted".to_string(),
        platform: ClusterPlatform::Laptop,
        proto_version: CLUSTER_PROTOCOL_VERSION,
        data_version: 35,
        port,
        addresses: vec!["127.0.0.1".to_string()],
        transport: ClusterTransportKind::Unknown,
    }
}

#[test]
fn clu02_a_malformed_code_or_a_host_not_nearby_fails_with_its_named_reason() {
    let clock = clock_at(80_000_000);
    let node = node_with(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        35,
        Duration::from_secs(5),
    );
    let short = node.service.pair_with_code("some-host", "12345");
    assert_eq!(
        short.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::InvalidCode
        }),
        "a malformed code is a named failure, never a silent snapshot"
    );
    assert!(short.paired.is_empty());
    let letters = node.service.pair_with_code("some-host", "12a456");
    assert_eq!(
        letters.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::InvalidCode
        })
    );
    let missing = node.service.pair_with_code("nope", "123456");
    assert_eq!(
        missing.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::HostNotFound
        }),
        "a host that is not on this network is a named failure"
    );
    assert!(missing.paired.is_empty());
}

#[test]
fn clu02_an_unreachable_host_fails_with_unreachable_and_no_refusal() {
    let clock = clock_at(81_000_000);
    let node = node_with(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        35,
        Duration::from_secs(5),
    );
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_port = closed.local_addr().unwrap().port();
    drop(closed);
    node.discovery.inject(PeerAdvert {
        id: "dead-device".to_string(),
        name: "Dead".to_string(),
        platform: ClusterPlatform::Laptop,
        proto_version: CLUSTER_PROTOCOL_VERSION,
        data_version: 35,
        port: closed_port,
        addresses: vec!["127.0.0.1".to_string()],
        transport: ClusterTransportKind::Unknown,
    });
    let state = node.service.pair_with_code("dead-device", "123456");
    assert_eq!(
        state.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::Unreachable
        }),
        "a refused dial is a named failure"
    );
    assert!(
        state.refused.is_empty(),
        "an unreachable host is no refusal: {:?}",
        state.refused
    );
    let detail = node
        .service
        .pairing_failure_detail()
        .expect("the honest detail is kept for the diagnostics");
    assert!(!detail.is_empty());
    // Issue 781: the failure ring names the peer and the dialled candidate.
    let recorded = sb_ports::failure_snapshot();
    let expected_candidate = format!("127.0.0.1:{closed_port}");
    assert!(
        recorded.iter().any(|entry| {
            entry.scope == sb_ports::FailureScope::Cluster
                && entry.operation == sb_ports::FailureOperation::Pair
                && entry.error_class == "unreachable"
                && entry.entity_kind == "device"
                && entry.entity_id == "dead-device"
                && entry.detail.contains(&expected_candidate)
        }),
        "the pairing failure is in the ring with its candidate: {recorded:?}"
    );
    assert!(
        detail.contains(&expected_candidate),
        "the honest detail names the candidate: {detail}"
    );
    // Issue 780 Card D: the pairingRefused log/diagnostics entry names the
    // dialled candidate while the contract word stays `unreachable`.
    let refused = node
        .service
        .cluster_log()
        .into_iter()
        .find(|entry| entry.kind == ClusterLogKind::PairingRefused)
        .expect("the failed pairing dial is logged as pairingRefused");
    assert_eq!(refused.device_name, "Dead");
    assert_eq!(
        refused.reason.as_deref(),
        Some(format!("unreachable via 127.0.0.1:{closed_port}").as_str()),
        "the pairingRefused reason names the dialled candidate"
    );

    // A peer advert without an address cannot be dialed either.
    node.discovery.inject(PeerAdvert {
        id: "addressless".to_string(),
        name: "NoAddress".to_string(),
        platform: ClusterPlatform::Laptop,
        proto_version: CLUSTER_PROTOCOL_VERSION,
        data_version: 35,
        port: 47820,
        addresses: Vec::new(),
        transport: ClusterTransportKind::Unknown,
    });
    let state = node.service.pair_with_code("addressless", "123456");
    assert_eq!(
        state.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::Unreachable
        })
    );
    let addressless = node
        .service
        .cluster_log()
        .into_iter()
        .find(|entry| {
            entry.kind == ClusterLogKind::PairingRefused && entry.device_name == "NoAddress"
        })
        .expect("the addressless dial is logged as pairingRefused");
    assert_eq!(
        addressless.reason.as_deref(),
        Some("unreachable"),
        "no dialled candidate reasons plain unreachable"
    );
}

#[test]
fn clu02_a_peer_with_several_addresses_is_dialled_until_one_answers() {
    // Issue 729: a joinable host with several advertised addresses (an
    // unreachable IPv6 first, the reachable IPv4 second) pairs — the dialer
    // walks the list and stops at the first address that answers.
    let clock = clock_at(87_500_000);
    let host = node_with(
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        clock.clone(),
        35,
        Duration::from_secs(5),
    );
    let joiner = node_with(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        35,
        Duration::from_secs(5),
    );
    let host_id = host.service.snapshot().this_device.id;
    let mut advert = host.service.local_advert();
    advert.addresses = vec!["::1".to_string(), "127.0.0.1".to_string()];
    joiner.discovery.inject(advert);
    let code = host.service.start_pairing().pairing.expect("code").code;
    let state = joiner.service.pair_with_code(&host_id, &code);
    assert_eq!(
        state.pairing_outcome,
        Some(PairingOutcome::Paired),
        "the second address answers after the first one is unreachable"
    );
    assert!(state.paired.iter().any(|peer| peer.device_id == host_id));
    let joiner_id = joiner.service.snapshot().this_device.id;
    assert!(
        wait_until(3_000, || host.service.snapshot().link_of(&joiner_id).0),
        "the host link to the joiner is up"
    );
}

#[test]
fn clu02_a_host_that_answers_outside_the_handshake_fails_with_bad_reply() {
    // A stray frame, an unreadable offer message and an empty offer are all
    // answers that do not belong to the pairing handshake.
    type ScriptedReply = Box<dyn FnOnce(&mut TlsConn, Frame) + Send>;
    let cases: Vec<ScriptedReply> = vec![
        Box::new(|conn, _hello| {
            let _ = conn.write_frame(&Frame::Ping);
        }),
        Box::new(|conn, _hello| {
            let _ = conn.write_frame(&Frame::PairOffer {
                msgs: vec!["zz".to_string()],
            });
        }),
        Box::new(|conn, _hello| {
            let _ = conn.write_frame(&Frame::PairOffer { msgs: Vec::new() });
        }),
    ];
    for (index, reply) in cases.into_iter().enumerate() {
        let clock = clock_at(82_000_000 + index as u64 * 1_000);
        let node = node_with(
            "Pixel 8",
            ClusterPlatform::Phone,
            clock,
            35,
            Duration::from_secs(5),
        );
        let (port, handle) = scripted_host(reply);
        node.discovery
            .inject(scripted_advert(port, "scripted-host"));
        let state = node.service.pair_with_code("scripted-host", "123456");
        handle.join().unwrap();
        assert_eq!(
            state.pairing_outcome,
            Some(PairingOutcome::Failed {
                reason: PairingFailure::BadReply
            }),
            "case {index}"
        );
        assert!(state.paired.is_empty(), "case {index} pairs nothing");
        assert!(state.refused.is_empty(), "case {index} records no refusal");
    }
}

#[test]
fn clu02_a_host_confirm_that_does_not_match_the_code_fails_with_bad_reply() {
    use sb_cluster::trust::hex_encode;
    use spake2::{Ed25519Group, Identity, Password, Spake2};

    let clock = clock_at(83_000_000);
    let node = node_with(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        35,
        Duration::from_secs(5),
    );
    let cert = generate_device_certificate("confirm-host").unwrap();
    let host_id = "a".repeat(32);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let host_id_for_thread = host_id.clone();
    let handle = std::thread::spawn(move || {
        let (tcp, _) = listener.accept().unwrap();
        let (mut conn, _der) = TlsConn::accept(tcp, &cert.cert_der, &cert.key_der).unwrap();
        let _hello = conn.read_frame().unwrap();
        let (_state_a, msg_a) = Spake2::<Ed25519Group>::start_a(
            &Password::new(b"123456"),
            &Identity::new(host_id_for_thread.as_bytes()),
            &Identity::new(b"joiner"),
        );
        conn.write_frame(&Frame::PairOffer {
            msgs: vec![hex_encode(&msg_a)],
        })
        .unwrap();
        let _ = conn.read_frame();
        let _ = conn.write_frame(&Frame::PairConfirm {
            confirm: "00".repeat(32),
        });
    });
    node.discovery.inject(scripted_advert(port, &host_id));
    let state = node.service.pair_with_code(&host_id, "123456");
    handle.join().unwrap();
    assert_eq!(
        state.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::BadReply
        }),
        "a confirmation that does not match the code is a broken reply"
    );
    assert!(state.paired.is_empty());
    assert!(state.refused.is_empty());
}

#[test]
fn clu02_a_host_that_takes_the_connection_but_never_answers_fails_with_no_answer() {
    let clock = clock_at(84_000_000);
    let node = node_with(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        35,
        Duration::from_millis(200),
    );
    let (port, handle) = scripted_host(|conn, _hello| {
        // Hold the connection open without answering the Hello.
        std::thread::sleep(Duration::from_millis(600));
        let _ = conn.read_frame();
    });
    node.discovery.inject(scripted_advert(port, "silent-host"));
    let state = node.service.pair_with_code("silent-host", "123456");
    handle.join().unwrap();
    assert_eq!(
        state.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::NoAnswer
        }),
        "a host that never answers inside the handshake window is `no answer`"
    );
    assert!(state.paired.is_empty());
    assert!(state.refused.is_empty());
}

#[test]
fn clu02_a_link_dropped_mid_handshake_fails_with_link_dropped() {
    use sb_cluster::trust::hex_encode;
    use spake2::{Ed25519Group, Identity, Password, Spake2};

    // The host closes right after the Hello: nothing was answered at all.
    let clock = clock_at(85_000_000);
    let node = node_with(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        35,
        Duration::from_secs(5),
    );
    let (port, handle) = scripted_host(|_conn, _hello| {});
    node.discovery.inject(scripted_advert(port, "closing-host"));
    let state = node.service.pair_with_code("closing-host", "123456");
    handle.join().unwrap();
    assert_eq!(
        state.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::LinkDropped
        }),
        "a host that closes before the offer dropped the link"
    );
    assert!(state.paired.is_empty());
    assert!(state.refused.is_empty());

    // The host offers, reads the PairMsg, and closes before the confirmation.
    let clock = clock_at(85_500_000);
    let node = node_with(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        35,
        Duration::from_secs(5),
    );
    let (port, handle) = scripted_host(|conn, hello| {
        let Frame::Hello { device_id, .. } = hello else {
            panic!("the joiner opens with Hello");
        };
        let (_state_a, msg_a) = Spake2::<Ed25519Group>::start_a(
            &Password::new(b"123456"),
            &Identity::new(b"closing-host"),
            &Identity::new(device_id.as_bytes()),
        );
        let _ = conn.write_frame(&Frame::PairOffer {
            msgs: vec![hex_encode(&msg_a)],
        });
        let _ = conn.read_frame();
    });
    node.discovery.inject(scripted_advert(port, "closing-host"));
    let state = node.service.pair_with_code("closing-host", "123456");
    handle.join().unwrap();
    assert_eq!(
        state.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::LinkDropped
        }),
        "a host that closes after the pair message dropped the link"
    );
    assert!(state.paired.is_empty());
    assert!(state.refused.is_empty());
}

#[test]
fn clu02_the_admitting_device_names_a_reason_when_the_joiner_answers_badly_or_leaves() {
    let clock = clock_at(86_000_000);
    let host = node_with(
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        clock,
        35,
        Duration::from_millis(200),
    );
    let client = generate_device_certificate("bad-joiner").unwrap();
    let client_id = "dddddddddddddddddddddddddddddddd";

    for mode in ["ping", "drop", "silent"] {
        assert!(
            host.service.start_pairing().pairing.is_some(),
            "a pairing code is shown"
        );
        let (mut conn, _der) = TlsConn::dial(
            "127.0.0.1",
            host.service.port(),
            &client.cert_der,
            &client.key_der,
            None,
        )
        .unwrap();
        conn.write_frame(&Frame::Hello {
            proto: CLUSTER_PROTOCOL_VERSION,
            data: 35,
            device_id: client_id.to_string(),
            name: "Rude Joiner".to_string(),
            platform: "phone".to_string(),
            port: 1111,
            intent: HelloIntent::Pair,
        })
        .unwrap();
        let frame = conn.read_frame().unwrap();
        assert!(matches!(frame, Frame::PairOffer { .. }), "case {mode}");
        match mode {
            "ping" => {
                conn.write_frame(&Frame::Ping).unwrap();
            }
            "drop" => {
                conn.shutdown();
            }
            _ => {
                // Hold the connection open without a PairMsg: the handshake
                // window (200 ms here) runs out.
                std::thread::sleep(Duration::from_millis(400));
            }
        }
        let expected = match mode {
            "ping" => PairingFailure::BadReply,
            "drop" => PairingFailure::LinkDropped,
            _ => PairingFailure::NoAnswer,
        };
        assert!(
            wait_until(2_000, || {
                host.service.snapshot().pairing_outcome
                    == Some(PairingOutcome::Failed { reason: expected })
            }),
            "case {mode}: the admitting device names its reason: {:?}",
            host.service.snapshot().pairing_outcome
        );
        drop(conn);
    }
}

#[test]
fn clu02_a_host_without_a_running_session_notes_the_refusal_on_both_sides() {
    let clock = clock_at(87_000_000);
    let host = node_with(
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        clock.clone(),
        35,
        Duration::from_secs(5),
    );
    let joiner = node_with(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        35,
        Duration::from_secs(5),
    );
    joiner.discovery.inject(host.service.local_advert());
    host.discovery.inject(joiner.service.local_advert());
    let host_id = host.service.snapshot().this_device.id;
    assert!(host.service.snapshot().pairing_outcome.is_none());

    let state = joiner.service.pair_with_code(&host_id, "123456");
    assert_eq!(
        state.pairing_outcome,
        Some(PairingOutcome::Refused {
            reason: RefusalReason::NotInTrustList
        }),
        "the joiner reads the refusal word"
    );
    assert!(
        wait_until(2_000, || {
            host.service.snapshot().pairing_outcome
                == Some(PairingOutcome::Refused {
                    reason: RefusalReason::NotInTrustList,
                })
        }),
        "the admitting device notes the refusal instead of returning silently: {:?}",
        host.service.snapshot().pairing_outcome
    );
}

#[test]
fn clu02_a_refusal_word_this_build_does_not_know_fails_as_refused() {
    let clock = clock_at(88_000_000);
    let node = node_with(
        "Pixel 8",
        ClusterPlatform::Phone,
        clock,
        35,
        Duration::from_secs(5),
    );
    let (port, handle) = scripted_host(|conn, _hello| {
        let _ = conn.write_frame(&Frame::Refuse {
            reason: "some future word".to_string(),
        });
    });
    node.discovery.inject(scripted_advert(port, "future-host"));
    let state = node.service.pair_with_code("future-host", "123456");
    handle.join().unwrap();
    assert_eq!(
        state.pairing_outcome,
        Some(PairingOutcome::Failed {
            reason: PairingFailure::Refused
        }),
        "a refusal without a known word is the defined `refused` failure"
    );
    assert!(state.paired.is_empty());
    assert!(
        state.refused.is_empty(),
        "no refused row is invented for a word the store cannot hold"
    );
}
