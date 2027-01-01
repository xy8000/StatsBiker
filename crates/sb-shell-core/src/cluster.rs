//! The cluster runtime of the shell (Cluster-Sync-MVP; CLU-01, CLU-02,
//! CLU-22, PLT-05, PLT-07, PLT-08, PLT-13, PLT-20; plan §5.6).
//!
//! [`ClusterRuntime`] wraps the `sb_ports::ClusterServicePort` the composition
//! root wired ([`crate::wire::open_cluster`]) and owns the one background lane
//! of the cluster: the discovery refresh (which renews the always-on discovery
//! look every `sb_ports::DISCOVERY_REFRESH_INTERVAL_MS` — issue 509) and the
//! pairing-window reads (a code rolls every 30 s and is valid for 120 s — the
//! snapshot and the use case compute the window against the injected clock).
//! The automatic connect and redial of paired peers lives in the service
//! (CLU-01, issue 633: the 1 s reconnect driver with its bounded backoff, the
//! manual-disconnect block and the debounced presence); the lane dials
//! nothing.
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

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use sb_ipc::{ClusterStateDto, ErrorDto, cluster_state_dto};
use sb_ports::{
    ClockPort, ClusterApplySink, ClusterKeepAlivePort, ClusterServicePort, KnownDevice,
    LiveNotificationPort, NotificationRole, PublishedPeripheral, RideNotification,
};

/// How often the `sb-cluster` lane refreshes discovery and looks at the link
/// state of the paired peers.
pub const CLUSTER_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// How long a shutdown waits for the `sb-cluster` lane before detaching it.
const CLUSTER_SHUTDOWN_GRACE: Duration = Duration::from_millis(1_000);

/// The error message of a shell that was built without a cluster service (the
/// tests' `from_runtime` constructors, the default-feature library build and
/// the simulator build).
pub const CLUSTER_NOT_WIRED: &str =
    "this shell has no LAN cluster wired — build the app with `--features shell`";

fn error_dto(error: sb_app::AppError) -> ErrorDto {
    crate::service::to_error(&error)
}

/// How a [`ClusterRuntime`] reopens its service (issue 492): a factory that
/// opens a fresh cluster service, or the adapter's own reason why it could
/// not (a missing permission names the permission, a listener or network
/// error its cause).
pub type ClusterOpener =
    Box<dyn FnMut() -> Result<Arc<dyn ClusterServicePort + Send + Sync>, String> + Send>;

/// The labelled reason of a cluster service that could not start (issue 492):
/// the adapter's own cause — a missing permission still names the permission.
pub(crate) fn start_failure(reason: &str) -> String {
    format!("the cluster service could not start: {reason}")
}

/// The shared state of a [`ClusterRuntime`]: the port (or the reason there is
/// none and the factory that may still open it), the clock the pairing window
/// is read against and the shell's own manual-disconnect blocks (a peer the
/// athlete disconnected stays closed until `connect` or a restart — the
/// service's own block dies with it).
struct ClusterState {
    service: Option<Arc<dyn ClusterServicePort + Send + Sync>>,
    reason: String,
    /// The reopen factory; dropped on the first successful open (there is
    /// nothing to reopen once the service stands).
    opener: Option<ClusterOpener>,
}

struct ClusterInner {
    state: Mutex<ClusterState>,
    /// Serialises open attempts: two commands hitting an unavailable runtime
    /// at the same time open the service once, not twice (issue 492).
    open: Mutex<()>,
    clock: Arc<dyn ClockPort + Send + Sync>,
    /// The peripheral inventory the session lane last fed (CLU-15): the lane
    /// re-publishes it on every pass, so the inventory is refreshed at least
    /// every `CLUSTER_POLL_INTERVAL` (≥ 1 Hz, `INVENTORY_REFRESH_MS`).
    inventory: Mutex<Vec<PublishedPeripheral>>,
    /// The shell's receiver of committed remote applies (issue 692), kept
    /// until a service stands and forwarded after every successful open.
    apply_sink: Mutex<Option<Arc<dyn ClusterApplySink>>>,
    /// CLU-16 (issue 734): the shell's receiver of accepted routed commands,
    /// kept until a service stands and forwarded after every successful open.
    command_sink: Mutex<Option<Arc<dyn sb_ports::ClusterCommandSink>>>,
    poll_interval: Duration,
    /// The phone's background lifetime for the cluster (PLT-22, CLU-21,
    /// issue #694): held while the phone has something to replicate.
    keep_alive: Arc<dyn ClusterKeepAlivePort + Send + Sync>,
    /// The last background state the platform accepted: `None` until the
    /// first pass is accepted, so the lane edge-triggers the port.
    background: Mutex<Option<bool>>,
    /// The live ride notification port for the mirror role (PLT-22, CLU-10;
    /// issue #699): the shell sets the shared background port at build; a
    /// runtime constructed directly keeps the silent default.
    live_notification: Mutex<Arc<dyn LiveNotificationPort + Send + Sync>>,
    /// The mirror's pending / not-applied rule (issue #699), observed once
    /// per lane pass.
    notification: Mutex<sb_app::MirrorNotificationTracker>,
}

/// The silent notification port of a cluster runtime built without the shell
/// (the tests that do not exercise notifications): every call is refused.
struct NoLiveNotification;

impl LiveNotificationPort for NoLiveNotification {
    fn set_live_notification(
        &self,
        _role: NotificationRole,
        _notification: Option<&RideNotification>,
    ) -> bool {
        false
    }
}

impl ClusterInner {
    fn lock_state(&self) -> std::sync::MutexGuard<'_, ClusterState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The service of the runtime, or the stored reason as a retryable error.
    /// While no service exists and a reopen factory is held, this tries the
    /// open again (issue 492); the flag says whether this call opened it (the
    /// lane starts once, on that transition).
    fn ensure_service(
        &self,
    ) -> Result<(Arc<dyn ClusterServicePort + Send + Sync>, bool), ErrorDto> {
        {
            let state = self.lock_state();
            if let Some(service) = &state.service {
                return Ok((Arc::clone(service), false));
            }
        }
        // One attempt at a time; a command that waited re-checks the state
        // and shares the service the first attempt opened.
        let _attempt = self
            .open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut opener = {
            let mut state = self.lock_state();
            if let Some(service) = &state.service {
                return Ok((Arc::clone(service), false));
            }
            state.opener.take()
        };
        let Some(opener_fn) = opener.as_mut() else {
            let reason = self.lock_state().reason.clone();
            return Err(ErrorDto {
                reason: None,
                copy_key: None,
                message: reason,
                retryable: true,
            });
        };
        // The factory runs outside the state lock: opening a store, keystore,
        // listener and the NSD start can take a moment.
        match opener_fn() {
            Ok(service) => {
                {
                    let mut state = self.lock_state();
                    state.service = Some(Arc::clone(&service));
                    state.reason.clear();
                }
                // The sink installed before the open reaches the reopened
                // service too (issue 692: a failed start retried later).
                let sink = self
                    .apply_sink
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                if let Some(sink) = sink {
                    service.set_apply_sink(sink);
                }
                let command_sink = self
                    .command_sink
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                if let Some(sink) = command_sink {
                    service.set_command_sink(sink);
                }
                Ok((service, true))
            }
            Err(reason) => {
                let mut state = self.lock_state();
                state.reason = start_failure(&reason);
                state.opener = opener;
                Err(ErrorDto {
                    reason: None,
                    copy_key: None,
                    message: state.reason.clone(),
                    retryable: true,
                })
            }
        }
    }

    fn state(
        &self,
        service: &Arc<dyn ClusterServicePort + Send + Sync>,
    ) -> Result<ClusterStateDto, ErrorDto> {
        service.refresh_discovery();
        let view =
            sb_app::cluster_state(service.as_ref(), self.clock.as_ref()).map_err(error_dto)?;
        Ok(cluster_state_dto(&view))
    }

    fn scan_discovery(
        &self,
        service: &Arc<dyn ClusterServicePort + Send + Sync>,
    ) -> Result<ClusterStateDto, ErrorDto> {
        let view =
            sb_app::scan_discovery(service.as_ref(), self.clock.as_ref()).map_err(error_dto)?;
        Ok(cluster_state_dto(&view))
    }

    fn start_pairing(
        &self,
        service: &Arc<dyn ClusterServicePort + Send + Sync>,
    ) -> Result<ClusterStateDto, ErrorDto> {
        let view =
            sb_app::start_pairing(service.as_ref(), self.clock.as_ref()).map_err(error_dto)?;
        Ok(cluster_state_dto(&view))
    }

    fn cancel_pairing(
        &self,
        service: &Arc<dyn ClusterServicePort + Send + Sync>,
    ) -> Result<ClusterStateDto, ErrorDto> {
        let view =
            sb_app::cancel_pairing(service.as_ref(), self.clock.as_ref()).map_err(error_dto)?;
        Ok(cluster_state_dto(&view))
    }

    fn pair_with_code(
        &self,
        service: &Arc<dyn ClusterServicePort + Send + Sync>,
        device_id: &str,
        code: &str,
    ) -> Result<ClusterStateDto, ErrorDto> {
        let view = sb_app::pair_with_code(service.as_ref(), self.clock.as_ref(), device_id, code)
            .map_err(error_dto)?;
        Ok(cluster_state_dto(&view))
    }

    fn connect(
        &self,
        service: &Arc<dyn ClusterServicePort + Send + Sync>,
        device_id: &str,
    ) -> Result<ClusterStateDto, ErrorDto> {
        let view =
            sb_app::connect(service.as_ref(), self.clock.as_ref(), device_id).map_err(error_dto)?;
        Ok(cluster_state_dto(&view))
    }

    fn disconnect(
        &self,
        service: &Arc<dyn ClusterServicePort + Send + Sync>,
        device_id: &str,
    ) -> Result<ClusterStateDto, ErrorDto> {
        let view = sb_app::disconnect(service.as_ref(), self.clock.as_ref(), device_id)
            .map_err(error_dto)?;
        Ok(cluster_state_dto(&view))
    }

    fn unpair(
        &self,
        service: &Arc<dyn ClusterServicePort + Send + Sync>,
        device_id: &str,
    ) -> Result<ClusterStateDto, ErrorDto> {
        let view =
            sb_app::unpair(service.as_ref(), self.clock.as_ref(), device_id).map_err(error_dto)?;
        Ok(cluster_state_dto(&view))
    }

    /// One pass of the background lane: refresh the discovery list and
    /// publish the inventory. The automatic connect and redial of paired
    /// peers is the service's own reconnect driver (CLU-01, issue 633) — the
    /// lane dials nothing, so a manual `disconnect` block lives in the
    /// service with the link state.
    ///
    /// PLT-22 / CLU-21 (issue #694): the pass also evaluates the hold rule —
    /// the phone holds its background lifetime exactly while it has something
    /// to replicate: a paired peer, an open pairing window or a running
    /// cluster session. No paired peer, no pairing window, no session → no
    /// service and no notification.
    fn pass(&self) {
        let standing = { self.lock_state().service.clone() };
        let service = match standing {
            Some(service) => Some(service),
            None => {
                // Issue 692: a failed start is retried in the background, so
                // the lane exists and brings the cluster up with no command.
                match self.ensure_service() {
                    Ok((service, _opened)) => Some(service),
                    Err(_) => None,
                }
            }
        };
        let held = match &service {
            Some(service) => {
                service.refresh_discovery();
                // CLU-15: the inventory is refreshed at least every pass (≥ 1 Hz);
                // the session lane hands the live-linked peripherals of the device
                // registry over as they change.
                let inventory = self
                    .inventory
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                service.publish_peripherals(&inventory);
                let snapshot = service.snapshot();
                !snapshot.paired.is_empty()
                    || snapshot.pairing.is_some()
                    || snapshot.session.is_some()
            }
            None => false,
        };
        self.apply_background(held);
        self.publish_live_notification(service.as_ref());
    }

    /// PLT-22, CLU-10 (issue #699): the mirror's live notification — the
    /// replicated session ride hosted by another member, rendered by the one
    /// Rust renderer through the mirror tracker. No ride, a finished ride or
    /// this member being the host clears the mirror notification.
    fn publish_live_notification(
        &self,
        service: Option<&Arc<dyn ClusterServicePort + Send + Sync>>,
    ) {
        let now_ms = self.clock.epoch_millis() as i64;
        let view = service.and_then(|service| {
            let snapshot = service.snapshot();
            let session_state = snapshot.session.as_ref()?;
            let session = sb_app::session_view(session_state, now_ms);
            let read = service.session_document()?;
            let members: Vec<(String, String)> = session
                .members
                .iter()
                .map(|member| (member.device_id.clone(), member.name.clone()))
                .collect();
            let ride = sb_app::cluster_ride_view(&read, &members)?;
            if ride.host_device_id == snapshot.this_device.id {
                return None;
            }
            sb_app::mirror_view(&ride, &session)
        });
        let notification = {
            let mut tracker = self
                .notification
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            tracker.observe(view.as_ref(), now_ms)
        };
        let port = Arc::clone(
            &self
                .live_notification
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        let _ = port.set_live_notification(NotificationRole::Mirror, notification.as_ref());
    }

    /// CLU-10 (issue #699): a mirror's notification action press enters the
    /// pending rule; the next pass renders the inert `Pause…` / `Continue…`.
    fn note_notification_action(&self, action: sb_app::LiveAction, now_ms: i64) {
        let mut tracker = self
            .notification
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        tracker.press(action, now_ms);
    }

    /// Edge-trigger the cluster keep-alive port: a state equal to the last
    /// accepted one is skipped, a refused call leaves the last accepted state
    /// unchanged so the next pass retries (PLT-22, CLU-21, issue #694).
    fn apply_background(&self, held: bool) {
        let mut background = self
            .background
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *background == Some(held) {
            return;
        }
        if self.keep_alive.set_cluster_active(held) {
            *background = Some(held);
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
        *self
            .signalled
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        self.signal.notify_all();
    }

    fn wait(&self, timeout: Duration) {
        let mut signalled = self
            .signalled
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *signalled {
            *signalled = false;
            return;
        }
        let mut signalled = self
            .signal
            .wait_timeout(signalled, timeout)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0;
        // Issue #699: a wake is consumed by the pass it wakes (shutdown keeps
        // the stop flag, so a consumed wake never loses the shutdown).
        *signalled = false;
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
    /// How many times the lane thread was started (tests: a retry that opens
    /// the service starts exactly one lane, issue 492).
    lane_starts: AtomicU64,
}

impl ClusterRuntime {
    /// A runtime over the wired cluster port (the `sb-cluster` service, the
    /// Android NSD bridge inside it or a test double).
    pub fn new(
        service: Arc<dyn ClusterServicePort + Send + Sync>,
        clock: Arc<dyn ClockPort + Send + Sync>,
        keep_alive: Arc<dyn ClusterKeepAlivePort + Send + Sync>,
    ) -> Self {
        Self::build(
            Some(service),
            String::new(),
            clock,
            CLUSTER_POLL_INTERVAL,
            keep_alive,
        )
    }

    /// A runtime with no cluster port: every cluster command answers `reason`
    /// as a retryable `ErrorDto` (plan §5.6: no listener, no network).
    pub fn unavailable(
        reason: impl Into<String>,
        clock: Arc<dyn ClockPort + Send + Sync>,
        keep_alive: Arc<dyn ClusterKeepAlivePort + Send + Sync>,
    ) -> Self {
        Self::build(
            None,
            reason.into(),
            clock,
            CLUSTER_POLL_INTERVAL,
            keep_alive,
        )
    }

    /// A runtime whose service is opened now and reopened while it is missing
    /// (issue 492): the first start may fail — e.g. the Android local-network
    /// permission is granted only after the first start — and every later
    /// cluster command tries `opener` again. The cause of the failed attempt
    /// stays the retryable error until an open succeeds; the lane starts
    /// once, when the service first exists.
    pub fn retryable(
        opener: ClusterOpener,
        clock: Arc<dyn ClockPort + Send + Sync>,
        keep_alive: Arc<dyn ClusterKeepAlivePort + Send + Sync>,
    ) -> Self {
        Self::retryable_with_interval(opener, clock, CLUSTER_POLL_INTERVAL, keep_alive)
    }

    /// The retryable runtime with an explicit lane poll interval (tests).
    fn retryable_with_interval(
        opener: ClusterOpener,
        clock: Arc<dyn ClockPort + Send + Sync>,
        poll_interval: Duration,
        keep_alive: Arc<dyn ClusterKeepAlivePort + Send + Sync>,
    ) -> Self {
        let runtime = Self {
            inner: Arc::new(ClusterInner {
                state: Mutex::new(ClusterState {
                    service: None,
                    reason: String::new(),
                    opener: Some(opener),
                }),
                open: Mutex::new(()),
                clock,
                inventory: Mutex::new(Vec::new()),
                apply_sink: Mutex::new(None),
                command_sink: Mutex::new(None),
                poll_interval,
                keep_alive,
                background: Mutex::new(None),
                live_notification: Mutex::new(Arc::new(NoLiveNotification)),
                notification: Mutex::new(sb_app::MirrorNotificationTracker::new()),
            }),
            runner: Mutex::new(None),
            lane_starts: AtomicU64::new(0),
        };
        // The first open happens when the shell is built, as before: a failure
        // is stored with its cause and retried by the lane (issue 692) and by
        // the next cluster command. The shell starts the lane (`start`), not
        // this constructor.
        let _ = runtime.inner.ensure_service();
        runtime
    }

    fn build(
        service: Option<Arc<dyn ClusterServicePort + Send + Sync>>,
        reason: String,
        clock: Arc<dyn ClockPort + Send + Sync>,
        poll_interval: Duration,
        keep_alive: Arc<dyn ClusterKeepAlivePort + Send + Sync>,
    ) -> Self {
        Self {
            inner: Arc::new(ClusterInner {
                state: Mutex::new(ClusterState {
                    service,
                    reason,
                    opener: None,
                }),
                open: Mutex::new(()),
                clock,
                inventory: Mutex::new(Vec::new()),
                apply_sink: Mutex::new(None),
                command_sink: Mutex::new(None),
                poll_interval,
                keep_alive,
                background: Mutex::new(None),
                live_notification: Mutex::new(Arc::new(NoLiveNotification)),
                notification: Mutex::new(sb_app::MirrorNotificationTracker::new()),
            }),
            runner: Mutex::new(None),
            lane_starts: AtomicU64::new(0),
        }
    }

    /// Set the live-notification port the mirror role pushes through
    /// (PLT-22, CLU-10; issue #699): called once from `Shell::build` with the
    /// shared background port.
    pub fn set_live_notification(&self, port: Arc<dyn LiveNotificationPort + Send + Sync>) {
        *self
            .inner
            .live_notification
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = port;
    }

    /// CLU-10 (issue #699): a mirror's notification action press enters the
    /// pending rule and wakes the cluster lane so `Pause…` posts at once.
    pub fn note_notification_action(&self, action: sb_app::LiveAction, now_ms: i64) {
        self.inner.note_notification_action(action, now_ms);
        let runner = self
            .runner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(runner) = runner.as_ref() {
            runner.wake.wake();
        }
    }

    /// One pass of the background lane driven by a test (issue #699): the
    /// same `pass` the lane thread runs every second.
    #[cfg(test)]
    pub(crate) fn pass_once(&self) {
        self.inner.pass();
    }

    /// Install the shell's receiver of committed remote applies (issue 692):
    /// a standing service gets it at once; a later open (the background
    /// retry) forwards it from the stored copy.
    pub fn set_apply_sink(&self, sink: Arc<dyn ClusterApplySink>) {
        *self
            .inner
            .apply_sink
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::clone(&sink));
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.set_apply_sink(sink);
        }
    }

    /// CLU-16 (issue 734): install the shell's receiver of accepted routed
    /// commands; a later open forwards the stored copy.
    pub fn set_command_sink(&self, sink: Arc<dyn sb_ports::ClusterCommandSink>) {
        *self
            .inner
            .command_sink
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::clone(&sink));
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.set_command_sink(sink);
        }
    }

    /// CLU-16 (issue 734): the owner's shell reports whether the trainer write
    /// of one accepted routed command completed.
    pub fn complete_command(&self, command_id: &str, wrote: bool) {
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.complete_command(command_id, wrote);
        }
    }

    /// Record one named event in the Diagnostics cluster log (issue 734): the
    /// desired-value and command path.
    pub fn note_event(
        &self,
        kind: sb_ports::ClusterLogKind,
        device_name: &str,
        state: Option<&str>,
        reason: Option<&str>,
    ) {
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.note_event(kind, device_name, state, reason);
        }
    }

    /// The service for one cluster command: reopens a failed start when a
    /// factory is held (issue 492) and starts the lane once, on the
    /// transition from no service to a standing one.
    fn service(&self) -> Result<Arc<dyn ClusterServicePort + Send + Sync>, ErrorDto> {
        let (service, opened) = self.inner.ensure_service()?;
        if opened {
            self.start();
        }
        Ok(service)
    }

    /// Start the `sb-cluster` lane (idempotent: a lane already running is
    /// left alone). The lane starts when a service stands or an opener can
    /// still bring one up (issue 692: the lane's `pass` retries a failed
    /// start); a runtime with neither starts no thread.
    pub fn start(&self) {
        if self.is_running() {
            return;
        }
        self.stop();
        {
            let state = self.inner.lock_state();
            if state.service.is_none() && state.opener.is_none() {
                return;
            }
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
        self.lane_starts.fetch_add(1, Ordering::SeqCst);
        *self
            .runner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(RunnerHandle {
            stop,
            wake,
            done,
            handle,
        });
    }

    /// How many times the `sb-cluster` lane was started (tests, issue 492).
    #[cfg(test)]
    pub(crate) fn lane_starts(&self) -> u64 {
        self.lane_starts.load(Ordering::SeqCst)
    }

    /// Whether the `sb-cluster` lane is alive (tests and diagnostics).
    pub fn is_running(&self) -> bool {
        let runner = self
            .runner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        runner
            .as_ref()
            .is_some_and(|runner| !runner.handle.is_finished())
    }

    /// Stop the `sb-cluster` lane and wait at most the grace for it to end;
    /// past the grace the thread is detached so closing the window never
    /// hangs on a dial. The cluster role of the background service is
    /// released here, not in `stop()` (a lane restart calls `stop()` — issue
    /// 492, #694); a ride role that still holds keeps the service.
    pub fn shutdown(&self) {
        self.stop();
        *self
            .inner
            .background
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        let _ = self.inner.keep_alive.set_cluster_active(false);
        // PLT-22, CLU-10 (issue #699): the mirrored ride's notification goes
        // with the lane; the owner's notification is the ride's own lifecycle.
        let port = Arc::clone(
            &self
                .inner
                .live_notification
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        let _ = port.set_live_notification(NotificationRole::Mirror, None);
    }

    fn stop(&self) {
        let runner = self
            .runner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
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
        let service = self.service()?;
        self.inner.state(&service)
    }

    /// Feed the peripheral inventory from the session lane (CLU-15, plan
    /// §4.1): the list is published to the standing cluster service at once
    /// and kept for the 1 Hz lane pass that refreshes it. A runtime without a
    /// cluster service drops the list.
    pub fn publish_peripherals(&self, peripherals: &[PublishedPeripheral]) {
        *self
            .inner
            .inventory
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = peripherals.to_vec();
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.publish_peripherals(peripherals);
        }
    }

    /// Wake the replication pump of the standing cluster service (issue 692):
    /// the session lane calls this after a job grew this device's own chain,
    /// so a local save leaves the link at once. A runtime without a service
    /// drops the wake.
    pub fn notify_local_change(&self) {
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.notify_local_change();
        }
    }

    /// Feed this member's remembered device list into the read-only `KNOWN`
    /// section (Q66 = b, CLU-15). A runtime without a cluster service drops it.
    pub fn publish_known_devices(&self, devices: &[KnownDevice]) {
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.publish_known_devices(devices);
        }
    }

    /// Publish one live reading of a peripheral this device owns (CLU-16):
    /// the owner receipt timestamp and the `via <device>` label travel to
    /// every consumer. A runtime without a cluster service drops it.
    pub fn publish_reading(&self, reading: &sb_ports::ProxiedReading) {
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.publish_reading(reading);
        }
    }

    /// Send one command for a peripheral (CLU-16): routed to the owner, which
    /// writes it under its on-demand permit and acknowledges it back. A runtime
    /// without a cluster service drops it.
    pub fn send_command(&self, command: &sb_ports::SessionCommand) {
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.send_command(command);
        }
    }

    /// Publish the session's one ride id (issue 695). No service drops it.
    pub fn session_ride(&self, ride_id: &str) {
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.session_ride(ride_id);
        }
    }

    /// Publish the adjusted plan object being executed (issue 695).
    pub fn session_plan(&self, plan_id: &str, plan: &str, at_ms: i64) {
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.session_plan(plan_id, plan, at_ms);
        }
    }

    /// Publish one plain desired value (issue 695).
    pub fn session_desired(&self, key: &str, value: &str, at_ms: i64, ride_id: &str) {
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.session_desired(key, value, at_ms, ride_id);
        }
    }

    /// Submit one one-shot action event (issue 695).
    pub fn session_event(
        &self,
        id: &str,
        action: sb_domain::cluster_session::SessionAction,
        requested_at_ms: i64,
        ride_id: &str,
    ) {
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.session_event(id, action, requested_at_ms, ride_id);
        }
    }

    /// Publish the host's ride position words (issue 695).
    pub fn session_position(&self, position: &sb_ports::ClusterRidePosition) {
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.session_position(position);
        }
    }

    /// Publish one 1 Hz sample of an owner-published metric series (issue 695).
    pub fn session_metric(
        &self,
        peripheral_id: &str,
        metric: &str,
        value: i64,
        at_ms: i64,
        ride_id: &str,
    ) {
        let service = self.inner.lock_state().service.clone();
        if let Some(service) = service {
            service.session_metric(peripheral_id, metric, value, at_ms, ride_id);
        }
    }

    /// The read of the replicated session document (issue 695): `None`
    /// without a service or a session document.
    pub fn session_document(&self) -> Option<sb_ports::ClusterRideRead> {
        let service = self.inner.lock_state().service.clone();
        service.and_then(|service| service.session_document())
    }

    /// The member names of the session snapshot (issue 695), for resolving the
    /// ride host and the metric publishers.
    pub fn session_member_names(&self) -> Vec<(String, String)> {
        let service = self.inner.lock_state().service.clone();
        service
            .and_then(|service| {
                service.snapshot().session.map(|session| {
                    session
                        .members
                        .iter()
                        .map(|member| (member.device_id.clone(), member.name.clone()))
                        .collect()
                })
            })
            .unwrap_or_default()
    }

    /// The fresh readings proxied from other members' peripherals (CLU-16,
    /// LIVE-06). No service wired answers empty.
    pub fn proxied_readings(&self) -> Vec<sb_ports::ProxiedReading> {
        let service = self.inner.lock_state().service.clone();
        match service {
            Some(service) => service.proxied_readings(),
            None => Vec::new(),
        }
    }

    /// The recent acknowledgements of routed commands (CLU-16). No service
    /// wired answers empty.
    pub fn command_acks(&self) -> Vec<sb_ports::SessionCommandAck> {
        let service = self.inner.lock_state().service.clone();
        match service {
            Some(service) => service.command_acks(),
            None => Vec::new(),
        }
    }

    /// The session's peripheral rows as the cluster service publishes them
    /// (CLU-16): the controller finds the owner and the active permit fence
    /// of a peripheral it does not own here.
    pub fn session_leases(&self) -> Vec<sb_ports::ClusterSessionLease> {
        let service = self.inner.lock_state().service.clone();
        match service {
            Some(service) => service
                .snapshot()
                .session
                .map(|session| session.leases)
                .unwrap_or_default(),
            None => Vec::new(),
        }
    }

    /// This device's own cluster id (empty without a service).
    pub fn own_device_id(&self) -> String {
        let service = self.inner.lock_state().service.clone();
        match service {
            Some(service) => service.snapshot().this_device.id,
            None => String::new(),
        }
    }

    /// The adverts the discovery adapter dropped, with the reason (CLU-01,
    /// issue 514): the diagnostics report export carries them. No service
    /// wired or no dropped advert answers empty — never an error.
    pub fn ignored_adverts(&self) -> Vec<sb_ports::IgnoredAdvert> {
        let service = self.inner.lock_state().service.clone();
        match service {
            Some(service) => service.ignored_adverts(),
            None => Vec::new(),
        }
    }

    /// The cluster event log, newest first (issue 639, PLT-20, CLU-01): the
    /// diagnostics cluster-log row and its read-only view read it. No service
    /// wired answers empty — never an error.
    pub fn cluster_log(&self) -> Vec<sb_ports::ClusterLogEntry> {
        let service = self.inner.lock_state().service.clone();
        match service {
            Some(service) => service.cluster_log(),
            None => Vec::new(),
        }
    }

    /// The in-memory frame trace, oldest first (issue 766): diagnostics
    /// export only. No service wired answers empty — never an error.
    pub fn frame_trace(&self) -> Vec<sb_ports::ClusterFrameTraceEntry> {
        let service = self.inner.lock_state().service.clone();
        match service {
            Some(service) => service.frame_trace(),
            None => Vec::new(),
        }
    }

    /// The per-peer replication lane notes (issue 766), sorted by peer device
    /// id: diagnostics export only. No service wired answers empty.
    pub fn lane_notes(&self) -> Vec<sb_ports::ClusterLaneNotes> {
        let service = self.inner.lock_state().service.clone();
        match service {
            Some(service) => service.lane_notes(),
            None => Vec::new(),
        }
    }

    /// The internal cluster link measurements for the diagnostics report
    /// export only (issue 698, NFR-55 exception): the own reach, its window
    /// and one measurement per linked peer. No service wired answers the
    /// default (no device, no links) — never an error.
    pub fn link_diagnostics(&self) -> sb_ports::ClusterLinkDiagnostics {
        let service = self.inner.lock_state().service.clone();
        match service {
            Some(service) => service.link_diagnostics(),
            None => sb_ports::ClusterLinkDiagnostics::default(),
        }
    }

    /// `cluster_scan {}`: re-arm the always-on discovery look at once (the
    /// cluster page mounted or its Retry, issue 509) and answer the full state.
    pub fn scan_discovery(&self) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        self.inner.scan_discovery(&service)
    }

    /// `cluster_start_pairing {}`: the admitting side's six-digit code.
    pub fn start_pairing(&self) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        self.inner.start_pairing(&service)
    }

    /// `cluster_cancel_pairing {}`: close the running pairing session.
    pub fn cancel_pairing(&self) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        self.inner.cancel_pairing(&service)
    }

    /// `cluster_pair_with_code { deviceId, code }`: the joining side.
    pub fn pair_with_code(&self, device_id: &str, code: &str) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        self.inner.pair_with_code(&service, device_id, code)
    }

    /// `cluster_connect { deviceId }`: rejoin a paired device without a code.
    pub fn connect(&self, device_id: &str) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        self.inner.connect(&service, device_id)
    }

    /// `cluster_disconnect { deviceId }`: close the link, keep the trust row.
    pub fn disconnect(&self, device_id: &str) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        self.inner.disconnect(&service, device_id)
    }

    /// `cluster_unpair { deviceId }`: remove the trust row, refuse and close.
    pub fn unpair(&self, device_id: &str) -> Result<ClusterStateDto, ErrorDto> {
        let service = self.service()?;
        self.inner.unpair(&service, device_id)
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
/// nearby devices, a fixed pairing code with the ten-attempt budget. The
/// window arithmetic (`rollsInMs` / `validForMs`) still comes from the
/// `sb-app` use case over the injected clock.
#[cfg(feature = "sim")]
mod sim {
    use std::sync::{Arc, Mutex};

    use sb_ports::{
        CLUSTER_PROTOCOL_VERSION, ClockPort, ClusterPlatform, ClusterServicePort, ClusterSnapshot,
        ClusterTransportKind, PAIRING_MAX_ATTEMPTS, PairingCode, PairingOutcome, ThisDevice,
        short_id,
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
        /// How the last pairing attempt ended (CLU-02, issue 515).
        pairing_outcome: Option<PairingOutcome>,
        discovery_look_at_ms: i64,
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
            let discovery_look_at_ms = clock.epoch_millis() as i64;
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
                    pairing_outcome: None,
                    discovery_look_at_ms,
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
            let discovery =
                if now_ms - state.discovery_look_at_ms < sb_ports::DISCOVERY_REFRESH_INTERVAL_MS {
                    sb_ports::ClusterDiscoveryState::Scanning
                } else {
                    sb_ports::ClusterDiscoveryState::Settled
                };
            let expired = state.pairing.as_ref().is_some_and(|pairing| {
                now_ms - pairing.issued_at_ms >= sb_ports::PAIRING_CODE_VALID_MS
            });
            let pairing = state
                .pairing
                .as_ref()
                .filter(|_| !expired)
                .map(|pairing| PairingCode {
                    code: pairing.code.clone(),
                    issued_at_ms: pairing.issued_at_ms,
                });
            let pairing_outcome = if expired {
                Some(PairingOutcome::Expired)
            } else {
                state.pairing_outcome
            };
            ClusterSnapshot {
                this_device: self.device.clone(),
                nearby: Vec::new(),
                paired: Vec::new(),
                refused: Vec::new(),
                links: Vec::new(),
                pairing,
                pairing_outcome,
                protocol_version: CLUSTER_PROTOCOL_VERSION,
                data_version: sb_adapter_store::CURRENT_SCHEMA_VERSION,
                replication: Vec::new(),
                discovery,
                session: None,
                cluster_status: sb_domain::cluster_status::ClusterStatus::NoSession,
            }
        }
    }

    impl ClusterServicePort for SimClusterService {
        fn snapshot(&self) -> ClusterSnapshot {
            let state = self.lock();
            self.build(&state)
        }

        fn refresh_discovery(&self) {
            let mut state = self.lock();
            let now_ms = self.clock.epoch_millis() as i64;
            if now_ms - state.discovery_look_at_ms >= sb_ports::DISCOVERY_REFRESH_INTERVAL_MS {
                state.discovery_look_at_ms = now_ms;
            }
        }

        fn scan_discovery(&self) {
            let mut state = self.lock();
            state.discovery_look_at_ms = self.clock.epoch_millis() as i64;
        }

        fn start_pairing(&self) -> ClusterSnapshot {
            let mut state = self.lock();
            state.pairing = Some(PairingCode {
                code: SIM_PAIRING_CODE.to_string(),
                issued_at_ms: self.clock.epoch_millis() as i64,
            });
            state.attempts_left = PAIRING_MAX_ATTEMPTS;
            state.pairing_outcome = None;
            self.build(&state)
        }

        fn cancel_pairing(&self) -> ClusterSnapshot {
            let mut state = self.lock();
            if state.pairing.take().is_some() {
                state.pairing_outcome = Some(PairingOutcome::Cancelled);
            }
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
                state.pairing_outcome = Some(PairingOutcome::wrong_code(state.attempts_left));
            } else {
                state.pairing_outcome = Some(PairingOutcome::Paired);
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
    use sb_ports::{
        ClusterPlatform, ClusterServicePort, ClusterSessionQuorum, ClusterSessionState,
        ClusterSnapshot, PeerAdvert, SessionMemberRole, TrustedPeer,
    };
    use sb_testkit::{
        FAKE_PAIRING_CODE, FakeClusterKeepAlive, FakeClusterService, fake_this_device,
    };
    use std::sync::atomic::AtomicU64;
    use std::time::Instant;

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
            data_version: 37,
            port: 47820,
            addresses: vec!["192.168.0.20".to_string()],
            transport: sb_ports::ClusterTransportKind::Wifi,
        }
    }

    fn runtime_over_fake() -> (FakeClusterService, ClusterRuntime) {
        let (service, _keep_alive, runtime) = runtime_over_fake_with_keep_alive();
        (service, runtime)
    }

    fn runtime_over_fake_with_keep_alive()
    -> (FakeClusterService, FakeClusterKeepAlive, ClusterRuntime) {
        let service = FakeClusterService::new(device(), 1_000_000);
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let keep_alive = FakeClusterKeepAlive::new();
        let runtime = ClusterRuntime::new(
            Arc::new(service.clone()),
            clock,
            Arc::new(keep_alive.clone()),
        );
        (service, keep_alive, runtime)
    }

    /// CLU-01, issue 514: the runtime hands the discovery's dropped adverts
    /// to the diagnostics read; no wired service and no dropped advert answer
    /// empty, never an error.
    #[test]
    fn the_runtime_answers_the_discovery_ignored_adverts() {
        let (_service, runtime) = runtime_over_fake();
        assert!(runtime.ignored_adverts().is_empty());
        // Issue 639: the runtime answers the cluster event log the same way —
        // empty when the service records none or none is wired.
        assert!(runtime.cluster_log().is_empty());
        assert!(runtime.frame_trace().is_empty());
        assert!(runtime.lane_notes().is_empty());
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let unavailable = ClusterRuntime::unavailable(
            "no cluster wired",
            clock,
            Arc::new(FakeClusterKeepAlive::new()),
        );
        assert!(unavailable.ignored_adverts().is_empty());
        assert!(!unavailable.ignored_adverts().iter().any(|_| true));
        assert!(unavailable.cluster_log().is_empty());
        assert!(unavailable.frame_trace().is_empty());
        assert!(unavailable.lane_notes().is_empty());
    }

    #[test]
    fn the_state_poll_renews_the_always_on_look_and_cluster_scan_answers_scanning() {
        let service = FakeClusterService::new(device(), 1_000_000);
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let runtime = ClusterRuntime::new(
            Arc::new(service.clone()),
            clock,
            Arc::new(FakeClusterKeepAlive::new()),
        );
        let fake_clock = service.clock();
        assert_eq!(runtime.state().unwrap().discovery, "scanning");
        // The 1 Hz poll path (`state` refreshes discovery first) renews the look
        // every interval: the word stays `scanning` across 20 s (issue 509).
        for second in 1..=20 {
            fake_clock.advance_ms(1_000);
            assert_eq!(
                runtime.state().unwrap().discovery,
                "scanning",
                "second {second}"
            );
        }
        assert_eq!(runtime.scan_discovery().unwrap().discovery, "scanning");
        assert_eq!(runtime.state().unwrap().discovery, "scanning");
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
        assert!(started.pairing_outcome.is_none());
        let pairing = started.pairing.expect("the pairing session runs");
        assert_eq!(pairing.code, FAKE_PAIRING_CODE);
        assert_eq!(pairing.valid_for_ms, 120_000);
        assert_eq!(pairing.rolls_in_ms, 30_000);

        let cancelled = runtime.cancel_pairing().unwrap();
        assert!(cancelled.pairing.is_none());
        assert_eq!(
            cancelled.pairing_outcome.as_ref().map(|o| o.state.as_str()),
            Some("cancelled"),
            "the admitting side reads the cancel reason from the DTO"
        );

        runtime.start_pairing().unwrap();
        let paired = runtime
            .pair_with_code(&peer().id, FAKE_PAIRING_CODE)
            .unwrap();
        assert_eq!(
            paired.pairing_outcome.as_ref().map(|o| o.state.as_str()),
            Some("paired")
        );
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
        let outcome = wrong
            .pairing_outcome
            .as_ref()
            .expect("the outcome rides in the DTO");
        assert_eq!(outcome.state, "wrong code");
        assert_eq!(
            outcome.attempts_left,
            Some(sb_ports::PAIRING_MAX_ATTEMPTS - 1)
        );
        assert_eq!(outcome.reason, None);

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
        let runtime = ClusterRuntime::unavailable(
            "no listener on this platform",
            Arc::clone(&clock),
            Arc::new(FakeClusterKeepAlive::new()),
        );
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

    /// CS-08/CLU-15, Q66 = b: the session lane feeds the peripheral inventory
    /// and the read-only `KNOWN` list into the cluster port, and the 1 Hz lane
    /// pass re-publishes the stored inventory (the ≥ 1 Hz refresh).
    #[test]
    fn the_inventory_and_known_feed_reach_the_port_and_the_pass_refreshes_the_inventory() {
        let (service, runtime) = runtime_over_fake();
        let peripherals = vec![sb_ports::PublishedPeripheral {
            peripheral_id: "fake-kickr".to_string(),
            name: "Fake Kickr".to_string(),
            kind: "trainer".to_string(),
            protocol: "ble".to_string(),
            capability: sb_ports::PeripheralCapability::Control,
            score: sb_ports::LinkScore::THREE,
            rssi_dbm: Some(-58),
            rtt_p95_ms: Some(18),
            loss_permille: Some(2),
        }];
        runtime.publish_peripherals(&peripherals);
        assert_eq!(service.published_peripherals(), peripherals);
        let calls = service.peripheral_publish_calls();
        runtime.inner.pass();
        assert_eq!(
            service.peripheral_publish_calls(),
            calls + 1,
            "the lane pass refreshes the inventory at least every second"
        );
        assert_eq!(service.published_peripherals(), peripherals);
        let known = vec![sb_ports::KnownDevice {
            device_id: "fake-kickr".to_string(),
            name: "Fake Kickr".to_string(),
            role: "control".to_string(),
            priority: None,
        }];
        runtime.publish_known_devices(&known);
        assert_eq!(service.published_known_devices(), known);
        assert_eq!(service.known_publish_calls(), 1);
        runtime.shutdown();
    }

    #[test]
    fn the_lane_refreshes_discovery_and_leaves_auto_connect_to_the_service() {
        // CLU-01 (issue 633): the shell lane only refreshes discovery; the
        // service's own reconnect driver dials paired peers and owns the
        // manual-disconnect block, so the lane never calls connect and never
        // undoes a manual disconnect.
        let service = FakeClusterService::new(device(), 1_000_000);
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let runtime = ClusterRuntime::build(
            Some(Arc::new(service.clone())),
            String::new(),
            clock,
            Duration::from_millis(5),
            Arc::new(FakeClusterKeepAlive::new()),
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
        while service.refresh_calls() == 0 {
            assert!(Instant::now() < deadline, "the lane passes discovery");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            service.connect_calls(),
            0,
            "the lane never dials a paired peer"
        );
        // A manual disconnect holds on the lane too: no pass dials the peer.
        let disconnected = runtime.disconnect(&peer().id).unwrap();
        assert!(!disconnected.paired[0].connected);
        std::thread::sleep(Duration::from_millis(40));
        assert!(
            !runtime.state().unwrap().paired[0].connected,
            "the lane must not undo a manual disconnect"
        );
        assert_eq!(service.connect_calls(), 0);
        runtime.shutdown();
        // The connect command still clears the block and links the peer.
        runtime.connect(&peer().id).unwrap();
        assert!(runtime.state().unwrap().paired[0].connected);
    }

    #[test]
    fn a_cluster_snapshot_over_the_fake_reads_the_link_rows() {
        let (service, runtime) = runtime_over_fake();
        service.add_nearby(peer());
        let snapshot: ClusterSnapshot = service.snapshot();
        assert_eq!(snapshot.this_device.id, device().id);
        assert_eq!(
            runtime.state().unwrap().protocol_version,
            sb_ports::CLUSTER_PROTOCOL_VERSION
        );
        assert_eq!(runtime.state().unwrap().data_version, 37);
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
        let runtime =
            ClusterRuntime::unavailable("no port", clock, Arc::new(FakeClusterKeepAlive::new()));
        runtime.inner.pass();
        assert!(runtime.state().is_err());
    }

    #[test]
    fn the_cluster_state_dto_carries_the_link_level_and_cluster_state_fields() {
        // CLU-19 amendment / CLU-23 (issue 633, issue 635): the DTO over the
        // service carries the three-bar level (0–3) and the derived state
        // word, per paired row, per nearby row and as the cluster word.
        let service = FakeClusterService::new(device(), 1_000_000);
        service.add_nearby(peer());
        service.add_paired(paired_peer(&peer().id));
        service.set_replication_state(sb_ports::PeerReplicationState {
            device_id: peer().id,
            state: sb_ports::ReplicationState::Current,
            pending_count: 0,
            last_converged_at_ms: Some(1_000_000),
            last_hlc: None,
        });
        let runtime = ClusterRuntime::new(
            Arc::new(service),
            Arc::new(StepClock::new(1_000_000)),
            Arc::new(FakeClusterKeepAlive::new()),
        );
        let state = runtime.connect(&peer().id).unwrap();
        assert!(state.paired[0].connected);
        assert_eq!(state.paired[0].link_level, 3);
        assert_eq!(state.paired[0].cluster_state, "synced");
        assert_eq!(state.cluster_state.as_deref(), Some("synced"));
        assert_eq!(state.nearby[0].link_level, 3);
        // Nothing paired: no cluster word.
        let empty = FakeClusterService::new(device(), 1_000_000);
        let runtime = ClusterRuntime::new(
            Arc::new(empty),
            Arc::new(StepClock::new(1_000_000)),
            Arc::new(FakeClusterKeepAlive::new()),
        );
        assert_eq!(runtime.state().unwrap().cluster_state, None);
    }

    #[test]
    fn a_lane_stuck_in_a_slow_refresh_is_detached_after_the_shutdown_grace() {
        let service = FakeClusterService::new(device(), 1_000_000);
        service.set_refresh_delay(Duration::from_millis(1_500));
        let port: Arc<dyn ClusterServicePort + Send + Sync> = Arc::new(service);
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let runtime = ClusterRuntime::build(
            Some(port),
            String::new(),
            clock,
            Duration::from_millis(5),
            Arc::new(FakeClusterKeepAlive::new()),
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
        assert_eq!(empty.protocol_version, sb_ports::CLUSTER_PROTOCOL_VERSION);
        assert_eq!(empty.data_version, sb_adapter_store::CURRENT_SCHEMA_VERSION);
        assert_eq!(
            empty.discovery,
            sb_ports::ClusterDiscoveryState::Scanning,
            "the simulator service starts with the browse window open"
        );

        let started = service.start_pairing();
        assert_eq!(started.pairing_outcome, None);
        assert_eq!(started.pairing.as_ref().unwrap().code, SIM_PAIRING_CODE);
        let wrong = service.pair_with_code("peer", "000000");
        assert!(
            wrong.pairing.is_some(),
            "the first wrong code keeps the code"
        );
        assert_eq!(
            wrong.pairing_outcome,
            Some(sb_ports::PairingOutcome::WrongCode {
                attempts_left: sb_ports::PAIRING_MAX_ATTEMPTS - 1
            })
        );
        let right = service.pair_with_code("peer", SIM_PAIRING_CODE);
        assert!(right.pairing.is_some());
        assert_eq!(
            right.pairing_outcome,
            Some(sb_ports::PairingOutcome::Paired)
        );
        let cancelled = service.cancel_pairing();
        assert!(cancelled.pairing.is_none());
        assert_eq!(
            cancelled.pairing_outcome,
            Some(sb_ports::PairingOutcome::Cancelled)
        );
        // Without a session a code changes nothing.
        assert!(service.pair_with_code("peer", "000000").pairing.is_none());
        // Ten wrong codes invalidate the session.
        service.start_pairing();
        let mut last = service.start_pairing();
        for _ in 0..sb_ports::PAIRING_MAX_ATTEMPTS {
            last = service.pair_with_code("peer", "000001");
        }
        assert!(last.pairing.is_none());
        assert_eq!(
            last.pairing_outcome,
            Some(sb_ports::PairingOutcome::Cancelled)
        );
        service.refresh_discovery();
        service.scan_discovery();
        assert_eq!(service.connect("peer").paired.len(), 0);
        assert_eq!(service.disconnect("peer").paired.len(), 0);
        assert_eq!(service.unpair("peer").paired.len(), 0);
    }

    const PERMISSION_REASON: &str = "unavailable: Android NSD: local network permission required (step permission: denied: android.permission.ACCESS_LOCAL_NETWORK is not granted)";

    #[test]
    fn a_failed_cluster_start_is_reopened_and_starts_one_lane_issue_492() {
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let attempts = Arc::new(AtomicU64::new(0));
        let attempts_in_opener = Arc::clone(&attempts);
        let runtime = ClusterRuntime::retryable_with_interval(
            Box::new(move || {
                let attempt = attempts_in_opener.fetch_add(1, Ordering::SeqCst) + 1;
                if attempt <= 2 {
                    Err(PERMISSION_REASON.to_string())
                } else {
                    let service = FakeClusterService::new(device(), 1_000_000);
                    Ok(Arc::new(service) as Arc<dyn ClusterServicePort + Send + Sync>)
                }
            }),
            clock,
            Duration::from_millis(10),
            Arc::new(FakeClusterKeepAlive::new()),
        );
        // The constructor tried once; the lane starts even without a service
        // (issue 692) and retries the open in its own pass — no command.
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
        assert!(!runtime.is_running());
        runtime.start();
        assert!(runtime.is_running(), "the lane starts without a service");
        let deadline = Instant::now() + Duration::from_secs(2);
        while runtime.inner.lock_state().service.is_none() {
            assert!(Instant::now() < deadline, "the lane reopened the service");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(attempts.load(Ordering::SeqCst), 3);
        assert_eq!(runtime.lane_starts(), 1);
        // A command now reuses the open service: no open, no second lane.
        let state = runtime.state().expect("the service is open");
        assert_eq!(state.this_device.short_id, "8f3c");
        runtime.start_pairing().unwrap();
        assert_eq!(attempts.load(Ordering::SeqCst), 3);
        assert_eq!(runtime.lane_starts(), 1);
        runtime.shutdown();
    }

    #[test]
    fn a_lane_starts_without_a_service_and_opens_when_the_opener_succeeds() {
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let attempts = Arc::new(AtomicU64::new(0));
        let attempts_in_opener = Arc::clone(&attempts);
        let runtime = ClusterRuntime::retryable_with_interval(
            Box::new(move || {
                let attempt = attempts_in_opener.fetch_add(1, Ordering::SeqCst) + 1;
                if attempt == 1 {
                    Err(PERMISSION_REASON.to_string())
                } else {
                    Ok(Arc::new(FakeClusterService::new(device(), 1_000_000))
                        as Arc<dyn ClusterServicePort + Send + Sync>)
                }
            }),
            clock,
            Duration::from_millis(10),
            Arc::new(FakeClusterKeepAlive::new()),
        );
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
        runtime.start();
        assert!(runtime.is_running());
        let deadline = Instant::now() + Duration::from_secs(2);
        while runtime.inner.lock_state().service.is_none() {
            assert!(
                Instant::now() < deadline,
                "the opener's later success is taken"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
        assert_eq!(runtime.lane_starts(), 1);
        // `start` is a no-op while the lane runs.
        runtime.start();
        assert_eq!(runtime.lane_starts(), 1);
        assert_eq!(runtime.state().unwrap().this_device.short_id, "8f3c");
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
        runtime.shutdown();
    }

    #[test]
    fn a_failed_open_is_retried_by_the_lane_with_no_command() {
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let attempts = Arc::new(AtomicU64::new(0));
        let attempts_in_opener = Arc::clone(&attempts);
        let runtime = ClusterRuntime::retryable_with_interval(
            Box::new(move || {
                attempts_in_opener.fetch_add(1, Ordering::SeqCst);
                Err(PERMISSION_REASON.to_string())
            }),
            clock,
            Duration::from_millis(10),
            Arc::new(FakeClusterKeepAlive::new()),
        );
        runtime.start();
        let deadline = Instant::now() + Duration::from_secs(2);
        while attempts.load(Ordering::SeqCst) < 4 {
            assert!(
                Instant::now() < deadline,
                "the lane keeps retrying the failed open: {} attempts",
                attempts.load(Ordering::SeqCst)
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(runtime.is_running(), "the lane lives through failed opens");
        assert_eq!(runtime.lane_starts(), 1);
        assert!(runtime.state().is_err(), "the stored cause stays the error");
        runtime.shutdown();
    }

    #[test]
    fn concurrent_retries_share_one_open_and_start_one_lane_issue_492() {
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000_000));
        let attempts = Arc::new(AtomicU64::new(0));
        let attempts_in_opener = Arc::clone(&attempts);
        let (entered_tx, entered_rx) = mpsc::channel::<()>();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let runtime = Arc::new(ClusterRuntime::retryable(
            Box::new(move || {
                let attempt = attempts_in_opener.fetch_add(1, Ordering::SeqCst) + 1;
                if attempt == 1 {
                    return Err(PERMISSION_REASON.to_string());
                }
                let _ = entered_tx.send(());
                let _ = release_rx.recv();
                let service = FakeClusterService::new(device(), 1_000_000);
                Ok(Arc::new(service) as Arc<dyn ClusterServicePort + Send + Sync>)
            }),
            clock,
            Arc::new(FakeClusterKeepAlive::new()),
        ));
        let first = {
            let runtime = Arc::clone(&runtime);
            std::thread::spawn(move || runtime.state().map(|state| state.this_device.short_id))
        };
        entered_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("the first open runs");
        let second = {
            let runtime = Arc::clone(&runtime);
            std::thread::spawn(move || runtime.state().map(|state| state.this_device.short_id))
        };
        // Give the second thread a moment to wait on the one open attempt.
        std::thread::sleep(Duration::from_millis(50));
        release_tx.send(()).expect("the open finishes");
        assert_eq!(first.join().unwrap().unwrap(), "8f3c");
        assert_eq!(second.join().unwrap().unwrap(), "8f3c");
        assert_eq!(
            attempts.load(Ordering::SeqCst),
            2,
            "one shared open after the failed start"
        );
        assert!(runtime.is_running());
        assert_eq!(runtime.lane_starts(), 1, "one lane for both retries");
        // A further `start` while the lane runs is a no-op (issue 692).
        runtime.start();
        assert_eq!(
            runtime.lane_starts(),
            1,
            "start leaves a running lane alone"
        );
        runtime.shutdown();
    }

    fn running_session() -> ClusterSessionState {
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
            members: Vec::new(),
            leases: Vec::new(),
            reconnecting: false,
            record_only: false,
            known: Vec::new(),
            notice: None,
        }
    }

    /// PLT-22 / CLU-21 (issue #694): with no paired peer, no pairing window
    /// and no session the phone holds no background service — the release is
    /// sent once and not repeated on every pass; a running session holds it
    /// on the edge only, and `shutdown()` releases it again.
    #[test]
    fn an_idle_cluster_never_holds_the_background_service() {
        let (service, keep_alive, runtime) = runtime_over_fake_with_keep_alive();
        runtime.inner.pass();
        runtime.inner.pass();
        assert_eq!(keep_alive.calls(), [false], "idle: no repeat per pass");
        assert!(!keep_alive.is_active());

        service.set_session(Some(running_session()));
        runtime.inner.pass();
        runtime.inner.pass();
        assert_eq!(keep_alive.calls(), [false, true], "held once on the edge");
        assert!(keep_alive.is_active());

        runtime.shutdown();
        assert_eq!(keep_alive.calls(), [false, true, false]);
        assert!(!keep_alive.is_active());
    }

    /// PLT-22 / CLU-21 (issue #694): an open pairing window or a paired peer
    /// holds the background lifetime; closing the window or unpairing the
    /// last peer releases it.
    #[test]
    fn a_paired_peer_or_pairing_window_holds_and_unpairing_releases_the_background() {
        let (service, keep_alive, runtime) = runtime_over_fake_with_keep_alive();
        service.start_pairing();
        runtime.inner.pass();
        assert_eq!(keep_alive.calls(), [true], "the pairing window holds");
        runtime.cancel_pairing().unwrap();
        runtime.inner.pass();
        assert_eq!(keep_alive.calls(), [true, false]);
        assert!(!keep_alive.is_active());

        service.add_nearby(peer());
        runtime.start_pairing().unwrap();
        runtime
            .pair_with_code(&peer().id, FAKE_PAIRING_CODE)
            .unwrap();
        runtime.inner.pass();
        runtime.inner.pass();
        assert_eq!(
            keep_alive.calls(),
            [true, false, true],
            "a paired peer holds once, not per pass"
        );
        runtime.unpair(&peer().id).unwrap();
        runtime.inner.pass();
        assert_eq!(keep_alive.calls(), [true, false, true, false]);
        assert!(!keep_alive.is_active());
    }

    /// PLT-22 / CLU-21 (issue #694): a refused background change is retried
    /// on every pass until the platform accepts it, then not called again.
    #[test]
    fn a_refused_background_change_is_retried_until_accepted() {
        let (service, keep_alive, runtime) = runtime_over_fake_with_keep_alive();
        service.set_session(Some(running_session()));
        keep_alive.set_accept(false);
        runtime.inner.pass();
        runtime.inner.pass();
        assert_eq!(keep_alive.calls(), [true, true]);
        assert!(!keep_alive.is_active());
        keep_alive.set_accept(true);
        runtime.inner.pass();
        runtime.inner.pass();
        assert_eq!(keep_alive.calls(), [true, true, true]);
        assert!(keep_alive.is_active());
    }

    /// PLT-22 / CLU-21 (issue #694): a shell without a cluster service never
    /// holds the background lifetime (only the release is sent).
    #[test]
    fn an_unavailable_runtime_never_holds_the_background_service() {
        let keep_alive = FakeClusterKeepAlive::new();
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(StepClock::new(1_000));
        let runtime = ClusterRuntime::unavailable("no port", clock, Arc::new(keep_alive.clone()));
        runtime.inner.pass();
        assert_eq!(keep_alive.calls(), [false]);
        assert!(!keep_alive.is_active());
        runtime.shutdown();
        assert_eq!(keep_alive.calls(), [false, false]);
    }
}
