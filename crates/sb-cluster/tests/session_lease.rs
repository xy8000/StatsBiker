//! Loopback lease rigs (CS-06, Cluster-Session plan §5; CLU-07, CLU-06,
//! NFR-48).
//!
//! Two and three `ClusterService` nodes on `127.0.0.1:0`, paired over the real
//! TLS loopback channel, asserting the on-demand write permit of §8.7.3:
//! request → grant → renew-while-changing → release → expiry in the log, the
//! owner's door (the fence on every command, a stale fence refused), a grant
//! without quorum refused, the owner stopping within 200 ms of a quorum loss
//! or a failed renewal, and two claimants for one peripheral — the higher
//! fence wins, the loser is a reader within 200 ms.
//!
//! The evidence is what the lane publishes: the active-permit column of the
//! inventory rows on every member (`ClusterSnapshot.session.leases`), the
//! permit answers of the handle and the owner's write gate.

#![cfg(feature = "session")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::session::PermitOutcome;
use sb_cluster::test_support::StepClock;
use sb_cluster::{ClusterConfig, ClusterService};
use sb_domain::cluster_session::{GrantRefusal, WriteVerdict};
use sb_ports::cluster_session::{
    ClusterSessionState, LinkScore, PeripheralCapability, PublishedPeripheral, SessionCommand,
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

/// Wait until three members are all voters (N = 3, majority 2 of 3).
fn wait_all_voters(nodes: &[&Node], timeout_ms: u64) -> bool {
    wait_until(timeout_ms, || {
        nodes.iter().all(|node| {
            let status = node.service.session_handle().status();
            status.members.len() == nodes.len() && status.learners.is_empty() && !status.joint
        })
    })
}

/// The answer of one permit operation (the lane always answers).
fn answer(receiver: std::sync::mpsc::Receiver<PermitOutcome>) -> PermitOutcome {
    receiver
        .recv_timeout(Duration::from_secs(8))
        .expect("the lane answers the permit operation")
}

/// One command at `node`'s owner door: the verdict the lane answers.
fn submit(node: &Node, peripheral_id: &str, fence: u64) -> WriteVerdict {
    node.service
        .session_handle()
        .submit_command(&SessionCommand {
            command_id: format!("cmd-{peripheral_id}-{fence}"),
            peripheral_id: peripheral_id.to_string(),
            action: "set_target".to_string(),
            value: Some(180),
            fence,
            requested_at_ms: 0,
        })
        .recv_timeout(Duration::from_secs(5))
        .expect("the owner answers the command")
}

/// The owner column of one peripheral row on `node`.
fn owner_of(node: &Node, peripheral_id: &str) -> Option<String> {
    node.session().and_then(|session| {
        session
            .leases
            .iter()
            .find(|lease| lease.peripheral_id == peripheral_id)
            .map(|lease| lease.owner_device_id.clone())
    })
}

/// The active permit fence of one peripheral row on `node`.
fn permit_fence_of(node: &Node, peripheral_id: &str) -> Option<u64> {
    node.session().and_then(|session| {
        session
            .leases
            .iter()
            .find(|lease| lease.peripheral_id == peripheral_id)
            .and_then(|lease| lease.active_permit.as_ref())
            .map(|permit| permit.fence)
    })
}

#[test]
fn clu07_a_permit_is_requested_granted_renewed_released_and_expires_in_the_log() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 10_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 10_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));
    hub.service
        .publish_peripherals(&[peripheral("t1", "trainer")]);
    assert!(
        wait_until(3_000, || owner_of(&hub, "t1").as_deref() == Some(HUB)
            && owner_of(&left, "t1").as_deref() == Some(HUB)),
        "the trainer row reaches every member: hub={:?} left={:?}",
        hub.session(),
        left.session()
    );

    let handle = hub.service.session_handle();
    // Nobody holds write authority while nothing is written.
    assert!(handle.permit("t1").is_none());
    assert!(hub.session_state().leases[0].active_permit.is_none());
    let applied_before = handle.last_applied().unwrap_or(0);

    // Request → grant at the next fence (the grant entry's log index).
    let PermitOutcome::Granted(permit) = answer(handle.request_permit("t1")) else {
        panic!("the owner's request is granted with a quorum");
    };
    assert!(permit.fence > 0);
    assert_eq!(permit.holder_device_id, HUB);
    assert_eq!(
        permit.expires_at_ms,
        permit.issued_at_ms + 3_000,
        "the permit is valid for 3 s (PERMIT_TTL_MS)"
    );
    assert!(
        handle.last_applied().unwrap_or(0) > applied_before,
        "the request and the grant are committed log entries"
    );
    // The active-permit column reaches every member within 1 s.
    assert!(
        wait_until(1_000, || {
            permit_fence_of(&hub, "t1") == Some(permit.fence)
                && permit_fence_of(&left, "t1") == Some(permit.fence)
        }),
        "the active permit reaches every member: hub={:?} left={:?}",
        hub.session_state().leases,
        left.session_state().leases
    );

    // The owner writes at the fence; a stale fence is refused at its door.
    assert_eq!(submit(&hub, "t1", permit.fence), WriteVerdict::Allowed);
    assert_eq!(
        submit(&hub, "t1", permit.fence - 1),
        WriteVerdict::FenceMismatch,
        "the owner refuses a write that does not carry the current fence"
    );
    assert_eq!(
        submit(&hub, "t1", permit.fence + 1),
        WriteVerdict::FenceMismatch
    );
    assert_eq!(
        submit(&left, "t1", permit.fence),
        WriteVerdict::NotOwner,
        "only the owner writes"
    );
    assert!(
        handle
            .write_gate("t1")
            .is_some_and(|gate| gate.allowed() && gate.fence == Some(permit.fence)),
        "the owner's gate is open while the permit is valid"
    );

    // One permit per peripheral: a second request while the permit is valid
    // answers the same grant — no second fence, no new entry.
    let PermitOutcome::Granted(same) = answer(handle.request_permit("t1")) else {
        panic!("a valid permit is answered as it is");
    };
    assert_eq!(
        same.fence, permit.fence,
        "no second permit for one peripheral"
    );
    assert_eq!(same.expires_at_ms, permit.expires_at_ms);

    // Renewed only while values change.
    assert_eq!(
        answer(handle.renew_permit("t1", false)),
        PermitOutcome::Unchanged,
        "no renewal while nothing changes"
    );
    assert_eq!(
        handle.permit("t1").map(|permit| permit.expires_at_ms),
        Some(permit.expires_at_ms),
        "the expiry did not move without a value change"
    );
    let PermitOutcome::Renewed(renewed) = answer(handle.renew_permit("t1", true)) else {
        panic!("a value change renews the permit");
    };
    assert_eq!(renewed.fence, permit.fence, "the fence stays on renewal");
    assert!(
        renewed.expires_at_ms > permit.expires_at_ms,
        "the expiry moved: {} > {}",
        renewed.expires_at_ms,
        permit.expires_at_ms
    );

    // Released when writing stops: the row is cleared on every member.
    assert_eq!(answer(handle.release_permit("t1")), PermitOutcome::Released);
    assert!(
        wait_until(1_000, || permit_fence_of(&hub, "t1").is_none()
            && permit_fence_of(&left, "t1").is_none()),
        "the released permit leaves every member's row"
    );
    assert_eq!(
        submit(&hub, "t1", renewed.fence),
        WriteVerdict::NoPermit,
        "no standing permit after the release"
    );
    assert!(handle.write_gate("t1").is_some_and(|gate| !gate.allowed()));
    // With nothing held there is nothing to renew and nothing to release.
    assert_eq!(
        answer(handle.renew_permit("t1", true)),
        PermitOutcome::NoPermit
    );
    assert_eq!(answer(handle.release_permit("t1")), PermitOutcome::Released);

    // A fresh request takes the next fence: one permit per peripheral.
    let PermitOutcome::Granted(again) = answer(handle.request_permit("t1")) else {
        panic!("the owner may ask again after a release");
    };
    assert!(
        again.fence > renewed.fence,
        "each grant takes a higher fence: {} > {}",
        again.fence,
        renewed.fence
    );
    // Expiry: with no renewal the permit lapses after the 3 s TTL and the
    // expiry is in the log (the row leaves the table on every member).
    let granted_at = Instant::now();
    assert!(
        wait_until(5_000, || handle.permit("t1").is_none()
            && permit_fence_of(&hub, "t1").is_none()
            && permit_fence_of(&left, "t1").is_none()),
        "the permit expires after its TTL: hub={:?}",
        hub.session_state().leases
    );
    assert!(
        granted_at.elapsed() >= Duration::from_millis(3_000),
        "no permit lapses before the 3 s TTL: {:?}",
        granted_at.elapsed()
    );
    assert_eq!(
        submit(&hub, "t1", again.fence),
        WriteVerdict::NoPermit,
        "the owner stops accepting at the expiry"
    );
    assert!(handle.write_gate("t1").is_some_and(|gate| !gate.allowed()));
}

#[test]
fn clu07_the_pair_mirror_is_never_a_permit_holder_and_a_sleeping_mirror_never_takes_the_permit() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 12_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 12_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));

    // The Mirror owns a strap and asks for its permit: at N = 2 a Mirror is
    // never a permit holder (the pair cannot produce a second writer).
    left.service
        .publish_peripherals(&[peripheral("h1", "heart_rate")]);
    assert!(wait_until(3_000, || owner_of(&left, "h1").as_deref()
        == Some(LEFT)
        && owner_of(&hub, "h1").as_deref() == Some(LEFT)));
    let mirror = left.service.session_handle();
    assert_eq!(
        answer(mirror.request_permit("h1")),
        PermitOutcome::Refused(GrantRefusal::NotPermitted),
        "a Mirror is never a permit holder at N = 2"
    );
    assert!(mirror.permit("h1").is_none());
    assert!(
        mirror.write_gate("h1").is_some_and(|gate| !gate.allowed()),
        "the Mirror holds no write authority"
    );

    // The Main owns the trainer and takes its permit.
    hub.service
        .publish_peripherals(&[peripheral("t1", "trainer")]);
    assert!(wait_until(3_000, || owner_of(&hub, "t1").as_deref() == Some(HUB)));
    let handle = hub.service.session_handle();
    let PermitOutcome::Granted(permit) = answer(handle.request_permit("t1")) else {
        panic!("the Main is the permit holder of the pair");
    };
    assert_eq!(submit(&hub, "t1", permit.fence), WriteVerdict::Allowed);

    // The Mirror sleeps: the Main keeps the quorum and the control (§8.7.2).
    hub.service.disconnect(&left.device_id());
    assert!(
        wait_until(4_000, || hub.session().is_some_and(|session| {
            session
                .members
                .iter()
                .any(|member| member.device_id == LEFT && member.presence.word() == "lost")
        })),
        "the sleeping Mirror reads lost after three missed beats: {:?}",
        hub.session()
    );
    assert!(
        hub.session_state().quorum.held,
        "a sleeping Mirror never takes the quorum away"
    );
    // The Main still writes: renew inside the window, else a fresh grant.
    let fence = match answer(handle.renew_permit("t1", true)) {
        PermitOutcome::Renewed(renewed) => renewed.fence,
        _ => match answer(handle.request_permit("t1")) {
            PermitOutcome::Granted(granted) => granted.fence,
            other => {
                panic!("the Main keeps its write authority while the Mirror sleeps: {other:?}")
            }
        },
    };
    assert_eq!(submit(&hub, "t1", fence), WriteVerdict::Allowed);
    assert!(handle.write_gate("t1").is_some_and(|gate| gate.allowed()));
}

#[test]
fn clu07_a_grant_without_quorum_is_refused_and_quorum_loss_stops_the_owner_within_200_ms() {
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
    assert!(wait_all_voters(&[&hub, &left, &right], 10_000));
    assert!(wait_main(&[&hub, &left, &right], HUB, 10_000));

    hub.service
        .publish_peripherals(&[peripheral("t1", "trainer")]);
    assert!(wait_until(3_000, || owner_of(&hub, "t1").as_deref() == Some(HUB)));
    let handle = hub.service.session_handle();
    let PermitOutcome::Granted(permit) = answer(handle.request_permit("t1")) else {
        panic!("a quorum of 2 of 3 grants the permit");
    };
    assert!(handle.write_gate("t1").is_some_and(|gate| gate.allowed()));

    // The Main loses both peers: one of three alive is no quorum.
    hub.service.disconnect(&left.device_id());
    hub.service.disconnect(&right.device_id());
    assert!(
        wait_until(8_000, || hub
            .session()
            .is_some_and(|session| !session.quorum.held)),
        "`no quorum` after the Main lost both peers: {:?}",
        hub.session()
    );
    // Every permit lapsed: the owner stops writing within 200 ms.
    let stopped = Instant::now();
    assert!(
        wait_until(200, || handle
            .write_gate("t1")
            .is_some_and(|gate| !gate.allowed())),
        "the owner stops within STOP_WRITES_MS of the quorum loss: {:?}",
        handle.write_gate("t1")
    );
    assert!(
        stopped.elapsed() < Duration::from_millis(200),
        "the owner stopped after {:?}",
        stopped.elapsed()
    );
    assert_eq!(
        submit(&hub, "t1", permit.fence),
        WriteVerdict::NoPermit,
        "without quorum there is no permit and no write"
    );
    // A renewal that cannot reach the quorum is a failed renewal; past the
    // TTL there is no permit left to renew at all.
    let renewal = answer(handle.renew_permit("t1", true));
    if handle.permit("t1").is_some() {
        assert!(
            matches!(renewal, PermitOutcome::FailedRenewal(_)),
            "a renewal without quorum is a failed renewal: {renewal:?}"
        );
    } else {
        assert_eq!(renewal, PermitOutcome::NoPermit);
    }
    // A grant without quorum is refused: record only.
    assert_eq!(
        answer(handle.request_permit("t1")),
        PermitOutcome::Refused(GrantRefusal::NoQuorum),
        "no permit without a quorum"
    );
    assert!(
        !handle.write_gate("t1").is_some_and(|gate| gate.allowed()),
        "no grant was made: the owner's gate stays closed"
    );

    // The quorum returns: the next requested permit is granted without a click.
    hub.service.connect(&left.device_id());
    hub.service.connect(&right.device_id());
    assert!(
        wait_until(10_000, || hub
            .session()
            .is_some_and(|session| session.quorum.held)),
        "the quorum returns with the peers: {:?}",
        hub.session()
    );
    // A request asked while the survivors are still re-electing has no leader
    // to forward to; the owner asks again as soon as it has something to write.
    let deadline = Instant::now() + Duration::from_secs(10);
    let again = loop {
        match answer(handle.request_permit("t1")) {
            PermitOutcome::Granted(permit) => break permit,
            other if Instant::now() < deadline => {
                let _ = other;
                std::thread::sleep(Duration::from_millis(100));
            }
            other => {
                panic!("the next requested permit is granted once the quorum is back: {other:?}")
            }
        }
    };
    assert!(
        again.fence > permit.fence,
        "the recovered grant takes a new fence"
    );
    assert!(handle.write_gate("t1").is_some_and(|gate| gate.allowed()));
}

#[test]
fn clu07_two_claimants_the_higher_fence_wins_and_the_loser_is_a_reader_within_200_ms() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 13_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 13_000_000);
    let right = node_with(RIGHT, "Pixel 9", ClusterPlatform::Phone, 13_000_000);
    pair(&hub, &left);
    pair(&hub, &right);
    pair(&left, &right);
    assert!(wait_members(&[&hub, &left, &right], 3, 20_000));
    assert!(wait_all_voters(&[&hub, &left, &right], 10_000));
    assert!(wait_main(&[&hub, &left, &right], HUB, 10_000));

    // The Main connects to the trainer and takes the first permit.
    hub.service
        .publish_peripherals(&[peripheral("t1", "trainer")]);
    assert!(wait_until(3_000, || owner_of(&hub, "t1").as_deref() == Some(HUB)));
    let hub_handle = hub.service.session_handle();
    let PermitOutcome::Granted(first) = answer(hub_handle.request_permit("t1")) else {
        panic!("the first claimant is granted with a quorum");
    };
    assert!(
        hub_handle
            .write_gate("t1")
            .is_some_and(|gate| gate.allowed())
    );

    // A second device also connects to the same physical trainer and claims it.
    left.service
        .publish_peripherals(&[peripheral("t1", "trainer")]);
    assert!(
        wait_until(3_000, || owner_of(&hub, "t1").as_deref() == Some(LEFT)
            && owner_of(&left, "t1").as_deref() == Some(LEFT)),
        "the ownership claim reaches every member: hub={:?}",
        hub.session()
    );
    // The new owner asks for its own permit: a higher fence, one permit.
    let left_handle = left.service.session_handle();
    let PermitOutcome::Granted(second) = answer(left_handle.request_permit("t1")) else {
        panic!("the second claimant (N = 3, a plain member) is granted a higher fence");
    };
    assert!(
        second.fence > first.fence,
        "the higher fence wins: {} > {}",
        second.fence,
        first.fence
    );

    // The loser stops within 200 ms and becomes a reader.
    let lost_at = Instant::now();
    assert!(
        wait_until(200, || hub_handle
            .write_gate("t1")
            .is_some_and(|gate| gate.verdict == WriteVerdict::NotOwner)),
        "the loser reads NotOwner within STOP_WRITES_MS: {:?}",
        hub_handle.write_gate("t1")
    );
    assert!(
        lost_at.elapsed() < Duration::from_millis(200),
        "the loser stopped after {:?}",
        lost_at.elapsed()
    );
    assert!(
        !hub_handle
            .write_gate("t1")
            .is_some_and(|gate| gate.allowed())
    );
    // The winner writes at its fence; the loser's fence is stale at its door.
    assert_eq!(submit(&left, "t1", second.fence), WriteVerdict::Allowed);
    assert_eq!(
        submit(&left, "t1", first.fence),
        WriteVerdict::FenceMismatch,
        "the winner refuses the loser's stale fence"
    );
    assert!(
        left_handle
            .write_gate("t1")
            .is_some_and(|gate| gate.allowed() && gate.fence == Some(second.fence)),
        "the winner holds the one active permit"
    );
    // One active permit per peripheral on every member (NFR-48).
    assert!(
        wait_until(1_000, || {
            [&hub, &left, &right].iter().all(|node| {
                node.session_state()
                    .leases
                    .iter()
                    .filter_map(|lease| lease.active_permit.as_ref())
                    .count()
                    == 1
            })
        }),
        "exactly one active permit for the trainer reaches every member: hub={:?} left={:?} right={:?}",
        hub.session_state().leases,
        left.session_state().leases,
        right.session_state().leases
    );
    for node in [&hub, &left, &right] {
        let state = node.session_state();
        let active: Vec<_> = state
            .leases
            .iter()
            .filter_map(|lease| lease.active_permit.as_ref())
            .collect();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].holder_device_id, LEFT);
        assert_eq!(active[0].fence, second.fence);
    }
}
