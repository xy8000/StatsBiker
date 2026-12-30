//! Loopback session rigs (CS-04, Cluster-Session plan §4.2/§4.8/§5).
//!
//! Two and three `ClusterService` nodes on `127.0.0.1:0`, paired over the real
//! TLS loopback channel. The session lanes of the paired members exchange
//! `SessHello` / `SessMsg` frames on the established trust link, form the
//! openraft group and commit an entry. Also: a proto-3 peer and a peer with
//! another session sub-version are refused with the contract word
//! `protocol version`.

#![cfg(feature = "session")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::protocol::{Frame, HelloIntent};
use sb_cluster::session::{ProposeOutcome, session_node_id};
use sb_cluster::test_support::StepClock;
use sb_cluster::transport::{TlsConn, generate_device_certificate};
use sb_cluster::{ClusterConfig, ClusterService};
use sb_domain::cluster_session::SESSION_PROTO;
use sb_ports::{
    CLUSTER_PROTOCOL_VERSION, ClusterPlatform, ClusterServicePort, ClusterTransportKind,
    ClusterTrustStorePort, PairingOutcome, PeerAdvert, RefusalReason, TrustedPeer, short_id,
};
use sb_testkit::{
    InMemoryClusterDiscovery, InMemoryClusterReplication, InMemoryClusterTrust, InMemorySecrets,
};

const DATA_VERSION: u32 = 40;

struct Node {
    service: ClusterService,
    trust: InMemoryClusterTrust,
    discovery: InMemoryClusterDiscovery,
}

fn node_with(
    id: Option<&str>,
    name: &str,
    platform: ClusterPlatform,
    epoch_ms: u64,
    proto_version: u16,
) -> Node {
    let clock = Arc::new(StepClock::new(epoch_ms));
    let mut trust = InMemoryClusterTrust::new();
    if let Some(id) = id {
        trust
            .save_self_identity(&sb_ports::ThisDevice {
                id: id.to_string(),
                short_id: short_id(id),
                name: name.to_string(),
                platform,
                transport: ClusterTransportKind::Unknown,
            })
            .expect("the fixed identity is stored");
    }
    let discovery = InMemoryClusterDiscovery::new();
    let secrets = InMemorySecrets::new();
    let replication = InMemoryClusterReplication::new();
    let mut config = ClusterConfig::new(name, platform, DATA_VERSION)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    config.proto_version = proto_version;
    let service = ClusterService::open(
        config,
        Box::new(trust.clone()),
        Box::new(secrets.clone()),
        Box::new(discovery.clone()),
        Box::new(replication.clone()),
        clock,
    )
    .expect("cluster service opens on loopback");
    Node {
        service,
        trust,
        discovery,
    }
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
    assert_eq!(result.paired.len(), 1, "joiner pins the host");
    assert!(
        wait_until(3_000, || {
            host.service.snapshot().link_of(&joiner.device_id()).0
        }),
        "the host link to the joiner is up"
    );
}

/// Wait until every node reports the same leader and the expected number of
/// voters and learners (the N = 2 pair rule: one voter and one learner).
fn wait_group(nodes: &[&Node], voters: usize, learners: usize, timeout_ms: u64) -> bool {
    wait_until(timeout_ms, || {
        let statuses: Vec<_> = nodes
            .iter()
            .map(|node| node.service.session_handle().status())
            .collect();
        let Some(leader) = statuses[0].leader else {
            return false;
        };
        statuses.iter().all(|status| {
            status.leader == Some(leader)
                && status.members.len() == voters
                && status.members.contains(&leader)
                && status.learners.len() == learners
        })
    })
}

/// Propose `key = value` on the current leader (retrying on a leadership
/// change) and answer whether it committed.
fn commit_entry(nodes: &[&Node], key: &str, value: &str) -> bool {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        for node in nodes {
            let handle = node.service.session_handle();
            let status = handle.status();
            if status.leader != Some(status.node_id) {
                continue;
            }
            let rx = handle.propose(key, value);
            if let Ok(ProposeOutcome::Committed(_)) = rx.recv_timeout(Duration::from_secs(5)) {
                return true;
            }
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn applied_on(node: &Node, key: &str, value: &str) -> bool {
    node.service.session_handle().applied_value(key).as_deref() == Some(value)
}

#[test]
fn two_loopback_nodes_elect_a_leader_and_commit_an_entry() {
    let a = node_with(
        Some("0000000000000000000000000000000a"),
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        1_000_000,
        CLUSTER_PROTOCOL_VERSION,
    );
    let b = node_with(
        Some("0000000000000000000000000000000b"),
        "Pixel 8",
        ClusterPlatform::Phone,
        1_000_000,
        CLUSTER_PROTOCOL_VERSION,
    );
    pair(&a, &b);

    let a_node = session_node_id(&a.device_id());
    let b_node = session_node_id(&b.device_id());
    assert!(
        wait_group(&[&a, &b], 1, 1, 15_000),
        "two linked members form the group under the pair rule (one voter, one learner): a={:?} b={:?}",
        a.service.session_handle().status(),
        b.service.session_handle().status()
    );
    let status = a.service.session_handle().status();
    assert_eq!(
        status.leader,
        Some(a_node),
        "the creator (the smaller device id) is the one voter of the pair"
    );
    assert_eq!(status.learners, vec![b_node]);

    assert!(
        commit_entry(&[&a, &b], "plan", "ride"),
        "an entry commits on the two-node group"
    );
    assert!(wait_until(5_000, || {
        applied_on(&a, "plan", "ride") && applied_on(&b, "plan", "ride")
    }));
    assert!(
        a.service.session_handle().last_applied().is_some()
            && b.service.session_handle().last_applied().is_some(),
        "both members applied the committed entry"
    );
}

#[test]
fn three_loopback_nodes_elect_a_leader_and_commit_an_entry() {
    let hub = node_with(
        Some("00000000000000000000000000000001"),
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        2_000_000,
        CLUSTER_PROTOCOL_VERSION,
    );
    let left = node_with(
        Some("00000000000000000000000000000002"),
        "Pixel 8",
        ClusterPlatform::Phone,
        2_000_000,
        CLUSTER_PROTOCOL_VERSION,
    );
    let right = node_with(
        Some("00000000000000000000000000000003"),
        "Pixel 9",
        ClusterPlatform::Phone,
        2_000_000,
        CLUSTER_PROTOCOL_VERSION,
    );
    pair(&hub, &left);
    pair(&hub, &right);

    assert!(
        wait_group(&[&hub, &left, &right], 3, 0, 20_000),
        "three linked members converge on one three-voter group: hub={:?} left={:?} right={:?}",
        hub.service.session_handle().status(),
        left.service.session_handle().status(),
        right.service.session_handle().status()
    );
    assert!(
        commit_entry(&[&hub, &left, &right], "plan", "ride"),
        "an entry commits on the three-node group"
    );
    assert!(
        wait_until(8_000, || {
            applied_on(&hub, "plan", "ride")
                && applied_on(&left, "plan", "ride")
                && applied_on(&right, "plan", "ride")
        }),
        "the committed entry is applied on every member: hub={:?} left={:?} right={:?}",
        hub.service.session_handle().applied_value("plan"),
        left.service.session_handle().applied_value("plan"),
        right.service.session_handle().applied_value("plan")
    );
}

#[test]
fn a_proto_3_peer_is_refused_with_protocol_version() {
    // The old wire protocol (3) is refused at the `Hello` with the contract
    // word `protocol version` and the channel closes (PLT-13, plan §4.2).
    let host = node_with(
        Some("0000000000000000000000000000000a"),
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        3_000_000,
        CLUSTER_PROTOCOL_VERSION,
    );
    let raw = generate_device_certificate("proto-3-peer").unwrap();
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        host.service.port(),
        &raw.cert_der,
        &raw.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Hello {
        proto: 3,
        data: DATA_VERSION,
        device_id: "11111111111111111111111111111111".to_string(),
        name: "Old Phone".to_string(),
        platform: "phone".to_string(),
        port: 1111,
        intent: HelloIntent::Rejoin,
    })
    .unwrap();
    assert_eq!(
        conn.read_frame().unwrap(),
        Frame::Refuse {
            reason: "protocol version".to_string()
        }
    );
    assert!(
        conn.read_frame().is_err(),
        "the channel closes right after the refusal"
    );

    // The pairing path refuses the same peer with the same reason.
    let mut config = ClusterConfig::new("Old Phone", ClusterPlatform::Phone, DATA_VERSION)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    config.proto_version = 3;
    let discovery = InMemoryClusterDiscovery::new();
    discovery.inject(host.advert());
    let old = ClusterService::open(
        config,
        Box::new(InMemoryClusterTrust::new()),
        Box::new(InMemorySecrets::new()),
        Box::new(discovery.clone()),
        Box::new(InMemoryClusterReplication::new()),
        Arc::new(StepClock::new(3_000_000)),
    )
    .expect("the old build opens");
    let host_id = host.device_id();
    let pair_state = old.pair_with_code(&host_id, "123456");
    assert!(pair_state.paired.is_empty());
    assert_eq!(
        pair_state.pairing_outcome,
        Some(PairingOutcome::Refused {
            reason: RefusalReason::ProtocolVersion
        })
    );
    assert_eq!(
        pair_state
            .refused
            .iter()
            .find(|row| row.device_id == host_id)
            .map(|row| row.reason),
        Some(RefusalReason::ProtocolVersion)
    );
}

#[test]
fn a_session_hello_of_another_session_version_is_refused_with_protocol_version() {
    // `SessHello.sess != SESSION_PROTO` is refused with the contract word
    // `protocol version` and the channel closes, nothing else written (plan
    // §4.2, no new refusal word).
    let mut host = node_with(
        Some("0000000000000000000000000000000a"),
        "LP-XPS 15",
        ClusterPlatform::Laptop,
        4_000_000,
        CLUSTER_PROTOCOL_VERSION,
    );
    let raw = generate_device_certificate("sess-version-peer").unwrap();
    let raw_id = "22222222222222222222222222222222";
    host.trust
        .upsert_paired(&TrustedPeer {
            device_id: raw_id.to_string(),
            name: "Other Session".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: sb_cluster::trust::sha256_hex(&raw.cert_der),
            cert_pem: sb_cluster::trust::der_to_pem(&raw.cert_der),
            paired_at_ms: 1,
        })
        .unwrap();
    let (mut conn, _der) = TlsConn::dial(
        "127.0.0.1",
        host.service.port(),
        &raw.cert_der,
        &raw.key_der,
        None,
    )
    .unwrap();
    conn.write_frame(&Frame::Hello {
        proto: CLUSTER_PROTOCOL_VERSION,
        data: DATA_VERSION,
        device_id: raw_id.to_string(),
        name: "Other Session".to_string(),
        platform: "phone".to_string(),
        port: 2222,
        intent: HelloIntent::Rejoin,
    })
    .unwrap();
    assert_eq!(conn.read_frame().unwrap(), Frame::Accepted);
    conn.write_frame(&Frame::SessHello {
        sess: SESSION_PROTO + 1,
        session_id: "33333333333333333333333333333333".to_string(),
    })
    .unwrap();
    // The host sends its RepHello and its own SessHello first; the refusal of
    // the version mismatch follows.
    let mut refused = None;
    for _ in 0..40 {
        match conn.read_frame() {
            Ok(Frame::Refuse { reason }) => {
                refused = Some(reason);
                break;
            }
            Ok(_) => continue,
            Err(_) => break,
        }
    }
    assert_eq!(refused.as_deref(), Some("protocol version"));
    assert!(
        conn.read_frame().is_err(),
        "the channel closes right after the refusal"
    );
    assert!(
        wait_until(2_000, || !host
            .service
            .session_handle()
            .status()
            .peers
            .contains_key(raw_id)),
        "the mismatched peer never entered the session"
    );
}
