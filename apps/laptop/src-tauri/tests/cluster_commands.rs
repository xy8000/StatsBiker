//! Cluster-Sync-MVP at the shell boundary (CLU-01, CLU-02, CLU-22, PLT-05,
//! PLT-07, PLT-08, PLT-13; plan §5.6/§6.3).
//!
//! The seven cluster commands of `crates/sb-shell-core/src/commands.rs`
//! (`cluster_state`, `cluster_start_pairing`, `cluster_cancel_pairing`,
//! `cluster_pair_with_code`, `cluster_connect`, `cluster_disconnect`,
//! `cluster_unpair`) are driven through the shell's public service surface
//! (`Shell::cluster_*`) over a temporary SQLite store and the deterministic
//! `sb_testkit::FakeClusterService` cluster port — no socket, no radio, no
//! webview. This file is not feature-gated, so the default-feature workspace
//! tests (the coverage job) run it beside the `sim` build.
//!
//! What the fake port proves: every one of the seven commands answers the full
//! `ClusterStateDto`, a wrong code keeps the session and a right code pins the
//! peer, connect/disconnect/unpair change the trust state, malformed input is
//! a non-retryable `ErrorDto`, identity and trust survive a shell restart
//! (the same port reopened), the background `sb-cluster` lane refreshes
//! discovery and stops on `shutdown`, and a shell built without a
//! cluster port answers the labelled retryable reason. The persistent identity
//! and trust rows themselves are proven by `sb-cluster` and `sb-adapter-store`
//! at the port boundary; the real `sb-cluster` wiring of `wire::open_cluster`
//! is compiled and checked by `cargo check -p sb-shell-core --features cluster`
//! and the `shell` / `android` CI jobs.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ports::{
    CLUSTER_PROTOCOL_VERSION, ClockPort, ClusterPlatform, ClusterServicePort, ClusterSnapshot,
    ClusterTransportKind, PeerAdvert, TrustedPeer,
};
use sb_shell_laptop::cluster::CLUSTER_NOT_WIRED;
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{
    FAKE_PAIRING_CODE, FakeClusterService, FakeProbe, FakeTrainer, InMemorySecrets,
    fake_this_device,
};

/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);
/// The fixed instant both the shell clock and the fake cluster port read
/// (there is no wall clock in the test).
const EPOCH_MS: u64 = 1_797_444_000_000;

/// A clock whose wall-clock epoch the test advances by hand (the fake's
/// `ManualClock` keeps its epoch fixed, and the pairing window is read against
/// the epoch of the shell's runtime clock).
#[derive(Clone)]
struct StepClock {
    epoch_ms: Arc<AtomicU64>,
}

impl StepClock {
    fn new(epoch_ms: u64) -> Self {
        Self {
            epoch_ms: Arc::new(AtomicU64::new(epoch_ms)),
        }
    }

    fn advance_ms(&self, ms: u64) {
        self.epoch_ms.fetch_add(ms, Ordering::SeqCst);
    }
}

impl ClockPort for StepClock {
    fn epoch_millis(&self) -> u64 {
        self.epoch_ms.load(Ordering::SeqCst)
    }

    fn monotonic_millis(&self) -> u64 {
        0
    }
}

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sb-cluster-commands-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn this_device() -> sb_ports::ThisDevice {
    fake_this_device(
        "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c",
        "LP-XPS 15",
        ClusterPlatform::Laptop,
    )
}

const PEER_ID: &str = "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41";

fn peer() -> PeerAdvert {
    PeerAdvert {
        id: PEER_ID.to_string(),
        name: "Pixel 8".to_string(),
        platform: ClusterPlatform::Phone,
        proto_version: 1,
        data_version: 36,
        port: 47820,
        addresses: vec!["192.168.0.20".to_string()],
        transport: ClusterTransportKind::Wifi,
    }
}

fn runtime(dir: &DataDir, clock: Arc<StepClock>) -> Runtime {
    Runtime {
        clock: clock as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(sb_ports::Capabilities::default())),
        probe: Box::new(FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(InMemorySecrets::new()),
    }
}

/// One shell over the temp store and the given cluster port.
fn shell_over(dir: &DataDir, clock: Arc<StepClock>, service: &FakeClusterService) -> Shell {
    let port: Arc<dyn ClusterServicePort + Send + Sync> = Arc::new(service.clone());
    Shell::from_runtime_with_cluster(runtime(dir, clock), SLOW_TICK, port)
        .expect("the shell opens over the temp store")
}

/// CLU-01/CLU-02: the seven commands answer the full `ClusterStateDto` —
/// state read, pairing start/cancel, a wrong code (session kept), the right
/// code (trust row pinned and connected), connect/disconnect and unpair.
#[test]
fn the_seven_cluster_commands_answer_the_full_state() {
    let dir = DataDir::new("seven");
    let clock = Arc::new(StepClock::new(EPOCH_MS));
    let service = FakeClusterService::new(this_device(), EPOCH_MS as i64);
    service.add_nearby(peer());
    let shell = shell_over(&dir, Arc::clone(&clock), &service);

    let state = shell.cluster_state().expect("cluster_state answers");
    assert_eq!(state.this_device.id, this_device().id);
    assert_eq!(state.this_device.short_id, "8f3c");
    assert_eq!(state.this_device.name, "LP-XPS 15");
    assert_eq!(state.this_device.platform, "laptop");
    assert_eq!(state.nearby.len(), 1);
    assert_eq!(state.nearby[0].device_id, PEER_ID);
    assert_eq!(state.nearby[0].short_id, "9a41");
    assert_eq!(state.nearby[0].name, "Pixel 8");
    assert_eq!(state.nearby[0].platform, "phone");
    assert_eq!(state.nearby[0].transport, "wifi");
    assert!(!state.nearby[0].paired && !state.nearby[0].connected);
    assert!(state.nearby[0].refused_reason.is_none());
    assert!(state.paired.is_empty());
    assert!(state.refused.is_empty());
    assert!(state.pairing.is_none());
    assert_eq!(state.protocol_version, CLUSTER_PROTOCOL_VERSION);
    assert_eq!(state.data_version, 37);

    let started = shell
        .cluster_start_pairing()
        .expect("cluster_start_pairing answers");
    let pairing = started.pairing.expect("the pairing session shows a code");
    assert_eq!(pairing.code, FAKE_PAIRING_CODE);
    assert_eq!(pairing.valid_for_ms, 120_000);
    assert_eq!(pairing.rolls_in_ms, 30_000);

    let cancelled = shell
        .cluster_cancel_pairing()
        .expect("cluster_cancel_pairing answers");
    assert!(cancelled.pairing.is_none(), "cancel closes the session");
    assert_eq!(
        cancelled.pairing_outcome.as_ref().map(|o| o.state.as_str()),
        Some("cancelled"),
        "CLU-02: the admitting side reads the cancel reason from the DTO"
    );

    shell
        .cluster_start_pairing()
        .expect("a second session starts");
    let wrong = shell
        .cluster_pair_with_code(PEER_ID, "000000")
        .expect("a wrong code is a state, not an error");
    assert!(wrong.paired.is_empty());
    assert!(
        wrong.pairing.is_some(),
        "one wrong code keeps the pairing session"
    );
    let outcome = wrong
        .pairing_outcome
        .as_ref()
        .expect("the wrong code outcome rides in the DTO");
    assert_eq!(outcome.state, "wrong code");
    assert_eq!(
        outcome.attempts_left,
        Some(sb_ports::PAIRING_MAX_ATTEMPTS - 1)
    );
    assert_eq!(outcome.reason, None);

    let paired = shell
        .cluster_pair_with_code(PEER_ID, FAKE_PAIRING_CODE)
        .expect("the right code pairs");
    assert_eq!(paired.paired.len(), 1);
    assert_eq!(
        paired.pairing_outcome.as_ref().map(|o| o.state.as_str()),
        Some("paired")
    );
    assert!(paired.pairing.is_none(), "the code is redeemed once");
    assert_eq!(paired.paired[0].device_id, PEER_ID);
    assert_eq!(paired.paired[0].platform, "phone");
    assert_eq!(paired.paired[0].paired_at_ms, EPOCH_MS as i64);
    assert!(paired.paired[0].key_pinned);
    assert!(paired.paired[0].connected);
    assert!(paired.nearby[0].paired && paired.nearby[0].connected);

    let disconnected = shell
        .cluster_disconnect(PEER_ID)
        .expect("cluster_disconnect answers");
    assert!(!disconnected.paired[0].connected);
    assert!(
        disconnected.paired.len() == 1,
        "disconnect keeps the trust row"
    );

    let connected = shell
        .cluster_connect(PEER_ID)
        .expect("cluster_connect answers");
    assert!(connected.paired[0].connected);

    let unpaired = shell
        .cluster_unpair(PEER_ID)
        .expect("cluster_unpair answers");
    assert!(unpaired.paired.is_empty(), "unpair removes the trust row");
    assert!(!unpaired.nearby[0].paired && !unpaired.nearby[0].connected);
    shell.shutdown();
}

/// CLU-02: the pairing window is read against the shell clock — after the
/// 120 s window the DTO carries `pairing: null`.
#[test]
fn the_pairing_window_counts_down_and_closes_after_120_seconds() {
    let dir = DataDir::new("window");
    let clock = Arc::new(StepClock::new(EPOCH_MS));
    let service = FakeClusterService::new(this_device(), EPOCH_MS as i64);
    let shell = shell_over(&dir, Arc::clone(&clock), &service);

    shell.cluster_start_pairing().expect("pairing starts");
    clock.advance_ms(31_000);
    let state = shell.cluster_state().expect("cluster_state answers");
    let pairing = state.pairing.expect("still inside the 120 s window");
    assert_eq!(pairing.valid_for_ms, 89_000);
    assert_eq!(pairing.rolls_in_ms, 29_000);

    clock.advance_ms(89_000);
    let state = shell.cluster_state().expect("cluster_state answers");
    assert!(state.pairing.is_none(), "the 120 s window closed");
    shell.shutdown();
}

/// Plan §5.6: malformed input and unknown devices are loud non-retryable
/// `ErrorDto`s, never a silent no-op.
#[test]
fn invalid_input_and_an_unknown_device_are_error_dtos() {
    let dir = DataDir::new("errors");
    let clock = Arc::new(StepClock::new(EPOCH_MS));
    let service = FakeClusterService::new(this_device(), EPOCH_MS as i64);
    service.add_nearby(peer());
    let shell = shell_over(&dir, Arc::clone(&clock), &service);

    let short_code = shell
        .cluster_pair_with_code(PEER_ID, "12")
        .expect_err("a malformed code is an error");
    assert!(!short_code.retryable);
    assert!(
        short_code.message.contains("six digits"),
        "{}",
        short_code.message
    );

    let unknown = shell
        .cluster_pair_with_code("not-a-device", FAKE_PAIRING_CODE)
        .expect("CLU-02: a host no longer nearby is a state outcome, not an error DTO");
    let outcome = unknown
        .pairing_outcome
        .as_ref()
        .expect("the host not found outcome rides in the DTO");
    assert_eq!(outcome.state, "failed");
    assert_eq!(outcome.reason.as_deref(), Some("host not found"));

    for error in [
        shell
            .cluster_connect("not-a-device")
            .expect_err("unknown connect"),
        shell
            .cluster_disconnect("not-a-device")
            .expect_err("unknown disconnect"),
        shell
            .cluster_unpair("not-a-device")
            .expect_err("unknown unpair"),
    ] {
        assert!(!error.retryable);
        assert!(!error.message.is_empty());
    }
    shell.shutdown();
}

/// CLU-02: identity and trust survive a shell restart — a second shell over
/// the same store and the same cluster port reads the same device and the
/// same pinned trust row back without asking for a code.
#[test]
fn identity_and_trust_survive_a_shell_restart() {
    let dir = DataDir::new("restart");
    let clock = Arc::new(StepClock::new(EPOCH_MS));
    let service = FakeClusterService::new(this_device(), EPOCH_MS as i64);
    service.add_nearby(peer());

    {
        let first = shell_over(&dir, Arc::clone(&clock), &service);
        first.cluster_start_pairing().expect("pairing starts");
        let paired = first
            .cluster_pair_with_code(PEER_ID, FAKE_PAIRING_CODE)
            .expect("the code pairs");
        assert_eq!(paired.paired.len(), 1);
        first.shutdown();
    }

    let second = shell_over(&dir, Arc::clone(&clock), &service);
    let state = second.cluster_state().expect("cluster_state answers");
    assert_eq!(state.this_device.id, this_device().id);
    assert_eq!(state.this_device.short_id, "8f3c");
    assert_eq!(state.paired.len(), 1, "the trust row is still there");
    assert_eq!(state.paired[0].device_id, PEER_ID);
    assert!(state.paired[0].key_pinned);
    assert!(
        state.pairing.is_none(),
        "no new code is asked after a restart"
    );
    second.shutdown();
}

/// Plan §5.6, PLT-05: a shell built without a cluster port still opens; every
/// cluster command answers the labelled retryable reason.
#[test]
fn an_unwired_shell_answers_the_not_wired_error() {
    let dir = DataDir::new("unwired");
    let clock = Arc::new(StepClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(runtime(&dir, clock), SLOW_TICK)
        .expect("the shell opens without a cluster port");

    let error = shell.cluster_state().expect_err("no cluster is wired");
    assert!(
        error.retryable,
        "the cluster may come back with a build fix"
    );
    assert_eq!(error.message, CLUSTER_NOT_WIRED);
    assert!(shell.cluster_start_pairing().is_err());
    assert!(shell.cluster_cancel_pairing().is_err());
    assert!(shell.cluster_pair_with_code(PEER_ID, "000000").is_err());
    assert!(shell.cluster_connect(PEER_ID).is_err());
    assert!(shell.cluster_disconnect(PEER_ID).is_err());
    assert!(shell.cluster_unpair(PEER_ID).is_err());
    shell.start_cluster_runner();
    assert!(
        !shell.cluster_thread_running(),
        "no cluster port, no background lane"
    );
    shell.shutdown();
}

/// CLU-01 (issue 633): the `sb-cluster` lane refreshes discovery and never
/// dials a paired peer (the service's own reconnect driver dials); shutdown
/// stops the lane.
#[test]
fn the_cluster_lane_refreshes_discovery_and_stops_on_shutdown() {
    let dir = DataDir::new("lane");
    let clock = Arc::new(StepClock::new(EPOCH_MS));
    let service = FakeClusterService::new(this_device(), EPOCH_MS as i64);
    service.add_nearby(peer());
    service.add_paired(TrustedPeer {
        device_id: PEER_ID.to_string(),
        name: "Pixel 8".to_string(),
        platform: ClusterPlatform::Phone,
        cert_fingerprint: "ab".repeat(32),
        cert_pem: "pem".to_string(),
        paired_at_ms: EPOCH_MS as i64 - 5_000,
    });
    let shell = shell_over(&dir, Arc::clone(&clock), &service);
    assert!(!shell.cluster_thread_running());

    shell.start_cluster_runner();
    assert!(shell.cluster_thread_running());
    let deadline = Instant::now() + Duration::from_secs(5);
    while service.refresh_calls() == 0 {
        assert!(
            Instant::now() < deadline,
            "the cluster lane passes discovery"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(
        service.connect_calls(),
        0,
        "the lane never dials a paired peer"
    );
    shell.shutdown();
    assert!(
        !shell.cluster_thread_running(),
        "shutdown stops the sb-cluster lane"
    );
    let snapshot: ClusterSnapshot = service.snapshot();
    assert_eq!(
        snapshot.linked_id(PEER_ID),
        Some(false),
        "the fake service was never asked to connect the peer"
    );
}

/// Small local helper so the test can assert the fake port's link state
/// without importing the snapshot internals into the DTO assertions.
trait LinkProbe {
    fn linked_id(&self, device_id: &str) -> Option<bool>;
}

impl LinkProbe for ClusterSnapshot {
    fn linked_id(&self, device_id: &str) -> Option<bool> {
        let (connected, _) = self.link_of(device_id);
        if self.is_paired(device_id) {
            Some(connected)
        } else {
            None
        }
    }
}
