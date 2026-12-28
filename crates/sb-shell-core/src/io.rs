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
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use sb_app::{ReconnectJob, ReconnectResult, TargetTicket};
use sb_domain::{DeviceId, DeviceRole, DeviceState};
use sb_ports::{
    Ack, Capabilities, DiscoveredTrainer, PortError, RememberedDevice, SampleTick, ScanHandle,
    TrainerPort,
};

/// How long a shutdown waits for an I/O lane thread to finish before it
/// detaches it (#281, #282): closing the window must not hang on an in-flight
/// device call bounded only by the 30 s call timeout.
pub const LANE_SHUTDOWN_GRACE: Duration = Duration::from_millis(500);

/// How long the shell waits for a `pair_device` answer of the device lane
/// (F3, DEV-02): above the adapter's own 30 s connect call timeout, so the
/// adapter's classified reason wins whenever the radio answers at all. A wait
/// that outlives it rejects the pair with the named `timeout` reason — never
/// an endless spinner behind the trainer access mutex the poller shares.
pub const PAIR_WAIT: Duration = Duration::from_secs(35);

/// The answer slot of one device-lane job whose waiting caller collects the
/// answer itself (the pair connect and its FTMS control request, F3): the
/// lane thread fills it and wakes the wait; the caller reads it at most
/// `wait` later and answers the named `timeout` reason when nothing came.
pub type AnswerSlot<T> = Arc<(Mutex<Option<T>>, Condvar)>;

/// A fresh, empty answer slot for one device-lane job.
pub fn answer_slot<T>() -> AnswerSlot<T> {
    Arc::new((Mutex::new(None), Condvar::new()))
}

/// Wait at most `wait` for the lane job that fills `slot`. `None` when the
/// device lane did not answer in time (F3: the caller answers the named
/// `timeout` reason instead of blocking on the access mutex forever).
pub fn wait_answer<T: Clone>(slot: &AnswerSlot<T>, wait: Duration) -> Option<T> {
    let (lock, wake) = &**slot;
    let guard = lock.lock().unwrap_or_else(poisoned);
    let (guard, _) = wake
        .wait_timeout_while(guard, wait, |answer| answer.is_none())
        .unwrap_or_else(poisoned);
    guard.clone()
}

fn fill_answer<T>(slot: &AnswerSlot<T>, answer: T) {
    let (lock, wake) = &**slot;
    *lock.lock().unwrap_or_else(poisoned) = Some(answer);
    wake.notify_all();
}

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
    /// The start reconnect of one remembered device (#281): the connect
    /// answer and the optional control request, decided and recorded on the
    /// session lane.
    Remembered {
        device: RememberedDevice,
        connect: Result<Capabilities, PortError>,
        control: Option<Result<(), PortError>>,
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

    fn set_gear(&mut self, _gear: sb_domain::GearLevel) -> Result<Ack, PortError> {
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

    fn set_gear(&mut self, _gear: sb_domain::GearLevel) -> Result<Ack, PortError> {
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
    done: Mutex<Option<Receiver<()>>>,
}

impl SetpointLane {
    fn start(access: Arc<TrainerAccess>, sink: Arc<dyn LaneSink>) -> Self {
        let slot = Arc::new(Mutex::new(SetpointSlot {
            pending: None,
            running: false,
            stopped: false,
        }));
        let wake = Arc::new(Condvar::new());
        let (done_tx, done_rx) = mpsc::channel();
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
                            let _ = done_tx.send(());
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
            done: Mutex::new(Some(done_rx)),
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
        finish_bounded(&self.handle, &self.done, LANE_SHUTDOWN_GRACE, "sb-setpoint");
    }
}

/// The device lane's queue entry: a due ride reconnect or the start reconnect
/// of one remembered device (#281), and the two steps of a user-initiated pair
/// (F3: its connect and its FTMS control request).
#[derive(Clone)]
enum DeviceJob {
    Ride(ReconnectJob),
    Remembered(RememberedDevice),
    /// The connect of a `pair_device` call (F3, DEV-02): it runs on the device
    /// lane — not on the caller's thread behind the access mutex the poller
    /// and the reconnects share — and answers into the caller's slot.
    Connect {
        device: DeviceId,
        answer: AnswerSlot<Result<Capabilities, PortError>>,
    },
    /// The FTMS control request of a pair (F3), after its connect answered.
    Control {
        answer: AnswerSlot<Result<(), PortError>>,
    },
}

/// Wait at most `grace` for a lane's `done` signal; if the thread finished,
/// join it, otherwise drop the handle (detach) so shutdown never hangs.
fn finish_bounded(
    handle: &Mutex<Option<JoinHandle<()>>>,
    done: &Mutex<Option<Receiver<()>>>,
    grace: Duration,
    name: &str,
) {
    let finished = match done.lock().unwrap_or_else(poisoned).take() {
        Some(receiver) => match receiver.recv_timeout(grace) {
            Ok(()) => true,
            Err(_) => {
                eprintln!("StatsBiker: {name} did not stop within {grace:?}; detaching it");
                false
            }
        },
        None => false,
    };
    let taken = handle.lock().unwrap_or_else(poisoned).take();
    if finished && let Some(handle) = taken {
        let _ = handle.join();
    }
}

struct DeviceLane {
    queue: Arc<Mutex<VecDeque<DeviceJob>>>,
    wake: Arc<(Mutex<()>, Condvar)>,
    stopped: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    handle: Mutex<Option<JoinHandle<()>>>,
    done: Mutex<Option<Receiver<()>>>,
}

impl DeviceLane {
    fn start(access: Arc<TrainerAccess>, sink: Arc<dyn LaneSink>) -> Self {
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        let wake = Arc::new((Mutex::new(()), Condvar::new()));
        let stopped = Arc::new(AtomicBool::new(false));
        let running = Arc::new(AtomicBool::new(false));
        let (done_tx, done_rx) = mpsc::channel();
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
                        let _ = done_tx.send(());
                        return;
                    };
                    let completion = run_device_job(&access, &job);
                    if let Some(completion) = completion {
                        sink.complete(completion);
                    }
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
            done: Mutex::new(Some(done_rx)),
        }
    }

    fn submit(&self, job: DeviceJob) {
        // The wake mutex is the condvar's own lock, and the lane checks the
        // queue **under it** before waiting (see `start`). Ringing the condvar
        // without holding it let a submitter notify into the gap between the
        // lane's empty check and its `wait`: the job stayed in the queue while
        // the lane slept through the whole idle wait (the flake that timed out
        // `wait_io_idle` in `a_ble_busy_refusal_is_shown_on_the_device_line`
        // under llvm-cov). Same lock order as the lane (wake, then queue).
        let _armed = self.wake.0.lock().unwrap_or_else(poisoned);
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
        finish_bounded(&self.handle, &self.done, LANE_SHUTDOWN_GRACE, "sb-device");
    }
}

/// Run one device-lane job against the real port and answer what the session
/// lane must record. `None` for a job whose caller collects its own answer
/// through the slot it posted (the pair connect and its control request, F3).
fn run_device_job(access: &TrainerAccess, job: &DeviceJob) -> Option<IoCompletion> {
    match job {
        DeviceJob::Connect { device, answer } => {
            let connect = access.with(|trainer| trainer.connect(device));
            fill_answer(answer, connect);
            None
        }
        DeviceJob::Control { answer } => {
            let control = access.with(|trainer| trainer.request_control());
            fill_answer(answer, control);
            None
        }
        DeviceJob::Ride(job) => Some(access.with(|trainer| IoCompletion::Reconnect {
            job: job.clone(),
            result: run_reconnect_job(trainer, job),
        })),
        DeviceJob::Remembered(device) => Some(access.with(|trainer| {
            let connect = trainer.connect(&device.id);
            let control = match &connect {
                Ok(capabilities) if device.role == DeviceRole::Control && capabilities.control => {
                    Some(trainer.request_control())
                }
                _ => None,
            };
            IoCompletion::Remembered {
                device: device.clone(),
                connect,
                control,
            }
        })),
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
        if can_reapply && let Some(target) = job.reapply_target {
            reapply = Some(trainer.set_target(target));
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
    poller_done: Mutex<Option<Receiver<()>>>,
    /// The bounded wait of one pair answer in milliseconds: production keeps
    /// [`PAIR_WAIT`], tests lower it to prove the named timeout (F3).
    pair_wait_ms: AtomicU64,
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
            poller_done: Mutex::new(None),
            pair_wait_ms: AtomicU64::new(PAIR_WAIT.as_millis() as u64),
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
        let (done_tx, done_rx) = mpsc::channel();
        let handle = std::thread::Builder::new()
            .name("sb-ble-poll".into())
            .spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    poll_into(&access, &cache, BACKGROUND_POLL_BATCH, true);
                    std::thread::sleep(POLL_INTERVAL);
                }
                let _ = done_tx.send(());
            })
            .expect("the shell spawns its BLE poll thread");
        *self.poller.lock().unwrap_or_else(poisoned) = Some(handle);
        *self.poller_done.lock().unwrap_or_else(poisoned) = Some(done_rx);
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
        self.device.submit(DeviceJob::Ride(job));
    }

    /// Queue the connect of one `pair_device` call on the device lane (F3,
    /// DEV-02) and answer the slot the lane fills: the caller waits at most
    /// [`PAIR_WAIT`] for it and never blocks on the access mutex the poller
    /// and the reconnects share.
    pub fn submit_connect(&self, device: DeviceId) -> AnswerSlot<Result<Capabilities, PortError>> {
        let answer = answer_slot();
        self.device.submit(DeviceJob::Connect {
            device,
            answer: Arc::clone(&answer),
        });
        answer
    }

    /// Queue the FTMS control request of a pair on the device lane (F3).
    pub fn submit_control(&self) -> AnswerSlot<Result<(), PortError>> {
        let answer = answer_slot();
        self.device.submit(DeviceJob::Control {
            answer: Arc::clone(&answer),
        });
        answer
    }

    /// The bounded wait of one pair answer (F3): production keeps
    /// [`PAIR_WAIT`], tests lower it to prove the named timeout.
    pub fn pair_wait(&self) -> Duration {
        Duration::from_millis(self.pair_wait_ms.load(Ordering::SeqCst))
    }

    /// Lower the bounded pair wait (tests prove the timeout without waiting
    /// the production limit; production keeps [`PAIR_WAIT`], the same shape as
    /// the session lane's `set_timeout`).
    pub fn set_pair_wait(&self, wait: Duration) {
        self.pair_wait_ms
            .store(wait.as_millis() as u64, Ordering::SeqCst);
    }

    /// Queue the background start reconnect of one remembered device (#281):
    /// runs on the device lane after the shell is built, in the order queued
    /// (the control device first, see `reconnect_order`).
    pub fn submit_remembered(&self, device: RememberedDevice) {
        self.device.submit(DeviceJob::Remembered(device));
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
        finish_bounded(
            &self.poller,
            &self.poller_done,
            LANE_SHUTDOWN_GRACE,
            "sb-ble-poll",
        );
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
    use sb_domain::{GearLevel, Metric, Millis, SourceId, Watt};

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
        let resistance = GearLevel::new(5).expect("valid gear");

        assert!(trainer.scan(Duration::ZERO).is_err());
        assert!(trainer.connect(&id).is_err());
        assert!(trainer.request_control().is_err());
        assert!(trainer.set_target(watts).is_err());
        assert!(trainer.release().is_err());
        assert!(trainer.set_gear(resistance).is_err());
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
    fn a_submitted_device_job_cannot_slip_past_the_lanes_wake_lock() {
        // The flaw this guards: `DeviceLane::submit` pushed the job and rang
        // the condvar without holding the mutex the lane waits on, so a
        // submitter could notify into the gap between the lane's empty check
        // and its `wait` — the job sat in the queue while the lane slept and
        // `wait_io_idle` ran out its 5 s bound (seen as the flake of
        // `a_ble_busy_refusal_is_shown_on_the_device_line` under llvm-cov).
        // Holding the wake mutex here plays the lane's check-and-wait critical
        // section, so the assertion is deterministic: a submitter that rings
        // the condvar without the lock queues its job during that section and
        // fails the assertion below.
        use std::sync::atomic::AtomicU64;

        #[derive(Default)]
        struct CountingSink {
            enqueued: AtomicU64,
            handled: AtomicU64,
        }

        impl LaneSink for CountingSink {
            fn complete(&self, _completion: IoCompletion) {
                self.enqueued.fetch_add(1, Ordering::SeqCst);
            }

            fn completions_enqueued(&self) -> u64 {
                self.enqueued.load(Ordering::SeqCst)
            }

            fn completions_handled(&self) -> u64 {
                self.handled.load(Ordering::SeqCst)
            }

            fn mark_handled(&self) {
                self.handled.fetch_add(1, Ordering::SeqCst);
            }
        }

        let access = Arc::new(TrainerAccess::new(Box::new(sb_testkit::FakeTrainer::new(
            Capabilities::default(),
        ))));
        let sink = Arc::new(CountingSink::default());
        let lane = DeviceLane::start(access, Arc::clone(&sink) as Arc<dyn LaneSink>);
        let device = RememberedDevice::new(
            DeviceId::new("fake-kickr"),
            "Fake Kickr",
            DeviceRole::Control,
        );

        let submitted = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let armed = lane.wake.0.lock().expect("the wake mutex");
            scope.spawn(|| {
                lane.submit(DeviceJob::Remembered(device));
                submitted.store(true, Ordering::SeqCst);
            });
            // Long enough for a submitter that ignores the wake lock to push
            // and return; a submitter that honours it waits for the release.
            std::thread::sleep(Duration::from_millis(50));
            assert!(
                !submitted.load(Ordering::SeqCst),
                "submit returned while the lane's wake lock was held"
            );
            assert!(
                lane.queue.lock().expect("the lane queue").is_empty(),
                "the job was queued without the lane's wake lock"
            );
            drop(armed);
        });
        assert!(
            submitted.load(Ordering::SeqCst),
            "submit finished after the release"
        );

        // The release woke the lane: the job ran and its completion is out.
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while std::time::Instant::now() < deadline && !lane.is_idle() {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(lane.is_idle(), "the lane ran the submitted job");
        assert_eq!(sink.completions_enqueued(), 1, "one completion per job");
        // The shell's sink marks the completion handled on its session lane.
        sink.mark_handled();
        assert_eq!(sink.completions_handled(), 1);
        lane.shutdown();
    }

    #[test]
    fn the_detached_trainer_reports_the_io_layer_as_the_owner() {
        let mut trainer = DetachedTrainer;
        let id = DeviceId::new("fake-kickr");
        let watts = Watt::new(200).expect("valid watts");
        let resistance = GearLevel::new(5).expect("valid gear");

        assert!(trainer.scan(Duration::ZERO).is_err());
        assert!(trainer.connect(&id).is_err());
        assert!(trainer.request_control().is_err());
        assert!(trainer.set_target(watts).is_err());
        assert!(trainer.release().is_err());
        assert!(trainer.set_gear(resistance).is_err());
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
