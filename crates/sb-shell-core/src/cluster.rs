//! The cluster runtime of the shell (Cluster-Sync-MVP; CLU-01, CLU-02,
//! CLU-22, PLT-05, PLT-07, PLT-08, PLT-13, PLT-20; plan §5.6).
//!
//! [`ClusterRuntime`] wraps the `sb_ports::ClusterServicePort` the composition
//! root wired ([`crate::wire::open_cluster`]) and owns the one background lane
//! of the cluster: the discovery refresh, the auto-rejoin of paired peers every
//! [`CLUSTER_REJOIN_INTERVAL`] (plan §5.3.7) and the pairing-window reads (a
//! code rolls every 30 s and is valid for 120 s — the snapshot and the use case
//! compute the window against the injected clock).
//!
//! It is deliberately a lane of its own. The seven commands of plan §5.6 run on
//! the Tauri blocking pool (`run_blocking`) or on the `sb-cluster` lane, never
//! on the session lane: a dial, a keepalive or an unreachable network must
//! never block a ride (PLT-05). The session lane (`ShellInner`) does not know
//! this type exists.
//!
//! The runtime holds no cluster rule. Every operation maps 1:1 onto an
//! `sb-app` use case (`sb_app::cluster_state`, `start_pairing`,
//! `cancel_pairing`, `pair_with_code`, `connect`, `disconnect`, `unpair`), and
//! the answer is the full `sb_ipc::ClusterStateDto` (never a delta).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sb_ipc::{ClusterStateDto, ErrorDto, cluster_state_dto};
use sb_ports::{ClockPort, ClusterServicePort};

/// How often the `sb-cluster` lane refreshes discovery and looks at the link
/// state of the paired peers.
pub const CLUSTER_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// How long a paired, discovered and disconnected peer is left alone before
/// the lane dials it again (plan §5.3.7: a rejoin attempt every 2 s).
pub const CLUSTER_REJOIN_INTERVAL: Duration = Duration::from_secs(2);

/// How long a shutdown waits for the `sb-cluster` lane before detaching it.
const CLUSTER_SHUTDOWN_GRACE: Duration = Duration::from_millis(1_000);

/// The error message of a shell that was built without a cluster service (the
/// tests' `from_runtime` constructors, the default-feature library build and
/// the simulator build).
pub const CLUSTER_NOT_WIRED: &str =
    "this shell has no LAN cluster wired — build the app with `--features shell`";

fn error_dto(error: sb_app::AppError) -> ErrorDto {
    ErrorDto::from(&error)
}

/// The shared state of a [`ClusterRuntime`]: the port (or the reason there is
/// none), the clock the pairing window is read against and the shell's own
/// manual-disconnect blocks (a peer the athlete disconnected stays closed
/// until `connect` or a restart — the service's own block dies with it).
struct ClusterInner {
    service: Option<Arc<dyn ClusterServicePort + Send + Sync>>,
    reason: String,
    clock: Arc<dyn ClockPort + Send + Sync>,
    blocked: Mutex<HashSet<String>>,
    last_attempt: Mutex<HashMap<String, Instant>>,
    poll_interval: Duration,
    rejoin_interval: Duration,
}

impl ClusterInner {
    fn service(&self) -> Result<&Arc<dyn ClusterServicePort + Send + Sync>, ErrorDto> {
        self.service.as_ref().ok_or_else(|| ErrorDto {
            message: self.reason.clone(),
            retryable: true,
        })
    }

    fn state(&self) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        service.refresh_discovery();
        let view =
            sb_app::cluster_state(service.as_ref(), self.clock.as_ref()).map_err(error_dto)?;
        Ok(cluster_state_dto(&view))
    }

    fn start_pairing(&self) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        let view =
            sb_app::start_pairing(service.as_ref(), self.clock.as_ref()).map_err(error_dto)?;
        Ok(cluster_state_dto(&view))
    }

    fn cancel_pairing(&self) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        let view =
            sb_app::cancel_pairing(service.as_ref(), self.clock.as_ref()).map_err(error_dto)?;
        Ok(cluster_state_dto(&view))
    }

    fn pair_with_code(&self, device_id: &str, code: &str) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        let view = sb_app::pair_with_code(service.as_ref(), self.clock.as_ref(), device_id, code)
            .map_err(error_dto)?;
        self.set_block(device_id, false);
        Ok(cluster_state_dto(&view))
    }

    fn connect(&self, device_id: &str) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        let view =
            sb_app::connect(service.as_ref(), self.clock.as_ref(), device_id).map_err(error_dto)?;
        self.set_block(device_id, false);
        Ok(cluster_state_dto(&view))
    }

    fn disconnect(&self, device_id: &str) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        let view = sb_app::disconnect(service.as_ref(), self.clock.as_ref(), device_id)
            .map_err(error_dto)?;
        self.set_block(device_id, true);
        Ok(cluster_state_dto(&view))
    }

    fn unpair(&self, device_id: &str) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        let view =
            sb_app::unpair(service.as_ref(), self.clock.as_ref(), device_id).map_err(error_dto)?;
        self.set_block(device_id, false);
        Ok(cluster_state_dto(&view))
    }

    /// One pass of the background lane: refresh discovery and dial every
    /// paired peer that is discovered right now, not connected and not held
    /// closed by a manual `disconnect`, at most once per `rejoin_interval`.
    /// Hold (or release) the shell-side manual-disconnect block of a peer.
    fn set_block(&self, device_id: &str, blocked: bool) {
        let mut set = self.blocked.lock().unwrap_or_else(|e| e.into_inner());
        if blocked {
            set.insert(device_id.trim().to_string());
        } else {
            set.remove(device_id.trim());
        }
    }

    fn pass(&self) {
        if let Some(service) = self.service.as_ref() {
            service.refresh_discovery();
            let snapshot = service.snapshot();
            let blocked = {
                let guard = self.blocked.lock().unwrap_or_else(|e| e.into_inner());
                guard.clone()
            };
            let now = Instant::now();
            let mut attempts = self.last_attempt.lock().unwrap_or_else(|e| e.into_inner());
            for peer in &snapshot.paired {
                let device_id = &peer.device_id;
                if blocked.contains(device_id) {
                    continue;
                }
                let (connected, _) = snapshot.link_of(device_id);
                if connected {
                    attempts.remove(device_id);
                    continue;
                }
                if !snapshot.nearby.iter().any(|nearby| &nearby.id == device_id) {
                    continue;
                }
                if let Some(last) = attempts.get(device_id)
                    && now.duration_since(*last) < self.rejoin_interval
                {
                    continue;
                }
                attempts.insert(device_id.clone(), now);
                let _ = service.connect(device_id);
            }
        }
    }
}

/// The wake handshake of the `sb-cluster` lane: shutdown flips the flag and
/// wakes the wait so the lane ends at once.
#[derive(Default)]
struct RunnerWake {
    signalled: Mutex<bool>,
    signal: Condvar,
}

impl RunnerWake {
    fn wake(&self) {
        *self.signalled.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.signal.notify_all();
    }

    fn wait(&self, timeout: Duration) {
        let signalled = self.signalled.lock().unwrap_or_else(|e| e.into_inner());
        if *signalled {
            return;
        }
        let _ = self.signal.wait_timeout(signalled, timeout);
    }
}

struct RunnerHandle {
    stop: Arc<AtomicBool>,
    wake: Arc<RunnerWake>,
    done: Receiver<()>,
    handle: JoinHandle<()>,
}

/// The cluster runtime of the shell: the port behind the seven cluster
/// commands plus the one `sb-cluster` background lane.
pub struct ClusterRuntime {
    inner: Arc<ClusterInner>,
    runner: Mutex<Option<RunnerHandle>>,
}

impl ClusterRuntime {
    /// A runtime over the wired cluster port (the `sb-cluster` service, the
    /// Android NSD bridge inside it or a test double).
    pub fn new(
        service: Arc<dyn ClusterServicePort + Send + Sync>,
        clock: Arc<dyn ClockPort + Send + Sync>,
    ) -> Self {
        Self::build(
            Some(service),
            String::new(),
            clock,
            CLUSTER_POLL_INTERVAL,
            CLUSTER_REJOIN_INTERVAL,
        )
    }

    /// A runtime with no cluster port: every cluster command answers `reason`
    /// as a retryable `ErrorDto` (plan §5.6: no listener, no network).
    pub fn unavailable(reason: impl Into<String>, clock: Arc<dyn ClockPort + Send + Sync>) -> Self {
        Self::build(
            None,
            reason.into(),
            clock,
            CLUSTER_POLL_INTERVAL,
            CLUSTER_REJOIN_INTERVAL,
        )
    }

    fn build(
        service: Option<Arc<dyn ClusterServicePort + Send + Sync>>,
        reason: String,
        clock: Arc<dyn ClockPort + Send + Sync>,
        poll_interval: Duration,
        rejoin_interval: Duration,
    ) -> Self {
        Self {
            inner: Arc::new(ClusterInner {
                service,
                reason,
                clock,
                blocked: Mutex::new(HashSet::new()),
                last_attempt: Mutex::new(HashMap::new()),
                poll_interval,
                rejoin_interval,
            }),
            runner: Mutex::new(None),
        }
    }

    /// Start the `sb-cluster` lane (idempotent: a previous lane is stopped
    /// first). A runtime with no cluster port starts no thread.
    pub fn start(&self) {
        self.stop();
        if self.inner.service.is_none() {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let wake = Arc::new(RunnerWake::default());
        let inner = Arc::clone(&self.inner);
        let stop_in_thread = Arc::clone(&stop);
        let wake_in_thread = Arc::clone(&wake);
        let (done_tx, done) = mpsc::channel();
        let handle = std::thread::Builder::new()
            .name("sb-cluster".into())
            .spawn(move || cluster_loop(inner, stop_in_thread, wake_in_thread, done_tx))
            .expect("the shell spawns its sb-cluster lane");
        *self.runner.lock().unwrap_or_else(|e| e.into_inner()) = Some(RunnerHandle {
            stop,
            wake,
            done,
            handle,
        });
    }

    /// Whether the `sb-cluster` lane is alive (tests and diagnostics).
    pub fn is_running(&self) -> bool {
        let runner = self.runner.lock().unwrap_or_else(|e| e.into_inner());
        runner
            .as_ref()
            .is_some_and(|runner| !runner.handle.is_finished())
    }

    /// Stop the `sb-cluster` lane and wait at most the grace for it to end;
    /// past the grace the thread is detached so closing the window never
    /// hangs on a dial.
    pub fn shutdown(&self) {
        self.stop();
    }

    fn stop(&self) {
        let runner = self.runner.lock().unwrap_or_else(|e| e.into_inner()).take();
        let Some(RunnerHandle {
            stop,
            wake,
            done,
            handle,
        }) = runner
        else {
            return;
        };
        stop.store(true, Ordering::SeqCst);
        wake.wake();
        match done.recv_timeout(CLUSTER_SHUTDOWN_GRACE) {
            Ok(()) => {
                let _ = handle.join();
            }
            Err(_) => {
                eprintln!(
                    "StatsBiker: sb-cluster did not stop within {CLUSTER_SHUTDOWN_GRACE:?}; detaching it"
                );
                drop(handle);
            }
        }
    }

    /// `cluster_state {}`: the full cluster state (plan §5.5/§5.6).
    pub fn state(&self) -> Result<ClusterStateDto, ErrorDto> {
        self.inner.state()
    }

    /// `cluster_start_pairing {}`: the admitting side's six-digit code.
    pub fn start_pairing(&self) -> Result<ClusterStateDto, ErrorDto> {
        self.inner.start_pairing()
    }

    /// `cluster_cancel_pairing {}`: close the running pairing session.
    pub fn cancel_pairing(&self) -> Result<ClusterStateDto, ErrorDto> {
        self.inner.cancel_pairing()
    }

    /// `cluster_pair_with_code { deviceId, code }`: the joining side.
    pub fn pair_with_code(&self, device_id: &str, code: &str) -> Result<ClusterStateDto, ErrorDto> {
        self.inner.pair_with_code(device_id, code)
    }

    /// `cluster_connect { deviceId }`: rejoin a paired device without a code.
    pub fn connect(&self, device_id: &str) -> Result<ClusterStateDto, ErrorDto> {
        self.inner.connect(device_id)
    }

    /// `cluster_disconnect { deviceId }`: close the link, keep the trust row.
    pub fn disconnect(&self, device_id: &str) -> Result<ClusterStateDto, ErrorDto> {
        self.inner.disconnect(device_id)
    }

    /// `cluster_unpair { deviceId }`: remove the trust row, refuse and close.
    pub fn unpair(&self, device_id: &str) -> Result<ClusterStateDto, ErrorDto> {
        self.inner.unpair(device_id)
    }
}

impl Drop for ClusterRuntime {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The `sb-cluster` lane: one pass per `poll_interval`, woken at once by
/// shutdown.
fn cluster_loop(
    inner: Arc<ClusterInner>,
    stop: Arc<AtomicBool>,
    wake: Arc<RunnerWake>,
    done: Sender<()>,
) {
    while !stop.load(Ordering::SeqCst) {
        inner.pass();
        wake.wait(inner.poll_interval);
    }
    let _ = done.send(());
}

/// The deterministic simulator cluster service of the `--features sim` build
/// (plan §5.6: "no sockets, no thread"): one fixed device identity, no
/// nearby devices, a fixed pairing code with the five-attempt budget. The
/// window arithmetic (`rollsInMs` / `validForMs`) still comes from the
/// `sb-app` use case over the injected clock.
#[cfg(feature = "sim")]
mod sim {
    use std::sync::{Arc, Mutex};

    use sb_ports::{
        CLUSTER_PROTOCOL_VERSION, ClockPort, ClusterPlatform, ClusterServicePort, ClusterSnapshot,
        ClusterTransportKind, PAIRING_MAX_ATTEMPTS, PairingCode, ThisDevice, short_id,
    };

    /// The fixed device id of the simulated laptop.
    pub const SIM_LAPTOP_ID: &str = "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c";
    /// The fixed device id of the simulated phone.
    pub const SIM_PHONE_ID: &str = "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41";
    /// The code the simulated pairing session always shows.
    pub const SIM_PAIRING_CODE: &str = "418907";

    struct SimState {
        pairing: Option<PairingCode>,
        attempts_left: u8,
    }

    /// The in-process cluster port of the simulator build.
    pub struct SimClusterService {
        device: ThisDevice,
        clock: Arc<dyn ClockPort + Send + Sync>,
        state: Mutex<SimState>,
    }

    impl SimClusterService {
        /// A fresh simulator service reading its pairing clock from `clock`.
        pub fn new(clock: Arc<dyn ClockPort + Send + Sync>) -> Self {
            let (id, platform) = if cfg!(target_os = "android") {
                (SIM_PHONE_ID, ClusterPlatform::Phone)
            } else {
                (SIM_LAPTOP_ID, ClusterPlatform::Laptop)
            };
            Self {
                device: ThisDevice {
                    id: id.to_string(),
                    short_id: short_id(id),
                    name: "StatsBiker Sim".to_string(),
                    platform,
                    transport: ClusterTransportKind::Unknown,
                },
                clock,
                state: Mutex::new(SimState {
                    pairing: None,
                    attempts_left: PAIRING_MAX_ATTEMPTS,
                }),
            }
        }

        fn lock(&self) -> std::sync::MutexGuard<'_, SimState> {
            self.state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }

        fn build(&self, state: &SimState) -> ClusterSnapshot {
            let now_ms = self.clock.epoch_millis() as i64;
            let pairing = state
                .pairing
                .as_ref()
                .filter(|pairing| now_ms - pairing.issued_at_ms < sb_ports::PAIRING_CODE_VALID_MS)
                .map(|pairing| PairingCode {
                    code: pairing.code.clone(),
                    issued_at_ms: pairing.issued_at_ms,
                });
            ClusterSnapshot {
                this_device: self.device.clone(),
                nearby: Vec::new(),
                paired: Vec::new(),
                refused: Vec::new(),
                links: Vec::new(),
                pairing,
                protocol_version: CLUSTER_PROTOCOL_VERSION,
                data_version: sb_adapter_store::CURRENT_SCHEMA_VERSION,
                replication: Vec::new(),
            }
        }
    }

    impl ClusterServicePort for SimClusterService {
        fn snapshot(&self) -> ClusterSnapshot {
            let state = self.lock();
            self.build(&state)
        }

        fn refresh_discovery(&self) {}

        fn start_pairing(&self) -> ClusterSnapshot {
            let mut state = self.lock();
            state.pairing = Some(PairingCode {
                code: SIM_PAIRING_CODE.to_string(),
                issued_at_ms: self.clock.epoch_millis() as i64,
            });
            state.attempts_left = PAIRING_MAX_ATTEMPTS;
            self.build(&state)
        }

        fn cancel_pairing(&self) -> ClusterSnapshot {
            let mut state = self.lock();
            state.pairing = None;
            self.build(&state)
        }

        fn pair_with_code(&self, _device_id: &str, code: &str) -> ClusterSnapshot {
            let mut state = self.lock();
            if state.pairing.is_none() {
                return self.build(&state);
            }
            if code.trim() != SIM_PAIRING_CODE {
                state.attempts_left = state.attempts_left.saturating_sub(1);
                if state.attempts_left == 0 {
                    state.pairing = None;
                }
            }
            self.build(&state)
        }

        fn connect(&self, _device_id: &str) -> ClusterSnapshot {
            self.snapshot()
        }

        fn disconnect(&self, _device_id: &str) -> ClusterSnapshot {
            self.snapshot()
        }

        fn unpair(&self, _device_id: &str) -> ClusterSnapshot {
            self.snapshot()
        }
    }
}

#[cfg(feature = "sim")]
pub use sim::{SIM_LAPTOP_ID, SIM_PAIRING_CODE, SIM_PHONE_ID, SimClusterService};

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::{ClusterPlatform, ClusterServicePort, ClusterSnapshot, PeerAdvert, TrustedPeer};
    use sb_testkit::{FAKE_PAIRING_CODE, FakeClusterService, fake_this_device};
    use std::sync::atomic::AtomicU64;

    /// A clock a test advances by hand.
    struct StepClock(Arc<AtomicU64>);

    impl StepClock {
        fn new(now_ms: u64) -> Self {
            Self(Arc::new(AtomicU64::new(now_ms)))
        }
    }

    impl ClockPort for StepClock {
        fn epoch_millis(&self) -> u64 {
            self.0.load(Ordering::SeqCst)
        }

        fn monotonic_millis(&self) -> u64 {
            self.0.load(Ordering::SeqCst)
        }
    }

    fn paired_peer(id: &str) -> TrustedPeer {
        TrustedPeer {
            device_id: id.to_string(),
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: "ab".repeat(32),
            cert_pem: "pem".to_string(),
            paired_at_ms: 999_000,
        }
    }

    fn device() -> sb_ports::ThisDevice {
        fake_this_device(
            "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c",
            "LP-XPS 15",
            ClusterPlatform::Laptop,
        )
    }

    fn peer() -> PeerAdvert {
        PeerAdvert {
            id: "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41".to_string(),
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            proto_version: 2,
            data_version: 36,
            port: 47820,
            addresses: vec!["192.168.0.20".to_string()],
            transport: sb_ports::ClusterTransportKind::Wifi,
        }
    }

    fn runtime_over_fake() -> (FakeClusterService, ClusterRuntime) {
        let service = FakeClusterService::new(device(), 1_000_000);
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let runtime = ClusterRuntime::new(Arc::new(service.clone()), clock);
        (service, runtime)
    }

    #[test]
    fn the_seven_commands_map_onto_the_use_cases_and_answer_the_full_dto() {
        let (service, runtime) = runtime_over_fake();
        service.add_nearby(peer());

        let state = runtime.state().unwrap();
        assert_eq!(state.this_device.short_id, "8f3c");
        assert_eq!(state.nearby.len(), 1);
        assert_eq!(state.nearby[0].short_id, "9a41");
        assert!(state.pairing.is_none());

        let started = runtime.start_pairing().unwrap();
        let pairing = started.pairing.expect("the pairing session runs");
        assert_eq!(pairing.code, FAKE_PAIRING_CODE);
        assert_eq!(pairing.valid_for_ms, 120_000);
        assert_eq!(pairing.rolls_in_ms, 30_000);

        let cancelled = runtime.cancel_pairing().unwrap();
        assert!(cancelled.pairing.is_none());

        runtime.start_pairing().unwrap();
        let paired = runtime
            .pair_with_code(&peer().id, FAKE_PAIRING_CODE)
            .unwrap();
        assert_eq!(paired.paired.len(), 1);
        assert!(paired.paired[0].connected);
        assert!(paired.paired[0].key_pinned);

        let disconnected = runtime.disconnect(&peer().id).unwrap();
        assert!(!disconnected.paired[0].connected);
        let connected = runtime.connect(&peer().id).unwrap();
        assert!(connected.paired[0].connected);
        let unpaired = runtime.unpair(&peer().id).unwrap();
        assert!(unpaired.paired.is_empty());
    }

    #[test]
    fn a_wrong_code_is_a_state_and_invalid_input_is_an_error_dto() {
        let (service, runtime) = runtime_over_fake();
        service.add_nearby(peer());
        runtime.start_pairing().unwrap();
        let wrong = runtime.pair_with_code(&peer().id, "000000").unwrap();
        assert!(wrong.paired.is_empty());
        assert!(wrong.pairing.is_some(), "one wrong code keeps the session");

        let invalid = runtime.pair_with_code(&peer().id, "12").unwrap_err();
        assert!(!invalid.retryable);
        assert!(
            invalid.message.contains("six digits"),
            "{}",
            invalid.message
        );
        let unknown = runtime.connect("ffff").unwrap_err();
        assert!(!unknown.retryable);
    }

    #[test]
    fn an_unwired_runtime_answers_the_reason_as_a_retryable_error() {
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000));
        let runtime =
            ClusterRuntime::unavailable("no listener on this platform", Arc::clone(&clock));
        let error = runtime.state().unwrap_err();
        assert!(error.retryable);
        assert_eq!(error.message, "no listener on this platform");
        assert!(runtime.start_pairing().is_err());
        runtime.start();
        assert!(!runtime.is_running(), "no port, no lane");
        runtime.shutdown();
    }

    #[test]
    fn the_lane_starts_polls_and_stops_on_shutdown() {
        let (service, runtime) = runtime_over_fake();
        service.add_nearby(peer());
        assert!(!runtime.is_running());
        runtime.start();
        assert!(runtime.is_running());
        runtime.start();
        assert!(runtime.is_running(), "a second start replaces the lane");
        runtime.shutdown();
        assert!(!runtime.is_running());
    }

    #[test]
    fn the_lane_rejoins_a_discovered_paired_peer_but_not_a_disconnected_one() {
        let service = FakeClusterService::new(device(), 1_000_000);
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let runtime = ClusterRuntime::build(
            Some(Arc::new(service.clone())),
            String::new(),
            clock,
            Duration::from_millis(5),
            Duration::from_millis(10),
        );
        service.add_nearby(peer());
        service.add_paired(TrustedPeer {
            device_id: peer().id,
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: "ab".repeat(32),
            cert_pem: "pem".to_string(),
            paired_at_ms: 999_000,
        });
        runtime.start();
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let state = runtime.state().unwrap();
            if state.paired.first().is_some_and(|row| row.connected) {
                break;
            }
            assert!(Instant::now() < deadline, "the lane dials the paired peer");
            std::thread::sleep(Duration::from_millis(5));
        }
        // The lane keeps polling a connected peer before the shutdown.
        std::thread::sleep(Duration::from_millis(30));
        runtime.shutdown();

        // A manual disconnect holds the peer closed: the lane dials nothing.
        let disconnected = runtime.disconnect(&peer().id).unwrap();
        assert!(!disconnected.paired[0].connected);
        runtime.start();
        std::thread::sleep(Duration::from_millis(80));
        let state = runtime.state().unwrap();
        assert!(
            !state.paired[0].connected,
            "the lane must not undo a manual disconnect"
        );
        runtime.shutdown();

        // `connect` clears the block and the lane is back.
        runtime.connect(&peer().id).unwrap();
        assert!(runtime.state().unwrap().paired[0].connected);
    }

    #[test]
    fn a_cluster_snapshot_over_the_fake_reads_the_link_rows() {
        let (service, runtime) = runtime_over_fake();
        service.add_nearby(peer());
        let snapshot: ClusterSnapshot = service.snapshot();
        assert_eq!(snapshot.this_device.id, device().id);
        assert_eq!(runtime.state().unwrap().protocol_version, 2);
        assert_eq!(runtime.state().unwrap().data_version, 36);
    }

    #[test]
    fn the_wake_returns_at_once_when_it_was_already_signalled() {
        let wake = RunnerWake::default();
        wake.wake();
        let started = Instant::now();
        wake.wait(Duration::from_millis(500));
        assert!(started.elapsed() < Duration::from_millis(200));
    }

    #[test]
    fn a_pass_without_a_port_does_nothing_and_the_clock_stays_monotonic() {
        let clock = StepClock::new(1_000);
        assert_eq!(clock.monotonic_millis(), 1_000);
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000));
        let runtime = ClusterRuntime::unavailable("no port", clock);
        runtime.inner.pass();
        assert!(runtime.state().is_err());
    }

    #[test]
    fn the_lane_dials_a_stubborn_peer_on_the_rejoin_interval_and_skips_absents() {
        let service = FakeClusterService::new(device(), 1_000_000);
        service.add_nearby(peer());
        service.add_paired(paired_peer(&peer().id));
        service.set_connect_refused(true);
        let port: Arc<dyn ClusterServicePort + Send + Sync> = Arc::new(service.clone());
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let runtime = ClusterRuntime::build(
            Some(port),
            String::new(),
            Arc::clone(&clock),
            Duration::from_millis(5),
            Duration::from_millis(30),
        );
        runtime.inner.pass();
        assert_eq!(service.connect_calls(), 1, "the first pass dials the peer");
        runtime.inner.pass();
        assert_eq!(
            service.connect_calls(),
            1,
            "a second pass inside the rejoin interval dials nothing"
        );
        std::thread::sleep(Duration::from_millis(40));
        runtime.inner.pass();
        assert_eq!(
            service.connect_calls(),
            2,
            "after the interval the lane dials again"
        );

        // A paired peer that is not discovered right now is left alone.
        let absent = FakeClusterService::new(device(), 1_000_000);
        absent.add_paired(paired_peer(&peer().id));
        absent.set_connect_refused(true);
        let absent_port: Arc<dyn ClusterServicePort + Send + Sync> = Arc::new(absent.clone());
        let runtime = ClusterRuntime::build(
            Some(absent_port),
            String::new(),
            Arc::clone(&clock),
            Duration::from_millis(5),
            Duration::from_millis(10),
        );
        runtime.inner.pass();
        assert_eq!(
            absent.connect_calls(),
            0,
            "an undiscovered peer is never dialled"
        );
    }

    #[test]
    fn a_lane_stuck_in_a_dial_is_detached_after_the_shutdown_grace() {
        let service = FakeClusterService::new(device(), 1_000_000);
        service.add_nearby(peer());
        service.add_paired(paired_peer(&peer().id));
        service.set_connect_delay(Duration::from_millis(1_500));
        let port: Arc<dyn ClusterServicePort + Send + Sync> = Arc::new(service);
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let runtime = ClusterRuntime::build(
            Some(port),
            String::new(),
            clock,
            Duration::from_millis(5),
            Duration::from_millis(10),
        );
        runtime.start();
        std::thread::sleep(Duration::from_millis(30));
        let started = Instant::now();
        runtime.shutdown();
        assert!(
            started.elapsed() >= CLUSTER_SHUTDOWN_GRACE,
            "the shutdown waited out the grace before detaching the lane"
        );
        assert!(!runtime.is_running());
    }

    #[cfg(feature = "sim")]
    #[test]
    fn the_simulator_service_is_deterministic_and_walks_the_pairing_budget() {
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(5_000));
        let service = SimClusterService::new(clock);
        let empty = service.snapshot();
        assert!(empty.nearby.is_empty() && empty.paired.is_empty());
        assert_eq!(empty.protocol_version, 2);
        assert_eq!(empty.data_version, sb_adapter_store::CURRENT_SCHEMA_VERSION);

        let started = service.start_pairing();
        assert_eq!(started.pairing.as_ref().unwrap().code, SIM_PAIRING_CODE);
        let wrong = service.pair_with_code("peer", "000000");
        assert!(
            wrong.pairing.is_some(),
            "the first wrong code keeps the code"
        );
        let right = service.pair_with_code("peer", SIM_PAIRING_CODE);
        assert!(right.pairing.is_some());
        assert!(service.cancel_pairing().pairing.is_none());
        // Without a session a code changes nothing.
        assert!(service.pair_with_code("peer", "000000").pairing.is_none());
        // Five wrong codes invalidate the session.
        service.start_pairing();
        let mut last = service.start_pairing();
        for _ in 0..sb_ports::PAIRING_MAX_ATTEMPTS {
            last = service.pair_with_code("peer", "000001");
        }
        assert!(last.pairing.is_none());
        service.refresh_discovery();
        assert_eq!(service.connect("peer").paired.len(), 0);
        assert_eq!(service.disconnect("peer").paired.len(), 0);
        assert_eq!(service.unpair("peer").paired.len(), 0);
    }
}
