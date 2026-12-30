//! Loopback inventory rigs (CS-08, Cluster-Session plan §6; CLU-15, DEV-05,
//! Q66 = b).
//!
//! Two `ClusterService` nodes on `127.0.0.1:0`, paired over the real TLS
//! loopback channel, asserting what the *inventory* half of the session
//! publishes and what the read-only `KNOWN` section lists:
//!
//! * a peripheral appears on every member within 1 s with its kind, protocol,
//!   capability word (`control` / `read`), link score and measurements, and
//!   leaves within 1 s of the link's loss;
//! * a ride that Starts with no controllable trainer in the inventory is
//!   record-only (the `record_only` flag and the notice that names the missing
//!   trainer, no permit, nothing to write); a trainer published mid-ride is in
//!   the inventory within 1 s on every member, clears the record-only state
//!   and the notice, and is controlled under its permit without restarting the
//!   ride (same ride id);
//! * the `KNOWN` section lists every member's remembered devices (names,
//!   roles, priority) read-only on every member — no control and no score.

#![cfg(feature = "session")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::session::PermitOutcome;
use sb_cluster::test_support::StepClock;
use sb_cluster::{ClusterConfig, ClusterService};
use sb_domain::cluster_session::{GrantRefusal, WriteVerdict};
use sb_ports::cluster_session::{
    ClusterSessionState, KnownDevice, LinkScore, NoticeSeverity, PeripheralCapability,
    PublishedPeripheral, SessionCommand, SessionNoticeKind,
};
use sb_ports::{
    ClusterPlatform, ClusterServicePort, ClusterTransportKind, ClusterTrustStorePort, PeerAdvert,
    short_id,
};
use sb_testkit::{
    InMemoryClusterDiscovery, InMemoryClusterReplication, InMemoryClusterTrust, InMemorySecrets,
};

const DATA_VERSION: u32 = 40;
const HUB: &str = "00000000000000000000000000000021";
const LEFT: &str = "00000000000000000000000000000022";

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
        let statuses: Vec<_> = nodes
            .iter()
            .map(|node| node.service.session_handle().status())
            .collect();
        statuses
            .iter()
            .all(|status| status.main_device_id.as_deref() == Some(main) && status.fence > 0)
    })
}

/// One peripheral row as the shell's assembly publishes it (CLU-15).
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

fn answer(receiver: std::sync::mpsc::Receiver<PermitOutcome>) -> PermitOutcome {
    receiver
        .recv_timeout(Duration::from_secs(8))
        .expect("the lane answers the permit operation")
}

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

/// The lease row of one peripheral on `node`.
fn lease_of(
    node: &Node,
    peripheral_id: &str,
) -> Option<sb_ports::cluster_session::ClusterSessionLease> {
    node.session().and_then(|session| {
        session
            .leases
            .into_iter()
            .find(|lease| lease.peripheral_id == peripheral_id)
    })
}

#[test]
fn clu15_a_peripheral_appears_and_leaves_on_every_member_within_one_second() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 30_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 30_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));

    // The owner publishes a controllable trainer and a read-only strap: both
    // rows appear on every member within 1 s with the capability word, the
    // protocol, the kind, the score and the measurements behind it.
    let began = Instant::now();
    hub.service.publish_peripherals(&[
        peripheral("tacx-neo-2t", "trainer", PeripheralCapability::Control),
        peripheral("hrm-pro", "heart_rate", PeripheralCapability::Read),
    ]);
    let visible = |node: &Node| -> bool {
        lease_of(node, "tacx-neo-2t").is_some() && lease_of(node, "hrm-pro").is_some()
    };
    assert!(
        wait_until(1_000, || visible(&hub) && visible(&left)),
        "both inventory rows reach every member within 1 s: hub={:?} left={:?}",
        hub.session(),
        left.session()
    );
    assert!(began.elapsed() < Duration::from_secs(1));
    for node in [&hub, &left] {
        let trainer = lease_of(node, "tacx-neo-2t").expect("the trainer row");
        assert_eq!(trainer.owner_device_id, HUB);
        assert_eq!(trainer.owner_device_name, "LP-XPS 15");
        assert_eq!(trainer.kind, "trainer");
        assert_eq!(trainer.capability, PeripheralCapability::Control);
        assert_eq!(trainer.capability.word(), "control");
        assert_eq!(trainer.score, LinkScore::THREE);
        assert_eq!(trainer.rssi_dbm, Some(-52));
        assert_eq!(trainer.rtt_p95_ms, Some(18));
        assert_eq!(trainer.loss_permille, Some(2));
        assert!(trainer.active_permit.is_none(), "no permit while idle");
        let strap = lease_of(node, "hrm-pro").expect("the strap row");
        assert_eq!(strap.kind, "heart_rate");
        assert_eq!(strap.capability, PeripheralCapability::Read);
        assert_eq!(strap.capability.word(), "read");
    }

    // The link goes: the rows leave every member within 1 s (CLU-18).
    let began = Instant::now();
    hub.service.publish_peripherals(&[]);
    assert!(
        wait_until(1_000, || hub
            .session()
            .is_some_and(|session| session.leases.is_empty())
            && left
                .session()
                .is_some_and(|session| session.leases.is_empty())),
        "both rows leave every member within 1 s: hub={:?} left={:?}",
        hub.session(),
        left.session()
    );
    assert!(began.elapsed() < Duration::from_secs(1));
}

#[test]
fn clu15_a_record_only_start_raises_the_notice_and_a_late_trainer_is_controlled_mid_ride() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 31_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 31_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));

    // Start a ride with no trainer in the inventory: both members read the
    // session as record-only and show the notice naming the missing trainer;
    // there is no peripheral row and nothing a permit could be granted for.
    let ride_id = "8f3c2a1b4d5e6f708192a3b4c5d6e7f8";
    hub.service.session_handle().set_ride(ride_id);
    assert!(
        wait_until(3_000, || {
            [&hub, &left].iter().all(|node| {
                node.session().is_some_and(|session| {
                    session.ride_id.as_deref() == Some(ride_id)
                        && session.record_only
                        && session.leases.is_empty()
                        && session.notice.as_ref().is_some_and(|notice| {
                            notice.kind == SessionNoticeKind::RecordOnly
                                && notice.severity == NoticeSeverity::Warning
                        })
                })
            })
        }),
        "the record-only start reaches every member: hub={:?} left={:?}",
        hub.session(),
        left.session()
    );
    // The missing trainer names the notice kind (`record_only`), the word the
    // UI resolves to `No trainer · record only`.
    assert_eq!(SessionNoticeKind::RecordOnly.word(), "record_only");
    // Without a trainer there is no peripheral to request a permit for: the
    // owner's request is refused (record-only session, no setpoint written).
    let handle = hub.service.session_handle();
    assert_eq!(
        answer(handle.request_permit("tacx-neo-2t")),
        PermitOutcome::Refused(GrantRefusal::NotPermitted)
    );
    assert!(handle.write_gates().is_empty());

    // A trainer appears mid-ride: published on every member within 1 s, the
    // record-only state and the notice clear on their own, the ride id stays
    // the same (no restart) and the owner controls it under its permit.
    let began = Instant::now();
    hub.service.publish_peripherals(&[peripheral(
        "tacx-neo-2t",
        "trainer",
        PeripheralCapability::Control,
    )]);
    assert!(
        wait_until(1_000, || {
            [&hub, &left].iter().all(|node| {
                node.session().is_some_and(|session| {
                    session.ride_id.as_deref() == Some(ride_id)
                        && !session.record_only
                        && node.notice() != Some(SessionNoticeKind::RecordOnly)
                        && session
                            .leases
                            .iter()
                            .any(|lease| lease.peripheral_id == "tacx-neo-2t")
                })
            })
        }),
        "the late trainer is in the inventory on every member within 1 s and clears record-only: hub={:?} left={:?}",
        hub.session(),
        left.session()
    );
    assert!(began.elapsed() < Duration::from_secs(1));

    let PermitOutcome::Granted(permit) = answer(handle.request_permit("tacx-neo-2t")) else {
        panic!("the owner of the late trainer is granted its permit");
    };
    assert_eq!(
        submit(&hub, "tacx-neo-2t", permit.fence),
        WriteVerdict::Allowed,
        "the late trainer is controlled mid-ride under its permit"
    );
    assert_eq!(
        hub.session_state().ride_id.as_deref(),
        Some(ride_id),
        "the ride was never restarted"
    );
}

#[test]
fn clu15_q66_b_the_known_section_lists_every_members_remembered_devices_read_only() {
    let hub = node_with(HUB, "LP-XPS 15", ClusterPlatform::Laptop, 32_000_000);
    let left = node_with(LEFT, "Pixel 8", ClusterPlatform::Phone, 32_000_000);
    pair(&hub, &left);
    assert!(wait_members(&[&hub, &left], 2, 15_000));
    assert!(wait_main(&[&hub, &left], HUB, 8_000));

    // The laptop remembers its trainer and a power meter (first in the power
    // priority list); the phone remembers a heart-rate strap.
    hub.service.publish_known_devices(&[
        KnownDevice {
            device_id: "fake-kickr".to_string(),
            name: "Fake Kickr".to_string(),
            role: "control".to_string(),
            priority: None,
        },
        KnownDevice {
            device_id: "fake-mps".to_string(),
            name: "Fake MPS".to_string(),
            role: "power".to_string(),
            priority: Some(1),
        },
    ]);
    left.service.publish_known_devices(&[KnownDevice {
        device_id: "fake-hr".to_string(),
        name: "Fake HR".to_string(),
        role: "heart_rate".to_string(),
        priority: Some(1),
    }]);

    let listed = |node: &Node| -> bool {
        node.session()
            .is_some_and(|session| session.known.len() == 3)
    };
    assert!(
        wait_until(3_000, || listed(&hub) && listed(&left)),
        "every member's remembered devices reach every member: hub={:?} left={:?}",
        hub.session(),
        left.session()
    );
    for node in [&hub, &left] {
        let state = node.session_state();
        let kickr = state
            .known
            .iter()
            .find(|row| row.device_id == "fake-kickr")
            .expect("the laptop's trainer is listed");
        assert_eq!(kickr.name, "Fake Kickr");
        assert_eq!(kickr.role, "control");
        assert_eq!(kickr.priority, None);
        assert_eq!(kickr.remembered_by_device_id, HUB);
        assert_eq!(kickr.remembered_by_device_name, "LP-XPS 15");
        let meter = state
            .known
            .iter()
            .find(|row| row.device_id == "fake-mps")
            .expect("the laptop's power meter is listed");
        assert_eq!(meter.role, "power");
        assert_eq!(meter.priority, Some(1));
        let strap = state
            .known
            .iter()
            .find(|row| row.device_id == "fake-hr")
            .expect("the phone's strap is listed");
        assert_eq!(strap.role, "heart_rate");
        assert_eq!(strap.priority, Some(1));
        assert_eq!(strap.remembered_by_device_id, LEFT);
        assert_eq!(strap.remembered_by_device_name, "Pixel 8");
        // Read-only: names, roles and priority only — no control affordance
        // and no score on any row.
        let debug = format!("{:?}", state.known).to_lowercase();
        assert!(!debug.contains("score"), "{debug}");
        assert!(!debug.contains("permit"), "{debug}");
        assert!(!debug.contains("capability"), "{debug}");
        // Nothing of KNOWN is in the inventory: the live inventory is empty.
        assert!(state.leases.is_empty());
    }

    // A member that forgets its list removes its rows on every member; the
    // other member's rows stay.
    hub.service.publish_known_devices(&[]);
    assert!(
        wait_until(3_000, || {
            [&hub, &left].iter().all(|node| {
                node.session().is_some_and(|session| {
                    session.known.len() == 1 && session.known[0].remembered_by_device_id == LEFT
                })
            })
        }),
        "the laptop's rows leave the KNOWN section on every member: hub={:?} left={:?}",
        hub.session(),
        left.session()
    );
}
