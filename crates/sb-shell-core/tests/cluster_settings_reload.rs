//! CLU-20/CLU-21 at the shell boundary (issue 692): a setting changed on one
//! paired device reaches the other device's shell in-memory settings and its
//! read DTOs without a local write or a restart.
//!
//! Two real `ClusterService` nodes over real SQLite stores on loopback
//! (`127.0.0.1:0`, discovery injected); the shell is built over node B's
//! store with node B's service, and node A writes the settings (FTP, max HR,
//! control mode, audio flags, athlete name, retention policy, source
//! priority). B's read DTOs must show every value within a `test_budget` wait.
//!
//! Run with `cargo test -p sb-shell-core --features cluster --test
//! cluster_settings_reload`.

#![cfg(feature = "cluster")]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_adapter_store::SqliteStore;
use sb_cluster::test_support::StepClock;
use sb_cluster::{ClusterConfig, ClusterService};
use sb_domain::{
    AudioCategories, ControlMode, DeviceId, MaxHr, Metric, RetentionPolicy, SettingsPatch, Watt,
};
use sb_ports::{
    ClockPort, ClusterPlatform, ClusterServicePort, ClusterTransportKind, ReplicationState,
    SettingsPort,
};
use sb_shell_core::service::Shell;
use sb_shell_core::wire::{DEFAULT_UPLOAD_BASE_URL, Runtime};
use sb_testkit::{FakeProbe, FakeTrainer, InMemoryClusterDiscovery, InMemorySecrets, test_budget};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-cluster-reload-it-{tag}-{}-{}",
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

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Node {
    store: SqliteStore,
    discovery: InMemoryClusterDiscovery,
    service: Arc<ClusterService>,
    clock: Arc<StepClock>,
}

impl Node {
    fn open(name: &str, dir: &TempDir, clock: Arc<StepClock>) -> Self {
        let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
        store.set_replication_clock({
            let clock = Arc::clone(&clock);
            Arc::new(move || clock.epoch_millis() as i64)
        });
        let replication = store.reopen().expect("a replication connection");
        let discovery = InMemoryClusterDiscovery::new();
        let config = ClusterConfig::new(
            name,
            ClusterPlatform::Laptop,
            sb_adapter_store::CURRENT_SCHEMA_VERSION,
        )
        .with_bind("127.0.0.1", 0)
        .with_transport(ClusterTransportKind::Unknown);
        let service = ClusterService::open(
            config,
            Box::new(store.reopen().expect("a trust connection")),
            Box::new(InMemorySecrets::new()),
            Box::new(discovery.clone()),
            Box::new(replication),
            Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        )
        .expect("the cluster service opens on loopback");
        Self {
            store,
            discovery,
            service: Arc::new(service),
            clock,
        }
    }

    fn device_id(&self) -> String {
        self.service.snapshot().this_device.id
    }

    fn discover(&self, other: &Node) {
        self.discovery.inject(other.service.local_advert());
        other.discovery.inject(self.service.local_advert());
    }
}

fn wait_until(timeout: Duration, mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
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

fn pair_and_converge(a: &Node, b: &Node) {
    a.discover(b);
    let state = a.service.start_pairing();
    let code = state.pairing.expect("the host shows a code").code;
    let a_id = a.device_id();
    let joined = b.service.pair_with_code(&a_id, &code);
    assert_eq!(joined.paired.len(), 1, "the joiner pins the host");
    let b_id = b.device_id();
    assert!(
        wait_until(test_budget(Duration::from_secs(6)), || {
            a.service
                .snapshot()
                .replication_of(&b_id)
                .map(|state| state.state)
                == Some(ReplicationState::Current)
                && b.service
                    .snapshot()
                    .replication_of(&a_id)
                    .map(|state| state.state)
                    == Some(ReplicationState::Current)
        }),
        "both peers converge after pairing"
    );
}

/// Build the shell over B's store with B's service: the remote apply reaches
/// the shell through the service's apply sink, no local write, no restart.
fn shell_over(dir: &TempDir, service: Arc<ClusterService>, clock: Arc<StepClock>) -> Shell {
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the shell store opens"),
        trainer: Box::new(FakeTrainer::new(sb_ports::Capabilities::default())),
        probe: Box::new(FakeProbe::default()),
        library: sb_app::WorkoutLibrary::starter(),
        upload_base_url: DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(InMemorySecrets::new()),
    };
    let port: Arc<dyn ClusterServicePort + Send + Sync> = service;
    Shell::from_runtime_with_cluster(runtime, Duration::from_secs(600), port)
        .expect("the shell opens")
}

#[test]
fn a_setting_change_reaches_the_other_shell_without_a_local_write_or_restart() {
    let clock_a = Arc::new(StepClock::new(1_000_000));
    let clock_b = Arc::new(StepClock::new(1_000_000));
    let dir_a = TempDir::new("a");
    let dir_b = TempDir::new("b");
    let a = Node::open("Laptop", &dir_a, Arc::clone(&clock_a));
    let b = Node::open("Pixel 8", &dir_b, Arc::clone(&clock_b));
    pair_and_converge(&a, &b);

    let shell = shell_over(&dir_b, Arc::clone(&b.service), Arc::clone(&clock_b));
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("a starter is selected");
    assert_eq!(shell.pre_ride_check().unwrap().ftp_w, 200);
    assert!(shell.home_state().unwrap().ftp_is_default);

    // Device A changes the replicated settings and the source priority.
    a.clock.advance(10_000);
    let trainer = DeviceId::new("ble:trainer");
    let mut writer = a.store.reopen().expect("a write connection");
    sb_app::Settings::new(&mut writer)
        .apply(&SettingsPatch {
            ftp_w: Some(Watt::new(280).unwrap()),
            control_mode: Some(ControlMode::Sim),
            max_hr: Some(MaxHr::measured(190).unwrap()),
            audio_categories: Some(AudioCategories {
                countdown: false,
                workout_end: false,
                notice: false,
            }),
            athlete_name: Some("Ada".to_owned()),
            retention_policy: Some(RetentionPolicy::Months6),
            ..Default::default()
        })
        .expect("A writes the settings");
    sb_app::Settings::new(&mut writer)
        .set_metric_priority(Metric::Power, std::slice::from_ref(&trainer))
        .expect("A writes the source priority");

    // B's shell shows every value with no local write and no restart.
    let deadline = Instant::now() + test_budget(Duration::from_secs(6));
    loop {
        let pre = shell.pre_ride_check().ok();
        let home = shell.home_state().ok();
        let library = shell.workout_library().ok();
        let settings = shell.athlete_settings().ok();
        let priority = shell.source_priority().ok();
        let retention = shell.retention_state().ok();
        let session = shell.session_state();
        let shown = pre.as_ref().is_some_and(|pre| {
            pre.ftp_w == 280 && pre.control_mode == "sim" && !pre.ftp_is_default
        }) && home.as_ref().is_some_and(|home| !home.ftp_is_default)
            && library.as_ref().is_some_and(|library| {
                library
                    .slots
                    .iter()
                    .flat_map(|slot| &slot.workouts)
                    .chain(library.your_workouts.iter())
                    .any(|row| row.profile.ftp_w == 280)
            })
            && settings.as_ref().is_some_and(|settings| {
                settings.ftp_w == 280
                    && settings.max_hr_bpm == Some(190)
                    && settings.control_mode == "sim"
                    && settings.athlete_name == "Ada"
            })
            && priority.as_ref().is_some_and(|priority| {
                priority.order(Metric::Power) == std::slice::from_ref(&trainer)
            })
            && retention
                .as_ref()
                .is_some_and(|retention| retention.policy == sb_ipc::RetentionPolicyDto::Months6)
            && session.ftp_w == 280
            && session.control_mode == "sim";
        if shown {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "B's read DTOs show the replicated settings within the budget: pre={:?} settings={:?} priority={:?} retention={:?} A={:?} B={:?} log={:?}",
            pre.as_ref()
                .map(|pre| (pre.ftp_w, pre.control_mode, pre.ftp_is_default)),
            settings.as_ref().map(|settings| (
                settings.ftp_w,
                settings.max_hr_bpm,
                settings.control_mode,
                settings.athlete_name.clone()
            )),
            priority
                .as_ref()
                .map(|priority| priority.order(Metric::Power).len()),
            retention
                .as_ref()
                .map(|retention| format!("{:?}", retention.policy)),
            a.store.load().map(|s| (
                s.ftp_w.value(),
                s.max_hr.map(|h| h.bpm()),
                s.athlete_name.clone(),
                format!("{:?}", s.retention_policy)
            )),
            b.store.load().map(|s| (
                s.ftp_w.value(),
                s.max_hr.map(|h| h.bpm()),
                s.athlete_name.clone(),
                format!("{:?}", s.retention_policy)
            )),
            b.service
                .cluster_log()
                .iter()
                .take(8)
                .map(|entry| (entry.kind, entry.reason.clone()))
                .collect::<Vec<_>>(),
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    shell.shutdown();
}
