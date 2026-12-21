//! The shell's device I/O without the session owner (review #280, A4/A5/B4).
//!
//! The session lane owns the state and the store; it never performs a blocking
//! device call. This module holds what the lane talks to instead:
//!
//! * [`TrainerAccess`] — the one real `TrainerPort`, behind its own mutex that
//!   is never held together with session state. The command threads (the
//!   user-initiated transitions of A5), the poller thread and the two I/O lanes
//!   reach the device through it.
//! * [`PollCache`] — the newest reading per source, the cached device state
//!   and the cached linked devices. A poller thread (`sb-ble-poll`, 100 ms)
//!   fills it in production; the lane's `poll_sample`/`state`/`linked_devices`
//!   read it without a worker roundtrip.
//! * [`SetpointLane`] — one thread, one-deep latest-wins: target tickets are
//!   written one at a time; a waiting target is replaced by a newer one, a
//!   running write always finishes.
//! * [`DeviceLane`] — one thread, FIFO: reconnect attempts (`connect`,
//!   `request_control`, target re-apply) run here, never on the lane.
//!
//! Everything a lane finishes is posted back through a [`LaneSink`], which the
//! shell turns into a session-lane message; the lane counters let a test driver
//! wait until the work it started has been recorded.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use sb_app::{ReconnectJob, ReconnectResult, TargetTicket};
use sb_domain::{DeviceId, DeviceState};
use sb_ports::{
    Ack, Capabilities, DiscoveredTrainer, PortError, SampleTick, ScanHandle, TrainerPort,
};

/// What an I/O lane posts back to the session owner.
pub enum IoCompletion {
    Target {
        ticket: TargetTicket,
        outcome: Result<Ack, PortError>,
    },
    Reconnect {
        job: ReconnectJob,
        result: ReconnectResult,
    },
}

/// The session lane's side of the I/O lanes: turns one completion into a lane
/// job and tracks how many completions were enqueued and handled.
pub trait LaneSink: Send + Sync {
    fn complete(&self, completion: IoCompletion);
    fn completions_enqueued(&self) -> u64;
    fn completions_handled(&self) -> u64;
    fn mark_handled(&self);
}

/// The one real trainer port, behind its own mutex (never session state).
pub struct TrainerAccess {
    real: Mutex<Box<dyn TrainerPort + Send>>,
}

impl TrainerAccess {
    pub fn new(real: Box<dyn TrainerPort + Send>) -> Self {
        Self {
            real: Mutex::new(real),
        }
    }

    /// Run one port call on the caller's thread (the command thread of A5, the
    /// poller, or an I/O lane).
    pub fn with<T>(&self, call: impl FnOnce(&mut dyn TrainerPort) -> T) -> T {
        let mut guard = self.real.lock().unwrap_or_else(poisoned);
        call(&mut **guard)
    }

    /// Run one port call only when no lane is using the device: a read
    /// refresh that must never queue behind a hanging write or connect.
    pub fn try_with<T>(&self, call: impl FnOnce(&mut dyn TrainerPort) -> T) -> Option<T> {
        let mut guard = self.real.try_lock().ok()?;
        Some(call(&mut **guard))
    }

    pub fn scan_handle(&self) -> Option<Arc<dyn ScanHandle>> {
        self.with(|trainer| trainer.scan_handle())
    }
}

fn poisoned<T>(error: std::sync::PoisonError<T>) -> T {
    error.into_inner()
}

#[derive(Default)]
struct CacheState {
    samples: VecDeque<SampleTick>,
    error: Option<PortError>,
    state: Option<DeviceState>,
    linked: Vec<DeviceId>,
}

/// The lane's read side: the newest sample per source (no backlog), the last
/// device state and linked-device list, and a pending poll error.
#[derive(Default)]
pub struct PollCache {
    inner: Mutex<CacheState>,
}

impl PollCache {
    pub fn new() -> Self {
        Self::default()
    }

    fn push(&self, tick: SampleTick) {
        let mut cache = self.inner.lock().unwrap_or_else(poisoned);
        cache.samples.retain(|queued| queued.source != tick.source);
        cache.samples.push_back(tick);
    }

    fn push_backlog(&self, tick: SampleTick) {
        let mut cache = self.inner.lock().unwrap_or_else(poisoned);
        cache.samples.push_back(tick);
    }

    fn set_error(&self, error: PortError) {
        self.inner.lock().unwrap_or_else(poisoned).error = Some(error);
    }

    fn set_reads(&self, state: DeviceState, linked: Vec<DeviceId>) {
        let mut cache = self.inner.lock().unwrap_or_else(poisoned);
        cache.state = Some(state);
        cache.linked = linked;
    }

    fn take(&self) -> Result<Option<SampleTick>, PortError> {
        let mut cache = self.inner.lock().unwrap_or_else(poisoned);
        if let Some(error) = cache.error.take() {
            return Err(error);
        }
        Ok(cache.samples.pop_front())
    }

    fn state(&self) -> DeviceState {
        self.inner
            .lock()
            .unwrap_or_else(poisoned)
            .state
            .unwrap_or(DeviceState::Closed)
    }

    fn linked(&self) -> Vec<DeviceId> {
        self.inner.lock().unwrap_or_else(poisoned).linked.clone()
    }
}

/// The trainer the session lane sees: reads come from the cache, every
/// blocking call is refused because it belongs to a command thread or an I/O
/// lane.
pub struct LaneTrainer {
    cache: Arc<PollCache>,
}

impl LaneTrainer {
    pub fn new(cache: Arc<PollCache>) -> Self {
        Self { cache }
    }

    fn lane_only<T>(&self) -> Result<T, PortError> {
        Err(PortError::Unavailable(
            "the session lane must not perform blocking device I/O",
        ))
    }
}

impl TrainerPort for LaneTrainer {
    fn scan(&mut self, _timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.lane_only()
    }

    fn connect(&mut self, _id: &DeviceId) -> Result<Capabilities, PortError> {
        self.lane_only()
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.lane_only()
    }

    fn set_target(&mut self, _target: sb_domain::Watt) -> Result<Ack, PortError> {
        self.lane_only()
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.lane_only()
    }

    fn set_resistance(&mut self, _percent: sb_domain::ResistancePercent) -> Result<Ack, PortError> {
        self.lane_only()
    }

    fn state(&self) -> DeviceState {
        self.cache.state()
    }

    fn poll_sample(&mut self, _wait: Duration) -> Result<Option<SampleTick>, PortError> {
        self.cache.take()
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.lane_only()
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.cache.linked()
    }
}

/// The placeholder trainer of a `Runtime` whose real port was taken into the
/// I/O layer (and of [`DetachedTrainer`] itself): every call says so.
pub struct DetachedTrainer;

impl TrainerPort for DetachedTrainer {
    fn scan(&mut self, _timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        Err(detached())
    }

    fn connect(&mut self, _id: &DeviceId) -> Result<Capabilities, PortError> {
        Err(detached())
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        Err(detached())
    }

    fn set_target(&mut self, _target: sb_domain::Watt) -> Result<Ack, PortError> {
        Err(detached())
    }

    fn release(&mut self) -> Result<(), PortError> {
        Err(detached())
    }

    fn set_resistance(&mut self, _percent: sb_domain::ResistancePercent) -> Result<Ack, PortError> {
        Err(detached())
    }

    fn state(&self) -> DeviceState {
        DeviceState::Closed
    }

    fn poll_sample(&mut self, _wait: Duration) -> Result<Option<SampleTick>, PortError> {
        Ok(None)
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        Err(detached())
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        Vec::new()
    }
}

fn detached() -> PortError {
    PortError::Unavailable("the trainer port moved into the shell's I/O layer")
}

struct SetpointSlot {
    pending: Option<TargetTicket>,
    running: bool,
    stopped: bool,
}

struct SetpointLane {
    slot: Arc<Mutex<SetpointSlot>>,
    wake: Arc<Condvar>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl SetpointLane {
    fn start(access: Arc<TrainerAccess>, sink: Arc<dyn LaneSink>) -> Self {
        let slot = Arc::new(Mutex::new(SetpointSlot {
            pending: None,
            running: false,
            stopped: false,
        }));
        let wake = Arc::new(Condvar::new());
        let worker_slot = Arc::clone(&slot);
        let worker_wake = Arc::clone(&wake);
        let handle = std::thread::Builder::new()
            .name("sb-setpoint".into())
            .spawn(move || {
                loop {
                    let ticket = {
                        let mut guard = worker_slot.lock().unwrap_or_else(poisoned);
                        while guard.pending.is_none() && !guard.stopped {
                            guard = worker_wake.wait(guard).unwrap_or_else(poisoned);
                        }
                        if guard.stopped {
                            return;
                        }
                        guard.running = true;
                        guard.pending.take().expect("a pending target exists")
                    };
                    let outcome = access.with(|trainer| trainer.set_target(ticket.target));
                    sink.complete(IoCompletion::Target { ticket, outcome });
                    let mut guard = worker_slot.lock().unwrap_or_else(poisoned);
                    guard.running = false;
                    worker_wake.notify_all();
                }
            })
            .expect("the shell spawns its setpoint lane");
        Self {
            slot,
            wake,
            handle: Mutex::new(Some(handle)),
        }
    }

    /// Hand one target ticket to the writer: a waiting ticket is replaced
    /// (latest wins), a running write always finishes.
    fn submit(&self, ticket: TargetTicket) {
        let mut guard = self.slot.lock().unwrap_or_else(poisoned);
        guard.pending = Some(ticket);
        self.wake.notify_all();
    }

    fn is_idle(&self) -> bool {
        let guard = self.slot.lock().unwrap_or_else(poisoned);
        guard.pending.is_none() && !guard.running
    }

    fn shutdown(&self) {
        {
            let mut guard = self.slot.lock().unwrap_or_else(poisoned);
            guard.stopped = true;
            guard.pending = None;
            self.wake.notify_all();
        }
        if let Some(handle) = self.handle.lock().unwrap_or_else(poisoned).take() {
            let _ = handle.join();
        }
    }
}

struct DeviceLane {
    queue: Arc<Mutex<VecDeque<ReconnectJob>>>,
    wake: Arc<(Mutex<()>, Condvar)>,
    stopped: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl DeviceLane {
    fn start(access: Arc<TrainerAccess>, sink: Arc<dyn LaneSink>) -> Self {
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        let wake = Arc::new((Mutex::new(()), Condvar::new()));
        let stopped = Arc::new(AtomicBool::new(false));
        let running = Arc::new(AtomicBool::new(false));
        let worker_queue = Arc::clone(&queue);
        let worker_wake = Arc::clone(&wake);
        let worker_stopped = Arc::clone(&stopped);
        let worker_running = Arc::clone(&running);
        let handle = std::thread::Builder::new()
            .name("sb-device".into())
            .spawn(move || {
                loop {
                    let job = {
                        let mut guard = worker_wake.0.lock().unwrap_or_else(poisoned);
                        loop {
                            if let Some(job) =
                                worker_queue.lock().unwrap_or_else(poisoned).pop_front()
                            {
                                worker_running.store(true, Ordering::SeqCst);
                                break Some(job);
                            }
                            if worker_stopped.load(Ordering::SeqCst) {
                                break None;
                            }
                            guard = worker_wake.1.wait(guard).unwrap_or_else(poisoned);
                        }
                    };
                    let Some(job) = job else {
                        return;
                    };
                    let result = access.with(|trainer| run_reconnect_job(trainer, &job));
                    sink.complete(IoCompletion::Reconnect { job, result });
                    worker_running.store(false, Ordering::SeqCst);
                }
            })
            .expect("the shell spawns its device lane");
        Self {
            queue,
            wake,
            stopped,
            running,
            handle: Mutex::new(Some(handle)),
        }
    }

    fn submit(&self, job: ReconnectJob) {
        self.queue.lock().unwrap_or_else(poisoned).push_back(job);
        self.wake.1.notify_all();
    }

    fn is_idle(&self) -> bool {
        self.queue.lock().unwrap_or_else(poisoned).is_empty()
            && !self.running.load(Ordering::SeqCst)
    }

    fn shutdown(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.wake.1.notify_all();
        if let Some(handle) = self.handle.lock().unwrap_or_else(poisoned).take() {
            let _ = handle.join();
        }
    }
}

fn run_reconnect_job(trainer: &mut dyn TrainerPort, job: &ReconnectJob) -> ReconnectResult {
    let connect = trainer.connect(&job.device_id);
    let mut control = None;
    let mut control_reacquired = false;
    let mut reapply = None;
    if let Ok(capabilities) = &connect {
        let mut can_reapply = true;
        if job.holds_control && capabilities.control {
            match trainer.request_control() {
                Ok(()) => control_reacquired = true,
                Err(error) => {
                    control = Some(Err(error));
                    can_reapply = false;
                }
            }
            if control.is_none() {
                control = Some(Ok(()));
            }
        }
        if can_reapply {
            if let Some(target) = job.reapply_target {
                reapply = Some(trainer.set_target(target));
            }
        }
    }
    ReconnectResult {
        connect,
        control,
        control_reacquired,
        reapply,
    }
}

/// Everything the shell's I/O edge owns: the real trainer, the poll cache, the
/// two I/O lanes and the production poller thread.
pub struct Io {
    pub access: Arc<TrainerAccess>,
    pub cache: Arc<PollCache>,
    setpoint: SetpointLane,
    device: DeviceLane,
    sink: Arc<dyn LaneSink>,
    poller_stop: Arc<AtomicBool>,
    poller: Mutex<Option<JoinHandle<()>>>,
}

/// How often the production poller drains the port (review #280, A4).
pub const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// The most samples one background poll takes before it yields.
const BACKGROUND_POLL_BATCH: usize = 32;

impl Io {
    pub fn new(real: Box<dyn TrainerPort + Send>, sink: Arc<dyn LaneSink>, poller: bool) -> Self {
        let access = Arc::new(TrainerAccess::new(real));
        let cache = Arc::new(PollCache::new());
        let setpoint = SetpointLane::start(Arc::clone(&access), Arc::clone(&sink));
        let device = DeviceLane::start(Arc::clone(&access), Arc::clone(&sink));
        let io = Self {
            access,
            cache,
            setpoint,
            device,
            sink,
            poller_stop: Arc::new(AtomicBool::new(false)),
            poller: Mutex::new(None),
        };
        io.refresh_reads();
        if poller {
            io.start_poller();
        }
        io
    }

    /// Start the production poller thread (`sb-ble-poll`, 100 ms).
    pub fn start_poller(&self) {
        let access = Arc::clone(&self.access);
        let cache = Arc::clone(&self.cache);
        let stop = Arc::clone(&self.poller_stop);
        let handle = std::thread::Builder::new()
            .name("sb-ble-poll".into())
            .spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    poll_into(&access, &cache, BACKGROUND_POLL_BATCH, true);
                    std::thread::sleep(POLL_INTERVAL);
                }
            })
            .expect("the shell spawns its BLE poll thread");
        *self.poller.lock().unwrap_or_else(poisoned) = Some(handle);
    }

    /// Refresh the cached state and linked devices without waiting for the
    /// device: a locked access keeps the last cached values.
    pub fn refresh_reads(&self) {
        let cache = Arc::clone(&self.cache);
        let updated = self.access.try_with(|trainer| {
            let state = trainer.state();
            let linked = trainer.linked_devices();
            (state, linked)
        });
        if let Some((state, linked)) = updated {
            cache.set_reads(state, linked);
        }
    }

    /// Poll the real trainer into the cache right now (the explicit read of a
    /// test driver or of the device-readings command). `max` samples at most;
    /// `backlog` keeps every sample (a test's explicit pump), `false` keeps
    /// the newest per source (the live cache).
    pub fn poll_now(&self, max: usize, backlog: bool) -> usize {
        poll_into(&self.access, &self.cache, max, !backlog)
    }

    pub fn submit_target(&self, ticket: TargetTicket) {
        self.setpoint.submit(ticket);
    }

    pub fn submit_reconnect(&self, job: ReconnectJob) {
        self.device.submit(job);
    }

    /// True when both I/O lanes are idle and every completion they posted has
    /// been handled by the session lane.
    pub fn is_idle(&self) -> bool {
        self.setpoint.is_idle()
            && self.device.is_idle()
            && self.sink.completions_handled() >= self.sink.completions_enqueued()
    }

    /// Block until the work the shell started has been recorded (the test
    /// driver's synchronisation point). Bounded so a deliberately blocked port
    /// call cannot hang a test forever.
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        while std::time::Instant::now() < deadline {
            if self.is_idle() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        self.is_idle()
    }

    pub fn shutdown(&self) {
        self.poller_stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.poller.lock().unwrap_or_else(poisoned).take() {
            let _ = handle.join();
        }
        self.setpoint.shutdown();
        self.device.shutdown();
    }
}

fn poll_into(access: &TrainerAccess, cache: &PollCache, max: usize, collapse: bool) -> usize {
    let mut polled = 0usize;
    access.with(|trainer| {
        for _ in 0..max {
            match trainer.poll_sample(Duration::ZERO) {
                Ok(Some(tick)) => {
                    if collapse {
                        cache.push(tick);
                    } else {
                        cache.push_backlog(tick);
                    }
                    polled += 1;
                }
                Ok(None) => break,
                Err(error) => {
                    // A poll error of an idle, unpaired device is noise: it
                    // says nothing about a link. Only a linked device's error
                    // is surfaced to the next tick (via `PollCache`).
                    let state = trainer.state();
                    if !matches!(state, DeviceState::Idle | DeviceState::Closed) {
                        cache.set_error(error);
                    }
                    break;
                }
            }
        }
        let state = trainer.state();
        let linked = trainer.linked_devices();
        cache.set_reads(state, linked);
    });
    polled
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::{Metric, Millis, ResistancePercent, SourceId, Watt};

    fn sample(power_w: u16) -> SampleTick {
        SampleTick {
            source: SourceId::new(DeviceId::new("fake-kickr"), Metric::Power),
            at: Millis::ZERO,
            power: Some(Watt::new(power_w).expect("valid watts")),
            cadence_rpm: Some(90),
            heart_rate_bpm: None,
            speed_kmh: None,
        }
    }

    #[test]
    fn the_poll_cache_keeps_the_newest_reading_per_source_and_surfaces_errors() {
        let cache = PollCache::new();
        assert!(cache.take().expect("empty cache reads").is_none());
        cache.push(sample(100));
        cache.push(sample(120));
        let taken = cache
            .take()
            .expect("the newest reading reads")
            .expect("one reading is queued");
        assert_eq!(taken.power.map(|w| w.value()), Some(120));
        assert!(cache.take().expect("the cache drained").is_none());

        cache.push_backlog(sample(140));
        cache.push_backlog(sample(160));
        let first = cache.take().expect("backlog reads").expect("queued");
        let second = cache.take().expect("backlog reads").expect("queued");
        assert_eq!(first.power.map(|w| w.value()), Some(140));
        assert_eq!(second.power.map(|w| w.value()), Some(160));

        let linked = vec![DeviceId::new("fake-kickr")];
        cache.set_reads(DeviceState::Ready, linked.clone());
        assert_eq!(cache.state(), DeviceState::Ready);
        assert_eq!(cache.linked(), linked);

        cache.set_error(PortError::Timeout(2_000));
        assert!(cache.take().is_err(), "a pending poll error surfaces");
        assert!(cache.take().expect("the error is consumed").is_none());
    }

    #[test]
    fn the_lane_trainer_refuses_blocking_io_and_reads_the_cache() {
        let cache = Arc::new(PollCache::new());
        cache.set_reads(DeviceState::Ready, vec![DeviceId::new("fake-kickr")]);
        cache.push(sample(150));
        let mut trainer = LaneTrainer::new(Arc::clone(&cache));
        let id = DeviceId::new("fake-kickr");
        let watts = Watt::new(200).expect("valid watts");
        let resistance = ResistancePercent::new(50).expect("valid resistance");

        assert!(trainer.scan(Duration::ZERO).is_err());
        assert!(trainer.connect(&id).is_err());
        assert!(trainer.request_control().is_err());
        assert!(trainer.set_target(watts).is_err());
        assert!(trainer.release().is_err());
        assert!(trainer.set_resistance(resistance).is_err());
        assert!(trainer.disconnect().is_err());
        assert_eq!(trainer.state(), DeviceState::Ready);
        assert_eq!(trainer.linked_devices(), vec![id]);
        let reading = trainer
            .poll_sample(Duration::ZERO)
            .expect("cache read")
            .expect("one reading");
        assert_eq!(reading.power.map(|w| w.value()), Some(150));
    }

    #[test]
    fn the_detached_trainer_reports_the_io_layer_as_the_owner() {
        let mut trainer = DetachedTrainer;
        let id = DeviceId::new("fake-kickr");
        let watts = Watt::new(200).expect("valid watts");
        let resistance = ResistancePercent::new(50).expect("valid resistance");

        assert!(trainer.scan(Duration::ZERO).is_err());
        assert!(trainer.connect(&id).is_err());
        assert!(trainer.request_control().is_err());
        assert!(trainer.set_target(watts).is_err());
        assert!(trainer.release().is_err());
        assert!(trainer.set_resistance(resistance).is_err());
        assert!(trainer.disconnect().is_err());
        assert_eq!(trainer.state(), DeviceState::Closed);
        assert!(trainer.linked_devices().is_empty());
        assert!(
            trainer
                .poll_sample(Duration::ZERO)
                .expect("detached poll is empty")
                .is_none()
        );
    }
}
