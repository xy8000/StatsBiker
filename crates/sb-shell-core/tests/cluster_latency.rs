//! NFR-43 (issue 692): the control/state path renders on the other device
//! within the budget — median < 100 ms, p95 ≤ 200 ms from the action/save on
//! device A to the value on device B.
//!
//! Two real `ClusterService` nodes over real SQLite stores on loopback
//! (`127.0.0.1:0`, discovery injected), each with a shell over its store:
//! * a setting saved on A's shell (FTP) reaches B's shell read DTO;
//! * a session action submitted on A (the Main: pause/resume) reaches B's
//!   session document (the mirrored phase);
//! * a cluster status change (A disconnecting the link) reaches B's cluster
//!   snapshot.
//!
//! Run with `cargo test -p sb-shell-core --features cluster --test
//! cluster_latency`.

#![cfg(feature = "cluster")]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_adapter_store::SqliteStore;
use sb_cluster::session::state::{PHASE_PAUSED, PHASE_RUNNING};
use sb_cluster::test_support::StepClock;
use sb_cluster::{ClusterConfig, ClusterService};
use sb_domain::cluster_session::SessionAction;
use sb_ports::{
    ClockPort, ClusterPlatform, ClusterServicePort, ClusterTransportKind, ReplicationState,
};
use sb_shell_core::service::Shell;
use sb_shell_core::wire::{DEFAULT_UPLOAD_BASE_URL, Runtime};
use sb_testkit::{FakeProbe, FakeTrainer, InMemoryClusterDiscovery, InMemorySecrets, test_budget};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-cluster-latency-it-{tag}-{}-{}",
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
    dir: TempDir,
    discovery: InMemoryClusterDiscovery,
    service: Arc<ClusterService>,
    clock: Arc<StepClock>,
}

impl Node {
    fn open(name: &str, tag: &str, clock: Arc<StepClock>) -> Self {
        let dir = TempDir::new(tag);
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
            dir,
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
        std::thread::sleep(Duration::from_millis(10));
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

fn shell_over(node: &Node) -> Shell {
    let log = SqliteStore::open_in_data_dir(&node.dir.0).expect("the shell store opens");
    // Writes through the shell's own connection stamp the replication chain
    // (the app's store wires this clock at start; the service's store has it).
    log.set_replication_clock({
        let clock = Arc::clone(&node.clock);
        Arc::new(move || clock.epoch_millis() as i64)
    });
    let runtime = Runtime {
        clock: Arc::clone(&node.clock) as Arc<dyn ClockPort + Send + Sync>,
        log,
        trainer: Box::new(FakeTrainer::new(sb_ports::Capabilities::default())),
        probe: Box::new(FakeProbe::default()),
        library: sb_app::WorkoutLibrary::starter(),
        upload_base_url: DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(InMemorySecrets::new()),
    };
    let port: Arc<dyn ClusterServicePort + Send + Sync> =
        Arc::clone(&node.service) as Arc<dyn ClusterServicePort + Send + Sync>;
    Shell::from_runtime_with_cluster(runtime, Duration::from_secs(600), port)
        .expect("the shell opens")
}

fn median_and_p95(mut samples: Vec<Duration>) -> (Duration, Duration) {
    samples.sort();
    let median = samples[samples.len() / 2];
    let rank = ((samples.len() as f64) * 0.95).ceil() as usize;
    let p95 = samples[(rank.saturating_sub(1)).min(samples.len() - 1)];
    (median, p95)
}

fn assert_budget(name: &str, samples: Vec<Duration>) {
    let (median, p95) = median_and_p95(samples.clone());
    eprintln!(
        "NFR-43 {name}: median {median:?}, p95 {p95:?} over {} samples",
        samples.len()
    );
    let median_budget = test_budget(Duration::from_millis(100));
    let p95_budget = test_budget(Duration::from_millis(200));
    assert!(
        median < median_budget,
        "NFR-43 {name}: median {median:?} must be < {median_budget:?} (samples {samples:?})"
    );
    assert!(
        p95 <= p95_budget,
        "NFR-43 {name}: p95 {p95:?} must be <= {p95_budget:?} (samples {samples:?})"
    );
}

#[test]
fn the_control_path_renders_within_the_budget() {
    let clock = Arc::new(StepClock::new(1_000_000));
    let a = Node::open("LP-XPS 15", "a", Arc::clone(&clock));
    let b = Node::open("Pixel 8", "b", Arc::clone(&clock));
    pair_and_converge(&a, &b);
    let (a_id, b_id) = (a.device_id(), b.device_id());
    let shell_a = shell_over(&a);
    let shell_b = shell_over(&b);

    // 1. A setting saved on A reaches B's shell read DTO.
    let mut setting_samples = Vec::new();
    for i in 0..15u16 {
        let ftp = 220 + i;
        let started = Instant::now();
        shell_a.set_ftp(ftp).expect("A saves the FTP");
        let deadline = Instant::now() + test_budget(Duration::from_secs(5));
        while shell_b.athlete_settings().map(|settings| settings.ftp_w) != Ok(ftp) {
            assert!(Instant::now() < deadline, "B's shell shows FTP {ftp}");
            std::thread::sleep(Duration::from_millis(1));
        }
        setting_samples.push(started.elapsed());
    }
    assert_budget("setting save on A to B's read DTO", setting_samples);

    // 2. A session action on A (the Main) reaches B's mirrored session phase.
    let handle_a = a.service.session_handle();
    let handle_b = b.service.session_handle();
    assert!(
        wait_until(test_budget(Duration::from_secs(8)), || handle_b
            .document_view()
            .joined),
        "the session group is formed: {:?}",
        handle_b.status()
    );
    let mut action_samples = Vec::new();
    for i in 0..10u64 {
        let (action, phase) = if i % 2 == 0 {
            (SessionAction::Pause, PHASE_PAUSED)
        } else {
            (SessionAction::Resume, PHASE_RUNNING)
        };
        let started = Instant::now();
        let outcome = handle_a.submit_action(action);
        let deadline = Instant::now() + test_budget(Duration::from_secs(5));
        while handle_b
            .document_view()
            .session
            .get("phase")
            .map(String::as_str)
            != Some(phase)
        {
            assert!(
                Instant::now() < deadline,
                "B's mirrored phase is {phase}: {:?}",
                handle_b.document_view().session
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        action_samples.push(started.elapsed());
        let _ = outcome.recv_timeout(test_budget(Duration::from_secs(5)));
    }
    assert_budget("session action on A to B's mirrored phase", action_samples);

    // 3. A cluster status change on A (link disconnected) reaches B's snapshot.
    let mut status_samples = Vec::new();
    for _ in 0..6 {
        let started = Instant::now();
        a.service.disconnect(&b_id);
        let deadline = Instant::now() + test_budget(Duration::from_secs(5));
        while b.service.snapshot().link_of(&a_id).0 {
            assert!(
                Instant::now() < deadline,
                "B's cluster snapshot shows the link down"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        status_samples.push(started.elapsed());
        // Reconnect for the next sample (not measured).
        a.service.connect(&b_id);
        assert!(
            wait_until(test_budget(Duration::from_secs(5)), || b
                .service
                .snapshot()
                .link_of(&a_id)
                .0),
            "the link comes back for the next sample"
        );
    }
    assert_budget("cluster status change on A to B's snapshot", status_samples);

    shell_a.shutdown();
    shell_b.shutdown();
}
