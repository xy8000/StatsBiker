//! The lane and tick runtime of the shell (review #280, A2/A3; issue 518):
//! the session owner lane that owns `ShellInner` and runs its named jobs, the
//! completion sink of the I/O lanes, the Android radio sink and the 1 Hz tick
//! thread with its stop/wake pair. `service.rs` holds the `Shell` and the
//! `ShellInner` jobs; every command posts its job and waits on the lane here.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use sb_ipc::ErrorDto;
#[cfg(target_os = "android")]
use sb_ports::OsRadioSignal;

use crate::io::{IoCompletion, LaneSink};
use crate::service::{ShellInner, poisoned};

type LaneJob = Box<dyn FnOnce(&mut ShellInner) + Send>;

pub(super) enum Msg {
    Job { name: &'static str, job: LaneJob },
    Tick,
    Shutdown,
}

/// The job name the lane reports between jobs.
pub(super) const LANE_IDLE: &str = "idle";

/// How long a command waits for its answer from the session lane before it
/// answers a retryable error naming the job that holds the lane (issue 518,
/// the F1 start hang). Every lane job is short by design: store reads and
/// writes and the in-memory session step. Blocking network I/O runs on the
/// sync engine ([`SyncEngine`]), device I/O on the I/O lanes, never here — so
/// a call past this limit is a stuck job, not a slow one.
const LANE_CALL_TIMEOUT: Duration = Duration::from_secs(15);

/// The session owner lane (review #280, A2): one thread owns `ShellInner`;
/// commands post a job and wait for its answer. There is no mutex over state,
/// so no lock can ever be held across an fsync or a device call.
///
/// Every job carries its name and the lane records the one it is running: a
/// call that waits past its limit answers a retryable `ErrorDto` naming the
/// blocking job instead of waiting forever (issue 518).
pub(super) struct Lane {
    tx: Sender<Msg>,
    join: Mutex<Option<JoinHandle<()>>>,
    done: Mutex<Option<Receiver<()>>>,
    /// The job the lane thread runs right now ([`LANE_IDLE`] between jobs);
    /// a job that panics leaves its name here so the dead lane is named too.
    current: Arc<Mutex<&'static str>>,
    /// The wait of one call in milliseconds: production keeps
    /// [`LANE_CALL_TIMEOUT`], tests lower it to prove the timeout.
    timeout_ms: AtomicU64,
}

impl Lane {
    pub(super) fn new(
        tx: Sender<Msg>,
        join: JoinHandle<()>,
        done: Receiver<()>,
        current: Arc<Mutex<&'static str>>,
    ) -> Self {
        Self {
            tx,
            join: Mutex::new(Some(join)),
            done: Mutex::new(Some(done)),
            current,
            timeout_ms: AtomicU64::new(LANE_CALL_TIMEOUT.as_millis() as u64),
        }
    }

    /// Post one named job and wait at most the lane's call limit for its
    /// answer. A timeout answers a retryable error naming the job that holds
    /// the lane; a dead lane answers a non-retryable error naming the job it
    /// last ran (issue 518).
    pub(super) fn call<T: Send + 'static>(
        &self,
        name: &'static str,
        job: impl FnOnce(&mut ShellInner) -> T + Send + 'static,
    ) -> Result<T, ErrorDto> {
        let (reply_tx, reply_rx) = mpsc::channel();
        let posted = self.tx.send(Msg::Job {
            name,
            job: Box::new(move |inner| {
                let _ = reply_tx.send(job(inner));
            }),
        });
        if posted.is_err() {
            return Err(self.stopped_error(name));
        }
        let wait = Duration::from_millis(self.timeout_ms.load(Ordering::SeqCst));
        match reply_rx.recv_timeout(wait) {
            Ok(answer) => Ok(answer),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(self.stalled_error(name, wait)),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(self.stopped_error(name)),
        }
    }

    /// The job the lane thread is running right now ([`LANE_IDLE`] between
    /// jobs), or the one that stopped it (diagnostics, tests).
    pub(super) fn current_job(&self) -> &'static str {
        *self.current.lock().unwrap_or_else(poisoned)
    }

    /// Lower or raise the wait of one call (tests prove the timeout without
    /// waiting the production limit; production keeps [`LANE_CALL_TIMEOUT`]).
    #[cfg(test)]
    pub(super) fn set_timeout(&self, timeout: Duration) {
        self.timeout_ms
            .store(timeout.as_millis() as u64, Ordering::SeqCst);
    }

    /// A call that waited `wait` without an answer names the job holding the
    /// lane (issue 518): retryable — the lane is busy, not broken.
    fn stalled_error(&self, name: &'static str, wait: Duration) -> ErrorDto {
        let running = self.current_job();
        let message = format!(
            "the session lane did not answer within {} ms: job '{running}' is blocking it (call '{name}')",
            wait.as_millis()
        );
        sb_ports::record_failure(
            sb_ports::FailureRecord::new(
                sb_ports::FailureScope::Command,
                sb_ports::FailureOperation::Run,
                sb_ports::ERROR_CLASS_LANE_STALLED,
            )
            .detail(&message)
            .command(name),
        );
        eprintln!("StatsBiker: {message}");
        ErrorDto {
            message,
            retryable: true,
            reason: None,
            copy_key: None,
        }
    }

    /// The lane thread is gone: a job panicked or the shell shut down. The
    /// error names the job the lane last ran — the one that died.
    fn stopped_error(&self, name: &'static str) -> ErrorDto {
        let running = self.current_job();
        let message =
            format!("the session lane stopped while running job '{running}' (call '{name}')");
        sb_ports::record_failure(
            sb_ports::FailureRecord::new(
                sb_ports::FailureScope::Command,
                sb_ports::FailureOperation::Run,
                sb_ports::ERROR_CLASS_LANE_STOPPED,
            )
            .detail(&message)
            .command(name),
        );
        ErrorDto {
            reason: None,
            copy_key: None,
            message,
            retryable: false,
        }
    }

    fn post_tick(&self) {
        let _ = self.tx.send(Msg::Tick);
    }

    pub(super) fn shutdown(&self) {
        let _ = self.tx.send(Msg::Shutdown);
        finish_thread(
            &self.join,
            &self.done,
            Duration::from_millis(1_000),
            "sb-session",
        );
    }
}

impl Drop for Lane {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Shutdown);
        finish_thread(
            &self.join,
            &self.done,
            Duration::from_millis(1_000),
            "sb-session",
        );
    }
}

/// The shell's receiver of committed remote cluster applies (issue 692): the
/// cluster link thread calls it after the store transaction; the sink posts a
/// plain job to the session lane so the link thread never waits on the shell.
pub(super) struct LaneClusterApplySink {
    pub(super) lane: std::sync::Weak<Lane>,
}

impl sb_ports::ClusterApplySink for LaneClusterApplySink {
    fn applied(&self, kinds: &[sb_ports::EntityKind]) {
        let Some(lane) = self.lane.upgrade() else {
            return;
        };
        let kinds = kinds.to_vec();
        let _ = lane.tx.send(Msg::Job {
            name: "cluster apply",
            job: Box::new(move |inner: &mut ShellInner| {
                inner.apply_cluster_change(&kinds);
            }),
        });
    }
}

/// CLU-16 (issue 734): the shell's receiver of routed commands accepted at
/// this member's owner door; the sink posts a plain job to the session lane so
/// the cluster lane thread never waits on the shell.
pub(super) struct LaneClusterCommandSink {
    pub(super) lane: std::sync::Weak<Lane>,
}

impl sb_ports::ClusterCommandSink for LaneClusterCommandSink {
    fn command(&self, command: &sb_ports::SessionCommand, fence: u64) {
        let Some(lane) = self.lane.upgrade() else {
            return;
        };
        let command = command.clone();
        let _ = lane.tx.send(Msg::Job {
            name: "cluster command",
            job: Box::new(move |inner: &mut ShellInner| {
                inner.apply_cluster_command(&command, fence);
            }),
        });
    }
}

/// The shell's receiver of the Android radio signals (BE-104, PLT-22): the
/// Kotlin `Radio` object reports the Bluetooth state changes and the
/// activity's stop/resume over JNI, the adapter bridge calls this sink, and
/// the sink posts the signal to the session lane as a plain job so the
/// Android main thread never blocks on the ride. A signal that arrives after
/// the shell shut its lane down is dropped.
#[cfg(target_os = "android")]
pub(super) struct LaneRadioSink {
    pub(super) lane: std::sync::Weak<Lane>,
}

#[cfg(target_os = "android")]
impl sb_ports::RadioSignalSink for LaneRadioSink {
    fn forward(&self, signal: OsRadioSignal) {
        let Some(lane) = self.lane.upgrade() else {
            return;
        };
        let _ = lane.tx.send(Msg::Job {
            name: "os radio signal",
            job: Box::new(move |inner: &mut ShellInner| {
                inner.os_radio_signal(signal);
            }),
        });
    }
}

/// The sink of the notification action receiver (PLT-22, issue #699): the
/// Kotlin `RideActionReceiver` reports a pressed action over JNI, the bridge
/// maps the word and forwards it here, and this posts the job to the session
/// lane — the Android thread never waits for a ride.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(super) struct LaneNotificationActionSink {
    pub(super) lane: std::sync::Weak<Lane>,
}

#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
impl sb_ports::NotificationActionSink for LaneNotificationActionSink {
    fn forward(&self, action: sb_ports::NotificationAction) {
        let Some(lane) = self.lane.upgrade() else {
            return;
        };
        let _ = lane.tx.send(Msg::Job {
            name: "notification action",
            job: Box::new(move |inner: &mut ShellInner| {
                let _ = inner.notification_action(action);
            }),
        });
    }
}

/// Wait at most `grace` for a thread's `done` signal; join it when it
/// finished, drop the handle (detach) when the grace ran out (#281).
pub(super) fn finish_thread(
    join: &Mutex<Option<JoinHandle<()>>>,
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
        None => join
            .lock()
            .unwrap_or_else(poisoned)
            .as_ref()
            .is_some_and(JoinHandle::is_finished),
    };
    let taken = join.lock().unwrap_or_else(poisoned).take();
    if finished && let Some(handle) = taken {
        let _ = handle.join();
    }
}

pub(super) fn lane_loop(
    rx: Receiver<Msg>,
    mut inner: ShellInner,
    done_tx: Sender<()>,
    current: Arc<Mutex<&'static str>>,
) {
    while let Ok(msg) = rx.recv() {
        match msg {
            Msg::Job { name, job } => {
                *current.lock().unwrap_or_else(poisoned) = name;
                let _scope = sb_ports::enter_command(name);
                job(&mut inner);
                // Issue 692: a job that grew this device's own replication
                // chain wakes the cluster service's pump at once.
                inner.wake_cluster_on_local_change();
                drop(_scope);
                *current.lock().unwrap_or_else(poisoned) = LANE_IDLE;
            }
            Msg::Tick => {
                *current.lock().unwrap_or_else(poisoned) = "tick";
                let _scope = sb_ports::enter_command("tick");
                inner.tick_message();
                drop(_scope);
                *current.lock().unwrap_or_else(poisoned) = LANE_IDLE;
            }
            Msg::Shutdown => break,
        }
    }
    let _ = done_tx.send(());
}

/// The completion sink of the I/O lanes: turns one finished lane call into a
/// session-lane job and counts it for the test driver's idle wait.
pub(super) struct SinkImpl {
    pub(super) tx: Sender<Msg>,
    pub(super) enqueued: Arc<AtomicU64>,
    pub(super) handled: Arc<AtomicU64>,
}

impl LaneSink for SinkImpl {
    fn complete(&self, completion: IoCompletion) {
        self.enqueued.fetch_add(1, Ordering::SeqCst);
        let tx = self.tx.clone();
        let handled = Arc::clone(&self.handled);
        let name = match &completion {
            IoCompletion::Target { .. } => "io target write",
            IoCompletion::CommandTarget { .. } => "io command target write",
            IoCompletion::Reconnect { .. } => "io reconnect",
            IoCompletion::Remembered { .. } => "io remembered connect",
        };
        let job: LaneJob = Box::new(move |inner: &mut ShellInner| {
            inner.apply_io_completion(completion);
            handled.fetch_add(1, Ordering::SeqCst);
        });
        let _ = tx.send(Msg::Job { name, job });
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

/// The handle of the running tick timer thread plus its stop/wake pair.
pub(super) struct TickHandle {
    pub(super) stop: Arc<AtomicBool>,
    pub(super) wake: Arc<(Mutex<()>, Condvar)>,
    pub(super) handle: JoinHandle<()>,
    pub(super) done: Receiver<()>,
}

/// The 1 Hz timer (review #280, A3): holds no state, posts `Msg::Tick` to the
/// session lane and is woken by `resume` so it re-plans its next wake.
pub(super) struct TickControl {
    period: Duration,
    current: Mutex<Option<TickHandle>>,
}

/// How long shutdown waits for the tick thread before detaching it (#281).
const TICK_SHUTDOWN_GRACE: Duration = Duration::from_millis(1_000);

impl TickControl {
    pub(super) fn new(period: Duration) -> Self {
        Self {
            period,
            current: Mutex::new(None),
        }
    }

    pub(super) fn start(&self, lane: Arc<Lane>) {
        if let Some(previous) = self.current.lock().unwrap_or_else(poisoned).take() {
            stop_tick(previous, TICK_SHUTDOWN_GRACE);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let wake = Arc::new((Mutex::new(()), Condvar::new()));
        let stop_in_thread = Arc::clone(&stop);
        let wake_in_thread = Arc::clone(&wake);
        let (done_tx, done_rx) = mpsc::channel();
        let period = self.period;
        let handle = std::thread::Builder::new()
            .name("sb-tick".into())
            .spawn(move || tick_loop(lane, stop_in_thread, wake_in_thread, period, done_tx))
            .expect("the shell spawns its 1 Hz tick thread");
        *self.current.lock().unwrap_or_else(poisoned) = Some(TickHandle {
            stop,
            wake,
            handle,
            done: done_rx,
        });
    }

    pub(super) fn signal_stop(&self) {
        if let Some(handle) = self.current.lock().unwrap_or_else(poisoned).as_ref() {
            handle.stop.store(true, Ordering::SeqCst);
            handle.wake.1.notify_all();
        }
    }

    pub(super) fn signal_wake(&self) {
        if let Some(handle) = self.current.lock().unwrap_or_else(poisoned).as_ref() {
            handle.wake.1.notify_all();
        }
    }

    pub(super) fn is_running(&self) -> bool {
        self.current
            .lock()
            .unwrap_or_else(poisoned)
            .as_ref()
            .is_some_and(|handle| !handle.handle.is_finished())
    }

    pub(super) fn shutdown(&self) {
        if let Some(handle) = self.current.lock().unwrap_or_else(poisoned).take() {
            stop_tick(handle, TICK_SHUTDOWN_GRACE);
        }
    }
}

/// Signal the tick thread to stop and wait at most `grace`; past the grace
/// the thread is detached so closing the window never hangs (#281).
pub(super) fn stop_tick(handle: TickHandle, grace: Duration) {
    handle.stop.store(true, Ordering::SeqCst);
    handle.wake.1.notify_all();
    let TickHandle {
        handle: thread,
        done,
        ..
    } = handle;
    match done.recv_timeout(grace) {
        Ok(()) => {
            let _ = thread.join();
        }
        Err(_) => {
            eprintln!("StatsBiker: sb-tick did not stop within {grace:?}; detaching it");
            drop(thread);
        }
    }
}

impl Drop for TickControl {
    fn drop(&mut self) {
        let handle = self.current.get_mut().unwrap_or_else(poisoned).take();
        if let Some(handle) = handle {
            stop_tick(handle, TICK_SHUTDOWN_GRACE);
        }
    }
}

fn tick_loop(
    lane: Arc<Lane>,
    stop: Arc<AtomicBool>,
    wake: Arc<(Mutex<()>, Condvar)>,
    period: Duration,
    done_tx: Sender<()>,
) {
    loop {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let wait = match lane.call("tick wait", move |inner| {
            if inner.ride_active {
                Some(inner.next_tick_wait(period))
            } else if inner.host.remembered_work_pending() {
                // Standing: a remembered device has not settled yet (DEV-11,
                // device report F1), so the loop keeps its period to run the
                // due at-rest retries.
                Some(period)
            } else {
                None
            }
        }) {
            Ok(wait) => wait,
            // Another job holds the lane (#518): retry at the ride's period
            // instead of posting ticks at a lane that cannot answer.
            Err(_) => Some(period),
        };
        let Some(wait) = wait else {
            break;
        };
        {
            let guard = wake.0.lock().unwrap_or_else(poisoned);
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let (guard, timed_out) = wake.1.wait_timeout(guard, wait).unwrap_or_else(poisoned);
            let stopped = stop.load(Ordering::SeqCst);
            drop(guard);
            if stopped {
                break;
            }
            if !timed_out.timed_out() && !wait.is_zero() {
                continue;
            }
        }
        lane.post_tick();
    }
    let _ = done_tx.send(());
}
