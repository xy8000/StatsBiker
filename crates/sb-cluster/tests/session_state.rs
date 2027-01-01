//! Loopback rigs for the replicated session document and the late-joiner
//! snapshot (CS-09, Cluster-Session plan §6; CLU-08, CLU-09, NFR-42).
//!
//! Two and three `ClusterService` nodes on `127.0.0.1:0`, paired over the real
//! TLS loopback channel, asserting the **document view** the lane publishes
//! (`SessionLaneHandle::document_view`): plain desired values converging, the
//! event list applied exactly once and never twice across a re-sync, two
//! devices requesting the same action as two requests, the drop rule of
//! Q19/Q20 with `reconnecting cluster` and `Skip` still usable, and a late
//! joiner that shows `joining` and becomes live within 2 s (NFR-42) without
//! ever rendering a partial session.

#![cfg(feature = "session")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::session::SessionLaneHandle;
use sb_cluster::session::state::{
    KEY_APPLIED_EVENTS, KEY_FINALISED_DIGEST, KEY_FINALISED_RIDE, KEY_PHASE, KEY_RIDE_ID,
    PHASE_DISCARDED, PHASE_FINISHED, PHASE_PAUSED, PHASE_RUNNING, SECTION_SETTINGS, SessionDocView,
};
use sb_cluster::test_support::StepClock;
use sb_cluster::{ClusterConfig, ClusterService};
use sb_domain::cluster_session::SessionAction;
use sb_ports::cluster_session::{
    ClusterRidePosition, ClusterSessionState, LinkScore, PeripheralCapability, PublishedPeripheral,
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

    fn handle(&self) -> SessionLaneHandle {
        self.service.session_handle()
    }

    fn document(&self) -> SessionDocView {
        self.service.session_handle().document_view()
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

/// Wait until every node has its session document live (the Main is the
/// source, a joiner once the snapshot applied).
fn wait_joined(nodes: &[&Node], timeout_ms: u64) -> bool {
    wait_until(timeout_ms, || {
        nodes.iter().all(|node| node.document().joined)
    })
}

/// The Main's clock at its last 1 Hz tick, waited for.
fn wait_now(main: &Node) -> i64 {
    let mut now = None;
    assert!(
        wait_until(5_000, || {
            now = main.document().now_ms();
            now.is_some()
        }),
        "the Main ticks the document at 1 Hz: {:?}",
        main.document()
    );
    now.unwrap_or(0)
}

#[test]
fn clu08_desired_values_converge_and_events_apply_once_across_a_resync() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 7_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 7_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000), "the pair forms");
    assert!(
        wait_main(&[&hub, &left], HUB, 8_000),
        "the creator holds the fence"
    );
    assert!(
        wait_joined(&[&hub, &left], 6_000),
        "both members are live: hub={:?} left={:?}",
        hub.document(),
        left.document()
    );

    // The Main writes the adjusted plan and a setting; both members write
    // plain desired values — no proposal path, the document converges.
    let now = wait_now(&hub);
    hub.handle()
        .write_plan("plan-1", "{\"intervals\":[{\"watts\":210}]}", now);
    hub.handle()
        .write_setting(SECTION_SETTINGS, "retention_policy", "keepForever", now);
    left.handle().desired("watts", "240", now + 10);
    hub.handle().desired("watts", "250", now + 20);
    left.handle().desired("gear", "5", now + 15);
    assert!(
        wait_until(5_000, || {
            let (h, l) = (hub.document(), left.document());
            h.desired_value("watts") == Some("250")
                && l.desired_value("watts") == Some("250")
                && l.plan_id.as_deref() == Some("plan-1")
                && h.desired_value("gear") == Some("5")
                && l.desired_value("gear") == Some("5")
                && h.settings.get("retention_policy").map(String::as_str) == Some("keepForever")
                && l.settings.get("retention_policy").map(String::as_str) == Some("keepForever")
        }),
        "desired values converge on both members: hub={:?} left={:?}",
        hub.document(),
        left.document()
    );

    // A write of the non-Main after it imported the Main's next update still
    // reaches the Main: the per-peer bookkeeping never swallows an own write.
    assert!(
        wait_until(3_000, || hub.document().tick() >= 2),
        "the Main ticked twice: {:?}",
        hub.document()
    );
    let now = wait_now(&hub);
    left.handle().desired("scale", "95", now + 30);
    std::thread::sleep(Duration::from_millis(1_200));
    left.handle().desired("gear", "7", now + 40);
    assert!(
        wait_until(4_000, || {
            let h = hub.document();
            h.desired_value("scale") == Some("95") && h.desired_value("gear") == Some("7")
        }),
        "the non-Main's writes reach the Main: {:?}",
        hub.document()
    );

    // Two devices requesting the same action are two requests; the Main
    // applies each event exactly once, in its order.
    left.handle()
        .submit_event("e-skip-1", SessionAction::SkipInterval, now + 100);
    hub.handle()
        .submit_event("e-skip-2", SessionAction::SkipInterval, now + 101);
    hub.handle()
        .submit_event("e-pause", SessionAction::Pause, now + 102);
    hub.handle()
        .submit_event("e-stop", SessionAction::Stop, now + 103);
    assert!(
        wait_until(8_000, || {
            let (h, l) = (hub.document(), left.document());
            h.events.len() == 4
                && l.events.len() == 4
                && h.events.iter().all(|event| event.applied)
                && l.events.iter().all(|event| event.applied)
        }),
        "the events mirror and are applied: hub={:?} left={:?}",
        hub.document().events,
        left.document().events
    );
    let hub_view = hub.document();
    let left_view = left.document();
    assert_eq!(
        hub_view.applied_event_ids(),
        vec!["e-skip-1", "e-skip-2", "e-pause", "e-stop"],
        "two Skip requests are two events; the Main orders by (requested_at, id)"
    );
    assert_eq!(
        left_view.applied_event_ids(),
        hub_view.applied_event_ids(),
        "both members see the same applied marks"
    );
    assert_eq!(
        hub_view.phase(),
        Some(PHASE_DISCARDED),
        "the Stop event lands the discarded phase in the shared state"
    );
    assert_eq!(
        left_view.session.get(KEY_PHASE).map(String::as_str),
        Some(PHASE_DISCARDED)
    );
    assert_eq!(
        hub_view.session.get(KEY_APPLIED_EVENTS).map(String::as_str),
        Some("4")
    );

    // A late joiner takes one snapshot and re-syncs: an applied event is never
    // applied a second time.
    let right = node_with(RIGHT, "Pixel 9", ClusterPlatform::Phone, 7_000_000);
    pair(&hub, &right);
    assert!(
        wait_until(6_000, || right.document().joined),
        "the joiner is live: {:?}",
        right.document()
    );
    assert!(
        wait_until(4_000, || {
            !right.document().events.is_empty()
                && right.document().applied_event_ids() == hub.document().applied_event_ids()
        }),
        "the joiner's snapshot holds the applied marks: {:?}",
        right.document().events
    );
    let right_view = right.document();
    assert!(
        right_view.events.iter().all(|event| event.applied),
        "a re-sync never re-applies an event"
    );
    assert_eq!(right_view.plan_id.as_deref(), Some("plan-1"));
    assert_eq!(right_view.desired_value("watts"), Some("250"));
    assert_eq!(
        right_view
            .session
            .get(KEY_APPLIED_EVENTS)
            .map(String::as_str),
        Some("4"),
        "the applied counter never moved past four: nothing was applied twice"
    );
    assert_eq!(
        hub.document()
            .session
            .get(KEY_APPLIED_EVENTS)
            .map(String::as_str),
        Some("4")
    );
}

#[test]
fn clu09_a_late_joiner_never_renders_a_partial_session_and_is_live_within_two_seconds() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 8_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 8_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));
    assert!(wait_joined(&[&hub, &left], 6_000));

    // A session in progress: the plan, a desired value, the 1 Hz metric
    // series and an event the Main applied.
    let now = wait_now(&hub);
    hub.handle().write_plan(
        "plan-live",
        "{\"intervals\":[{\"watts\":200},{\"watts\":260}]}",
        now,
    );
    hub.handle().desired("watts", "260", now + 5);
    hub.handle()
        .publish_metric("trainer-1", "power", 245, now + 10);
    hub.handle()
        .publish_metric("trainer-1", "power", 247, now + 1_010);
    hub.handle()
        .submit_event("e-1", SessionAction::Pause, now + 20);
    assert!(
        wait_until(6_000, || {
            let view = hub.document();
            view.plan_id.as_deref() == Some("plan-live")
                && view.applied_event_ids() == vec!["e-1"]
                && view
                    .metrics
                    .values()
                    .any(|series| series.samples.len() >= 2)
        }),
        "the session is in progress: {:?}",
        hub.document()
    );

    // A third device joins mid-session.
    let right = node_with(RIGHT, "Pixel 9", ClusterPlatform::Phone, 8_000_000);
    pair(&hub, &right);
    let started = Instant::now();
    let mut ever_partial = false;
    let deadline = Instant::now() + Duration::from_millis(4_000);
    loop {
        let view = right.document();
        if !view.joined {
            // Never a partially applied session: before the snapshot applied
            // nothing of the document is rendered.
            if !view.session.is_empty()
                || view.plan_id.is_some()
                || view.plan.is_some()
                || !view.events.is_empty()
                || !view.metrics.is_empty()
                || !view.inventory.is_empty()
                || !view.desired.is_empty()
            {
                ever_partial = true;
            }
        }
        if view.joined || Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !ever_partial,
        "the joiner never renders a partial session: {:?}",
        right.document()
    );
    let view = right.document();
    assert!(view.joined, "the joiner is live: {view:?}");
    let elapsed = started.elapsed();
    assert!(
        elapsed <= Duration::from_millis(2_000),
        "NFR-42: join request → live rendering in {elapsed:?}"
    );
    assert_eq!(view.plan_id.as_deref(), Some("plan-live"));
    assert_eq!(view.desired_value("watts"), Some("260"));
    assert_eq!(view.phase(), Some(PHASE_PAUSED));
    assert_eq!(view.applied_event_ids(), vec!["e-1"]);
    assert!(
        view.metrics
            .values()
            .any(|series| { series.metric == "power" && series.samples.len() >= 2 }),
        "the snapshot carries the 1 Hz metric series: {:?}",
        view.metrics
    );
    // The joiner's numbers are the Main's at the snapshot sequence: the
    // session words agree and the increments continue from there.
    let hub_view = hub.document();
    assert_eq!(view.phase(), hub_view.phase());
    assert!(view.tick() <= hub_view.tick());
    assert!(
        wait_until(8_000, || right
            .session()
            .is_some_and(|state| !state.reconnecting)),
        "live means not reconnecting: {:?}",
        right.session()
    );
}

#[test]
fn clu08_q19_the_drop_rule_clears_values_and_skip_stays_usable_while_reconnecting() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 9_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 9_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));
    assert!(wait_joined(&[&hub, &left], 6_000));
    let now = wait_now(&hub);

    // Each member owns a peripheral and publishes its row; the Main also
    // publishes a desired value and a metric sample.
    hub.handle()
        .publish_peripherals(&[peripheral("trainer-1", "trainer")]);
    left.handle()
        .publish_peripherals(&[peripheral("hr-1", "heart_rate")]);
    hub.handle().desired("watts", "230", now);
    hub.handle().publish_metric("trainer-1", "power", 233, now);
    assert!(
        wait_until(5_000, || {
            let (h, l) = (hub.document(), left.document());
            h.inventory.contains_key("hr-1")
                && l.inventory.contains_key("trainer-1")
                && l.desired_value("watts") == Some("230")
                && !l.metrics.is_empty()
        }),
        "both inventory rows are in both views: hub={:?} left={:?}",
        hub.document(),
        left.document()
    );

    // The Main's link goes down: the non-Main drops the values it no longer
    // receives from the Main and the overview states `reconnecting cluster`.
    left.service.disconnect(&hub.device_id());
    assert!(
        wait_until(8_000, || {
            let view = left.document();
            view.reconnecting
                && !view.inventory.contains_key("trainer-1")
                && view.metrics.is_empty()
                && view.desired_value("watts").is_none()
                && view.session.is_empty()
        }),
        "the drop rule clears every foreign value: {:?}",
        left.document()
    );
    let state = left.session_state();
    assert!(
        state.reconnecting,
        "the overview states `reconnecting cluster`: {state:?}"
    );
    // The own values stay.
    assert!(left.document().inventory.contains_key("hr-1"));
    left.handle().desired("mode", "erg", now + 50);
    assert!(
        wait_until(2_000, || left.document().desired_value("mode")
            == Some("erg")),
        "the own desired value stays in the view"
    );

    // `Skip` is not disabled while the cluster is reconnecting: the event is
    // accepted as a request and applied exactly once the Main is back.
    left.handle()
        .submit_event("e-skip-left", SessionAction::SkipInterval, now + 60);
    assert!(
        wait_until(2_000, || left
            .document()
            .events
            .iter()
            .any(|event| event.id == "e-skip-left" && !event.applied)),
        "the Skip request is in the shared state: {:?}",
        left.document().events
    );

    // The Main is back: the values resync through the document, the pending
    // event applies once, and `reconnecting cluster` clears.
    left.service.connect(&hub.device_id());
    assert!(
        wait_until(8_000, || {
            let (h, l) = (hub.document(), left.document());
            l.events
                .iter()
                .any(|event| event.id == "e-skip-left" && event.applied)
                && h.events
                    .iter()
                    .any(|event| event.id == "e-skip-left" && event.applied)
        }),
        "the Skip applied once the cluster is back: hub={:?} left={:?}",
        hub.document().events,
        left.document().events
    );
    assert!(
        wait_until(6_000, || {
            let view = left.document();
            !view.reconnecting
                && view.inventory.contains_key("trainer-1")
                && view.desired_value("watts") == Some("230")
                && view.session.contains_key("seq")
        }),
        "the resync brings the Main's values back: {:?}",
        left.document()
    );
    assert!(
        wait_until(4_000, || left
            .session()
            .is_some_and(|state| !state.reconnecting)),
        "the overview leaves `reconnecting cluster`: {:?}",
        left.session()
    );
    assert_eq!(
        hub.document()
            .session
            .get(KEY_APPLIED_EVENTS)
            .map(String::as_str),
        Some("1"),
        "the event was applied exactly once"
    );
    assert_eq!(left.document().applied_event_ids(), vec!["e-skip-left"]);
    // The Main drops the values of a secondary device that stopped refreshing
    // them (Q19/Q20): the Left's own row aged out of the Main's view.
    assert!(
        wait_until(6_000, || !hub.document().inventory.contains_key("hr-1")),
        "the Main drops the stale secondary value: {:?}",
        hub.document().inventory
    );
}

#[test]
fn issue695_a_nons_main_host_position_words_and_metrics_converge_and_the_main_phase_wins() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 9_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 9_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000), "the pair forms");
    assert!(
        wait_main(&[&hub, &left], HUB, 8_000),
        "the creator holds the fence"
    );
    assert!(
        wait_joined(&[&hub, &left], 6_000),
        "both members are live: hub={:?} left={:?}",
        hub.document(),
        left.document()
    );
    let now = wait_now(&hub);
    // The session's one ride id comes from the Main (the Raft Ride entry).
    hub.handle().set_ride("ride-695");
    assert!(
        wait_until(4_000, || {
            hub.document().session.get("ride_id").map(String::as_str) == Some("ride-695")
                && left.document().session.get("ride_id").map(String::as_str) == Some("ride-695")
        }),
        "the Main writes the ride id: hub={:?} left={:?}",
        hub.document(),
        left.document()
    );
    // The non-Main ride host publishes the position words (any joined member,
    // no Main gate): every member's document view converges on them.
    left.handle().position(&ClusterRidePosition {
        phase: "running".to_string(),
        host_device_id: LEFT.to_string(),
        started_at_ms: 7_295_000,
        elapsed_ms: 9_000,
        remaining_ms: 480_000,
        block_remaining_ms: 51_000,
        interval_index: Some(1),
        repeat_index: None,
        target_w: Some(210),
        control_mode: "erg".to_string(),
        scale_percent: 100,
        ftp_w: 200,
        effective_ftp_w: 200,
        gear_level: None,
        free_ride: false,
    });
    left.handle()
        .publish_metric("left-trainer", "power", 210, now);
    left.handle()
        .publish_metric("left-strap", "heart_rate", 142, now);
    assert!(
        wait_until(5_000, || {
            let (h, l) = (hub.document(), left.document());
            let ok = |view: &SessionDocView| {
                view.session.get("host").map(String::as_str) == Some(LEFT)
                    && view.session.get("started_at_ms").map(String::as_str) == Some("7295000")
                    && view.session.get("elapsed_ms").map(String::as_str) == Some("9000")
                    && view.session.get("remaining_ms").map(String::as_str) == Some("480000")
                    && view.session.get("block_remaining_ms").map(String::as_str) == Some("51000")
                    && view.session.get("target_w").map(String::as_str) == Some("210")
                    && view.session.get("control_mode").map(String::as_str) == Some("erg")
                    && view.session.get("interval_index").map(String::as_str) == Some("1")
                    && view.metrics.values().any(|series| {
                        series.metric == "power"
                            && series.samples.last().map(|(_, v)| *v) == Some(210)
                    })
                    && view
                        .metrics
                        .values()
                        .any(|series| series.metric == "heart_rate")
            };
            ok(&h) && ok(&l)
        }),
        "the position words converge on both members: hub={:?} left={:?}",
        hub.document(),
        left.document()
    );
    // A one-shot action submitted from the non-Main is applied by the Main,
    // and the Main's applied-event phase stays the phase word of the doc.
    left.handle()
        .submit_event("e-pause-695", SessionAction::Pause, now + 10);
    assert!(
        wait_until(5_000, || {
            let (h, l) = (hub.document(), left.document());
            h.applied_event_ids() == vec!["e-pause-695"]
                && l.applied_event_ids() == vec!["e-pause-695"]
                && h.phase() == Some(PHASE_PAUSED)
                && l.phase() == Some(PHASE_PAUSED)
        }),
        "the Main applies the pause event and writes the phase: hub={:?} left={:?}",
        hub.document(),
        left.document()
    );
    // A late joiner receives the same ride read in its atomic snapshot (CLU-09).
    let right = node_with(RIGHT, "Pixel 9", ClusterPlatform::Phone, 9_500_000);
    pair(&hub, &right);
    assert!(
        wait_until(3_000, || {
            let view = right.document();
            view.joined
                && view.session.get("host").map(String::as_str) == Some(LEFT)
                && view.session.get("elapsed_ms").map(String::as_str) == Some("9000")
                && view.session.get("target_w").map(String::as_str) == Some("210")
                && view.plan.is_none()
                && view.phase() == Some(PHASE_PAUSED)
        }),
        "the late joiner's snapshot carries the ride read: {:?}",
        right.document()
    );
}

#[test]
fn issue735_a_second_ride_in_one_session_keeps_ride_words_scoped() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 10_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 10_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));
    assert!(wait_joined(&[&hub, &left], 6_000));
    let now = wait_now(&hub);

    // Ride 1: a desired value, a metric and an applied EndRide finalise it.
    hub.handle().set_ride("ride-1");
    assert!(
        wait_until(6_000, || {
            let (h, l) = (hub.document(), left.document());
            h.session.get(KEY_RIDE_ID).map(String::as_str) == Some("ride-1")
                && l.session.get(KEY_RIDE_ID).map(String::as_str) == Some("ride-1")
        }),
        "ride 1 lands on both members: hub={:?} left={:?}",
        hub.document().session,
        left.document().session
    );
    hub.handle().desired_for("watts", "200", now + 10, "ride-1");
    hub.handle()
        .publish_metric_for("trainer-1", "power", 210, now + 10, "ride-1");
    hub.handle()
        .submit_event_for("e-end-1", SessionAction::EndRide, now + 20, "ride-1");
    assert!(
        wait_until(6_000, || {
            let (h, l) = (hub.document(), left.document());
            h.phase() == Some(PHASE_FINISHED)
                && l.phase() == Some(PHASE_FINISHED)
                && h.session.get(KEY_FINALISED_RIDE).map(String::as_str) == Some("ride-1")
                && l.session.get(KEY_FINALISED_RIDE).map(String::as_str) == Some("ride-1")
        }),
        "ride 1 ends and finalises once: hub={:?} left={:?}",
        hub.document().session,
        left.document().session
    );
    let applied_before = hub.document().session.get(KEY_APPLIED_EVENTS).cloned();
    let digest_before = hub.document().session.get(KEY_FINALISED_DIGEST).cloned();

    // Ride 2 in the same session: the previous ride's parts and end are gone.
    hub.handle().set_ride("ride-2");
    assert!(
        wait_until(6_000, || {
            let (h, l) = (hub.document(), left.document());
            h.session.get(KEY_RIDE_ID).map(String::as_str) == Some("ride-2")
                && l.session.get(KEY_RIDE_ID).map(String::as_str) == Some("ride-2")
                && h.phase() == Some(PHASE_RUNNING)
                && l.phase() == Some(PHASE_RUNNING)
        }),
        "ride 2 lands as a fresh running ride: hub={:?} left={:?}",
        hub.document().session,
        left.document().session
    );
    for (who, view) in [("hub", hub.document()), ("left", left.document())] {
        assert!(view.events.is_empty(), "{who}: {:?}", view.events);
        assert!(view.desired.is_empty(), "{who}: {:?}", view.desired);
        assert!(view.metrics.is_empty(), "{who}: {:?}", view.metrics);
        assert_eq!(
            view.session.get(KEY_FINALISED_RIDE).map(String::as_str),
            Some("ride-1"),
            "{who}: ride 1's EndRide never finalises ride 2"
        );
        assert_eq!(
            view.session.get(KEY_FINALISED_DIGEST).map(String::as_str),
            digest_before.as_deref()
        );
        assert_eq!(
            view.session.get(KEY_APPLIED_EVENTS).map(String::as_str),
            applied_before.as_deref()
        );
    }

    // Ride 2's own desired, metric and Stop: discarded, never finalised.
    hub.handle().desired_for("watts", "250", now + 30, "ride-2");
    hub.handle()
        .publish_metric_for("trainer-1", "power", 250, now + 30, "ride-2");
    hub.handle()
        .submit_event_for("e-stop-2", SessionAction::Stop, now + 40, "ride-2");
    assert!(
        wait_until(6_000, || {
            let (h, l) = (hub.document(), left.document());
            h.phase() == Some(PHASE_DISCARDED)
                && l.phase() == Some(PHASE_DISCARDED)
                && h.desired_value("watts") == Some("250")
                && l.desired_value("watts") == Some("250")
                && h.metrics
                    .values()
                    .any(|series| series.samples.last().map(|(_, v)| *v) == Some(250))
                && l.metrics
                    .values()
                    .any(|series| series.samples.last().map(|(_, v)| *v) == Some(250))
                && h.applied_event_ids() == vec!["e-stop-2"]
                && l.applied_event_ids() == vec!["e-stop-2"]
        }),
        "ride 2's parts only and the Stop discarded it: hub={:?} left={:?}",
        hub.document(),
        left.document()
    );
    for (who, view) in [("hub", hub.document()), ("left", left.document())] {
        assert_eq!(
            view.session.get(KEY_FINALISED_RIDE).map(String::as_str),
            Some("ride-1"),
            "{who}: a discarded ride writes no finalisation record"
        );
    }
}
