//! Loopback foreign-use rigs (CS-11, Cluster-Session plan §6; CLU-16, LIVE-06,
//! NFR-46, NFR-47).
//!
//! Two and three `ClusterService` nodes on `127.0.0.1:0`, paired over the real
//! TLS loopback channel, asserting the proxied use of a peripheral another
//! device owns:
//!
//! * the live reading path — the owner publishes a reading with its receipt
//!   timestamp, every consumer receives it with the `via <device>` label and
//!   the owner's timestamp unchanged; NFR-46 (heart rate ≤ 600 ms p95, power
//!   ≤ 300 ms p95) measured on the loopback rig;
//! * the stale rule — a stream whose last reading is 2 s old reads `stale`
//!   (LIVE-06) and leaves the live list, and the first fresh reading clears
//!   it;
//! * the routed command path — intent on a controller that does not own the
//!   peripheral → owner → write under its on-demand permit → ack back to the
//!   controller; NFR-47 (≤ 400 ms p95, ≤ 800 ms max over 100 setpoint
//!   changes); a stale fence and an unknown peripheral are refused with the
//!   verdict on the ack.

#![cfg(feature = "session")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sb_cluster::session::{PermitOutcome, SessionLaneHandle};
use sb_cluster::test_support::StepClock;
use sb_cluster::{ClusterConfig, ClusterService};
use sb_domain::cluster_session::WriteVerdict;
use sb_ports::cluster_session::{
    ClusterSessionState, LinkScore, PeripheralCapability, PeripheralState, ProxiedReading,
    PublishedPeripheral, SessionCommand,
};
use sb_ports::{
    ClusterCommandSink, ClusterLogKind, ClusterPlatform, ClusterServicePort, ClusterTransportKind,
    ClusterTrustStorePort, PeerAdvert, short_id,
};
use sb_testkit::{
    InMemoryClusterDiscovery, InMemoryClusterReplication, InMemoryClusterTrust, InMemorySecrets,
};

const DATA_VERSION: u32 = 40;
const HUB: &str = "00000000000000000000000000000031";
const LEFT: &str = "00000000000000000000000000000032";
const RIGHT: &str = "00000000000000000000000000000033";
const EPOCH_MS: u64 = 20_000_000;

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
        std::thread::sleep(Duration::from_millis(5));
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

fn peripheral(id: &str, kind: &str, capability: PeripheralCapability) -> PublishedPeripheral {
    PublishedPeripheral {
        peripheral_id: id.to_string(),
        name: format!("{kind} {id}"),
        kind: kind.to_string(),
        protocol: "ble".to_string(),
        capability,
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
        nodes.iter().all(|node| {
            let status = node.service.session_handle().status();
            status.main_device_id.as_deref() == Some(main) && status.fence > 0
        })
    })
}

fn wait_all_voters(nodes: &[&Node], timeout_ms: u64) -> bool {
    wait_until(timeout_ms, || {
        nodes.iter().all(|node| {
            let status = node.service.session_handle().status();
            status.members.len() == nodes.len() && status.learners.is_empty() && !status.joint
        })
    })
}

fn owner_of(node: &Node, peripheral_id: &str) -> Option<String> {
    node.session().and_then(|session| {
        session
            .leases
            .iter()
            .find(|lease| lease.peripheral_id == peripheral_id)
            .map(|lease| lease.owner_device_id.clone())
    })
}

/// The 95th percentile of the samples (nearest-rank).
fn p95(mut samples: Vec<u64>) -> u64 {
    samples.sort_unstable();
    let index = (samples.len() * 95).div_ceil(100).saturating_sub(1);
    samples[index.min(samples.len() - 1)]
}

/// Wait until `check` answers with 1 ms polling; answers the elapsed ms.
fn wait_latency(mut check: impl FnMut() -> bool) -> Option<u64> {
    let started = Instant::now();
    loop {
        if check() {
            return Some(started.elapsed().as_millis() as u64);
        }
        if started.elapsed() >= Duration::from_millis(2_000) {
            return None;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn three_nodes(tag: u64) -> (Node, Node, Node) {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, EPOCH_MS + tag);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, EPOCH_MS + tag);
    let right = node_with(RIGHT, "Pixel 9", ClusterPlatform::Phone, EPOCH_MS + tag);
    pair(&hub, &left);
    pair(&hub, &right);
    pair(&left, &right);
    assert!(
        wait_members(&[&hub, &left, &right], 3, 20_000),
        "N = 3 on every member"
    );
    assert!(wait_all_voters(&[&hub, &left, &right], 10_000));
    assert!(wait_main(&[&hub, &left, &right], HUB, 10_000));
    (hub, left, right)
}

/// CLU-16 / NFR-46: the owner streams readings to every consumer with its
/// receipt timestamp and the `via <device>` label; heart rate ≤ 600 ms p95
/// and power ≤ 300 ms p95 from the owner's publish to the consumer; a
/// reading of a peripheral the publisher does not own is dropped.
#[test]
fn clu16_proxied_readings_reach_the_consumer_with_receipt_timestamp_and_via_nfr46() {
    let (hub, left, _right) = three_nodes(1);
    // The phone owns the strap and a power meter; the laptop owns nothing.
    left.service.publish_peripherals(&[
        peripheral("h1", "heart_rate", PeripheralCapability::Read),
        peripheral("p1", "power", PeripheralCapability::Read),
    ]);
    assert!(
        wait_until(3_000, || owner_of(&hub, "h1").as_deref() == Some(LEFT)
            && owner_of(&hub, "p1").as_deref() == Some(LEFT)
            && owner_of(&left, "h1").as_deref() == Some(LEFT)
            && owner_of(&left, "p1").as_deref() == Some(LEFT)),
        "both rows reach the laptop: {:?}",
        hub.session_state().leases
    );
    let owner = left.service.session_handle();
    let consumer = hub.service.session_handle();

    let mut hr_latencies = Vec::new();
    for index in 0..30i64 {
        let reading = ProxiedReading {
            peripheral_id: "h1".to_string(),
            metric: "heart_rate".to_string(),
            value: 130 + index,
            owner_receipt_ms: 19_000_000 + index * 100,
            // The lane stamps the owner's own id on the wire; a wrong value
            // from the caller is replaced.
            via_device_id: "someone-else".to_string(),
        };
        let expected = ProxiedReading {
            via_device_id: LEFT.to_string(),
            ..reading.clone()
        };
        owner.publish_reading(&reading);
        let latency = wait_latency(|| consumer.proxied_readings().contains(&expected))
            .unwrap_or_else(|| {
                panic!(
                    "the heart-rate reading {index} reached the laptop: {:?}",
                    consumer.proxied_readings()
                )
            });
        hr_latencies.push(latency);
    }
    let mut power_latencies = Vec::new();
    for index in 0..30i64 {
        let expected = ProxiedReading {
            peripheral_id: "p1".to_string(),
            metric: "power".to_string(),
            value: 200 + index,
            owner_receipt_ms: 19_500_000 + index * 100,
            via_device_id: LEFT.to_string(),
        };
        owner.publish_reading(&expected);
        let latency = wait_latency(|| consumer.proxied_readings().contains(&expected))
            .unwrap_or_else(|| {
                panic!(
                    "the power reading {index} reached the laptop: {:?}",
                    consumer.proxied_readings()
                )
            });
        power_latencies.push(latency);
    }
    let hr_p95 = p95(hr_latencies);
    let power_p95 = p95(power_latencies);
    assert!(
        hr_p95 <= 600,
        "NFR-46: heart rate over the mesh ≤ 600 ms p95, measured {hr_p95} ms"
    );
    assert!(
        power_p95 <= 300,
        "NFR-46: power over the mesh ≤ 300 ms p95, measured {power_p95} ms"
    );

    // The lease row on every consumer carries `via Pixel 8` and the age of
    // the reading received here — the chip's `via <device>` data.
    assert!(
        wait_until(1_000, || {
            hub.session_state().leases.iter().any(|lease| {
                lease.peripheral_id == "p1"
                    && lease.via_device_id.as_deref() == Some(LEFT)
                    && lease.via_device_name.as_deref() == Some("Pixel 8")
                    && lease.received_age_ms.is_some_and(|age| age < 2_000)
                    && lease.state == PeripheralState::Permit
            })
        }),
        "the laptop's lease carries via Pixel 8: {:?}",
        hub.session_state().leases
    );
    // The reception timestamp is the owner's: the reading holds the owner's
    // receipt instant unchanged.
    let held = consumer
        .proxied_readings()
        .into_iter()
        .find(|reading| reading.peripheral_id == "p1")
        .expect("the fresh power reading is held");
    assert_eq!(held.owner_receipt_ms, 19_500_000 + 29 * 100);

    // A reading published by a member that does not own the peripheral is
    // dropped: it reaches neither the consumer list nor another peer.
    hub.service
        .session_handle()
        .publish_reading(&ProxiedReading {
            peripheral_id: "h1".to_string(),
            metric: "heart_rate".to_string(),
            value: 1,
            owner_receipt_ms: 1,
            via_device_id: LEFT.to_string(),
        });
    std::thread::sleep(Duration::from_millis(150));
    assert!(
        consumer
            .proxied_readings()
            .iter()
            .all(|reading| reading.value != 1),
        "only the owner publishes a stream"
    );
}

/// CLU-16 / LIVE-06: a stream whose last reading is 2 s old reads `stale`,
/// leaves the fresh list, and the first reading after the resume clears it.
#[test]
fn clu16_a_stopped_stream_reads_stale_within_two_seconds_and_a_fresh_reading_clears_it() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, EPOCH_MS + 2);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, EPOCH_MS + 2);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));
    left.service
        .publish_peripherals(&[peripheral("h1", "heart_rate", PeripheralCapability::Read)]);
    assert!(wait_until(3_000, || {
        owner_of(&hub, "h1").as_deref() == Some(LEFT)
            && owner_of(&left, "h1").as_deref() == Some(LEFT)
    }));
    let owner = left.service.session_handle();
    let consumer = hub.service.session_handle();

    let reading = ProxiedReading {
        peripheral_id: "h1".to_string(),
        metric: "heart_rate".to_string(),
        value: 141,
        owner_receipt_ms: 19_900_000,
        via_device_id: LEFT.to_string(),
    };
    owner.publish_reading(&reading);
    assert!(wait_until(1_000, || consumer
        .proxied_readings()
        .contains(&reading)));
    assert_eq!(
        hub.session_state()
            .leases
            .iter()
            .find(|lease| lease.peripheral_id == "h1")
            .map(|lease| lease.state),
        Some(PeripheralState::Permit),
        "a fresh reading is live, not stale"
    );

    // The owner stops publishing (app paused): the stream goes stale at 2 s.
    let stopped = Instant::now();
    assert!(
        wait_until(2_400, || {
            hub.session_state()
                .leases
                .iter()
                .find(|lease| lease.peripheral_id == "h1")
                .is_some_and(|lease| lease.state == PeripheralState::Stale)
        }),
        "the stream reads stale within 2 s: {:?}",
        hub.session_state().leases
    );
    assert!(
        stopped.elapsed() >= Duration::from_millis(1_900),
        "no stream goes stale before its 2 s window: {:?}",
        stopped.elapsed()
    );
    assert!(
        stopped.elapsed() <= Duration::from_millis(2_400),
        "the stream reads stale within 2 s (LIVE-06): {:?}",
        stopped.elapsed()
    );
    assert!(
        consumer.proxied_readings().is_empty(),
        "a stale reading is not shown as live"
    );
    // The resume: one fresh reading clears the stale state at once.
    let resumed = ProxiedReading {
        value: 145,
        owner_receipt_ms: 19_902_500,
        ..reading.clone()
    };
    owner.publish_reading(&resumed);
    assert!(
        wait_until(1_000, || {
            consumer.proxied_readings().contains(&resumed)
                && hub
                    .session_state()
                    .leases
                    .iter()
                    .find(|lease| lease.peripheral_id == "h1")
                    .is_some_and(|lease| {
                        lease.state == PeripheralState::Permit
                            && lease.received_age_ms.is_some_and(|age| age < 2_000)
                    })
        }),
        "a fresh reading clears the stale state: {:?}",
        hub.session_state().leases
    );
}

/// CLU-16 / NFR-47: a command from a controller that does not own the trainer
/// is routed to the owner, written by the owner under its on-demand permit
/// and acknowledged back to the controller — ≤ 400 ms p95 and ≤ 800 ms max
/// over 100 setpoint changes; a stale fence and an unknown peripheral are
/// refused with the verdict on the ack.
#[test]
fn clu16_routed_commands_reach_the_owner_and_are_acknowledged_back_nfr47() {
    let (hub, left, _right) = three_nodes(3);
    hub.service
        .publish_peripherals(&[peripheral("t1", "trainer", PeripheralCapability::Control)]);
    assert!(
        wait_until(3_000, || owner_of(&hub, "t1").as_deref() == Some(HUB)
            && owner_of(&left, "t1").as_deref() == Some(HUB)),
        "the trainer row reaches the phone: hub={:?} left={:?}",
        hub.session_state().leases,
        left.session_state().leases
    );
    let owner = hub.service.session_handle();
    let controller = left.service.session_handle();

    // Issue 734: the owner's shell writes each accepted command and reports the
    // outcome; the ack follows the trainer's acknowledgement.
    #[derive(Clone)]
    struct RecordingSink {
        handle: SessionLaneHandle,
        wrote: Arc<AtomicBool>,
        seen: Arc<Mutex<Vec<(String, u64)>>>,
    }
    impl ClusterCommandSink for RecordingSink {
        fn command(&self, command: &SessionCommand, fence: u64) {
            if let Ok(mut seen) = self.seen.lock() {
                seen.push((command.command_id.clone(), fence));
            }
            self.handle
                .complete_command(&command.command_id, self.wrote.load(Ordering::SeqCst));
        }
    }
    let wrote = Arc::new(AtomicBool::new(true));
    let seen = Arc::new(Mutex::new(Vec::new()));
    hub.service.set_command_sink(Arc::new(RecordingSink {
        handle: owner.clone(),
        wrote: Arc::clone(&wrote),
        seen: Arc::clone(&seen),
    }));

    let PermitOutcome::Granted(permit) = owner
        .request_permit("t1")
        .recv_timeout(Duration::from_secs(8))
        .expect("the owner's permit request answers")
    else {
        panic!("a quorum of 2 of 3 grants the owner's permit");
    };
    assert!(owner.write_gate("t1").is_some_and(|gate| gate.allowed()));

    let mut latencies = Vec::new();
    let mut last_fence = permit.fence;
    for index in 0..100i64 {
        // Keep the on-demand permit valid across the 100 changes: renew only
        // while values change, as the owner does.
        let fence = match owner.permit("t1") {
            Some(held) if owner.write_gate("t1").is_some_and(|gate| gate.allowed()) => held.fence,
            _ => match owner
                .renew_permit("t1", true)
                .recv_timeout(Duration::from_secs(5))
                .expect("the renewal answers")
            {
                PermitOutcome::Renewed(renewed) => renewed.fence,
                other => match owner
                    .request_permit("t1")
                    .recv_timeout(Duration::from_secs(5))
                    .expect("the request answers")
                {
                    PermitOutcome::Granted(granted) => granted.fence,
                    failed => {
                        panic!("the owner keeps its permit across the loop: {failed:?} / {other:?}")
                    }
                },
            },
        };
        last_fence = fence;
        let command_id = format!("cmd-{index}");
        let command = SessionCommand {
            command_id: command_id.clone(),
            peripheral_id: "t1".to_string(),
            action: "set_target".to_string(),
            value: Some(200 + index % 50),
            fence,
            requested_at_ms: 20_000_000 + index,
        };
        controller.send_command(&command);
        let latency = wait_latency(|| {
            controller
                .command_acks()
                .iter()
                .any(|ack| ack.command_id == command_id)
        })
        .unwrap_or_else(|| panic!("the ack of {command_id} reaches the controller"));
        latencies.push(latency);
    }
    let acks = controller.command_acks();
    assert_eq!(acks.len(), 64, "the ack ring is bounded");
    let last = acks.last().expect("an ack is held");
    assert_eq!(last.command_id, "cmd-99");
    assert_eq!(last.verdict, WriteVerdict::Allowed);
    assert_eq!(last.owner_device_id, HUB);
    assert_eq!(last.fence, last_fence);
    assert!(
        wait_until(2_000, || {
            let controller_log = left.service.cluster_log();
            let owner_log = hub.service.cluster_log();
            let sent = controller_log
                .iter()
                .any(|entry| entry.kind.word() == "commandSent");
            let acked = controller_log
                .iter()
                .any(|entry| entry.kind.word() == "commandAcked");
            let written = owner_log
                .iter()
                .any(|entry| entry.kind.word() == "commandWritten");
            sent && acked && written
        }),
        "the command round trip leaves commandSent/commandAcked on the controller and commandWritten on the owner: controller={:?} owner={:?}",
        left.service.cluster_log(),
        hub.service.cluster_log()
    );
    assert!(
        seen.lock()
            .map(|seen| seen
                .iter()
                .any(|(id, fence)| id == "cmd-99" && *fence == permit.fence))
            .unwrap_or(false),
        "the owner's sink received cmd-99 under the permit fence"
    );
    assert!(
        last.at_ms >= 20_000_099,
        "the ack carries the owner's instant: {}",
        last.at_ms
    );
    let measured_p95 = p95(latencies.clone());
    let measured_max = latencies.iter().copied().max().unwrap_or_default();
    assert!(
        measured_p95 <= 400,
        "NFR-47: routed control ≤ 400 ms p95, measured {measured_p95} ms"
    );
    assert!(
        measured_max <= 800,
        "NFR-47: routed control ≤ 800 ms max, measured {measured_max} ms"
    );

    // A stale fence is refused at the owner's door, verdict on the ack.
    controller.send_command(&SessionCommand {
        command_id: "cmd-stale".to_string(),
        peripheral_id: "t1".to_string(),
        action: "set_target".to_string(),
        value: Some(250),
        fence: last_fence + 1,
        requested_at_ms: 20_000_200,
    });
    assert!(
        wait_until(1_000, || controller
            .command_acks()
            .iter()
            .any(|ack| ack.command_id == "cmd-stale")),
        "the refusal reaches the controller"
    );
    let refused = controller
        .command_acks()
        .into_iter()
        .find(|ack| ack.command_id == "cmd-stale")
        .expect("the refusal ack");
    assert_eq!(refused.verdict, WriteVerdict::FenceMismatch);
    assert_eq!(refused.owner_device_id, HUB);
    assert!(
        seen.lock()
            .map(|seen| seen.iter().all(|(id, _)| id != "cmd-stale"))
            .unwrap_or(false),
        "a stale fence is refused at the door: the sink is never called"
    );

    // A command for a peripheral nobody published is refused at once.
    controller.send_command(&SessionCommand {
        command_id: "cmd-unknown".to_string(),
        peripheral_id: "nope".to_string(),
        action: "set_target".to_string(),
        value: Some(250),
        fence: permit.fence,
        requested_at_ms: 20_000_300,
    });
    assert!(
        wait_until(1_000, || controller
            .command_acks()
            .iter()
            .any(|ack| ack.command_id == "cmd-unknown")),
        "an unknown peripheral is acknowledged as refused"
    );
    let unknown = controller
        .command_acks()
        .into_iter()
        .find(|ack| ack.command_id == "cmd-unknown")
        .expect("the unknown ack");
    assert_eq!(unknown.verdict, WriteVerdict::NotOwner);

    // A command at the owner's own door is answered locally at once.
    let live_fence = match owner.permit("t1") {
        Some(held) if owner.write_gate("t1").is_some_and(|gate| gate.allowed()) => held.fence,
        _ => match owner
            .request_permit("t1")
            .recv_timeout(Duration::from_secs(5))
            .expect("the request answers")
        {
            PermitOutcome::Granted(granted) => granted.fence,
            other => panic!("the owner asks for a fresh permit: {other:?}"),
        },
    };
    assert!(owner.write_gate("t1").is_some_and(|gate| gate.allowed()));
    owner.send_command(&SessionCommand {
        command_id: "cmd-local".to_string(),
        peripheral_id: "t1".to_string(),
        action: "set_target".to_string(),
        value: Some(220),
        fence: live_fence,
        requested_at_ms: 20_000_400,
    });
    assert!(
        wait_until(1_000, || owner
            .command_acks()
            .iter()
            .any(|ack| ack.command_id == "cmd-local")),
        "the owner's own command is acknowledged locally"
    );
    let local = owner
        .command_acks()
        .into_iter()
        .find(|ack| ack.command_id == "cmd-local")
        .expect("the local ack");
    assert_eq!(local.verdict, WriteVerdict::Allowed);
    assert_eq!(local.owner_device_id, HUB);
}

/// Issue 734: an accepted routed command whose owner reports a failed write
/// (or reports nothing inside the budget) is acknowledged `WriteFailed`, never
/// `Allowed`.
#[test]
fn clu16_owner_write_failure_and_timeout_ack_write_failed() {
    let (hub, left, _right) = three_nodes(734);
    hub.service
        .publish_peripherals(&[peripheral("t1", "trainer", PeripheralCapability::Control)]);
    assert!(
        wait_until(3_000, || owner_of(&hub, "t1").as_deref() == Some(HUB)
            && owner_of(&left, "t1").as_deref() == Some(HUB)),
        "the trainer row reaches the phone: hub={:?} left={:?}",
        hub.session_state().leases,
        left.session_state().leases
    );
    let owner = hub.service.session_handle();
    let controller = left.service.session_handle();
    let PermitOutcome::Granted(permit) = owner
        .request_permit("t1")
        .recv_timeout(Duration::from_secs(8))
        .expect("the owner's permit request answers")
    else {
        panic!("a quorum of 2 of 3 grants the owner's permit");
    };

    // A sink that never reports the outcome: the owner's write budget expires.
    struct SilentSink {
        handle: SessionLaneHandle,
        seen: Arc<Mutex<Vec<String>>>,
    }
    impl ClusterCommandSink for SilentSink {
        fn command(&self, command: &SessionCommand, _fence: u64) {
            let _ = self.handle;
            if let Ok(mut seen) = self.seen.lock() {
                seen.push(command.command_id.clone());
            }
        }
    }
    let seen = Arc::new(Mutex::new(Vec::new()));
    hub.service.set_command_sink(Arc::new(SilentSink {
        handle: owner.clone(),
        seen: Arc::clone(&seen),
    }));
    controller.send_command(&SessionCommand {
        command_id: "cmd-silent".to_string(),
        peripheral_id: "t1".to_string(),
        action: "set_target".to_string(),
        value: Some(180),
        fence: permit.fence,
        requested_at_ms: 20_000_000,
    });
    assert!(
        wait_until(5_000, || controller
            .command_acks()
            .iter()
            .any(|ack| ack.command_id == "cmd-silent")),
        "the silent write times out into an ack"
    );
    let silent = controller
        .command_acks()
        .into_iter()
        .find(|ack| ack.command_id == "cmd-silent")
        .expect("the timeout ack");
    assert_eq!(silent.verdict, WriteVerdict::WriteFailed);
    assert!(
        seen.lock()
            .map(|seen| seen.iter().any(|id| id == "cmd-silent"))
            .unwrap_or(false),
        "the sink received the accepted command before the timeout"
    );

    // A sink that reports a failed trainer write answers WriteFailed.
    struct FailingSink(SessionLaneHandle);
    impl ClusterCommandSink for FailingSink {
        fn command(&self, command: &SessionCommand, _fence: u64) {
            self.0.complete_command(&command.command_id, false);
        }
    }
    hub.service
        .set_command_sink(Arc::new(FailingSink(owner.clone())));
    let fence = match owner.permit("t1") {
        Some(held) if owner.write_gate("t1").is_some_and(|gate| gate.allowed()) => held.fence,
        _ => match owner
            .request_permit("t1")
            .recv_timeout(Duration::from_secs(5))
            .expect("the request answers")
        {
            PermitOutcome::Granted(granted) => granted.fence,
            other => panic!("the owner asks for a fresh permit: {other:?}"),
        },
    };
    controller.send_command(&SessionCommand {
        command_id: "cmd-failed".to_string(),
        peripheral_id: "t1".to_string(),
        action: "set_target".to_string(),
        value: Some(185),
        fence,
        requested_at_ms: 20_000_500,
    });
    assert!(
        wait_until(1_000, || controller
            .command_acks()
            .iter()
            .any(|ack| ack.command_id == "cmd-failed")),
        "the failed write is acknowledged"
    );
    let failed = controller
        .command_acks()
        .into_iter()
        .find(|ack| ack.command_id == "cmd-failed")
        .expect("the failure ack");
    assert_eq!(failed.verdict, WriteVerdict::WriteFailed);
}

/// Issue 734: a routed command whose owner cannot take a permit (the pair's
/// Mirror is never a permit holder) is acknowledged `NoPermit`, and the sink
/// never sees it.
#[test]
fn clu16_pair_mirror_owner_command_is_acknowledged_no_permit() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 11_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 11_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));
    left.service
        .publish_peripherals(&[peripheral("h1", "trainer", PeripheralCapability::Control)]);
    assert!(
        wait_until(3_000, || owner_of(&left, "h1").as_deref() == Some(LEFT)
            && owner_of(&hub, "h1").as_deref() == Some(LEFT)),
        "the mirror owns the trainer: left={:?} hub={:?}",
        left.session_state().leases,
        hub.session_state().leases
    );
    struct RecordingSink(Arc<Mutex<Vec<(String, u64)>>>);
    impl ClusterCommandSink for RecordingSink {
        fn command(&self, command: &SessionCommand, fence: u64) {
            if let Ok(mut seen) = self.0.lock() {
                seen.push((command.command_id.clone(), fence));
            }
        }
    }
    let seen = Arc::new(Mutex::new(Vec::new()));
    left.service
        .set_command_sink(Arc::new(RecordingSink(Arc::clone(&seen))));
    let controller = hub.service.session_handle();
    controller.send_command(&SessionCommand {
        command_id: "cmd-pair".to_string(),
        peripheral_id: "h1".to_string(),
        action: "set_target".to_string(),
        value: Some(160),
        fence: 0,
        requested_at_ms: 20_000_000,
    });
    assert!(
        wait_until(5_000, || controller
            .command_acks()
            .iter()
            .any(|ack| ack.command_id == "cmd-pair")),
        "the mirror's refusal answers the controller"
    );
    let ack = controller
        .command_acks()
        .into_iter()
        .find(|ack| ack.command_id == "cmd-pair")
        .expect("the refusal ack");
    assert_eq!(ack.verdict, WriteVerdict::NoPermit);
    assert!(
        seen.lock()
            .map(|seen| seen.iter().all(|(id, _)| id != "cmd-pair"))
            .unwrap_or(false),
        "a refused permit never reaches the sink"
    );
}

/// Issue 734: a routed command arriving at the owner with no sink installed
/// is acknowledged `WriteFailed` (never `Allowed`), and one arriving with
/// quorum but no active permit asks for one on demand and hands the command
/// to the sink under the granted fence.
#[test]
fn clu16_owner_door_without_sink_and_with_on_demand_permit() {
    let (hub, left, _right) = three_nodes(735);
    hub.service
        .publish_peripherals(&[peripheral("t1", "trainer", PeripheralCapability::Control)]);
    assert!(
        wait_until(3_000, || owner_of(&hub, "t1").as_deref() == Some(HUB)
            && owner_of(&left, "t1").as_deref() == Some(HUB)),
        "the trainer row reaches the phone: hub={:?} left={:?}",
        hub.session_state().leases,
        left.session_state().leases
    );
    let controller = left.service.session_handle();

    // No sink on the owner: an accepted command has nowhere to be written.
    controller.send_command(&SessionCommand {
        command_id: "cmd-no-sink".to_string(),
        peripheral_id: "t1".to_string(),
        action: "set_target".to_string(),
        value: Some(150),
        fence: 0,
        requested_at_ms: 20_000_000,
    });
    assert!(
        wait_until(5_000, || controller
            .command_acks()
            .iter()
            .any(|ack| ack.command_id == "cmd-no-sink")),
        "the no-sink command is acknowledged"
    );
    let no_sink = controller
        .command_acks()
        .into_iter()
        .find(|ack| ack.command_id == "cmd-no-sink")
        .expect("the no-sink ack");
    assert_eq!(
        no_sink.verdict,
        WriteVerdict::WriteFailed,
        "no sink is never Allowed"
    );

    // Quorum with no permit held: the owner asks on demand and the sink sees
    // the granted fence.
    #[derive(Clone)]
    struct RecordingSink {
        handle: SessionLaneHandle,
        seen: Arc<Mutex<Vec<(String, u64)>>>,
    }
    impl ClusterCommandSink for RecordingSink {
        fn command(&self, command: &SessionCommand, fence: u64) {
            if let Ok(mut seen) = self.seen.lock() {
                seen.push((command.command_id.clone(), fence));
            }
            self.handle.complete_command(&command.command_id, true);
        }
    }
    let seen = Arc::new(Mutex::new(Vec::new()));
    hub.service.set_command_sink(Arc::new(RecordingSink {
        handle: hub.service.session_handle(),
        seen: Arc::clone(&seen),
    }));
    controller.send_command(&SessionCommand {
        command_id: "cmd-ask".to_string(),
        peripheral_id: "t1".to_string(),
        action: "set_target".to_string(),
        value: Some(160),
        fence: 0,
        requested_at_ms: 20_000_100,
    });
    assert!(
        wait_until(5_000, || controller
            .command_acks()
            .iter()
            .any(|ack| ack.command_id == "cmd-ask")),
        "the on-demand permit answers the command"
    );
    let ask = controller
        .command_acks()
        .into_iter()
        .find(|ack| ack.command_id == "cmd-ask")
        .expect("the ask ack");
    assert_eq!(ask.verdict, WriteVerdict::Allowed);
    let fence = seen
        .lock()
        .ok()
        .and_then(|seen| {
            seen.iter()
                .find(|(id, _)| id == "cmd-ask")
                .map(|(_, fence)| *fence)
        })
        .unwrap_or_default();
    assert!(
        fence > 0,
        "the sink received the command under a granted fence"
    );
    assert_eq!(ask.fence, fence);

    // A named event pushed by the shell lands in the service's cluster log;
    // an unknown completion id is ignored.
    hub.service.note_event(
        ClusterLogKind::DesiredProposed,
        "LP-XPS 15",
        Some("scale"),
        Some("value=100"),
    );
    assert!(
        wait_until(2_000, || hub.service.cluster_log().iter().any(|entry| {
            entry.kind == ClusterLogKind::DesiredProposed
                && entry.state.as_deref() == Some("scale")
                && entry.reason.as_deref() == Some("value=100")
        })),
        "the named event is in the ring: {:?}",
        hub.service.cluster_log()
    );
    hub.service.complete_command("cmd-unknown-completion", true);

    // No active permit and a stale non-zero fence: the on-demand grant carries
    // a different fence, so the command is refused at the door.
    let released = hub
        .service
        .session_handle()
        .release_permit("t1")
        .recv_timeout(Duration::from_secs(5))
        .expect("the release answers");
    let _ = released;
    assert!(
        wait_until(5_000, || {
            hub.session_state()
                .leases
                .iter()
                .find(|lease| lease.peripheral_id == "t1")
                .is_some_and(|lease| lease.active_permit.is_none())
        }),
        "the permit is released on the owner: {:?}",
        hub.session_state().leases
    );
    controller.send_command(&SessionCommand {
        command_id: "cmd-fence".to_string(),
        peripheral_id: "t1".to_string(),
        action: "set_target".to_string(),
        value: Some(170),
        fence: 987_654,
        requested_at_ms: 20_000_200,
    });
    assert!(
        wait_until(5_000, || controller
            .command_acks()
            .iter()
            .any(|ack| ack.command_id == "cmd-fence")),
        "the stale fence on a new permit is acknowledged"
    );
    let stale = controller
        .command_acks()
        .into_iter()
        .find(|ack| ack.command_id == "cmd-fence")
        .expect("the stale ack");
    assert_eq!(stale.verdict, WriteVerdict::FenceMismatch);
    assert!(
        seen.lock()
            .map(|seen| seen.iter().all(|(id, _)| id != "cmd-fence"))
            .unwrap_or(false),
        "a fence mismatch never reaches the sink"
    );
}
