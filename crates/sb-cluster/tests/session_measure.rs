//! Loopback measurement rigs (CS-07, Cluster-Session plan §6; CLU-04, NFR-51).
//!
//! Two `ClusterService` nodes on `127.0.0.1:0`, paired over the real TLS
//! loopback channel, asserting what the *measurement* half of the session
//! publishes into the replicated table: this member's own reach from the
//! session-RPC probe round trips (measured through the probes the lane sends
//! every beat), the reach of every member readable on every member within 3 s,
//! the `no eligible Main` warning of §8.7.1 rule 9 on all-marginal reach and
//! its resolution the moment one member is back at reach 2, and a peripheral at
//! link score 1 staying owned and controlled (Q23 = a).

#![cfg(feature = "session")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::test_support::StepClock;
use sb_cluster::{ClusterConfig, ClusterService, ProbeStall};
use sb_domain::cluster_session::{NO_ELIGIBLE_MAIN, REACH_USABLE_RTT_P95_MAX_MS, Reach};
use sb_ports::cluster_session::{
    ClusterSessionState, LinkScore, NoticeSeverity, PeripheralCapability, PublishedPeripheral,
    SessionNoticeKind,
};
use sb_ports::{
    ClusterPlatform, ClusterServicePort, ClusterTransportKind, ClusterTrustStorePort, PeerAdvert,
    short_id,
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
    stall: ProbeStall,
}

fn node_with(id: &str, name: &str, platform: ClusterPlatform) -> Node {
    let clock = Arc::new(StepClock::new(2_000_000));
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
    let stall = ProbeStall::new();
    let config = ClusterConfig::new(name, platform, DATA_VERSION)
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown)
        .with_probe_stall(stall.clone());
    let service = ClusterService::open(
        config,
        Box::new(trust.clone()),
        Box::new(InMemorySecrets::new()),
        Box::new(discovery.clone()),
        Box::new(InMemoryClusterReplication::new()),
        clock,
    )
    .expect("cluster service opens on loopback");
    Node {
        service,
        discovery,
        stall,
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

    fn session(&self) -> Option<ClusterSessionState> {
        self.service.snapshot().session
    }

    fn reach_points(&self) -> Option<u8> {
        let id = self.device_id();
        self.service
            .session_handle()
            .membership()
            .members
            .get(&id)
            .map(|row| row.reach_points)
    }

    fn notice(&self) -> Option<SessionNoticeKind> {
        self.session()
            .and_then(|session| session.notice.map(|notice| notice.kind))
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

/// The rigs run on the machine's CPU one at a time: a neighbour cluster's
/// polling threads would widen the measured probe round trips, and the reach
/// is a latency measurement.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The reach a healthy loopback link measures at least: the usable wireless
/// row (2). Reach 4 needs a p95 of 30 ms or below, which a loaded CI runner
/// does not guarantee — the scripted profiles of the domain and app tests pin
/// the exact score of every §8.7.1 row.
fn is_measured_usable(reach: Option<u8>) -> bool {
    reach.is_some_and(|points| points >= Reach::USABLE.points())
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

fn wait_members(nodes: &[&Node], members: u32, timeout_ms: u64) -> bool {
    wait_until(timeout_ms, || {
        nodes.iter().all(|node| {
            node.session()
                .is_some_and(|session| session.quorum.members == members)
        })
    })
}

/// Both members read the same replicated membership table (every row of it,
/// including the reach column of every member — the entries travel separately
/// and converge).
fn tables_equal(a: &Node, b: &Node) -> bool {
    let left = a.service.session_handle().membership();
    let right = b.service.session_handle().membership();
    left.members == right.members && left.peripherals == right.peripherals
}

/// One peripheral published with a link score: the row the owner's measurement
/// assembly (CS-07, sb-app) fills and the session lane commits.
fn peripheral(id: &str, score: LinkScore) -> PublishedPeripheral {
    PublishedPeripheral {
        peripheral_id: id.to_string(),
        name: "Tacx NEO 2T".to_string(),
        kind: "trainer".to_string(),
        protocol: "ble".to_string(),
        capability: PeripheralCapability::Control,
        score,
        rssi_dbm: Some(-88),
        rtt_p95_ms: Some(140),
        loss_permille: Some(60),
    }
}

/// Script a delay profile on a node's own reach measurement: the handle
/// records `count` echo answers of `rtt_ms` (the scripted seam the link loop
/// otherwise fills with the real link-level echo round trips, issue 698).
fn script_delay(node: &Node, rtt_ms: u32, count: usize) {
    let handle = node.service.session_handle();
    for _ in 0..count {
        handle.note_probe(Some(rtt_ms));
    }
}

#[test]
fn clu04_the_measured_reach_lands_in_the_table_on_every_member_within_three_seconds() {
    let _serial = serial();
    let hub = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let phone = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    pair(&hub, &phone);
    assert!(
        wait_members(&[&hub, &phone], 2, 15_000),
        "both members publish the two-row membership table: hub={:?} phone={:?}",
        hub.session(),
        phone.session()
    );

    // The lane's own probes run over the real loopback link: the measured
    // round trips are this member's reach and it is published into the
    // replicated table on every member within 3 s (NFR-51). A healthy link is
    // a Main candidate (reach 2 or above), never unmeasured once a probe
    // answered.
    let started = Instant::now();
    assert!(
        wait_until(3_000, || {
            is_measured_usable(hub.reach_points())
                && is_measured_usable(phone.reach_points())
                && tables_equal(&hub, &phone)
        }),
        "both members measure and publish an eligible reach within 3 s: hub={:?} phone={:?} status={:?} measurements={:?} / {:?}",
        hub.reach_points(),
        phone.reach_points(),
        hub.service.session_handle().status().reach,
        hub.service.session_handle().status().reach_measurements,
        phone.service.session_handle().status().reach_measurements
    );
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "the measurement publish lands within 3 s"
    );
    // Every member reads the same reach column of every row (the replicated
    // table), and a member's reach is its own row's column.
    let hub_table = hub.service.session_handle().membership();
    let phone_table = phone.service.session_handle().membership();
    assert_eq!(
        hub_table.members, phone_table.members,
        "one table on both members"
    );
    // The internal diagnostics carry the measured reach and its measurements;
    // the session state (the DTO side) carries neither reach nor weight
    // (NFR-55). The lane publishes its own reach on the next fast tick after
    // the recompute, so wait for the diagnostics to settle on the same value
    // the table row carries (the row is committed a Raft round trip later).
    assert!(
        wait_until(2_000, || {
            hub.service.session_handle().status().reach.points() == hub.reach_points().unwrap_or(0)
        }),
        "the published diagnostics agree with the table row: diagnostics {:?} row {:?}",
        hub.service.session_handle().status().reach,
        hub.reach_points()
    );
    let status = hub.service.session_handle().status();
    assert_eq!(status.reach.points(), hub.reach_points().unwrap());
    let measurements = status
        .reach_measurements
        .expect("the measurement of the current window");
    assert!(
        measurements.rtt_p95_ms.is_some() && measurements.loss_permille.is_some(),
        "the reach came from measured round trips and loss: {measurements:?}"
    );
    let session_debug = format!("{:?}", hub.session().expect("a session block")).to_lowercase();
    assert!(!session_debug.contains("reach"), "{session_debug}");
    assert!(!session_debug.contains("weight"), "{session_debug}");
}

#[test]
fn clu04_all_marginal_reach_raises_no_eligible_main_and_reach_two_resolves_it() {
    let _serial = serial();
    let hub = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let phone = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    pair(&hub, &phone);
    assert!(
        wait_members(&[&hub, &phone], 2, 15_000),
        "both members publish the two-row membership table"
    );
    assert!(
        wait_until(3_000, || {
            is_measured_usable(hub.reach_points()) && is_measured_usable(phone.reach_points())
        }),
        "baseline: an eligible reach on both members: hub={:?} phone={:?}",
        hub.reach_points(),
        phone.reach_points()
    );

    // Script a delayed link on BOTH members: 60 probes answered after 250 ms
    // against the ~40 real answers of the 10 s window push the round-trip p95
    // to 250 ms → measured reach 1 (marginal). The held reach lands the lower
    // band after two consecutive 2 s recomputes (CLU-05, issue 698): no member
    // is a Main candidate any more and every member shows the `no eligible
    // Main` warning of §8.7.1 rule 9.
    script_delay(&hub, 250, 60);
    script_delay(&phone, 250, 60);

    let started = Instant::now();
    assert!(
        wait_until(6_000, || {
            hub.reach_points() == Some(Reach::MARGINAL.points())
                && phone.reach_points() == Some(Reach::MARGINAL.points())
                && tables_equal(&hub, &phone)
                && hub.notice() == Some(SessionNoticeKind::NoEligibleMain)
                && phone.notice() == Some(SessionNoticeKind::NoEligibleMain)
        }),
        "all-marginal reach reads `{}` on both members within 6 s: hub={:?}/{:?} phone={:?}/{:?}",
        NO_ELIGIBLE_MAIN,
        hub.reach_points(),
        hub.notice(),
        phone.reach_points(),
        phone.notice()
    );
    assert!(started.elapsed() < Duration::from_secs(6));
    let notice = hub
        .session()
        .and_then(|session| session.notice)
        .expect("a notice");
    assert_eq!(notice.kind, SessionNoticeKind::NoEligibleMain);
    assert_eq!(
        notice.severity,
        NoticeSeverity::Warning,
        "the all-marginal state is a warning, not an error"
    );

    // The first member back at reach 2 (a 50 ms round trip is the usable
    // wireless row) is a candidate again and the warning resolves on its own
    // on both members, without a click and without a cooldown.
    script_delay(&hub, 50, 1_200);
    let started = Instant::now();
    assert!(
        wait_until(5_000, || {
            hub.reach_points() == Some(Reach::USABLE.points())
                && tables_equal(&hub, &phone)
                && phone.notice() != Some(SessionNoticeKind::NoEligibleMain)
                && hub.notice() != Some(SessionNoticeKind::NoEligibleMain)
        }),
        "reach 2 on one member resolves the warning: hub={:?}/{:?} phone={:?}/{:?}",
        hub.reach_points(),
        hub.notice(),
        phone.reach_points(),
        phone.notice()
    );
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(hub.reach_points(), Some(Reach::USABLE.points()));
    // Reach 2 is eligible for Main, reach 1 is not (rule 2).
    assert!(Reach::USABLE.is_eligible());
    assert!(!Reach::MARGINAL.is_eligible());
}

#[test]
fn clu04_a_peripheral_at_score_one_stays_owned_and_controlled() {
    let _serial = serial();
    let hub = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let phone = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    pair(&hub, &phone);
    assert!(
        wait_members(&[&hub, &phone], 2, 15_000),
        "both members publish the two-row membership table"
    );

    // The owner's assembly measured a link at score 1 (one bar): the row is
    // published with that score and the owner keeps the peripheral.
    hub.service
        .publish_peripherals(&[peripheral("tacx-neo-2t", LinkScore::ONE)]);
    assert!(
        wait_until(3_000, || {
            [&hub, &phone].iter().all(|node| {
                node.session().is_some_and(|session| {
                    session.leases.iter().any(|lease| {
                        lease.peripheral_id == "tacx-neo-2t"
                            && lease.score == LinkScore::ONE
                            && lease.owner_device_id == hub.device_id()
                            && lease.capability == PeripheralCapability::Control
                    })
                })
            })
        }),
        "both members read the score-1 lease row, owned and controlled by the owner: hub={:?} phone={:?}",
        hub.session(),
        phone.session()
    );
    // Nothing refuses or downgrades the link: the score is the shown 1–3 value
    // and the capability word stays `control` (Q21, Q23 = a).
    let lease = hub
        .session()
        .and_then(|session| session.leases.into_iter().next())
        .expect("the lease row is published");
    assert_eq!(lease.score, LinkScore::ONE);
    assert_eq!(lease.capability.word(), "control");
    assert_eq!(lease.owner_device_id, hub.device_id());
}

#[test]
fn clu04_a_lost_probe_counts_as_loss_and_never_unmeasures_the_link() {
    let _serial = serial();
    let hub = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let phone = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    pair(&hub, &phone);
    assert!(
        wait_members(&[&hub, &phone], 2, 15_000),
        "both members publish the two-row membership table"
    );
    assert!(
        wait_until(3_000, || is_measured_usable(hub.reach_points())),
        "baseline: an eligible reach on the hub: {:?}",
        hub.reach_points()
    );
    // One lost probe in a window of ~40 answers is 1/41 = 24 ‰ loss: the link
    // drops at most to the usable row — never to reach 0 (unmeasured), which
    // is what a link with no answer at all reads as.
    hub.service.session_handle().note_probe(None);
    assert!(
        wait_until(3_000, || {
            let measurements = hub
                .service
                .session_handle()
                .status()
                .reach_measurements
                .expect("the current window");
            measurements.loss_permille.is_some_and(|loss| loss > 0)
        }),
        "the lost probe is one lost message of the window: {:?}",
        hub.service.session_handle().status().reach_measurements
    );
    assert!(
        is_measured_usable(hub.reach_points()),
        "a lost message drops the reach at most a step, never to unmeasured: {:?}",
        hub.reach_points()
    );
}

/// The link-level echo probe of a healthy loopback link carries a round trip
/// well inside the 30 ms row (issue 698): one 120 ms stall of one reply among
/// ~40 samples of the window does not move the nearest-rank p95 (3rd largest at
/// n = 40), so the reach stays eligible.
#[test]
fn clu04_one_short_reply_stall_leaves_both_members_at_an_eligible_reach() {
    let _serial = serial();
    let hub = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let phone = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    pair(&hub, &phone);
    assert!(
        wait_members(&[&hub, &phone], 2, 15_000),
        "both members publish the two-row membership table"
    );
    assert!(
        wait_until(3_000, || {
            is_measured_usable(hub.reach_points()) && is_measured_usable(phone.reach_points())
        }),
        "baseline: an eligible reach on both members: hub={:?} phone={:?}",
        hub.reach_points(),
        phone.reach_points()
    );
    // One reply of the hub's link thread is 120 ms late: the phone measures
    // one slow echo sample in a full window.
    hub.stall.stall_next(120, 1);
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(5) {
        assert!(
            is_measured_usable(hub.reach_points()) && is_measured_usable(phone.reach_points()),
            "one slow sample never leaves reach 2: hub={:?} phone={:?}",
            hub.reach_points(),
            phone.reach_points()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Three 120 ms reply stalls in one 10 s window put the phone's measured p95
/// at 120 ms (3rd largest at n = 40): the held reach keeps its band through the
/// first lower recompute and lands reach 1 only on the second consecutive one
/// (CLU-05 hysteresis, NFR-53).
#[test]
fn clu05_three_reply_stalls_drop_the_reach_only_on_the_second_lower_recompute() {
    let _serial = serial();
    let hub = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let phone = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    pair(&hub, &phone);
    assert!(
        wait_members(&[&hub, &phone], 2, 15_000),
        "both members publish the two-row membership table"
    );
    assert!(
        wait_until(3_000, || {
            is_measured_usable(hub.reach_points()) && is_measured_usable(phone.reach_points())
        }),
        "baseline: an eligible reach on both members: hub={:?} phone={:?}",
        hub.reach_points(),
        phone.reach_points()
    );
    hub.stall.stall_next(120, 3);
    assert!(
        wait_until(4_000, || {
            phone
                .service
                .session_handle()
                .status()
                .reach_measurements
                .is_some_and(|measurements| {
                    measurements
                        .rtt_p95_ms
                        .is_some_and(|p95| p95 > REACH_USABLE_RTT_P95_MAX_MS)
                })
                && is_measured_usable(phone.reach_points())
        }),
        "the measured p95 passes 80 ms while the held reach stays eligible: measurements={:?} reach={:?}",
        phone.service.session_handle().status().reach_measurements,
        phone.reach_points()
    );
    assert!(
        wait_until(6_000, || {
            phone.reach_points() == Some(Reach::MARGINAL.points()) && tables_equal(&hub, &phone)
        }),
        "the second consecutive lower recompute lands reach 1: phone={:?} hub={:?}",
        phone.reach_points(),
        hub.reach_points()
    );
    assert!(
        is_measured_usable(hub.reach_points()),
        "the hub's own link measured no slow echo: {:?}",
        hub.reach_points()
    );
}

/// Sustained 120 ms reply stalls on both members put both measured p95 at
/// 120 ms: after the two consecutive lower recomputes both hold reach 1 and
/// §8.7.1 rule 9 raises `no eligible Main` on both members.
#[test]
fn clu04_sustained_reply_stalls_drop_both_members_to_marginal_with_no_eligible_main() {
    let _serial = serial();
    let hub = node_with(ONE, "LP-XPS 15", ClusterPlatform::Laptop);
    let phone = node_with(TWO, "Pixel 8", ClusterPlatform::Phone);
    pair(&hub, &phone);
    assert!(
        wait_members(&[&hub, &phone], 2, 15_000),
        "both members publish the two-row membership table"
    );
    assert!(
        wait_until(3_000, || {
            is_measured_usable(hub.reach_points()) && is_measured_usable(phone.reach_points())
        }),
        "baseline: an eligible reach on both members: hub={:?} phone={:?}",
        hub.reach_points(),
        phone.reach_points()
    );
    hub.stall.stall_forever(120);
    phone.stall.stall_forever(120);
    assert!(
        wait_until(12_000, || {
            hub.reach_points() == Some(Reach::MARGINAL.points())
                && phone.reach_points() == Some(Reach::MARGINAL.points())
                && tables_equal(&hub, &phone)
                && hub.notice() == Some(SessionNoticeKind::NoEligibleMain)
                && phone.notice() == Some(SessionNoticeKind::NoEligibleMain)
        }),
        "sustained stalls land reach 1 and `{}` on both members: hub={:?}/{:?} phone={:?}/{:?}",
        NO_ELIGIBLE_MAIN,
        hub.reach_points(),
        hub.notice(),
        phone.reach_points(),
        phone.notice()
    );
}
