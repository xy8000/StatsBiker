//! CS-11 shell rigs: foreign peripheral use at the shell boundary
//! (`docs/planning/cluster-session-plan.md` §6; CLU-16, LIVE-06, NFR-47).
//!
//! The shell is built over a real SQLite store in a temp directory and an
//! injected `FakeClusterService`, so the tests prove what the shell's cluster
//! lane hands to the port and what it records in the ride:
//!
//! * the live reading path — the readings of this device's own live-linked
//!   peripherals go out through `publish_reading` with the owner receipt
//!   timestamp and this device as `via`;
//! * the provenance — a proxied stream received from another member writes a
//!   `ride_connection_log` row of kind `device` with `event=proxy via=<device
//!   id>` at attach and on every path change (and again after a stale gap);
//! * the routed command path — a target write for a trainer another member
//!   owns is routed through `send_command` instead of this device's trainer
//!   link, and the owner's acknowledgement completes the target ticket.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::{HostCapabilities, LocalNetworkAccess, WorkoutLibrary};
use sb_domain::Presence;
use sb_domain::cluster_session::WriteVerdict;
use sb_ports::cluster_session::{
    ClusterSessionLease, ClusterSessionMember, ClusterSessionPermit, ClusterSessionQuorum,
    ClusterSessionState, LinkScore, PeripheralCapability, PeripheralState, ProxiedReading,
    SessionCommandAck,
};
use sb_ports::{
    Capabilities, ClockPort, ClusterPlatform, ClusterServicePort, ClusterTransportKind,
    SessionMemberRole, ThisDevice,
};
use sb_shell_core::service::Shell;
use sb_shell_core::wire::{DEFAULT_UPLOAD_BASE_URL, Runtime};
use sb_testkit::{FakeClusterService, FakeProbe, FakeTrainer, InMemorySecrets, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);
/// This device's cluster id.
const OWN: &str = "9c1f0c2b3d4e5f60718293a4b5c6d8f4";
/// The paired phone that owns the trainer in the routed-command rig.
const REMOTE: &str = "a41f0b2c3d4e5f60718293a4b5c6d7e8";

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-cluster-proxy-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn controllable() -> Capabilities {
    Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    }
}

fn heart_rate() -> Capabilities {
    Capabilities {
        heart_rate: true,
        ..Capabilities::default()
    }
}

fn this_device() -> ThisDevice {
    ThisDevice {
        id: OWN.to_string(),
        short_id: OWN.chars().rev().take(4).collect(),
        name: "LP-XPS 15".to_string(),
        platform: ClusterPlatform::Laptop,
        transport: ClusterTransportKind::Wired,
    }
}

struct World {
    _dir: DataDir,
    shell: Shell,
    cluster: FakeClusterService,
}

fn world(tag: &str) -> World {
    let dir = DataDir::new(tag);
    let cluster = FakeClusterService::new(this_device(), EPOCH_MS as i64);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(
            FakeTrainer::new(controllable())
                .with_samples(16)
                .with_sensor("fake-hr", "Fake HR", heart_rate()),
        ),
        probe: Box::new(FakeProbe::new(HostCapabilities {
            ble: true,
            ant: false,
            background_recording: false,
            notifications: true,
            local_network: LocalNetworkAccess::NotAsked,
        })),
        library: WorkoutLibrary::starter(),
        upload_base_url: DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime_with_cluster(
        runtime,
        SLOW_TICK,
        Arc::new(cluster.clone()) as Arc<dyn ClusterServicePort + Send + Sync>,
    )
    .expect("the shell opens");
    World {
        _dir: dir,
        shell,
        cluster,
    }
}

/// CLU-16: the readings of this device's own live-linked peripherals go out
/// through the cluster port as they arrive — the owner receipt timestamp
/// travels with each sample and this device is the `via` owner.
#[test]
fn clu16_the_shell_publishes_its_own_live_readings_with_the_receipt_timestamp() {
    let world = world("readings");
    world.shell.scan_devices(50).expect("the scan settles");
    world
        .shell
        .pair_device("fake-kickr")
        .expect("the trainer pairs");
    world.shell.pair_device("fake-hr").expect("the strap pairs");
    world.shell.start_free_ride().expect("the free ride starts");
    // Pump a few samples: the live readings enter the cache and the next
    // state publication hands them to the cluster port.
    world.shell.pump(4).expect("the samples pump");
    world.shell.tick().expect("the ride ticks");

    let readings = world.cluster.published_readings();
    let power = readings
        .iter()
        .find(|reading| reading.peripheral_id == "fake-kickr" && reading.metric == "power")
        .unwrap_or_else(|| panic!("the trainer power reading went out: {readings:?}"));
    assert_eq!(power.via_device_id, OWN, "the owner labels its own stream");
    assert_eq!(power.value, 200, "the reading carries the measured value");
    assert!(
        power.owner_receipt_ms >= EPOCH_MS as i64
            && power.owner_receipt_ms <= EPOCH_MS as i64 + 5_000,
        "the receipt timestamp is the owner's instant: {power:?}"
    );
    world.shell.shutdown();
}

/// CLU-16: a proxied stream of another member records its proxy path in the
/// ride's connection log — one `device` row with `event=proxy via=<device
/// id>` at attach, on a path change, and again after the stream went stale
/// and came back.
#[test]
fn clu16_the_ride_connection_log_carries_the_proxy_path_at_attach_and_on_change() {
    let world = world("proxy-log");
    world.shell.scan_devices(50).expect("the scan settles");
    world
        .shell
        .pair_device("fake-kickr")
        .expect("the trainer pairs");
    world.shell.start_free_ride().expect("the free ride starts");
    world.shell.tick().expect("the ride ticks");

    let reading = |peripheral: &str, via: &str| ProxiedReading {
        peripheral_id: peripheral.to_string(),
        metric: "heart_rate".to_string(),
        value: 142,
        owner_receipt_ms: EPOCH_MS as i64,
        via_device_id: via.to_string(),
    };
    let proxy_rows = |shell: &Shell| {
        shell
            .connection_log()
            .expect("the connection log reads")
            .into_iter()
            .filter(|entry| {
                entry.kind() == "device"
                    && entry
                        .fields()
                        .iter()
                        .any(|(key, value)| *key == "event" && value == "proxy")
            })
            .collect::<Vec<_>>()
    };

    // Attach: the stream comes via the phone (`pixel-8`).
    world
        .cluster
        .set_proxied_readings(vec![reading("h1", "pixel-8")]);
    world.shell.tick().expect("the ride ticks");
    let rows = proxy_rows(&world.shell);
    assert_eq!(rows.len(), 1, "one proxy row at attach: {rows:?}");
    assert_eq!(
        rows[0].fields(),
        vec![
            ("event", "proxy".to_owned()),
            ("device", "h1".to_owned()),
            ("via", "pixel-8".to_owned()),
        ]
    );
    assert_eq!(rows[0].to_line().split('\t').nth(1), Some("device"));

    // Unchanged path: no second row.
    world.shell.tick().expect("the ride ticks");
    assert_eq!(proxy_rows(&world.shell).len(), 1);

    // Path change: the stream now comes via `pixel-9`.
    world
        .cluster
        .set_proxied_readings(vec![reading("h1", "pixel-9")]);
    world.shell.tick().expect("the ride ticks");
    let rows = proxy_rows(&world.shell);
    assert_eq!(rows.len(), 2, "a path change is recorded: {rows:?}");
    assert_eq!(
        rows[1]
            .fields()
            .iter()
            .find(|(key, _)| *key == "via")
            .map(|(_, value)| value.as_str()),
        Some("pixel-9")
    );

    // The stream goes stale (no fresh reading): it leaves the list; a fresh
    // reading after the gap records the path again.
    world.cluster.set_proxied_readings(Vec::new());
    world.shell.tick().expect("the ride ticks");
    assert_eq!(proxy_rows(&world.shell).len(), 2, "going stale adds no row");
    world
        .cluster
        .set_proxied_readings(vec![reading("h1", "pixel-9")]);
    world.shell.tick().expect("the ride ticks");
    assert_eq!(
        proxy_rows(&world.shell).len(),
        3,
        "the resume records the path again"
    );
    world.shell.shutdown();
}

fn remote_owned_session() -> ClusterSessionState {
    ClusterSessionState {
        session_id: "b41c0d5e6f7a8b9c0d1e2f3a4b5c6d7e".to_string(),
        ride_id: None,
        role: SessionMemberRole::Mirrored,
        fence: 7,
        quorum: ClusterSessionQuorum {
            members: 2,
            quorum: 1,
            held: true,
            pair: true,
        },
        members: vec![
            ClusterSessionMember {
                device_id: OWN.to_string(),
                name: "LP-XPS 15".to_string(),
                platform: ClusterPlatform::Laptop,
                role: SessionMemberRole::Mirrored,
                presence: Presence::Current,
                transport: ClusterTransportKind::Wifi,
                owns: Vec::new(),
                display_only: false,
            },
            ClusterSessionMember {
                device_id: REMOTE.to_string(),
                name: "Pixel 8".to_string(),
                platform: ClusterPlatform::Phone,
                role: SessionMemberRole::Main,
                presence: Presence::Current,
                transport: ClusterTransportKind::Wifi,
                owns: vec!["trainer".to_string()],
                display_only: false,
            },
        ],
        leases: vec![ClusterSessionLease {
            peripheral_id: "fake-kickr".to_string(),
            name: "Fake Kickr".to_string(),
            kind: "trainer".to_string(),
            owner_device_id: REMOTE.to_string(),
            owner_device_name: "Pixel 8".to_string(),
            capability: PeripheralCapability::Control,
            score: LinkScore::THREE,
            rssi_dbm: Some(-52),
            rtt_p95_ms: Some(18),
            loss_permille: Some(2),
            active_permit: Some(ClusterSessionPermit {
                holder_device_id: REMOTE.to_string(),
                fence: 7,
                expires_at_ms: EPOCH_MS as i64 + 2_000,
            }),
            state: PeripheralState::Permit,
            via_device_id: Some(REMOTE.to_string()),
            via_device_name: Some("Pixel 8".to_string()),
            received_age_ms: Some(120),
        }],
        reconnecting: false,
        record_only: false,
        known: Vec::new(),
        notice: None,
    }
}

/// CLU-16 / NFR-47: a target write for a trainer another member owns is
/// routed through `send_command` (with the owner's active permit fence)
/// instead of going to this device's trainer link; the owner's `Allowed` ack
/// completes the target ticket, a refusal leaves the write failed.
#[test]
fn clu16_a_target_write_for_a_foreign_trainer_is_routed_and_the_ack_completes_it() {
    let world = world("route");
    world.cluster.set_session(Some(remote_owned_session()));
    world.shell.scan_devices(50).expect("the scan settles");
    world
        .shell
        .pair_device("fake-kickr")
        .expect("the trainer pairs");
    world
        .shell
        .choose_workout("starter-vo2max-30-15")
        .expect("choose the starter");
    let running = world.shell.go(None).expect("GO starts the ride");
    assert_eq!(running.state, "running");
    assert_eq!(
        running.written_target_w,
        Some(110),
        "the first target is local"
    );
    // A target change while riding: the intent goes to the owner of the
    // trainer (the phone), not to this device's own trainer link.
    let state = world
        .shell
        .step_scale(1)
        .expect("the scaled intent is prepared");
    assert_eq!(state.state, "running");
    assert_eq!(
        state.written_target_w,
        Some(110),
        "nothing new was written on this device's own trainer link"
    );
    let commands = world.cluster.sent_commands();
    let command = commands
        .iter()
        .find(|command| command.action == "set_target")
        .unwrap_or_else(|| panic!("the target was routed as a command: {commands:?}"));
    let scaled_target = command.value.expect("the command carries the target");
    assert_ne!(scaled_target, 110, "the scaled target is a new value");
    assert_eq!(command.peripheral_id, "fake-kickr");
    assert_eq!(
        command.fence, 7,
        "the command carries the owner's active permit fence"
    );
    assert_eq!(
        command.requested_at_ms, EPOCH_MS as i64,
        "the intent carries its requested-at instant"
    );

    // The owner's acknowledgement comes back: the ticket completes with the
    // written target.
    world.cluster.push_command_ack(SessionCommandAck {
        command_id: command.command_id.clone(),
        peripheral_id: "fake-kickr".to_string(),
        owner_device_id: REMOTE.to_string(),
        fence: 7,
        verdict: WriteVerdict::Allowed,
        at_ms: EPOCH_MS as i64 + 40,
    });
    let state = world.shell.tick().expect("the ride ticks");
    assert_eq!(
        state.written_target_w,
        Some(scaled_target as u16),
        "the owner's ack completes the routed target"
    );

    // A refusal at the owner's door leaves the write failed, never applied.
    let _ = world.shell.step_scale(-1).expect("the next target intent");
    let commands = world.cluster.sent_commands();
    let next = commands
        .iter()
        .rfind(|command| command.action == "set_target")
        .unwrap_or_else(|| panic!("the next target was routed too: {commands:?}"));
    assert_ne!(
        next.command_id, command.command_id,
        "every command has its own id"
    );
    world.cluster.push_command_ack(SessionCommandAck {
        command_id: next.command_id.clone(),
        peripheral_id: "fake-kickr".to_string(),
        owner_device_id: REMOTE.to_string(),
        fence: 7,
        verdict: WriteVerdict::NoPermit,
        at_ms: EPOCH_MS as i64 + 80,
    });
    let state = world.shell.tick().expect("the ride ticks");
    assert_eq!(
        state.written_target_w,
        Some(scaled_target as u16),
        "a refused routed command does not change the written target"
    );
    let before = world.cluster.sent_commands().len();
    world.shell.tick().expect("the ride ticks");
    assert_eq!(
        world.cluster.sent_commands().len(),
        before,
        "an acknowledged command is not sent again"
    );
    world.shell.shutdown();
}
