//! Issue 738: the session's quorum, membership and permit events in the
//! Diagnostics cluster log. Three `ClusterService` nodes on loopback TLS, paired
//! over the real channel; the cluster log shows the quorum `held` and `lost`
//! with its census, each member `joined`/`left` with its role word, and every
//! permit answer (`granted`, `renewed`, `refused`, `released`) with the
//! peripheral detail.

#![cfg(feature = "session")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::session::PermitOutcome;
use sb_cluster::test_support::StepClock;
use sb_cluster::{ClusterConfig, ClusterService};
use sb_domain::cluster_session::GrantRefusal;
use sb_ports::cluster_session::{
    ClusterSessionState, LinkScore, PeripheralCapability, PublishedPeripheral,
};
use sb_ports::{
    ClusterLogEntry, ClusterLogKind, ClusterPlatform, ClusterServicePort, ClusterTransportKind,
    ClusterTrustStorePort, PeerAdvert, short_id,
};
use sb_testkit::{
    InMemoryClusterDiscovery, InMemoryClusterReplication, InMemoryClusterTrust, InMemorySecrets,
};

const DATA_VERSION: u32 = 40;
const HUB: &str = "00000000000000000000000000000001";
const LEFT: &str = "00000000000000000000000000000002";
const RIGHT: &str = "00000000000000000000000000000003";

struct Node {
    service: ClusterService,
    discovery: InMemoryClusterDiscovery,
}

fn node_with(id: &str, name: &str, platform: ClusterPlatform, epoch_ms: u64) -> Node {
    let clock = Arc::new(StepClock::new(epoch_ms));
    let mut trust = InMemoryClusterTrust::new();
    trust
        .save_self_identity(&sb_ports::ThisDevice {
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
        clock,
    )
    .expect("cluster service opens on loopback");
    Node { service, discovery }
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

    fn session(&self) -> Option<ClusterSessionState> {
        self.service.snapshot().session
    }

    fn log(&self) -> Vec<ClusterLogEntry> {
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
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn pair(host: &Node, joiner: &Node) {
    host.discover(joiner);
    let state = host.service.start_pairing();
    let code = state.pairing.expect("host shows a code").code;
    let host_id = host.device_id();
    let result = joiner.service.pair_with_code(&host_id, &code);
    assert!(
        result.paired.iter().any(|peer| peer.device_id == host_id),
        "joiner pins the host"
    );
    assert!(
        wait_until(3_000, || {
            host.service.snapshot().link_of(&joiner.device_id()).0
        }),
        "the host link to the joiner is up"
    );
}

fn answer(receiver: std::sync::mpsc::Receiver<PermitOutcome>) -> PermitOutcome {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("the lane answers the permit operation")
}

fn peripheral(id: &str, kind: &str) -> PublishedPeripheral {
    PublishedPeripheral {
        peripheral_id: id.to_string(),
        name: format!("{kind} {id}"),
        kind: kind.to_string(),
        protocol: "ble".to_string(),
        capability: PeripheralCapability::Control,
        score: LinkScore::THREE,
        rssi_dbm: Some(-52),
        rtt_p95_ms: Some(18),
        loss_permille: Some(2),
    }
}

fn wait_members(nodes: &[&Node], members: u32, timeout_ms: u64) -> bool {
    wait_until(timeout_ms, || {
        nodes.iter().all(|node| {
            node.session()
                .is_some_and(|session| session.quorum.members == members)
        })
    })
}

fn wait_main(nodes: &[&Node], main: &str, timeout_ms: u64) -> bool {
    wait_until(timeout_ms, || {
        let statuses: Vec<_> = nodes
            .iter()
            .map(|node| node.service.session_handle().status())
            .collect();
        statuses
            .iter()
            .all(|status| status.main_device_id.as_deref() == Some(main) && status.fence > 0)
    })
}

fn owner_of(node: &Node, peripheral_id: &str) -> Option<String> {
    node.session().and_then(|session| {
        session
            .leases
            .into_iter()
            .find(|lease| lease.peripheral_id == peripheral_id)
            .map(|lease| lease.owner_device_id)
    })
}

#[test]
fn issue738_session_quorum_members_and_permits_are_logged() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 11_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 11_000_000);
    let right = node_with(RIGHT, "Pixel 9", ClusterPlatform::Phone, 11_000_000);
    pair(&hub, &left);
    pair(&hub, &right);
    pair(&left, &right);
    assert!(
        wait_members(&[&hub, &left, &right], 3, 20_000),
        "the third device joins: N = 3 on every member"
    );
    assert!(
        wait_main(&[&hub, &left, &right], HUB, 10_000),
        "the hub is the Main"
    );

    // The quorum is logged as held with its census.
    assert!(
        wait_until(8_000, || {
            hub.log().iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionQuorum
                    && entry.device_name == "LP-XPS 15"
                    && entry.state.as_deref() == Some("held")
                    && entry
                        .reason
                        .as_deref()
                        .is_some_and(|reason| reason.starts_with("members 3 of "))
            })
        }),
        "the held quorum is logged: {:?}",
        hub.log()
    );
    // Every member that joined carries its role word.
    assert!(
        wait_until(5_000, || {
            let log = hub.log();
            log.iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionMember
                    && entry.device_name == "LP-XPS 15"
                    && entry.state.as_deref() == Some("joined")
                    && entry
                        .reason
                        .as_deref()
                        .is_some_and(|reason| reason.starts_with("role "))
            }) && log.iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionMember
                    && entry.device_name == "Pixel 8"
                    && entry.state.as_deref() == Some("joined")
                    && entry
                        .reason
                        .as_deref()
                        .is_some_and(|reason| reason.starts_with("role "))
            })
        }),
        "the joined members are logged with their role: {:?}",
        hub.log()
    );

    hub.service
        .publish_peripherals(&[peripheral("t1", "trainer")]);
    assert!(
        wait_until(3_000, || owner_of(&hub, "t1").as_deref() == Some(HUB)),
        "the hub owns the trainer"
    );
    let handle = hub.service.session_handle();
    let PermitOutcome::Granted(permit) = answer(handle.request_permit("t1")) else {
        panic!("the owner's request is granted with a quorum");
    };
    let fence = permit.fence;
    let granted_reason = format!("trainer t1, fence {fence}");
    assert!(
        wait_until(3_000, || {
            hub.log().iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionPermit
                    && entry.device_name == "LP-XPS 15"
                    && entry.state.as_deref() == Some("granted")
                    && entry.reason.as_deref() == Some(granted_reason.as_str())
            })
        }),
        "the granted permit is logged: {:?}",
        hub.log()
    );
    // Unchanged is not an event.
    let _ = hub.service.snapshot();
    let before = hub
        .log()
        .iter()
        .filter(|entry| entry.kind == ClusterLogKind::SessionPermit)
        .count();
    assert_eq!(
        answer(handle.renew_permit("t1", false)),
        PermitOutcome::Unchanged
    );
    let _ = hub.service.snapshot();
    assert_eq!(
        hub.log()
            .iter()
            .filter(|entry| entry.kind == ClusterLogKind::SessionPermit)
            .count(),
        before,
        "an unchanged renewal records no entry"
    );
    let PermitOutcome::Renewed(renewed) = answer(handle.renew_permit("t1", true)) else {
        panic!("a value change renews the permit");
    };
    assert_eq!(renewed.fence, fence);
    assert!(
        wait_until(3_000, || {
            hub.log().iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionPermit
                    && entry.state.as_deref() == Some("renewed")
                    && entry.reason.as_deref() == Some(granted_reason.as_str())
            })
        }),
        "the renewed permit is logged: {:?}",
        hub.log()
    );
    assert_eq!(answer(handle.release_permit("t1")), PermitOutcome::Released);
    assert!(
        wait_until(3_000, || {
            hub.log().iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionPermit
                    && entry.state.as_deref() == Some("released")
                    && entry.reason.as_deref() == Some("trainer t1")
            })
        }),
        "the released permit is logged: {:?}",
        hub.log()
    );
    // A renewal without a permit and an unknown peripheral are refusals.
    assert_eq!(
        answer(handle.renew_permit("t1", true)),
        PermitOutcome::NoPermit
    );
    assert_eq!(
        answer(handle.request_permit("nope")),
        PermitOutcome::Refused(GrantRefusal::NotPermitted)
    );
    assert!(
        wait_until(3_000, || {
            let log = hub.log();
            log.iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionPermit
                    && entry.state.as_deref() == Some("refused")
                    && entry.reason.as_deref() == Some("trainer t1, no permit")
            }) && log.iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionPermit
                    && entry.state.as_deref() == Some("refused")
                    && entry.reason.as_deref() == Some("nope, not permitted")
            })
        }),
        "the refused permits are logged: {:?}",
        hub.log()
    );

    // Losing both peers loses the quorum: `lost` with its census, the peers
    // leave the live membership and a fresh request is refused `no quorum`.
    hub.service.disconnect(&left.device_id());
    hub.service.disconnect(&right.device_id());
    assert!(
        wait_until(8_000, || hub
            .session()
            .is_some_and(|session| !session.quorum.held)),
        "no quorum after the Main lost both peers"
    );
    assert!(
        wait_until(5_000, || {
            let log = hub.log();
            log.iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionQuorum
                    && entry.state.as_deref() == Some("lost")
                    && entry
                        .reason
                        .as_deref()
                        .is_some_and(|reason| reason.starts_with("members 3 of "))
            }) && log.iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionMember
                    && entry.device_name == "Pixel 8"
                    && entry.state.as_deref() == Some("left")
                    && entry.reason.as_deref() == Some("role lost")
            })
        }),
        "the lost quorum and the left member are logged: {:?}",
        hub.log()
    );
    assert_eq!(
        answer(handle.request_permit("t1")),
        PermitOutcome::Refused(GrantRefusal::NoQuorum)
    );
    assert!(
        wait_until(3_000, || {
            hub.log().iter().any(|entry| {
                entry.kind == ClusterLogKind::SessionPermit
                    && entry.state.as_deref() == Some("refused")
                    && entry.reason.as_deref() == Some("trainer t1, no quorum")
            })
        }),
        "the no-quorum refusal is logged: {:?}",
        hub.log()
    );
}
