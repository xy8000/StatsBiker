//! The session lane's rejoin path and its supervision (issue 676; CLU-03,
//! CLU-06, CLU-11).
//!
//! Two `ClusterService` nodes on `127.0.0.1:0`, paired over the real TLS
//! loopback channel: a member that reopens with its in-memory session log gone
//! while the surviving member's openraft still tracks it (the log reversion of
//! openraft 0.10's `allow_log_reversion`, the panic of issue 676) must rejoin
//! and the session must form again; and a session lane thread that dies must
//! surface as a fault, read unavailable (never stale) and come back on its own.

#![cfg(feature = "session")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::test_support::StepClock;
use sb_cluster::{ClusterConfig, ClusterService};
use sb_ports::cluster::ClusterLogKind;
use sb_ports::cluster_session::SessionMemberRole;
use sb_ports::{
    CLUSTER_IDENTITY_KEY_REF, ClusterPlatform, ClusterServicePort, ClusterTransportKind,
    ClusterTrustStorePort, PeerAdvert, SecretPort, ThisDevice, short_id,
};
use sb_testkit::{
    InMemoryClusterDiscovery, InMemoryClusterReplication, InMemoryClusterTrust, InMemorySecrets,
};

const DATA_VERSION: u32 = 40;
const HUB: &str = "00000000000000000000000000000001";
const PHONE: &str = "00000000000000000000000000000002";

struct Node {
    service: ClusterService,
    trust: InMemoryClusterTrust,
    discovery: InMemoryClusterDiscovery,
    secrets: InMemorySecrets,
    replication: InMemoryClusterReplication,
    clock: Arc<StepClock>,
    id: String,
    name: String,
    platform: ClusterPlatform,
}

fn node_with(id: &str, name: &str, platform: ClusterPlatform, epoch_ms: u64) -> Node {
    let clock = Arc::new(StepClock::new(epoch_ms));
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
    let secrets = InMemorySecrets::new();
    let replication = InMemoryClusterReplication::new();
    let config = ClusterConfig::new(name, platform, DATA_VERSION)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
    let service = ClusterService::open(
        config,
        Box::new(trust.clone()),
        Box::new(secrets.clone()),
        Box::new(discovery.clone()),
        Box::new(replication.clone()),
        clock.clone(),
    )
    .expect("cluster service opens on loopback");
    Node {
        service,
        trust,
        discovery,
        secrets,
        replication,
        clock,
        id: id.to_string(),
        name: name.to_string(),
        platform,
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

    fn session(&self) -> Option<sb_ports::cluster_session::ClusterSessionState> {
        self.service.snapshot().session
    }

    fn status(&self) -> sb_cluster::session::SessionLaneStatus {
        self.service.session_handle().status()
    }

    /// Reopen this member on its own store rows (a restart): the trust list
    /// and the pinned key survive, the in-memory openraft log of the session
    /// lane does not — the process state is gone.
    fn restart(&self) -> Node {
        let mut secrets = InMemorySecrets::new();
        if let Ok(Some(secret)) = self.secrets.read(CLUSTER_IDENTITY_KEY_REF) {
            secrets
                .store(CLUSTER_IDENTITY_KEY_REF, &secret)
                .expect("the pinned key copies");
        }
        let config = ClusterConfig::new(&self.name, self.platform, DATA_VERSION)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Unknown);
        let service = ClusterService::open(
            config,
            Box::new(self.trust.clone()),
            Box::new(secrets.clone()),
            Box::new(self.discovery.clone()),
            Box::new(self.replication.clone()),
            self.clock.clone(),
        )
        .expect("the restarted service opens on loopback");
        Node {
            service,
            trust: self.trust.clone(),
            discovery: self.discovery.clone(),
            secrets,
            replication: self.replication.clone(),
            clock: self.clock.clone(),
            id: self.id.clone(),
            name: self.name.clone(),
            platform: self.platform,
        }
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

/// Wait until every node publishes a session with N members.
fn wait_members(nodes: &[&Node], members: u32, timeout_ms: u64) -> bool {
    wait_until(timeout_ms, || {
        nodes.iter().all(|node| {
            node.session()
                .is_some_and(|session| session.quorum.members == members)
        })
    })
}

fn wait_roles(nodes: &[&Node], roles: &[SessionMemberRole], timeout_ms: u64) -> bool {
    wait_until(timeout_ms, || {
        nodes
            .iter()
            .zip(roles)
            .all(|(node, role)| node.session().is_some_and(|s| s.role == *role))
    })
}

#[test]
fn clu03_clu06_a_member_reopened_with_its_log_gone_rejoins_and_the_session_forms_again() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 1_000_000);
    let phone = node_with(PHONE, "Pixel 8", ClusterPlatform::Phone, 1_000_000);
    pair(&hub, &phone);
    assert!(
        wait_members(&[&hub, &phone], 2, 15_000),
        "the first session forms: hub={:?} phone={:?}",
        hub.session(),
        phone.session()
    );
    assert!(
        wait_roles(
            &[&hub, &phone],
            &[SessionMemberRole::Main, SessionMemberRole::Mirrored],
            8_000
        ),
        "the creator holds the Main role before the reopen"
    );

    // Issue 676: the phone reopens. Its session log is in memory, so the
    // reopened member starts with an empty log while the hub's openraft still
    // tracks it at the index it last matched — the log reversion that used to
    // panic the hub's session lane thread
    // (`follower log reversion is not allowed without allow_log_reversion`).
    let phone = phone.restart();
    // The restarted member binds a new loopback port: its advert is published
    // again, so the hub dials the new address.
    hub.discovery.inject(phone.advert());

    assert!(
        wait_members(&[&hub, &phone], 2, 25_000),
        "the session forms again after the reopen: hub={:?} phone={:?}",
        hub.session(),
        phone.session()
    );
    assert!(
        wait_roles(
            &[&hub, &phone],
            &[SessionMemberRole::Main, SessionMemberRole::Mirrored],
            10_000
        ),
        "the reopened member is mirrored again: hub={:?} phone={:?}",
        hub.session(),
        phone.session()
    );
    assert_eq!(
        hub.session().map(|session| session.session_id),
        phone.session().map(|session| session.session_id),
        "both members read the same session"
    );
    assert_eq!(
        hub.status().error,
        None,
        "the hub's session lane never died on the rejoin"
    );
    let faults: Vec<_> = hub
        .service
        .cluster_log()
        .into_iter()
        .filter(|entry| entry.kind == ClusterLogKind::SessionFault)
        .collect();
    assert!(
        faults.is_empty(),
        "no lane fault was recorded on the rejoin: {faults:?}"
    );
}

#[test]
fn clu03_a_dead_session_lane_reads_unavailable_surfaces_and_restarts_without_the_app() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 1_000_000);
    let phone = node_with(PHONE, "Pixel 8", ClusterPlatform::Phone, 1_000_000);
    pair(&hub, &phone);
    assert!(
        wait_members(&[&hub, &phone], 2, 15_000),
        "the session forms: hub={:?} phone={:?}",
        hub.session(),
        phone.session()
    );

    // Issue 676: the lane thread dies with a panic inside openraft. The seam
    // raises the same panic in the lane's own thread — the app is not
    // restarted and the trust links stay up.
    hub.service
        .session_handle()
        .inject_lane_fault("openraft lane probe (issue 676)");

    // The fault surfaces on the lane's status and the derived session state
    // reads unavailable (`None`), never the stale block of the dead lane.
    assert!(
        wait_until(3_000, || {
            let status = hub.status();
            status
                .error
                .as_deref()
                .is_some_and(|error| error.contains("openraft lane probe (issue 676)"))
                && status.state.is_none()
        }),
        "the dead lane surfaces its fault and reads unavailable: {:?}",
        hub.status()
    );
    assert!(
        hub.session().is_none(),
        "the snapshot carries no stale session block while the lane is dead"
    );

    // The lane restarts on its own (with backoff) and the session recovers
    // without an app restart: both members read the pair again.
    assert!(
        wait_members(&[&hub, &phone], 2, 25_000),
        "the restarted lane forms the session again: hub={:?} phone={:?}",
        hub.session(),
        phone.session()
    );
    assert!(
        wait_roles(
            &[&hub, &phone],
            &[SessionMemberRole::Main, SessionMemberRole::Mirrored],
            10_000
        ),
        "the pair is Main and Mirrored again: hub={:?} phone={:?}",
        hub.session(),
        phone.session()
    );
    assert_eq!(
        hub.status().error,
        None,
        "the restarted lane cleared its fault"
    );

    // The operator sees the fault in the Diagnostics cluster log.
    hub.service.snapshot();
    let faults: Vec<_> = hub
        .service
        .cluster_log()
        .into_iter()
        .filter(|entry| entry.kind == ClusterLogKind::SessionFault)
        .collect();
    assert_eq!(faults.len(), 1, "one sessionFault entry: {faults:?}");
    assert_eq!(faults[0].device_name, "LP-XPS 15");
    assert_eq!(faults[0].reason.as_deref(), Some("panic"));
}
