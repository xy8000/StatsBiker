//! Loopback rigs for the one-shot actions, the acknowledgement rule, the
//! shadow log and the one finalisation of a cluster ride (CS-10,
//! Cluster-Session plan §6; CLU-10, PLT-03, DATA-02).
//!
//! Two `ClusterService` nodes on `127.0.0.1:0`, paired over the real TLS
//! loopback channel, asserting what the lane publishes: a control pressed on
//! the non-Main is an event with a unique id and a `requested at`, nothing is
//! applied locally before the Main's acknowledgement, the ≈ 5 s fallback
//! raises one quiet `not_applied` notice with the screen unchanged, every
//! member records the same ride rows in its shadow log under the one ride id,
//! the ride finalises once from the Main's log and a shadow log that
//! disagrees is a conflict for review, never a merge.

#![cfg(feature = "session")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::session::state::{
    KEY_APPLIED_EVENTS, KEY_FINALISED_AT, KEY_FINALISED_DIGEST, KEY_FINALISED_RIDE, KEY_RIDE_ID,
    PHASE_PAUSED,
};
use sb_cluster::session::{ActionOutcome, FinaliseOutcome, SessionLaneHandle};
use sb_cluster::test_support::StepClock;
use sb_cluster::{ClusterConfig, ClusterService};
use sb_domain::cluster_session::{SessionAction, ShadowLog, ShadowRow};
use sb_domain::{ConnectionLogEntry, Millis};
use sb_ports::cluster_session::{ClusterSessionState, NoticeSeverity, SessionNoticeKind};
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
const RIDE: &str = "8f3c2a1b8f3c2a1b8f3c2a1b8f3c2a1b";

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

    fn document(&self) -> sb_cluster::session::state::SessionDocView {
        self.service.session_handle().document_view()
    }

    fn shadow(&self) -> Option<ShadowLog> {
        self.service.session_handle().shadow_log()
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
        nodes
            .iter()
            .map(|node| node.service.session_handle().status())
            .all(|status| status.main_device_id.as_deref() == Some(main) && status.fence > 0)
    })
}

fn wait_joined(nodes: &[&Node], timeout_ms: u64) -> bool {
    wait_until(timeout_ms, || {
        nodes.iter().all(|node| node.document().joined)
    })
}

/// A formed pair with the hub holding the fence and both documents live.
fn pair_joined(epoch_ms: u64) -> (Node, Node) {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, epoch_ms);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, epoch_ms);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000), "the pair forms");
    assert!(
        wait_main(&[&hub, &left], HUB, 8_000),
        "the creator holds the fence"
    );
    assert!(
        wait_joined(&[&hub, &left], 8_000),
        "both members are live: hub={:?} left={:?}",
        hub.document(),
        left.document()
    );
    (hub, left)
}

/// Start the ride: the Main commits the one ride id and writes it into the
/// shared document; both members open a complete shadow log for it.
fn start_ride(hub: &Node, left: &Node) {
    hub.handle().set_ride(RIDE);
    assert!(
        wait_until(6_000, || {
            hub.document().session.get(KEY_RIDE_ID).map(String::as_str) == Some(RIDE)
                && left.document().session.get(KEY_RIDE_ID).map(String::as_str) == Some(RIDE)
        }),
        "one ride id on every member: hub={:?} left={:?}",
        hub.document().session,
        left.document().session
    );
    assert!(
        wait_until(6_000, || {
            hub.shadow()
                .is_some_and(|log| log.ride_id() == RIDE && log.is_complete())
                && left
                    .shadow()
                    .is_some_and(|log| log.ride_id() == RIDE && log.is_complete())
        }),
        "both members opened a complete shadow log: hub={:?} left={:?}",
        hub.shadow(),
        left.shadow()
    );
}

/// Issue 692: a local document write is gossiped on the write itself, not at
/// the next 25 ms session-lane tick. The median arrival on the peer document
/// sits well below `SESSION_LANE_TICK_MS`, where the tick alone would leave
/// it at the tick's phase (median ≈ 12.5 ms).
#[test]
fn gossip_goes_out_on_the_doc_write_not_the_next_tick() {
    let (hub, left) = pair_joined(74_000_000);
    let mut samples = Vec::new();
    for i in 0..25u64 {
        let key = format!("wake-{i}");
        let started = Instant::now();
        hub.handle().desired(&key, "1", 74_000_000 + i as i64);
        let mut spins = 0u64;
        while left.document().desired.get(&key).map(String::as_str) != Some("1") {
            spins += 1;
            assert!(
                spins < 50_000_000,
                "the write reached the peer document: {key}"
            );
            std::hint::spin_loop();
        }
        samples.push(started.elapsed());
    }
    samples.sort();
    let median = samples[samples.len() / 2];
    assert!(
        median < sb_testkit::test_budget(Duration::from_millis(10)),
        "median gossip delay {median:?} — the write goes out at once, not at the 25 ms tick: {samples:?}"
    );
}

#[test]
fn clu10_a_control_on_a_non_main_waits_for_the_ack_and_applies_once_with_the_same_numbers() {
    let (hub, left) = pair_joined(7_100_000);
    start_ride(&hub, &left);

    // One 1 Hz metric sample of the trainer the hub owns.
    hub.handle()
        .publish_metric("trainer-1", "power", 220, 7_101_000);
    assert!(
        wait_until(4_000, || {
            let (h, l) = (hub.document(), left.document());
            h.metrics
                .values()
                .any(|series| series.samples.contains(&(7_101_000, 220)))
                && l.metrics
                    .values()
                    .any(|series| series.samples.contains(&(7_101_000, 220)))
        }),
        "the metric mirrors on both members: hub={:?} left={:?}",
        hub.document().metrics,
        left.document().metrics
    );

    // The control is pressed on the non-Main: a pending event, no optimistic
    // apply — nothing changes here until the Main acknowledges.
    let started = Instant::now();
    let outcome = left.handle().submit_action(SessionAction::Pause);
    assert!(
        outcome.try_recv().is_err(),
        "no acknowledgement is invented locally before the Main applied it"
    );
    assert_ne!(
        left.document().phase(),
        Some(PHASE_PAUSED),
        "the screen stays as it was until the ack: {:?}",
        left.document()
    );

    // The Main orders and applies the event, and its applied mark reaches the
    // non-Main: the acknowledgement arrives with the unique id of the request.
    let applied = outcome
        .recv_timeout(Duration::from_secs(4))
        .expect("the Main acknowledged the control within 1 s");
    let ActionOutcome::Applied { id } = applied else {
        panic!("the press was acknowledged: {applied:?}");
    };
    assert!(
        id.starts_with(&left.device_id()),
        "the unique id names the requesting member: {id}"
    );
    let mirrored = started.elapsed();
    assert!(
        mirrored <= Duration::from_millis(1_500),
        "CLU-10: the action mirrored in {mirrored:?}"
    );
    assert!(
        wait_until(3_000, || {
            let (h, l) = (hub.document(), left.document());
            h.phase() == Some(PHASE_PAUSED) && l.phase() == Some(PHASE_PAUSED)
        }),
        "the state advance lands on both members: hub={:?} left={:?}",
        hub.document().phase(),
        left.document().phase()
    );
    // The same numbers: the same applied id and the same event counter.
    let hub_view = hub.document();
    let left_view = left.document();
    assert_eq!(hub_view.applied_event_ids(), vec![id.as_str()]);
    assert_eq!(left_view.applied_event_ids(), hub_view.applied_event_ids());
    assert_eq!(
        hub_view.session.get(KEY_APPLIED_EVENTS).map(String::as_str),
        Some("1"),
        "the event was applied exactly once"
    );
    assert_eq!(
        left_view
            .session
            .get(KEY_APPLIED_EVENTS)
            .map(String::as_str),
        Some("1")
    );
    // Both shadow logs carry the one ride id and the same row: same digest.
    // Wait for the metric row itself — two still-empty logs have equal
    // digests too, so the equality alone passes before the drive tick
    // recorded the sample.
    assert!(
        wait_until(2_000, || {
            let (h, l) = (hub.shadow(), left.shadow());
            h.is_some()
                && l.is_some()
                && h.as_ref().map(|log| log.digest()) == l.as_ref().map(|log| log.digest())
                && h.as_ref().is_some_and(|log| {
                    log.rows()
                        .iter()
                        .any(|row| matches!(row, ShadowRow::Metric { value: 220, .. }))
                })
                && l.as_ref().is_some_and(|log| {
                    log.rows()
                        .iter()
                        .any(|row| matches!(row, ShadowRow::Metric { value: 220, .. }))
                })
        }),
        "the shadow logs carry the same ride rows: hub={:?} left={:?}",
        hub.shadow(),
        left.shadow()
    );
    let hub_log = hub.shadow().expect("hub shadow log");
    let left_log = left.shadow().expect("left shadow log");
    assert_eq!(hub_log.ride_id(), RIDE);
    assert_eq!(left_log.ride_id(), RIDE);
    // The same rows with the same numbers, whichever order they arrived in.
    let mut hub_rows = hub_log.rows().to_vec();
    let mut left_rows = left_log.rows().to_vec();
    hub_rows.sort_by_key(|row| format!("{row:?}"));
    left_rows.sort_by_key(|row| format!("{row:?}"));
    assert_eq!(
        left_rows, hub_rows,
        "the same ride rows with the same numbers"
    );
    assert!(
        hub_log
            .rows()
            .iter()
            .any(|row| matches!(row, ShadowRow::Metric { value: 220, .. })),
        "the metric sample is a shadow row: {:?}",
        hub_log.rows()
    );
    // A second press on the non-Main is a second request with its own id.
    let second = left
        .handle()
        .submit_action(SessionAction::Next)
        .recv_timeout(Duration::from_secs(4))
        .expect("the second control is acknowledged");
    let ActionOutcome::Applied { id: second_id } = second else {
        panic!("the second press was acknowledged: {second:?}");
    };
    assert_ne!(second_id, id, "two presses are two requests with two ids");
}

#[test]
fn clu10_the_ack_rule_times_out_after_five_seconds_with_one_quiet_notice_and_the_screen_unchanged()
{
    let (hub, left) = pair_joined(7_200_000);
    start_ride(&hub, &left);
    // The link to the Main goes down: the press can reach nobody who applies
    // it, and the control still works (`Skip` is not disabled, Q19).
    left.service.disconnect(&hub.device_id());
    std::thread::sleep(Duration::from_millis(50));
    let pressed = Instant::now();
    let outcome = left.handle().submit_action(SessionAction::Pause);

    // No optimistic apply: the control waits, the screen stays as it was.
    std::thread::sleep(Duration::from_millis(1_500));
    assert!(
        outcome.try_recv().is_err(),
        "still pending inside the ≈ 5 s window"
    );
    assert_ne!(left.document().phase(), Some(PHASE_PAUSED));
    assert!(
        left.session_state()
            .notice
            .as_ref()
            .is_none_or(|notice| notice.kind != SessionNoticeKind::NotApplied),
        "no `not applied` notice while the wait is inside the timeout: {:?}",
        left.session_state().notice
    );

    // ≈ 5 s unacknowledged: the wait ends `NotApplied`.
    let resolved = outcome
        .recv_timeout(Duration::from_secs(9))
        .expect("the ~5 s fallback answers");
    let waited = pressed.elapsed();
    assert!(
        waited >= Duration::from_millis(4_500) && waited <= Duration::from_millis(8_000),
        "the fallback fires after ≈ 5 s, took {waited:?}"
    );
    let ActionOutcome::NotApplied { id } = resolved else {
        panic!("the unacknowledged press falls back: {resolved:?}");
    };
    assert!(id.starts_with(&left.device_id()), "{id}");
    // The screen is unchanged: no applied state and no paused phase.
    assert_ne!(left.document().phase(), Some(PHASE_PAUSED));
    assert!(
        left.document().applied_event_ids().is_empty(),
        "nothing was applied: {:?}",
        left.document().events
    );
    // One quiet `not applied` notice: info severity, in the session block.
    assert!(
        wait_until(2_000, || left
            .session_state()
            .notice
            .as_ref()
            .is_some_and(|notice| notice.kind == SessionNoticeKind::NotApplied)),
        "the quiet notice is published: {:?}",
        left.session_state().notice
    );
    let notice = left.session_state().notice.expect("the notice");
    assert_eq!(notice.severity, NoticeSeverity::Info, "one quiet notice");
    // Controls stay usable while the cluster is reconnecting: the press is
    // accepted as a pending request, not refused.
    let again = left.handle().submit_action(SessionAction::Next);
    std::thread::sleep(Duration::from_millis(600));
    assert!(
        again.try_recv().is_err(),
        "the control stays pending, it is not disabled while reconnecting"
    );
}

#[test]
fn clu10_the_ride_finalises_once_from_the_mains_log() {
    let (hub, left) = pair_joined(7_300_000);
    start_ride(&hub, &left);
    let sent = Instant::now();

    // A metric sample and an applied event on the ride.
    hub.handle()
        .publish_metric("trainer-1", "power", 233, 7_301_000);
    hub.handle()
        .publish_metric("trainer-1", "power", 236, 7_302_000);
    let skip = left
        .handle()
        .submit_action(SessionAction::SkipInterval)
        .recv_timeout(Duration::from_secs(4))
        .expect("the Skip is acknowledged");
    assert!(matches!(skip, ActionOutcome::Applied { .. }), "{skip:?}");

    // Both shadow logs carry the one ride id and the same numbers.
    assert!(
        wait_until(5_000, || {
            let (h, l) = (hub.shadow(), left.shadow());
            h.is_some()
                && l.is_some()
                && h.as_ref().map(|log| log.len()) == Some(3)
                && l.as_ref().map(|log| log.len()) == Some(3)
                && h.as_ref().map(ShadowLog::digest) == l.as_ref().map(ShadowLog::digest)
        }),
        "the ride rows mirror on both members: hub={:?} left={:?}",
        hub.shadow(),
        left.shadow()
    );
    let mirrored = sent.elapsed();
    assert!(
        mirrored <= Duration::from_millis(1_500),
        "CLU-10: the rows mirrored in {mirrored:?}"
    );
    let rows = hub.shadow().expect("hub shadow log");
    assert_eq!(rows.ride_id(), RIDE);
    assert_eq!(rows.len(), 3);
    let digest = rows.digest();
    assert_eq!(left.shadow().expect("left shadow log").digest(), digest);

    // End the ride: the Main applies `end ride`, finishes the phase and
    // writes the one finalisation record — its log's digest and row count.
    let ended = hub
        .handle()
        .submit_action(SessionAction::EndRide)
        .recv_timeout(Duration::from_secs(4))
        .expect("the hub's own control is acknowledged");
    assert!(matches!(ended, ActionOutcome::Applied { .. }), "{ended:?}");
    assert!(
        wait_until(5_000, || {
            hub.document()
                .session
                .get(KEY_FINALISED_RIDE)
                .map(String::as_str)
                == Some(RIDE)
                && left
                    .document()
                    .session
                    .get(KEY_FINALISED_RIDE)
                    .map(String::as_str)
                    == Some(RIDE)
                && left.shadow().is_some_and(|log| log.len() == 4)
        }),
        "the finalisation record mirrors: hub={:?} left={:?}",
        hub.document().session,
        left.document().session
    );
    let finalised_at = hub
        .document()
        .session
        .get(KEY_FINALISED_AT)
        .cloned()
        .expect("the finalisation instant");
    // The finalised digest is the Main's log digest including the EndRide row.
    let hub_log = hub.shadow().expect("hub shadow log");
    assert_eq!(
        hub_log.len(),
        4,
        "the applied EndRide is a row: {hub_log:?}"
    );
    let final_digest = hub_log.digest();
    assert_ne!(final_digest, digest);
    assert_eq!(
        hub.document()
            .session
            .get(KEY_FINALISED_DIGEST)
            .map(String::as_str),
        Some(final_digest.as_str()),
        "finalised from the Main's log: {:?}",
        hub.document().session
    );

    // Finalise once on each member, from the Main's log.
    let hub_final = hub
        .handle()
        .finalise_ride()
        .recv_timeout(Duration::from_secs(3))
        .expect("the hub finalises");
    assert_eq!(
        hub_final,
        FinaliseOutcome::Agreed {
            ride_id: RIDE.to_string(),
            digest: final_digest.clone(),
            rows: 4,
        }
    );
    let left_final = left
        .handle()
        .finalise_ride()
        .recv_timeout(Duration::from_secs(3))
        .expect("the left finalises");
    assert_eq!(
        left_final,
        FinaliseOutcome::Agreed {
            ride_id: RIDE.to_string(),
            digest: final_digest.clone(),
            rows: 4,
        },
        "the same one finalisation on every member"
    );
    assert!(hub.shadow().expect("hub shadow").is_finalised());
    assert!(left.shadow().expect("left shadow").is_finalised());
    // A second call writes, compares and merges nothing (DATA-02).
    assert_eq!(
        hub.handle()
            .finalise_ride()
            .recv_timeout(Duration::from_secs(3))
            .expect("the second finish answers"),
        FinaliseOutcome::AlreadyFinalised {
            ride_id: RIDE.to_string(),
            digest: final_digest.clone(),
            rows: 4,
        }
    );
    assert_eq!(
        left.handle()
            .finalise_ride()
            .recv_timeout(Duration::from_secs(3))
            .expect("the second finish answers"),
        FinaliseOutcome::AlreadyFinalised {
            ride_id: RIDE.to_string(),
            digest: final_digest.clone(),
            rows: 4,
        }
    );

    // A second `end ride` after the ride finished never moves the record.
    let again = left
        .handle()
        .submit_action(SessionAction::EndRide)
        .recv_timeout(Duration::from_secs(4))
        .expect("the second end ride is acknowledged");
    assert!(matches!(again, ActionOutcome::Applied { .. }), "{again:?}");
    std::thread::sleep(Duration::from_millis(1_300));
    assert_eq!(
        hub.document().session.get(KEY_FINALISED_AT).cloned(),
        Some(finalised_at),
        "finalisation happens once: {:?}",
        hub.document().session
    );
    assert_eq!(
        hub.document()
            .session
            .get(KEY_FINALISED_DIGEST)
            .map(String::as_str),
        Some(final_digest.as_str())
    );
    assert_eq!(
        hub.document()
            .session
            .get(KEY_FINALISED_RIDE)
            .map(String::as_str),
        Some(RIDE)
    );
}

#[test]
fn clu10_a_shadow_log_that_disagrees_is_a_conflict_for_review_and_never_merged() {
    let (hub, left) = pair_joined(7_400_000);
    start_ride(&hub, &left);

    // The hub's own sample is seen by both members.
    hub.handle()
        .publish_metric("trainer-1", "power", 220, 7_401_000);
    assert!(
        wait_until(4_000, || {
            hub.shadow().is_some_and(|log| log.len() == 1)
                && left.shadow().is_some_and(|log| log.len() == 1)
        }),
        "the hub's row is in both shadow logs: hub={:?} left={:?}",
        hub.shadow(),
        left.shadow()
    );

    // The link drops: the owner of the strap publishes one sample the Main
    // never receives, and the Main ends the ride without that row.
    left.service.disconnect(&hub.device_id());
    left.handle()
        .publish_metric("hr-1", "heart_rate", 142, 7_401_500);
    assert!(
        wait_until(3_000, || left.shadow().is_some_and(|log| log.len() == 2)),
        "the owner's own sample is its ride row: {:?}",
        left.shadow()
    );
    let ended = hub
        .handle()
        .submit_action(SessionAction::EndRide)
        .recv_timeout(Duration::from_secs(4))
        .expect("the hub's control is acknowledged");
    assert!(matches!(ended, ActionOutcome::Applied { .. }), "{ended:?}");
    assert!(
        wait_until(5_000, || hub
            .document()
            .session
            .get(KEY_FINALISED_RIDE)
            .map(String::as_str)
            == Some(RIDE)),
        "the Main finalised from its own log: {:?}",
        hub.document().session
    );
    let main_digest = hub
        .document()
        .session
        .get(KEY_FINALISED_DIGEST)
        .cloned()
        .expect("the finalised digest");
    assert_eq!(
        main_digest,
        hub.shadow().expect("hub shadow log").digest(),
        "the Main finalises from its own log"
    );
    assert_eq!(
        hub.handle()
            .finalise_ride()
            .recv_timeout(Duration::from_secs(3))
            .expect("the hub finalises"),
        FinaliseOutcome::Agreed {
            ride_id: RIDE.to_string(),
            digest: main_digest.clone(),
            rows: 2,
        },
        "the Main's own log agrees with itself"
    );

    // The link returns: the left's shadow log gains the Main's rows and still
    // holds its own sample. Its log disagrees with the Main's log.
    left.service.connect(&hub.device_id());
    assert!(
        wait_until(8_000, || {
            left.document()
                .session
                .get(KEY_FINALISED_RIDE)
                .map(String::as_str)
                == Some(RIDE)
                && left.shadow().is_some_and(|log| log.len() >= 3)
        }),
        "the left sees the Main's rows and the finalisation: doc={:?} shadow={:?}",
        left.document().session,
        left.shadow()
    );
    let left_log = left.shadow().expect("left shadow log");
    assert_eq!(left_log.ride_id(), RIDE);
    assert_ne!(left_log.digest(), main_digest);

    let outcome = left
        .handle()
        .finalise_ride()
        .recv_timeout(Duration::from_secs(3))
        .expect("the left finalises");
    let FinaliseOutcome::Conflict {
        ride_id,
        digest,
        rows,
        local_digest,
        local_rows,
    } = outcome
    else {
        panic!("the disagreeing shadow log is a conflict: {outcome:?}");
    };
    assert_eq!(ride_id, RIDE);
    // Never merged: the finalisation is the Main's log, not a union.
    assert_eq!(digest, main_digest, "finalised from the Main's log");
    assert_eq!(rows, 2, "the Main's row count");
    assert_eq!(local_digest, left_log.digest());
    assert_eq!(local_rows, left_log.len());
    assert!(local_rows > rows, "the left holds a row the Main lacked");
    assert_ne!(local_digest, digest);
    // §7 point 8: the conflict record is one `notice` row of the ride's
    // connection log; the History detail is the review surface.
    let record = ConnectionLogEntry::shadow_log_conflict(Millis::from_millis(4_000));
    assert_eq!(record.kind(), "notice");
    assert!(
        record.to_line().contains("notice=shadow_log_conflict"),
        "{}",
        record.to_line()
    );
    // The one finalisation record in the shared state never moved: nothing
    // was merged into it by the arrived row or the conflict.
    assert_eq!(
        hub.document()
            .session
            .get(KEY_FINALISED_DIGEST)
            .map(String::as_str),
        Some(main_digest.as_str())
    );
    assert_eq!(
        left.document()
            .session
            .get(KEY_FINALISED_DIGEST)
            .map(String::as_str),
        Some(main_digest.as_str())
    );
    assert_eq!(
        left.document()
            .session
            .get(KEY_FINALISED_RIDE)
            .map(String::as_str),
        Some(RIDE)
    );
    // Finalise once: even the conflicting member does not compare again.
    assert!(matches!(
        left.handle()
            .finalise_ride()
            .recv_timeout(Duration::from_secs(3))
            .expect("the second finalise answers"),
        FinaliseOutcome::AlreadyFinalised { .. }
    ));
    assert!(
        left.shadow().expect("left shadow log").is_finalised(),
        "the conflict is recorded once on the shadow log"
    );
}

#[test]
fn issue735_a_second_ride_in_one_session_has_only_its_own_shadow_rows_and_finalisation() {
    const RIDE2: &str = "8f3c2a1b8f3c2a1b8f3c2a1b8f3c2a1c";
    let (hub, left) = pair_joined(7_800_000);
    start_ride(&hub, &left);

    // Ride 1: one metric and its EndRide — finalised once.
    hub.handle()
        .publish_metric("trainer-1", "power", 200, 7_800_500);
    let ended = hub
        .handle()
        .submit_action(SessionAction::EndRide)
        .recv_timeout(Duration::from_secs(4))
        .expect("ride 1's EndRide is acknowledged");
    assert!(matches!(ended, ActionOutcome::Applied { .. }), "{ended:?}");
    assert!(
        wait_until(5_000, || {
            hub.document()
                .session
                .get(KEY_FINALISED_RIDE)
                .map(String::as_str)
                == Some(RIDE)
        }),
        "ride 1 finalised: {:?}",
        hub.document().session
    );
    let ride1_digest = hub
        .document()
        .session
        .get(KEY_FINALISED_DIGEST)
        .cloned()
        .expect("ride 1's digest");

    // Ride 2 in the same session: one metric and its own EndRide.
    hub.handle().set_ride(RIDE2);
    assert!(
        wait_until(6_000, || {
            hub.document().session.get(KEY_RIDE_ID).map(String::as_str) == Some(RIDE2)
                && left.document().session.get(KEY_RIDE_ID).map(String::as_str) == Some(RIDE2)
                && hub
                    .shadow()
                    .is_some_and(|log| log.ride_id() == RIDE2 && log.is_complete())
                && left
                    .shadow()
                    .is_some_and(|log| log.ride_id() == RIDE2 && log.is_complete())
        }),
        "ride 2 lands with fresh shadow logs: hub={:?} left={:?}",
        hub.shadow(),
        left.shadow()
    );
    hub.handle()
        .publish_metric("trainer-1", "power", 250, 7_801_500);
    let ended2 = hub
        .handle()
        .submit_action(SessionAction::EndRide)
        .recv_timeout(Duration::from_secs(4))
        .expect("ride 2's EndRide is acknowledged");
    assert!(
        matches!(ended2, ActionOutcome::Applied { .. }),
        "{ended2:?}"
    );
    assert!(
        wait_until(5_000, || {
            hub.document()
                .session
                .get(KEY_FINALISED_RIDE)
                .map(String::as_str)
                == Some(RIDE2)
                && left
                    .document()
                    .session
                    .get(KEY_FINALISED_RIDE)
                    .map(String::as_str)
                    == Some(RIDE2)
        }),
        "ride 2 finalises under its own id: hub={:?} left={:?}",
        hub.document().session,
        left.document().session
    );
    let ride2_log = hub.shadow().expect("hub shadow log");
    assert_eq!(ride2_log.ride_id(), RIDE2);
    assert_eq!(
        ride2_log.len(),
        2,
        "only ride 2's metric and EndRide become rows: {ride2_log:?}"
    );
    let ride2_digest = hub
        .document()
        .session
        .get(KEY_FINALISED_DIGEST)
        .cloned()
        .expect("ride 2's digest");
    assert_ne!(
        ride2_digest, ride1_digest,
        "the finalisation record is ride 2's own log, not ride 1's"
    );
}
