//! Issue 734: watt +/- through the cluster — a mirror chains its desired
//! value on the newest value it wrote (no burst collapse), the host reconciles
//! against its live scale and records only applied values, and a routed
//! command is written by the owner's shell with the ack following the write.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::{HostCapabilities, LocalNetworkAccess, WorkoutLibrary};
use sb_domain::Presence;
use sb_domain::cluster_session::WriteVerdict;
use sb_ports::cluster_session::{
    ClusterRideRead, ClusterSessionLease, ClusterSessionMember, ClusterSessionPermit,
    ClusterSessionQuorum, ClusterSessionState, LinkScore, PeripheralCapability, PeripheralState,
    SessionCommand, SessionCommandAck,
};
use sb_ports::{
    Capabilities, ClockPort, ClusterLogKind, ClusterPlatform, ClusterServicePort,
    ClusterTransportKind, SessionMemberRole, ThisDevice,
};
use sb_shell_core::service::Shell;
use sb_shell_core::wire::{DEFAULT_UPLOAD_BASE_URL, Runtime};
use sb_testkit::{FakeClusterService, FakeProbe, FakeTrainer, InMemorySecrets, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);
const OWN: &str = "9c1f0c2b3d4e5f60718293a4b5c6d8f4";
const REMOTE: &str = "a41f0b2c3d4e5f60718293a4b5c6d7e8";

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-cluster-mirror-{tag}-{}-{}",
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
    clock: Arc<ManualClock>,
}

fn world(tag: &str) -> World {
    let dir = DataDir::new(tag);
    let cluster = FakeClusterService::new(this_device(), EPOCH_MS as i64);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(controllable()).with_samples(16)),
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
        clock,
    }
}

fn desired(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
        .collect()
}

fn mirror_read(
    ride_id: &str,
    scale: u16,
    target_w: Option<u16>,
    free_ride: bool,
    desired: BTreeMap<String, String>,
) -> ClusterRideRead {
    let mut session = BTreeMap::new();
    session.insert("ride_id".to_string(), ride_id.to_string());
    session.insert("host".to_string(), REMOTE.to_string());
    session.insert("phase".to_string(), "running".to_string());
    session.insert("scale_percent".to_string(), scale.to_string());
    session.insert("control_mode".to_string(), "erg".to_string());
    session.insert("free_ride".to_string(), free_ride.to_string());
    if let Some(target_w) = target_w {
        session.insert("target_w".to_string(), target_w.to_string());
    }
    ClusterRideRead {
        joined: true,
        reconnecting: false,
        session,
        plan_id: None,
        plan: None,
        block_label: None,
        desired,
        events: Vec::new(),
        metrics: Vec::new(),
        seq: 0,
        tick: 0,
        now_ms: None,
    }
}

fn remote_owned_session() -> ClusterSessionState {
    ClusterSessionState {
        session_id: "b41c0d5e6f7a8b9c0d1e2f3a4b5c6d7e".to_string(),
        ride_id: None,
        role: SessionMemberRole::Main,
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
                owns: vec!["fake-kickr".to_string()],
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

/// A: five taps in one host window chain on the previous write, never on the
/// lagging position; a foreign write resets the base; clamps write nothing; a
/// new ride starts clean; free-ride watts chain from the shown value.
#[test]
fn a_mirror_chains_desired_values_on_the_newest_value_it_wrote() {
    let world = world("mirror-chain");
    world.cluster.set_ride_read(Some(mirror_read(
        "ride-1",
        100,
        Some(250),
        true,
        desired(&[("scale", "100"), ("watts", "250")]),
    )));
    for _ in 0..5 {
        world.shell.step_scale(-1).expect("the tap answers");
    }
    let scales: Vec<String> = world
        .cluster
        .session_desired()
        .into_iter()
        .filter(|(key, _, _, _)| key == "scale")
        .map(|(_, value, _, _)| value)
        .collect();
    assert_eq!(scales, vec!["99", "98", "97", "96", "95"]);

    // The host publishes the final 95: the next press bases on 95.
    world.cluster.set_ride_read(Some(mirror_read(
        "ride-1",
        95,
        Some(250),
        true,
        desired(&[("scale", "95"), ("watts", "250")]),
    )));
    world.shell.step_scale(1).expect("the tap answers");
    let last = world
        .cluster
        .session_desired()
        .into_iter()
        .rfind(|(key, _, _, _)| key == "scale")
        .expect("a scale write");
    assert_eq!(last.1, "96");

    // A foreign write to the document resets the base.
    world.cluster.set_ride_read(Some(mirror_read(
        "ride-1",
        95,
        Some(250),
        true,
        desired(&[("scale", "110"), ("watts", "250")]),
    )));
    world.shell.step_scale(1).expect("the tap answers");
    let last = world
        .cluster
        .session_desired()
        .into_iter()
        .rfind(|(key, _, _, _)| key == "scale")
        .expect("a scale write");
    assert_eq!(last.1, "111");

    // Free-ride watts: the screen sends the absolute value it displayed.
    let before = world.cluster.session_desired().len();
    world
        .shell
        .set_free_target(255)
        .expect("the first tap answers");
    world
        .shell
        .set_free_target(255)
        .expect("the second tap answers");
    let watts: Vec<String> = world
        .cluster
        .session_desired()
        .into_iter()
        .skip(before)
        .filter(|(key, _, _, _)| key == "watts")
        .map(|(_, value, _, _)| value)
        .collect();
    assert_eq!(watts, vec!["255", "260"]);

    // Clamped at the top of the scale: nothing is written.
    world.cluster.set_ride_read(Some(mirror_read(
        "ride-1",
        200,
        Some(250),
        true,
        desired(&[("scale", "200"), ("watts", "260")]),
    )));
    let before = world.cluster.session_desired().len();
    world.shell.step_scale(1).expect("the tap answers");
    assert_eq!(world.cluster.session_desired().len(), before);

    // A new ride id clears the chain and bases on the document.
    world.cluster.set_ride_read(Some(mirror_read(
        "ride-2",
        95,
        Some(250),
        true,
        desired(&[("scale", "95"), ("watts", "260")]),
    )));
    world.shell.step_scale(1).expect("the tap answers");
    let last = world
        .cluster
        .session_desired()
        .into_iter()
        .rfind(|(key, _, _, _)| key == "scale")
        .expect("a scale write");
    assert_eq!(last.1, "96");

    // Gear: the mirror chains the gear desired value from the shown level.
    let mut gear_read = mirror_read(
        "ride-3",
        95,
        Some(250),
        true,
        desired(&[("gear", "3"), ("watts", "260")]),
    );
    gear_read
        .session
        .insert("gear_level".to_string(), "3".to_string());
    world.cluster.set_ride_read(Some(gear_read));
    world.shell.set_gear(4).expect("the gear tap answers");
    assert_eq!(
        world
            .cluster
            .session_desired()
            .into_iter()
            .rfind(|(key, _, _, _)| key == "gear")
            .map(|(_, value, _, _)| value),
        Some("4".to_string())
    );

    // A mode switch on the mirror writes the desired mode.
    world
        .shell
        .set_control_mode("sim")
        .expect("the mode switch answers");
    assert!(
        world
            .cluster
            .session_desired()
            .iter()
            .any(|(key, value, _, _)| key == "mode" && value == "sim"),
        "the mirror writes the desired mode"
    );

    // Free-ride watts without a shown target: the absolute value is written.
    let no_target = mirror_read(
        "ride-3",
        95,
        None,
        true,
        desired(&[("gear", "4"), ("mode", "sim")]),
    );
    world.cluster.set_ride_read(Some(no_target));
    world
        .shell
        .set_free_target(255)
        .expect("the watts tap answers");
    assert_eq!(
        world
            .cluster
            .session_desired()
            .into_iter()
            .rfind(|(key, _, _, _)| key == "watts")
            .map(|(_, value, _, _)| value),
        Some("255".to_string())
    );

    let proposed = world
        .cluster
        .noted_events()
        .into_iter()
        .filter(|(kind, _, _, _)| *kind == ClusterLogKind::DesiredProposed)
        .count();
    assert!(
        proposed >= 7,
        "every written desired value is logged: {proposed}"
    );
    world.shell.shutdown();
}

/// B: the host reconciles a changed desired scale against its live scale
/// (one step), and a value refused while paused is not recorded but retried
/// once after resume — applied exactly once.
#[test]
fn b_host_applies_desired_once_and_retries_a_paused_value_after_resume() {
    let world = world("host-reconcile");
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
    assert_eq!(running.scale_percent, 100);
    let host_ride = running.ride_id.clone().expect("the host ride id");

    let mut zero = mirror_read(
        "ride-host",
        100,
        Some(110),
        false,
        desired(&[("scale", "100")]),
    );
    zero.session.insert("host".to_string(), OWN.to_string());
    zero.session
        .insert("ride_id".to_string(), host_ride.clone());
    world.cluster.set_ride_read(Some(zero));
    let state = world.shell.tick().expect("the ride ticks");
    assert_eq!(
        state.scale_percent, 100,
        "a desired value equal to the live scale changes nothing"
    );

    let mut read = mirror_read(
        "ride-host",
        100,
        Some(110),
        false,
        desired(&[("scale", "95")]),
    );
    read.session.insert("host".to_string(), OWN.to_string());
    read.session
        .insert("ride_id".to_string(), host_ride.clone());
    world.cluster.set_ride_read(Some(read.clone()));
    let state = world.shell.tick().expect("the ride ticks");
    assert_eq!(state.scale_percent, 95, "the host steps its scale by -5");

    // Paused: the desired value is refused and not remembered.
    world.shell.pause().expect("the ride pauses");
    let mut paused = read.clone();
    paused.desired = desired(&[("scale", "90")]);
    world.cluster.set_ride_read(Some(paused));
    let state = world.shell.tick().expect("the ride ticks while paused");
    assert_eq!(state.scale_percent, 95);
    let _ = world.shell.tick().expect("the ride ticks while paused");
    let refused = world
        .cluster
        .noted_events()
        .into_iter()
        .filter(|(kind, _, state, reason)| {
            *kind == ClusterLogKind::DesiredRefused
                && state.as_deref() == Some("scale")
                && reason
                    .as_deref()
                    .is_some_and(|reason| reason.contains("reason=paused"))
        })
        .count();
    assert!(refused >= 1, "the paused refusal is logged");

    // Resume: the same absolute value is applied once.
    world.cluster.set_ride_read(Some(read.clone()));
    let mut resumed = read;
    resumed.desired = desired(&[("scale", "90")]);
    world.cluster.set_ride_read(Some(resumed));
    world.shell.resume().expect("the ride resumes");
    let state = world.shell.tick().expect("the ride ticks after resume");
    assert_eq!(state.scale_percent, 90);
    let state = world.shell.tick().expect("the ride ticks again");
    assert_eq!(state.scale_percent, 90, "the value is applied once");
    let applied = world
        .cluster
        .noted_events()
        .into_iter()
        .filter(|(kind, _, state, _)| {
            *kind == ClusterLogKind::DesiredApplied && state.as_deref() == Some("scale")
        })
        .count();
    assert!(applied >= 2, "both applied values are logged: {applied}");

    // Malformed and unknown desired values are refused and logged.
    let mut invalid = mirror_read(
        "ride-host",
        90,
        Some(110),
        false,
        desired(&[
            ("scale", "abc"),
            ("watts", "abc"),
            ("gear", "xyz"),
            ("mode", "nope"),
            ("foo", "1"),
        ]),
    );
    invalid.session.insert("host".to_string(), OWN.to_string());
    invalid
        .session
        .insert("ride_id".to_string(), host_ride.clone());
    world.cluster.set_ride_read(Some(invalid));
    let _ = world.shell.tick().expect("the ride ticks");
    // A gear outside the range is refused as a permanent refusal.
    let mut gear = mirror_read(
        "ride-host",
        90,
        Some(110),
        false,
        desired(&[("gear", "12")]),
    );
    gear.session.insert("host".to_string(), OWN.to_string());
    gear.session
        .insert("ride_id".to_string(), host_ride.clone());
    world.cluster.set_ride_read(Some(gear));
    let _ = world.shell.tick().expect("the ride ticks");
    // Mode applies without a target ticket.
    let mut applied_mode = mirror_read(
        "ride-host",
        90,
        Some(110),
        false,
        desired(&[("mode", "sim")]),
    );
    applied_mode
        .session
        .insert("host".to_string(), OWN.to_string());
    applied_mode
        .session
        .insert("ride_id".to_string(), host_ride.clone());
    world.cluster.set_ride_read(Some(applied_mode));
    let _ = world.shell.tick().expect("the ride ticks");
    let events = world.cluster.noted_events();
    assert!(
        events.iter().any(
            |(kind, _, state, _)| *kind == ClusterLogKind::DesiredApplied
                && state.as_deref() == Some("mode")
        ),
        "the applied mode is logged: {events:?}"
    );
    world.shell.shutdown();
}

/// F: a free-ride host applies a desired watts value; a desired scale is
/// permanently refused there (logged as `free_ride_has_no_plan`).
#[test]
fn f_host_free_ride_applies_watts_and_refuses_scale() {
    let free = world("host-free-reconcile");
    free.shell.scan_devices(50).expect("the scan settles");
    free.shell
        .pair_device("fake-kickr")
        .expect("the trainer pairs");
    let started = free.shell.start_free_ride().expect("the free ride starts");
    let free_ride = started.ride_id.clone().expect("the free ride id");
    // A free ride starts in SIM: a desired gear value applies there.
    let mut gear_read = mirror_read("ride-free", 100, Some(250), true, desired(&[("gear", "2")]));
    gear_read
        .session
        .insert("host".to_string(), OWN.to_string());
    gear_read
        .session
        .insert("ride_id".to_string(), free_ride.clone());
    free.cluster.set_ride_read(Some(gear_read));
    let _ = free.shell.tick().expect("the free ride ticks");
    assert!(
        free.cluster
            .noted_events()
            .iter()
            .any(
                |(kind, _, state, _)| *kind == ClusterLogKind::DesiredApplied
                    && state.as_deref() == Some("gear")
            ),
        "the free ride's desired gear is applied: {:?}",
        free.cluster.noted_events()
    );
    // Switch to ERG through the shell, then a desired watts value applies and
    // a desired scale is permanently refused.
    free.shell
        .set_control_mode("erg")
        .expect("the free ride switches to ERG");
    let mut free_read = mirror_read(
        "ride-free",
        100,
        Some(250),
        true,
        desired(&[("gear", "2"), ("scale", "120"), ("watts", "300")]),
    );
    free_read
        .session
        .insert("host".to_string(), OWN.to_string());
    free_read.session.insert("ride_id".to_string(), free_ride);
    free.cluster.set_ride_read(Some(free_read));
    let _ = free.shell.tick().expect("the free ride ticks");
    let events = free.cluster.noted_events();
    assert!(
        events.iter().any(|(kind, _, state, reason)| {
            *kind == ClusterLogKind::DesiredRefused
                && state.as_deref() == Some("scale")
                && reason
                    .as_deref()
                    .is_some_and(|reason| reason.contains("reason=free_ride_has_no_plan"))
        }),
        "a free ride's desired scale is refused: {events:?}"
    );
    assert!(
        events.iter().any(
            |(kind, _, state, _)| *kind == ClusterLogKind::DesiredApplied
                && state.as_deref() == Some("watts")
        ),
        "the free ride's desired watts is applied: {events:?}"
    );
    let state = free.shell.tick().expect("the free ride ticks again");
    assert_eq!(state.target_w, Some(300));
    free.shell.shutdown();
}

/// D: the owner's shell performs an accepted routed command on its own
/// trainer; without a control entry it reports the write failed.
#[test]
fn d_owner_shell_writes_a_routed_command_or_reports_failure() {
    let bare = world("owner-no-control");
    let no_sink = FakeClusterService::new(this_device(), EPOCH_MS as i64);
    assert!(
        format!("{no_sink:?}").contains("CommandSinkSlot"),
        "the fake's Debug names the sink slot"
    );
    let probe = SessionCommand {
        command_id: "cmd-probe".to_string(),
        peripheral_id: "fake-kickr".to_string(),
        action: "set_target".to_string(),
        value: Some(120),
        fence: 0,
        requested_at_ms: EPOCH_MS as i64,
    };
    assert!(
        !no_sink.deliver_command(&probe, 0),
        "no sink installed yet: the command is not delivered"
    );
    let world = world("owner-write");
    world.shell.scan_devices(50).expect("the scan settles");
    world
        .shell
        .pair_device("fake-kickr")
        .expect("the trainer pairs");
    let command = SessionCommand {
        command_id: "cmd-owner-1".to_string(),
        peripheral_id: "fake-kickr".to_string(),
        action: "set_target".to_string(),
        value: Some(180),
        fence: 3,
        requested_at_ms: EPOCH_MS as i64,
    };
    assert!(
        world.cluster.deliver_command(&command, 3),
        "the shell installed its command sink at build"
    );
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let completed = loop {
        let completed = world.cluster.completed_commands();
        if completed.iter().any(|(id, _)| id == "cmd-owner-1") {
            break completed;
        }
        if std::time::Instant::now() > deadline {
            panic!("the shell never completed the routed command: {completed:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(
        completed
            .iter()
            .any(|(id, wrote)| id == "cmd-owner-1" && *wrote),
        "the trainer write succeeded: {completed:?}"
    );

    let command = SessionCommand {
        command_id: "cmd-owner-2".to_string(),
        peripheral_id: "fake-kickr".to_string(),
        action: "set_target".to_string(),
        value: Some(180),
        fence: 3,
        requested_at_ms: EPOCH_MS as i64,
    };
    assert!(bare.cluster.deliver_command(&command, 3));
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let completed = bare.cluster.completed_commands();
        if completed.iter().any(|(id, _)| id == "cmd-owner-2") {
            assert!(
                completed
                    .iter()
                    .any(|(id, wrote)| id == "cmd-owner-2" && !*wrote),
                "an owner without a control entry reports no write: {completed:?}"
            );
            break;
        }
        if std::time::Instant::now() > deadline {
            panic!("the shell never refused the command: {completed:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    // An unsupported action and a bad value are refused without a write.
    let wait_completed = |cluster: &FakeClusterService, id: &str, wrote: bool| {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let completed = cluster.completed_commands();
            if let Some((_, outcome)) = completed.iter().find(|(entry, _)| entry == id) {
                assert_eq!(
                    *outcome, wrote,
                    "the completion outcome of {id}: {completed:?}"
                );
                return;
            }
            if std::time::Instant::now() > deadline {
                panic!("the shell never completed {id}: {completed:?}");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    world.cluster.deliver_command(
        &SessionCommand {
            command_id: "cmd-unsupported".to_string(),
            peripheral_id: "fake-kickr".to_string(),
            action: "start_ride".to_string(),
            value: None,
            fence: 3,
            requested_at_ms: EPOCH_MS as i64,
        },
        3,
    );
    wait_completed(&world.cluster, "cmd-unsupported", false);
    world.cluster.deliver_command(
        &SessionCommand {
            command_id: "cmd-bad-value".to_string(),
            peripheral_id: "fake-kickr".to_string(),
            action: "set_target".to_string(),
            value: Some(70_000),
            fence: 3,
            requested_at_ms: EPOCH_MS as i64,
        },
        3,
    );
    wait_completed(&world.cluster, "cmd-bad-value", false);
    let events = world.cluster.noted_events();
    assert!(
        events.iter().any(|(kind, _, _, reason)| {
            *kind == ClusterLogKind::CommandRefused
                && reason
                    .as_deref()
                    .is_some_and(|reason| reason.contains("verdict=unsupported_action"))
        }),
        "the unsupported action is logged: {events:?}"
    );
    assert!(
        events.iter().any(|(kind, _, _, reason)| {
            *kind == ClusterLogKind::CommandRefused
                && reason
                    .as_deref()
                    .is_some_and(|reason| reason.contains("verdict=bad_value"))
        }),
        "the bad value is logged: {events:?}"
    );

    let _ = bare.shell.set_gear(1);
    world.shell.shutdown();
    // A command delivered after the lane is gone is dropped quietly.
    assert!(world.cluster.deliver_command(
        &SessionCommand {
            command_id: "cmd-after-shutdown".to_string(),
            peripheral_id: "fake-kickr".to_string(),
            action: "set_target".to_string(),
            value: Some(170),
            fence: 3,
            requested_at_ms: EPOCH_MS as i64,
        },
        3,
    ));
    bare.shell.shutdown();
}

/// G: a host without a local control entry still routes its target to the
/// foreign owner of the trainer lease (the lease scan fallback).
#[test]
fn g_host_without_local_control_routes_to_the_foreign_trainer_lease() {
    let world = world("route-fallback");
    let mut session = remote_owned_session();
    session.leases[0].peripheral_id = "remote-kickr".to_string();
    world.cluster.set_session(Some(session));
    world.shell.scan_devices(50).expect("the scan settles");
    world
        .shell
        .pair_device("fake-kickr")
        .expect("the trainer pairs");
    world
        .shell
        .choose_workout("starter-vo2max-30-15")
        .expect("choose the starter");
    world.shell.go(None).expect("GO starts the ride");
    world.shell.step_scale(1).expect("the scaled intent");
    let command = world
        .cluster
        .sent_commands()
        .last()
        .expect("the target was routed to the foreign lease")
        .clone();
    assert_eq!(command.peripheral_id, "remote-kickr");
    assert_eq!(command.action, "set_target");
    world.shell.shutdown();
}

/// E: a routed target whose ack is lost times out after the budget, the
/// ladder re-prepares the same absolute target, and the tick's retry ticket
/// is routed too (a new command id); a late ack is ignored.
#[test]
fn e_routed_ack_timeout_retries_as_a_new_routed_command() {
    let world = world("lost-ack");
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
    world.shell.go(None).expect("GO starts the ride");

    let state = world.shell.step_scale(1).expect("the scaled intent");
    let commands = world.cluster.sent_commands();
    let first = commands.last().expect("the target was routed").clone();
    assert_eq!(first.action, "set_target");
    let target = first.value.expect("the command carries the target");
    assert_eq!(state.written_target_w, Some(110), "not written locally");
    world.cluster.push_command_ack(SessionCommandAck {
        command_id: first.command_id.clone(),
        peripheral_id: first.peripheral_id.clone(),
        owner_device_id: REMOTE.to_string(),
        fence: 7,
        verdict: WriteVerdict::Allowed,
        at_ms: EPOCH_MS as i64 + 40,
    });
    let state = world.shell.tick().expect("the ride ticks");
    assert_eq!(state.written_target_w, Some(target as u16));

    // The next change is routed but its ack is lost.
    world.shell.step_scale(-1).expect("the next target intent");
    let second = world
        .cluster
        .sent_commands()
        .last()
        .expect("the next target was routed")
        .clone();
    assert_ne!(second.command_id, first.command_id);
    let lost_value = second.value.expect("the command carries the target");
    let before_written = world.shell.session_state().written_target_w;
    world.clock.advance_ms(2_000);
    let state = world.shell.tick().expect("the ride ticks");
    assert_eq!(
        state.written_target_w, before_written,
        "a timed-out ack never moves the written target"
    );

    // The ladder re-prepares the same absolute target; the retry is routed.
    let commands = world.cluster.sent_commands();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let commands_now = world.cluster.sent_commands();
        if commands_now.len() > commands.len() {
            break;
        }
        if std::time::Instant::now() > deadline {
            panic!("the tick retry was not routed: {commands_now:?}");
        }
        world.clock.advance_ms(500);
        let _ = world.shell.tick().expect("the ride ticks");
    }
    let retry = world
        .cluster
        .sent_commands()
        .last()
        .expect("the retry command")
        .clone();
    assert_ne!(retry.command_id, second.command_id, "a new command id");
    assert_eq!(retry.value, Some(lost_value), "the same absolute target");

    // A late ack for the timed-out command is ignored.
    world.cluster.push_command_ack(SessionCommandAck {
        command_id: second.command_id.clone(),
        peripheral_id: second.peripheral_id.clone(),
        owner_device_id: REMOTE.to_string(),
        fence: 7,
        verdict: WriteVerdict::Allowed,
        at_ms: EPOCH_MS as i64 + 2_100,
    });
    let before = world.shell.session_state().written_target_w;
    let state = world.shell.tick().expect("the ride ticks");
    assert_eq!(
        state.written_target_w, before,
        "a late ack for the timed-out command changes nothing"
    );
    world.shell.shutdown();
}
