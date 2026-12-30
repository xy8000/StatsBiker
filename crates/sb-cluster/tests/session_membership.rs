//! Loopback membership-table rigs (CS-05, Cluster-Session plan §5; CLU-03,
//! CLU-06, CLU-11, CLU-13).
//!
//! Two and three `ClusterService` nodes on `127.0.0.1:0`, paired over the real
//! TLS loopback channel, asserting the *published* session block of
//! `ClusterSnapshot.session`: the membership table with derived roles and
//! presence, the quorum per N, the N = 2 pair rule (one voter and a learner
//! Mirror), the session fence as the committed leader-change index, the
//! `no quorum` state and its recovery, the clean leave that shrinks N, and the
//! owner-loss fallback of Q22 = b.

#![cfg(feature = "session")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::test_support::StepClock;
use sb_cluster::{ClusterConfig, ClusterService};
use sb_ports::cluster_session::{
    ClusterSessionState, LinkScore, PeripheralCapability, PublishedPeripheral, SessionMemberRole,
};
use sb_ports::{
    ClusterPlatform, ClusterServicePort, ClusterTransportKind, ClusterTrustStorePort, PeerAdvert,
    short_id,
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
        Box::new(trust.clone()),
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

    fn session_state(&self) -> ClusterSessionState {
        self.session().unwrap_or_else(|| {
            panic!(
                "{} published no session block yet: {:?}",
                self.device_id(),
                self.service.session_handle().status()
            )
        })
    }

    fn role(&self) -> Option<SessionMemberRole> {
        self.session().map(|session| session.role)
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

/// Wait until every node publishes a session with N members.
fn wait_members(nodes: &[&Node], members: u32, timeout_ms: u64) -> bool {
    wait_until(timeout_ms, || {
        nodes.iter().all(|node| {
            node.session()
                .is_some_and(|session| session.quorum.members == members)
        })
    })
}

/// Wait until every node agrees on the fence holder and the fence index.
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

#[test]
fn clu03_clu06_the_pair_rule_puts_one_voter_a_learner_mirror_and_the_fence_on_both_members() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 1_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 1_000_000);
    pair(&hub, &left);

    assert!(
        wait_members(&[&hub, &left], 2, 15_000),
        "both members publish the two-row membership table: hub={:?} left={:?}",
        hub.session(),
        left.session()
    );
    assert!(
        wait_main(&[&hub, &left], HUB, 8_000),
        "both members see the creator as the fence holder"
    );
    // CLU-06 pair rule: N = 2 is a group with one voter (the Main) and a
    // non-voting learner (the Mirror).
    let hub_status = hub.service.session_handle().status();
    let left_status = left.service.session_handle().status();
    assert_eq!(hub_status.members.len(), 1, "one voter at N = 2");
    assert_eq!(hub_status.learners.len(), 1, "the Mirror is a learner");
    assert_eq!(left_status.members, hub_status.members);
    assert_eq!(left_status.learners, hub_status.learners);
    assert_eq!(
        hub_status.leader,
        Some(hub_status.node_id),
        "the single voter leads the pair"
    );

    // CLU-09: a member that is not the Main shows `joining` until the Main's
    // snapshot applied; the Mirror is live (and reads mirrored) right after.
    assert!(
        wait_until(6_000, || left.role() == Some(SessionMemberRole::Mirrored)),
        "the Mirror is live once the snapshot applied: {:?}",
        left.role()
    );
    let hub_state = hub.session_state();
    let left_state = left.session_state();
    assert_eq!(hub_state.role, SessionMemberRole::Main);
    assert_eq!(left_state.role, SessionMemberRole::Mirrored);
    assert!(hub_state.quorum.pair && left_state.quorum.pair);
    assert_eq!(hub_state.quorum.quorum, 1);
    assert!(hub_state.quorum.held && left_state.quorum.held);
    assert_eq!(hub_state.session_id, left_state.session_id);
    assert_eq!(
        hub_state.fence, left_state.fence,
        "every member reads the same session fence"
    );
    assert!(hub_state.fence > 0, "a fence was committed");
    // The rows: the fence holder reads main, the other mirrored, both current.
    assert_eq!(hub_state.members.len(), 2);
    assert_eq!(hub_state.members[0].role, SessionMemberRole::Main);
    assert_eq!(hub_state.members[1].role, SessionMemberRole::Mirrored);
    assert_eq!(hub_state.members[1].presence.word(), "current");
    assert_eq!(hub_state.members[1].name, "Pixel 8");
    assert_eq!(hub_state.members[1].platform, ClusterPlatform::Phone);
    assert!(hub_state.ride_id.is_none(), "no ride before Start");
    assert!(!hub_state.reconnecting);
}

#[test]
fn clu15_an_ownership_change_is_visible_on_every_member_within_one_second() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 2_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 2_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));

    let began = Instant::now();
    left.service
        .publish_peripherals(&[peripheral("t1", "trainer")]);
    let owner = |node: &Node| -> Option<String> {
        node.session().and_then(|session| {
            session
                .leases
                .iter()
                .find(|lease| lease.peripheral_id == "t1")
                .map(|lease| lease.owner_device_id.clone())
        })
    };
    assert!(
        wait_until(1_000, || owner(&hub).as_deref() == Some(LEFT)
            && owner(&left).as_deref() == Some(LEFT)),
        "the owner column reaches every member within 1 s (after {:?}): hub={:?} left={:?}",
        began.elapsed(),
        owner(&hub),
        owner(&left)
    );
    let elapsed = began.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "the ownership change took {elapsed:?}"
    );
    // The row: the owner's name, the capability word and the link score.
    let hub_state = hub.session_state();
    let lease = &hub_state.leases[0];
    assert_eq!(lease.owner_device_id, LEFT);
    assert_eq!(lease.owner_device_name, "Pixel 8");
    assert_eq!(lease.kind, "trainer");
    assert_eq!(lease.capability.word(), "control");
    assert_eq!(lease.score.value(), 3);
    assert!(
        lease.active_permit.is_none(),
        "no permit while nothing is written"
    );
    assert_eq!(lease.state.word(), "permit");
    assert_eq!(hub_state.members[1].owns, vec!["trainer".to_string()]);
    assert!(
        hub_state.members[0].owns.is_empty(),
        "the Main owns nothing"
    );

    // The peripheral leaves the inventory with its link (CLU-18).
    left.service.publish_peripherals(&[]);
    assert!(
        wait_until(1_000, || hub
            .session()
            .is_some_and(|session| session.leases.is_empty())),
        "the row leaves every member within 1 s"
    );
}

#[test]
fn clu06_a_mirror_that_sleeps_never_takes_the_quorum_or_the_control_away() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 3_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 3_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));
    let fence_before = hub.session_state().fence;

    // The Mirror's link goes down: it sleeps.
    hub.service.disconnect(&left.device_id());
    assert!(
        wait_until(4_000, || {
            hub.session().is_some_and(|session| {
                session
                    .members
                    .iter()
                    .find(|member| member.device_id == LEFT)
                    .is_some_and(|member| member.presence.word() == "lost")
            })
        }),
        "the sleeping Mirror reads lost after three missed beats: {:?}",
        hub.session()
    );
    let state = hub.session_state();
    assert!(
        state.quorum.held,
        "a sleeping Mirror never takes the quorum away (§8.7.2 N = 2 row)"
    );
    assert_eq!(state.role, SessionMemberRole::Main);
    assert_eq!(state.fence, fence_before, "no election, no new fence");
    assert_eq!(
        state
            .members
            .iter()
            .find(|member| member.device_id == LEFT)
            .map(|member| member.role),
        Some(SessionMemberRole::Lost)
    );
    // Control continues: the Main is still the single voter and commits.
    let outcome = hub
        .service
        .session_handle()
        .propose("plan", "ride")
        .recv_timeout(Duration::from_secs(5))
        .expect("the lane answers the proposal");
    assert!(
        matches!(outcome, sb_cluster::session::ProposeOutcome::Committed(_)),
        "the Main keeps writing while the Mirror sleeps: {outcome:?}"
    );
    assert!(wait_until(3_000, || hub
        .service
        .session_handle()
        .applied_value("plan")
        .as_deref()
        == Some("ride")));
}

#[test]
fn clu06_a_lost_main_leaves_no_quorum_and_the_pair_resumes_when_it_returns() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 4_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 4_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));
    // CLU-09: the Mirror is live (its snapshot applied) before the Main goes.
    assert!(
        wait_until(6_000, || left.role() == Some(SessionMemberRole::Mirrored)),
        "the Mirror is live once the snapshot applied: {:?}",
        left.role()
    );
    let fence_before = hub.session_state().fence;

    // The Main's link goes down.
    left.service.disconnect(&hub.device_id());
    assert!(
        wait_until(4_000, || {
            left.session().is_some_and(|session| !session.quorum.held)
        }),
        "`no quorum` within three missed beats: {:?}",
        left.session()
    );
    let state = left.session_state();
    assert!(state.quorum.pair);
    assert_eq!(state.quorum.members, 2);
    assert_eq!(
        state.role,
        SessionMemberRole::Mirrored,
        "no role change without quorum"
    );
    assert_eq!(
        state.fence, fence_before,
        "nothing can be granted without a quorum"
    );
    assert_eq!(
        state
            .notice
            .map(|notice| (notice.kind.word(), notice.severity.word())),
        Some(("quorum_loss", "warning")),
        "the quorum-loss warning is the newest notice"
    );
    // Nothing can be proposed by the Survivor (it is the learner of the pair).
    let outcome = left
        .service
        .session_handle()
        .propose("plan", "ride")
        .recv_timeout(Duration::from_secs(5))
        .expect("the lane answers the proposal");
    assert!(
        matches!(outcome, sb_cluster::session::ProposeOutcome::Failed(_)),
        "a lost Main at N = 2 leaves nothing to grant: {outcome:?}"
    );
    assert!(
        left.service
            .session_handle()
            .applied_value("plan")
            .is_none()
    );

    // The Main returns: the pair resumes without a click.
    left.service.connect(&hub.device_id());
    assert!(
        wait_until(8_000, || {
            left.session().is_some_and(|session| session.quorum.held)
                && hub.session().is_some_and(|session| session.quorum.held)
        }),
        "the quorum returns with the Main: left={:?} hub={:?}",
        left.session(),
        hub.session()
    );
    let state = left.session_state();
    assert_eq!(
        state.notice.map(|notice| notice.kind.word()),
        Some("quorum_restored"),
        "the notice resolves on its own"
    );
    assert_eq!(hub.session_state().role, SessionMemberRole::Main);
    assert_eq!(left.role(), Some(SessionMemberRole::Mirrored));
    assert_eq!(
        left.session_state().fence,
        fence_before,
        "the same session, no new election"
    );
}

#[test]
fn clu06_clu11_a_third_device_re_enables_the_election_after_the_main_is_lost() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 5_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 5_000_000);
    let right = node_with(RIGHT, "Pixel 9", ClusterPlatform::Phone, 5_000_000);
    pair(&hub, &left);
    pair(&hub, &right);
    pair(&left, &right);
    assert!(
        wait_members(&[&hub, &left, &right], 3, 20_000),
        "the third device joins: N = 3 on every member: {:?} {:?} {:?}",
        hub.session(),
        left.session(),
        right.session()
    );
    assert!(
        wait_until(10_000, || {
            [&hub, &left, &right].iter().all(|node| {
                let status = node.service.session_handle().status();
                status.members.len() == 3 && status.learners.is_empty() && !status.joint
            })
        }),
        "from N = 3 every member is a voter (majority 2 of 3): {:?}",
        hub.service.session_handle().status()
    );
    assert!(wait_main(&[&hub, &left, &right], HUB, 10_000));
    let fence_before = left.session_state().fence;
    let quorum = left.session_state().quorum;
    assert_eq!(quorum.quorum, 2);
    assert!(!quorum.pair);

    // The Main is gone: the two remaining voters elect a new Main.
    let died = Instant::now();
    drop(hub);
    assert!(
        wait_until(10_000, || {
            let roles: Vec<_> = [&left, &right].iter().map(|node| node.role()).collect();
            let main = left.service.session_handle().status().main_device_id;
            main.is_some()
                && main.as_deref() != Some(HUB)
                && roles.contains(&Some(SessionMemberRole::Main))
        }),
        "the survivors elect a new Main within the election ladder: left={:?} right={:?} status_left={:?} status_right={:?}",
        left.session(),
        right.session(),
        left.service.session_handle().status(),
        right.service.session_handle().status()
    );
    let failover = died.elapsed();
    assert!(
        failover < Duration::from_secs(6),
        "a Main loss heals within a few seconds on loopback: {failover:?} (three missed beats ≈ 1.5 s, then the ladder)"
    );
    let new_main = left.service.session_handle().status().main_device_id;
    assert!(
        new_main.as_deref() == Some(LEFT) || new_main.as_deref() == Some(RIGHT),
        "the new fence holder is one of the two survivors: {new_main:?}"
    );
    let state = left.session_state();
    assert!(state.quorum.held, "two of three keep the quorum");
    assert!(
        state.fence > fence_before,
        "the new Main took a new session fence: {} > {fence_before}",
        state.fence
    );
    let other = if new_main.as_deref() == Some(LEFT) {
        &right
    } else {
        &left
    };
    assert!(
        wait_until(3_000, || {
            left.session_state().fence == right.session_state().fence
                && left.session_state().fence > fence_before
        }),
        "both survivors read the same new fence: left={:?} right={:?}",
        left.session_state().fence,
        right.session_state().fence
    );
    assert!(other.session_state().quorum.held);
    assert_eq!(
        other
            .session_state()
            .members
            .iter()
            .find(|member| member.device_id == HUB)
            .map(|member| member.presence.word()),
        Some("lost")
    );
}

#[test]
fn clu06_clu03_a_clean_leave_shrinks_the_set_and_the_survivors_continue_as_the_pair() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 6_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 6_000_000);
    let right = node_with(RIGHT, "Pixel 9", ClusterPlatform::Phone, 6_000_000);
    pair(&hub, &left);
    pair(&hub, &right);
    pair(&left, &right);
    assert!(wait_members(&[&hub, &left, &right], 3, 20_000));
    assert!(wait_until(10_000, || {
        [&hub, &left, &right].iter().all(|node| {
            let status = node.service.session_handle().status();
            status.members.len() == 3 && status.learners.is_empty() && !status.joint
        })
    }));
    assert!(wait_main(&[&hub, &left, &right], HUB, 10_000));
    let fence_before = hub.session_state().fence;

    // The third device leaves cleanly: the cluster continues as the N = 2
    // pair (quorum 1, one voter and one learner) under the §8.7.2 table.
    right.service.leave_session();
    assert!(
        wait_until(10_000, || {
            hub.session()
                .is_some_and(|session| session.quorum.members == 2)
                && left
                    .session()
                    .is_some_and(|session| session.quorum.members == 2)
        }),
        "N = 3 → 2 after the clean leave: hub={:?} left={:?}",
        hub.session(),
        left.session()
    );
    let state = hub.session_state();
    assert!(
        state.quorum.pair,
        "the survivors continue under the N = 2 pair rule"
    );
    assert_eq!(state.quorum.quorum, 1);
    assert!(state.quorum.held);
    assert_eq!(state.role, SessionMemberRole::Main);
    assert_eq!(left.role(), Some(SessionMemberRole::Mirrored));
    assert_eq!(
        state.session_id,
        left.session_state().session_id,
        "the same session id"
    );
    assert_eq!(
        state
            .members
            .iter()
            .map(|member| member.device_id.clone())
            .collect::<Vec<_>>(),
        vec![HUB.to_string(), LEFT.to_string()],
        "the leaver's row left the table"
    );
    assert_eq!(
        right.role(),
        Some(SessionMemberRole::Lost),
        "the leaver reads lost"
    );
    assert!(
        wait_until(10_000, || {
            let status = hub.service.session_handle().status();
            status.members.len() == 1 && status.learners.len() == 1 && !status.joint
        }),
        "the pair rule reconfigures the openraft membership: {:?}",
        hub.service.session_handle().status()
    );
    assert_eq!(
        hub.session_state().fence,
        fence_before,
        "a pair that keeps its Main needs no new fence"
    );

    // The Mirror leaves cleanly: the last device continues as a single-device
    // session with itself as Main, no re-election (§8.7.2 clean-leave row).
    left.service.leave_session();
    assert!(
        wait_until(10_000, || hub
            .session()
            .is_some_and(|session| session.quorum.members == 1)),
        "N = 2 → 1 after the Mirror's clean leave: {:?}",
        hub.session()
    );
    let state = hub.session_state();
    assert_eq!(state.quorum.members, 1);
    assert_eq!(state.quorum.quorum, 1);
    assert!(!state.quorum.pair);
    assert!(state.quorum.held);
    assert_eq!(state.role, SessionMemberRole::Main);
    assert_eq!(state.members.len(), 1);
    assert_eq!(state.members[0].role, SessionMemberRole::Main);
}

#[test]
fn clu06_the_pair_main_leaving_hands_the_single_voter_to_the_survivor() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 7_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 7_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));
    let fence_before = hub.session_state().fence;

    // The pair's Main (the single voter) leaves cleanly: the survivor
    // continues as a single-device session with itself as Main.
    hub.service.leave_session();
    assert!(
        wait_until(10_000, || {
            left.session().is_some_and(|session| {
                session.quorum.members == 1
                    && session.role == SessionMemberRole::Main
                    && session.quorum.held
            })
        }),
        "the survivor continues as the N = 1 session: {:?} {:?}",
        left.session(),
        left.service.session_handle().status()
    );
    let state = left.session_state();
    assert_eq!(state.quorum.quorum, 1);
    assert!(!state.quorum.pair);
    assert_eq!(
        left.service
            .session_handle()
            .status()
            .main_device_id
            .as_deref(),
        Some(LEFT)
    );
    assert!(
        state.fence > fence_before,
        "the survivor takes a new fence: {} > {fence_before}",
        state.fence
    );
    assert_eq!(hub.role(), Some(SessionMemberRole::Lost));
}

#[test]
fn clu11_q22_b_the_owner_loss_fallback_hands_the_fence_to_the_best_remaining_owner() {
    let hub = node_with(HUB, "TV", ClusterPlatform::Laptop, 8_000_000);
    let left = node_with(LEFT, "LP-XPS 15", ClusterPlatform::Phone, 8_000_000);
    let right = node_with(RIGHT, "Pixel 8", ClusterPlatform::Phone, 8_000_000);
    pair(&hub, &left);
    pair(&hub, &right);
    pair(&left, &right);
    assert!(wait_members(&[&hub, &left, &right], 3, 20_000));
    assert!(wait_until(10_000, || {
        [&hub, &left, &right].iter().all(|node| {
            let status = node.service.session_handle().status();
            status.members.len() == 3 && status.learners.is_empty() && !status.joint
        })
    }));
    assert!(wait_main(&[&hub, &left, &right], HUB, 10_000));

    // Every member measures a good reach, so an owner is an eligible Main.
    for node in [&hub, &left, &right] {
        node.service.session_handle().publish_reach(4);
    }
    // The Main owns nothing; two other members own one peripheral each, the
    // trainer (score 3) on LEFT and the strap (score 2) on RIGHT.
    left.service
        .publish_peripherals(&[peripheral("t1", "trainer")]);
    let mut strap = peripheral("h1", "heart_rate");
    strap.score = LinkScore::TWO;
    strap.capability = PeripheralCapability::Read;
    right.service.publish_peripherals(&[strap]);
    assert!(
        wait_until(3_000, || {
            hub.session()
                .is_some_and(|session| session.leases.len() == 2)
                && left
                    .session()
                    .is_some_and(|session| session.leases.len() == 2)
        }),
        "both inventory rows reach every member: hub={:?}",
        hub.session()
    );
    let fence_before = hub.session_state().fence;

    // The owner of the trainer leaves cleanly: authority falls to the best
    // remaining owner (the strap's owner RIGHT), with ownership as criterion 1.
    left.service.leave_session();
    assert!(
        wait_until(10_000, || {
            let main = right.service.session_handle().status().main_device_id;
            main.as_deref() == Some(RIGHT) && right.role() == Some(SessionMemberRole::Main)
        }),
        "the owner-loss fallback makes RIGHT the Main: right={:?} status={:?}",
        right.session(),
        right.service.session_handle().status()
    );
    let state = right.session_state();
    assert_eq!(state.quorum.members, 2);
    assert!(state.quorum.pair && state.quorum.held);
    assert!(
        state.fence > fence_before,
        "the fallback holder takes a new fence: {} > {fence_before}",
        state.fence
    );
    assert_eq!(
        hub.role(),
        Some(SessionMemberRole::Mirrored),
        "the TV that owned nothing is demoted"
    );
    assert_eq!(
        hub.service
            .session_handle()
            .status()
            .main_device_id
            .as_deref(),
        Some(RIGHT),
        "every member agrees on the new fence holder"
    );
    // The trainer's row left with its owner; the strap stays with RIGHT.
    let state = hub.session_state();
    assert_eq!(state.leases.len(), 1);
    assert_eq!(state.leases[0].peripheral_id, "h1");
    assert_eq!(state.leases[0].owner_device_id, RIGHT);
    // No preemption: the fallback holder keeps the fence while it is healthy.
    std::thread::sleep(Duration::from_millis(1_200));
    assert_eq!(
        hub.service
            .session_handle()
            .status()
            .main_device_id
            .as_deref(),
        Some(RIGHT),
        "the fallback holder is not preempted while it is healthy"
    );
    assert_eq!(right.role(), Some(SessionMemberRole::Main));
}
