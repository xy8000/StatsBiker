//! The flow command surface behind the Tauri commands (BE-06, PLT-15, NFR-31,
//! NFR-09, LIVE-12, WKT-19, WKT-22, WKT-23).
//!
//! This is the service layer the commands forward to. It owns the runtime
//! (trainer, log, clock, library), the [`SessionHost`] of BE-04 and the
//! athlete settings of BE-01, and it is compiled without the `shell` feature
//! so the whole flow runs in `tests/flow_commands.rs` against `sb-adapter-sim`
//! and a temporary data dir — no webview and no radio.
//!
//! Every command is a thin forwarder in `commands.rs`, and this module holds
//! no domain arithmetic and no copy: targets, zones, durations, FTP scaling
//! and error wording come from `sb-domain`, `sb-app` and `sb-ipc`.
//!
//! # The 1 Hz tick thread
//!
//! While a ride runs one thread wakes once per [`TICK_PERIOD`], calls
//! `tick()` (the lead-in clock) and `pump(1)` (one durable transaction per
//! tick, NFR-02) and publishes the resulting snapshot. `session_state` reads
//! that published snapshot only, so a poll never blocks on the trainer. The
//! thread stops when the ride finishes, when the shell is shut down and when
//! the last [`Shell`] handle drops (app exit).
//!
//! The 1 Hz rhythm is shortened to the end of a resume lead-in: `resume` wakes
//! the thread, which then plans its next wake on the lead-in end, so the ride
//! clock restarts exactly 5 000 ms after `Continue` instead of up to a second
//! later on the phase of a former tick (LIVE-12, 2026-12-20).

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sb_adapter_export::connection_log::ConnectionLogFormat;
use sb_app::{
    AppError, ConnectionLogExportFormat, DeviceEntry, DeviceMemory, HistoryQuery, Paired,
    PreRideView, SessionHost, SessionPorts, SessionSettings, SessionState, Settings, planned_from,
    preselect_workout, reconnect_order, record_last_ridden,
};
use sb_domain::{
    CalendarDate, ControlMode, DeviceId, DeviceRole, ExportFormat, Metric, NoticeAction, RideId,
    SourcePriority, summarize_ride,
};
use sb_ipc::{
    AthleteSettingsDto, ConnectionLogExportDto, ConnectionLogPreviewDto, DeleteRideResultDto,
    DeviceLineDto, DeviceReadingsDto, DevicesDto, DuplicateCandidateDto, ErrorDto,
    EstimateMaxHrDto, ExportFormatDto, ExportPreviewDto, ExportResultDto, HistoryDto,
    HistoryQueryDto, HomeDto, MergeResultDto, MergeRidesDto, PairedDto, PreRideContext, PreRideDto,
    RetentionPolicyDto, RetentionPreviewDto, RetentionStateDto, SaveAthleteNameDto, SaveMaxHrDto,
    SaveSettingsDto, ScanResultDto, SessionStateDto, SummaryDto, WorkoutLibraryDto,
    athlete_settings_dto, connection_log_export_dto, connection_log_preview_dto,
    delete_ride_result_dto, device_entry_line, device_readings_dto, devices_dto,
    duplicate_candidates_dto, export_preview_dto, export_result_dto, history_dto, library_dto,
    merge_result_dto, planned_entry_dto, pre_ride_dto, retention_preview_dto, retention_state_dto,
    ride_detail_dto, scan_result_dto, session_state, summary_dto,
};
use sb_ports::{
    AthleteSettings, HistoryRange, HistorySort, HostCapabilities, PortError, RideLogPort,
    ScanCancel,
};

use crate::clock::{local_date, local_stamp};
use crate::wire::{Runtime, wire};

/// The production tick period: 1 Hz (NFR-09, plan §2.4).
pub const TICK_PERIOD: Duration = Duration::from_secs(1);

/// One sample per tick: the use case's unit-of-work boundary, one transaction
/// per second (NFR-02).
const SAMPLES_PER_TICK: usize = 1;

/// The last ride that finished, kept so both `finish_ride` (a second tap
/// returns the same finalisation, DATA-02) and `ride_summary` recompute its
/// summary from the raw record (DATA-06). Only the ride id and the
/// finalisation state live here: the executed plan, stats, zones, interval
/// rows and graph all come from the stored record (BE-33), never from a plan
/// carried in shell memory.
struct FinishedRide {
    ride: RideId,
    finalised: bool,
}

struct ShellInner {
    runtime: Runtime,
    host: SessionHost,
    settings: AthleteSettings,
    /// The operator's per-metric source priority (DEV-04, BE-16), read from
    /// the store at start and kept beside the host's copy.
    source_priority: SourcePriority,
    paired: Option<Paired>,
    /// True from a successful `go` until `finish_ride`: the tick thread ticks
    /// only while it is true.
    ride_active: bool,
    last_finished: Option<FinishedRide>,
}

/// The service the command surface forwards to. Cheap to clone: every method
/// goes through one mutex over the owned host, the settings and the runtime.
#[derive(Clone)]
pub struct Shell {
    inner: Arc<Mutex<ShellInner>>,
    /// The latest snapshot, published by the commands and the tick thread.
    /// `session_state` returns a clone of this and never touches the trainer.
    published: Arc<Mutex<SessionStateDto>>,
    tick: Arc<TickControl>,
    /// The cancel handle of the manual scan in flight (ISSUE-235). It lives
    /// outside `ShellInner` on purpose: `scan_devices` drops the inner lock
    /// for the whole window (ISSUE-247), and `stop_scan` must reach the
    /// waiting scan without that lock.
    scan_cancel: ScanCancel,
    /// At most one manual scan window at a time (ISSUE-247): a second
    /// `scan_devices` would reset the one cancel handle and queue behind the
    /// first on the worker, so it answers a retryable error instead.
    scan_slot: Arc<ScanSlot>,
}

/// One-bit gate for the manual scan window (ISSUE-247).
struct ScanSlot(AtomicBool);

impl ScanSlot {
    fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    fn acquire(self: &Arc<Self>) -> Option<ScanClaim> {
        self.0
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| ScanClaim(Arc::clone(self)))
    }
}

/// Frees the scan slot when the window ends — on every return path.
struct ScanClaim(Arc<ScanSlot>);

impl Drop for ScanClaim {
    fn drop(&mut self) {
        self.0.0.store(false, Ordering::SeqCst);
    }
}

/// The handle of the running tick thread plus its stop/wake pair.
struct TickHandle {
    stop: Arc<AtomicBool>,
    wake: Arc<(Mutex<()>, Condvar)>,
    handle: JoinHandle<()>,
}

/// At most one tick thread at a time. `start` stops and joins a previous
/// thread before spawning a new one; `signal_stop` only wakes it (the caller
/// may hold the inner lock, so it must never join there).
struct TickControl {
    period: Duration,
    current: Mutex<Option<TickHandle>>,
}

impl TickControl {
    fn new(period: Duration) -> Self {
        Self {
            period,
            current: Mutex::new(None),
        }
    }

    fn start(&self, inner: Weak<Mutex<ShellInner>>, published: Arc<Mutex<SessionStateDto>>) {
        // Stop a previous thread first; the caller holds no inner lock here,
        // so joining it cannot deadlock.
        if let Some(previous) = self.current.lock().unwrap_or_else(poisoned).take() {
            previous.stop.store(true, Ordering::SeqCst);
            previous.wake.1.notify_all();
            let _ = previous.handle.join();
        }
        let stop = Arc::new(AtomicBool::new(false));
        let wake = Arc::new((Mutex::new(()), Condvar::new()));
        let stop_in_thread = Arc::clone(&stop);
        let wake_in_thread = Arc::clone(&wake);
        let period = self.period;
        let handle = std::thread::Builder::new()
            .name("sb-tick".into())
            .spawn(move || tick_loop(inner, published, stop_in_thread, wake_in_thread, period))
            .expect("the shell spawns its 1 Hz tick thread");
        *self.current.lock().unwrap_or_else(poisoned) = Some(TickHandle { stop, wake, handle });
    }

    /// Wake the thread so it leaves its loop; never blocks.
    fn signal_stop(&self) {
        if let Some(handle) = self.current.lock().unwrap_or_else(poisoned).as_ref() {
            handle.stop.store(true, Ordering::SeqCst);
            handle.wake.1.notify_all();
        }
    }

    /// Wake the thread so it re-plans its next wake without ticking in
    /// between (`resume` starts a lead-in whose end is the next tick). Never
    /// blocks and a no-op without a running thread.
    fn signal_wake(&self) {
        if let Some(handle) = self.current.lock().unwrap_or_else(poisoned).as_ref() {
            handle.wake.1.notify_all();
        }
    }

    fn is_running(&self) -> bool {
        self.current
            .lock()
            .unwrap_or_else(poisoned)
            .as_ref()
            .is_some_and(|handle| !handle.handle.is_finished())
    }

    fn shutdown(&self) {
        if let Some(handle) = self.current.lock().unwrap_or_else(poisoned).take() {
            handle.stop.store(true, Ordering::SeqCst);
            handle.wake.1.notify_all();
            let _ = handle.handle.join();
        }
    }
}

impl Drop for TickControl {
    fn drop(&mut self) {
        let handle = self.current.get_mut().unwrap_or_else(poisoned).take();
        if let Some(handle) = handle {
            handle.stop.store(true, Ordering::SeqCst);
            handle.wake.1.notify_all();
            let _ = handle.handle.join();
        }
    }
}

fn poisoned<T>(error: std::sync::PoisonError<T>) -> T {
    error.into_inner()
}

fn to_error(error: &AppError) -> ErrorDto {
    ErrorDto::from(error)
}

fn message_error(message: impl Into<String>) -> ErrorDto {
    ErrorDto {
        message: message.into(),
        retryable: false,
    }
}

fn port_error(error: PortError) -> ErrorDto {
    ErrorDto::from(&AppError::Port(error))
}

/// Borrow the three ports of one session call out of the runtime.
fn session_ports(runtime: &mut Runtime) -> SessionPorts<'_> {
    let Runtime {
        clock,
        log,
        trainer,
        ..
    } = runtime;
    SessionPorts::new(trainer.as_mut(), log, &**clock)
}

fn session_settings(settings: &AthleteSettings, priority: &SourcePriority) -> SessionSettings {
    // Every new ride starts at 100 % of the base FTP (operator rule
    // 2026-12-20): the stored `settings.start_scale_n` column is kept for the
    // historical ride records and is never read for a new ride.
    SessionSettings::new(settings.ftp_w)
        .with_control_mode(settings.control_mode)
        .with_audio_notice(settings.audio_categories.notice)
        .with_source_priority(priority.clone())
        .with_max_hr(settings.max_hr)
}

impl ShellInner {
    /// The local calendar date of "today" from the injected clock (WKT-20,
    /// §8.10, BE-24): the shell is the edge that reads the wall clock and the
    /// machine's timezone, every use case receives the date it compares with.
    fn today(&self) -> Result<CalendarDate, ErrorDto> {
        local_date(self.runtime.clock.epoch_millis())
            .ok_or_else(|| message_error("the system clock is outside the calendar range"))
    }

    /// Recompute the §8.6/§8.10 pre-selection from the planned list and the
    /// last workout ridden (WKT-20, BE-24): today's first available entry,
    /// else the last workout ridden, else the first template of the library.
    fn refresh_preselection(&mut self, today: &CalendarDate) -> Result<(), ErrorDto> {
        let preselected = preselect_workout(&self.runtime.log, &self.runtime.library, today)
            .map_err(|error| to_error(&error))?;
        self.host.set_preselection(preselected);
        Ok(())
    }

    /// Remember a connected device with the role it holds right now (DEV-11,
    /// BE-17): called after a pairing, a sensor connect or an accepted role
    /// assignment, so the last successful role assignment is the one stored.
    fn remember(&mut self, entry: &DeviceEntry) -> Result<(), AppError> {
        let mut memory = DeviceMemory::new(&mut self.runtime.log);
        memory.remember(entry)
    }

    /// Sync the port's linked devices into the registry before a device read
    /// (HR-Tracker #236, B1): a strap that is taken off stops its notification
    /// stream without a ride poll noticing it, so `devices_state`,
    /// `home_state`, `pre_ride_check` and the `pair_device` answer ask the
    /// port which links it still holds and mark a gone sensor `lost`.
    fn refresh_linked_devices(&mut self) {
        let ShellInner { runtime, host, .. } = self;
        let at_epoch_ms = runtime.clock.epoch_millis() as i64;
        host.sync_linked_devices(runtime.trainer.as_mut(), at_epoch_ms);
    }

    /// One row per device the registry holds (DEV-05, BE-15): its role, its
    /// state from the domain's single state machine and the capabilities it
    /// reported at connect (DEV-01, BE-14: read-only labelling, missing
    /// characteristics and the labelled reason). The home screen, the
    /// pre-ride check and the session snapshot all render these lines.
    fn device_lines(&self) -> Vec<DeviceLineDto> {
        self.host
            .devices()
            .entries()
            .iter()
            .map(device_entry_line)
            .collect()
    }

    /// The shared devices read (BE-48, BE-50, RC-08): the `sb-app`
    /// [`sb_app::DevicesState`] use case — the registry rows with kind and
    /// signal word, the four fixed priority rows, the four resolved-source
    /// rows and the host capability probe's answer read per call — mapped onto
    /// the wire by `sb-ipc`.
    fn devices_dto(&self) -> DevicesDto {
        let state = self.host.devices_state(self.runtime.probe.as_ref());
        devices_dto(&state, std::env::consts::OS)
    }

    fn pre_ride_dto(&self, view: &PreRideView) -> PreRideDto {
        pre_ride_dto(
            view,
            PreRideContext {
                control_mode: self.settings.control_mode.as_str(),
                devices: self.device_lines(),
                ftp_is_default: self.settings.ftp_is_default,
            },
        )
    }

    /// Replace the host with a fresh one over the current settings and the
    /// same pre-selection. The host owns its settings and keeps its state
    /// after a finish, so the shell rebuilds it to return to `Idle` — or to
    /// re-price a `Selected` plan after a settings write.
    fn rebuild_host(&mut self) {
        let preselection = self.host.preselect_id();
        let selected_plan = match self.host.state() {
            SessionState::Selected => self.host.current_plan().cloned(),
            _ => None,
        };
        let devices = self.host.devices().clone();
        // BE-27: an unfinished ride the store recovered survives the rebuild
        // (a settings write or a finish must not drop the Resume offer).
        let recovered = self.host.unfinished_ride().cloned();
        let mut host = SessionHost::new(
            self.runtime.library.clone(),
            session_settings(&self.settings, &self.source_priority),
        )
        .with_preselection(preselection)
        .with_devices(devices)
        .with_unfinished_ride(recovered);
        if let Some(paired) = &self.paired {
            // Preserve the paired trainer's capabilities across the rebuild
            // (DEV-01, BE-14): a read-only trainer stays record-only.
            host.set_trainer_capabilities(&paired.capabilities);
        } else {
            // No device is connected (DEV-05, BE-15): the fresh host starts
            // record-only rather than assuming a trainer.
            host.set_no_device();
        }
        if let Some(plan) = selected_plan {
            if host.choose(plan.workout_id.as_str()).is_ok() {
                if let Some(repeats) = plan.repeat_count {
                    let _ = host.set_repeats(repeats);
                }
            }
        }
        self.host = host;
    }

    /// How long the tick loop may sleep before its next tick: the regular
    /// `period`, shortened to the end of a running resume lead-in so the
    /// lead-in clears exactly 5 000 ms after `Continue` (LIVE-12, 2026-12-20).
    /// While the lead-in runs the loop keeps its 1 Hz rhythm and only the last
    /// wait before the end is shortened (`min(period, remaining)`), so sample
    /// recording during the lead-in is unchanged.
    fn next_tick_wait(&mut self, period: Duration) -> Duration {
        let Self { runtime, host, .. } = self;
        match host.lead_in_remaining_ms(&*runtime.clock) {
            Some(remaining) => period.min(Duration::from_millis(remaining.max(0) as u64)),
            None => period,
        }
    }

    /// The code of one tick: advance the lead-in clock and record at most one
    /// sample in one transaction (NFR-02), then snapshot the ride. Errors of
    /// the device are not fatal to the tick — the snapshot still publishes and
    /// the next tick retries.
    fn one_tick(&mut self) -> SessionStateDto {
        let Self { runtime, host, .. } = self;
        let mut ports = session_ports(runtime);
        let _ = host.tick(&mut ports);
        let _ = host.pump(&mut ports, SAMPLES_PER_TICK);
        session_state(&host.snapshot(&mut ports))
    }

    /// Read the stored record of a finished ride and recompute its summary
    /// from the raw values (DATA-06); nothing derived is stored anywhere.
    fn summary_of(&self, finished: &FinishedRide) -> Result<SummaryDto, AppError> {
        let record = self
            .runtime
            .log
            .read_record(&finished.ride)?
            .ok_or_else(|| {
                AppError::Port(PortError::Store(format!(
                    "ride {} is not stored",
                    finished.ride.as_str()
                )))
            })?;
        // The record carries the snapshot of the executed plan written at
        // Start (BE-29, BE-33) and `summarize_ride` reads it first: the
        // summary — stats, zones, interval rows, workout name and graph — comes
        // from the stored record alone, with no plan carried in memory.
        let summary = summarize_ride(&record, None, finished.finalised);
        Ok(summary_dto(&summary))
    }

    /// Apply the validated settings write in one transaction per changed
    /// field (NFR-33) and re-price a selected workout. The start scale is no
    /// longer a setting (operator rule 2026-12-20): a new ride always starts
    /// at 100 %.
    fn apply_settings(
        &mut self,
        ftp: Option<sb_domain::Watt>,
    ) -> Result<AthleteSettings, AppError> {
        let mut stored = self.settings.clone();
        {
            let mut usecase = Settings::new(&mut self.runtime.log);
            if let Some(ftp) = ftp {
                stored = usecase.set_ftp(ftp)?;
            }
        }
        self.settings = stored.clone();
        if self.host.state() != SessionState::Running {
            self.rebuild_host();
        }
        Ok(stored)
    }

    /// Persist one athlete-settings write through the use case (the max-HR
    /// BE-39 setters, the athlete name) and apply it to the host unless a
    /// ride is running: a running ride keeps the header snapshot it wrote at
    /// Start (ANA-10), while the next ride (and the pre-ride check) sees the
    /// new value. Answers the rebuilt [`AthleteSettingsDto`] read model.
    fn write_athlete_settings(
        &mut self,
        write: impl FnOnce(&mut Settings<'_>) -> Result<AthleteSettings, AppError>,
    ) -> Result<AthleteSettingsDto, ErrorDto> {
        let stored = {
            let mut usecase = Settings::new(&mut self.runtime.log);
            write(&mut usecase).map_err(|error| to_error(&error))?
        };
        self.settings = stored;
        if self.host.state() != SessionState::Running {
            self.rebuild_host();
        }
        let view = {
            let usecase = Settings::new(&mut self.runtime.log);
            usecase
                .athlete_settings()
                .map_err(|error| to_error(&error))?
        };
        Ok(athlete_settings_dto(&view))
    }
}

impl Shell {
    /// Open the shell at `data_dir`: the one SQLite database under it holds
    /// the settings and every ride (BE-01, BE-03, Q20/ADR-0007). The settings
    /// are read at start and the host is built from them.
    pub fn open(data_dir: impl AsRef<Path>) -> Result<Self, ErrorDto> {
        let runtime = wire(data_dir).map_err(port_error)?;
        Self::from_runtime(runtime, TICK_PERIOD)
    }

    /// Build the shell over an already wired runtime with an explicit tick
    /// period. Tests use this to drive a manual clock and a sub-second tick
    /// without waiting on wall-clock seconds.
    pub fn from_runtime(mut runtime: Runtime, tick_period: Duration) -> Result<Self, ErrorDto> {
        let settings = {
            let usecase = Settings::new(&mut runtime.log);
            usecase.load().map_err(|error| to_error(&error))?
        };
        let source_priority = {
            let usecase = Settings::new(&mut runtime.log);
            usecase
                .load_source_priority()
                .map_err(|error| to_error(&error))?
        };
        let remembered = {
            let memory = DeviceMemory::new(&mut runtime.log);
            memory.load().map_err(|error| to_error(&error))?
        };
        let mut host = SessionHost::new(
            runtime.library.clone(),
            session_settings(&settings, &source_priority),
        );
        // No device has connected yet (DEV-05, BE-15): until a remembered
        // device reconnects below or `pair_trainer`/`connect_device` adds
        // one, GO starts a record-only ride.
        host.set_no_device();

        // WKT-20, §8.6: the chooser opens on today's first planned entry, else
        // the last workout ridden, else the first template — read from the
        // store before the first tap (BE-24).
        let today = local_date(runtime.clock.epoch_millis())
            .ok_or_else(|| message_error("the system clock is outside the calendar range"))?;
        let preselected = preselect_workout(&runtime.log, &runtime.library, &today)
            .map_err(|error| to_error(&error))?;
        host.set_preselection(preselected);

        // DEV-11 (BE-17): reconnect the remembered devices at app start,
        // before the first tap, so they are `ready` rather than `scanning`
        // and the home/pre-ride DTOs carry their states. A device that does
        // not answer stays listed as `lost`; the shell still opens.
        let mut paired: Option<Paired> = None;
        for device in reconnect_order(remembered) {
            let outcome = {
                let mut ports = session_ports(&mut runtime);
                host.reconnect_remembered(&mut ports, &device)
            };
            if let Ok(entry) = outcome {
                if paired.is_none() && entry.role == DeviceRole::Control {
                    paired = Some(Paired {
                        device: entry.id.clone(),
                        capabilities: entry.capabilities,
                        control: entry.capabilities.control,
                    });
                }
            }
        }
        // DATA-01 (BE-27): a ride a crash or kill left unfinished is recovered
        // before the first frame. Recovery reads the ride's last committed
        // batch, records the silence to the restart as an `app_restart` gap
        // and keeps the ride offered as `unfinishedRideId` until the athlete
        // resumes it or starts fresh. Opening twice writes nothing twice.
        {
            let mut ports = session_ports(&mut runtime);
            host.recover(&mut ports).map_err(|error| to_error(&error))?;
        }
        let initial = {
            let mut ports = session_ports(&mut runtime);
            session_state(&host.snapshot(&mut ports))
        };
        Ok(Self {
            inner: Arc::new(Mutex::new(ShellInner {
                runtime,
                host,
                settings,
                source_priority,
                paired,
                ride_active: false,
                last_finished: None,
            })),
            published: Arc::new(Mutex::new(initial)),
            tick: Arc::new(TickControl::new(tick_period)),
            scan_cancel: ScanCancel::new(),
            scan_slot: Arc::new(ScanSlot::new()),
        })
    }

    fn lock(&self) -> MutexGuard<'_, ShellInner> {
        self.inner.lock().unwrap_or_else(poisoned)
    }

    fn publish(&self, snapshot: SessionStateDto) -> SessionStateDto {
        *self.published.lock().unwrap_or_else(poisoned) = snapshot.clone();
        snapshot
    }

    /// The host capability answer from the wired probe (BE-47, PLT-12),
    /// read **per call**: nothing is cached at boot, so a probe whose answer
    /// flips is answered flipped on the next call without rebuilding the shell.
    pub fn host_capabilities(&self) -> HostCapabilities {
        self.lock().runtime.probe.host_capabilities()
    }

    /// The latest published snapshot. Never locks the host and never calls
    /// the trainer, so the 100 ms poll cannot block on a device (NFR-09).
    pub fn session_state(&self) -> SessionStateDto {
        self.published.lock().unwrap_or_else(poisoned).clone()
    }

    /// Stop the tick thread and wait for it (app exit, tests).
    pub fn shutdown(&self) {
        self.tick.shutdown();
    }

    /// Whether the tick thread is alive (tests assert it ends with the ride).
    pub fn tick_thread_running(&self) -> bool {
        self.tick.is_running()
    }

    /// Every reconnect attempt of the running ride, oldest first (DEV-07,
    /// BE-18): the connection log of BE-20 reads the same list.
    pub fn reconnect_attempts(&self) -> Vec<sb_domain::ReconnectAttempt> {
        self.lock().host.reconnect_attempts().to_vec()
    }

    /// Every gap mark of the running ride, oldest first (BE-19, DEV-06,
    /// NFR-06): stored in the ride record with start, end and cause, never
    /// interpolated. Empty before a ride starts or when no source was silent.
    pub fn gaps(&self) -> Vec<sb_domain::RideGap> {
        self.lock().host.gaps().to_vec()
    }

    /// The in-memory connection log of the running (or last finished) ride,
    /// oldest first (DEV-10, ERG-04, BE-20): projected from the state
    /// machines' own event lists — device moves, setpoint writes, fault
    /// decisions, notice transitions and reconnect attempts. Every row is
    /// written through the ride record as it is projected.
    pub fn connection_log(&self) -> Vec<sb_domain::ConnectionLogEntry> {
        self.lock().host.connection_log().to_vec()
    }

    /// `export_connection_log` (DEV-10, BE-20): the connection log of the
    /// stored ride `ride_id` rendered in `format` — `json` or `text`. The
    /// export is a store call: it reads the ride record (`RideLogPort::
    /// read_record`) and renders both formats from the same stored rows, so
    /// neither can omit an entry the other contains. v0.1 has no screen entry
    /// for it (diagnostics is PLT-10, v0.4); the service call is the surface.
    pub fn export_connection_log(&self, ride_id: &str, format: &str) -> Result<String, ErrorDto> {
        let format = ConnectionLogFormat::parse(format).ok_or_else(|| {
            message_error(format!(
                "connection log format must be \"json\" or \"text\", got \"{format}\""
            ))
        })?;
        let ride = RideId::new(ride_id).map_err(|error| to_error(&AppError::Domain(error)))?;
        let inner = self.lock();
        let record = inner
            .runtime
            .log
            .read_record(&ride)
            .map_err(port_error)?
            .ok_or_else(|| message_error(format!("ride {ride_id} is not stored")))?;
        Ok(sb_adapter_export::connection_log::export_connection_log(
            &ride,
            &record.connection_log,
            format,
        ))
    }

    /// `connection_log_preview` (RC-09, A-BLE-6, BE-51): the newest finalised
    /// ride that carries a connection log — its ride id, entry count and the
    /// save dialog's suggested file name for `format` (`json` or `text`). The
    /// suggested name's date and wall-clock minute are the ride's local start
    /// stamp, read here at the shell edge (`local_stamp`); the stem
    /// `connection-log` and the format's extension (`json` / `txt`) are
    /// computed by the core. No ride with a log answers the frozen no-ride
    /// shape (`rideId: null`, `entryCount: 0`, `suggestedFileName: null`) — a
    /// state, not an error. An unknown format word is refused non-retryable.
    pub fn connection_log_preview(
        &self,
        format: &str,
    ) -> Result<ConnectionLogPreviewDto, ErrorDto> {
        let format = ConnectionLogExportFormat::parse(format).ok_or_else(|| {
            message_error(format!(
                "connection log format must be \"json\" or \"text\", got \"{format}\""
            ))
        })?;
        let inner = self.lock();
        let found = sb_app::newest_logged_ride(&inner.runtime.log, &inner.runtime.log)
            .map_err(|error| to_error(&error))?;
        let Some(stored) = found else {
            return Ok(connection_log_preview_dto(
                &sb_app::no_connection_log_preview(format),
            ));
        };
        let started_local = local_stamp(stored.started_at_epoch_ms)
            .ok_or_else(|| message_error("the ride's start time is outside the calendar range"))?;
        Ok(connection_log_preview_dto(&sb_app::connection_log_preview(
            &stored,
            format,
            started_local,
        )))
    }

    /// `export_connection_log` (RC-09, A-BLE-6, BE-51): render the stored
    /// connection log of the finalised ride `ride_id` in `format` (`json` or
    /// `text`) and write it synchronously and atomically to exactly
    /// `destination_path` — the path the athlete chose in the OS save dialog.
    /// The write is the `export_ride` write: a temp file in the destination's
    /// own directory, synced, then renamed over the target, so a failed write
    /// leaves no temp or partial file and a previous export at that path stays
    /// whole. Non-retryable refusals: an unknown format word, an unknown or
    /// unfinished ride, an empty path and a destination whose directory cannot
    /// be written. An export reads the stored record and never writes into the
    /// store or mutates the ride. (`Shell::export_connection_log` returning
    /// the rendered `String` stays for the tests that read it.)
    pub fn export_connection_log_to(
        &self,
        ride_id: &str,
        format: &str,
        destination_path: &str,
    ) -> Result<ConnectionLogExportDto, ErrorDto> {
        let format = ConnectionLogExportFormat::parse(format).ok_or_else(|| {
            message_error(format!(
                "connection log format must be \"json\" or \"text\", got \"{format}\""
            ))
        })?;
        if destination_path.trim().is_empty() {
            return Err(message_error("the export destination path is empty"));
        }
        let inner = self.lock();
        let stored = sb_app::read_connection_log_for_export(&inner.runtime.log, ride_id)
            .map_err(|error| to_error(&error))?;
        let adapter_format = match format {
            ConnectionLogExportFormat::Json => ConnectionLogFormat::Json,
            ConnectionLogExportFormat::Text => ConnectionLogFormat::Text,
        };
        let rendered = sb_adapter_export::connection_log::export_connection_log(
            &stored.ride,
            &stored.entries,
            adapter_format,
        );
        let written =
            sb_adapter_export::write_export_file(Path::new(destination_path), rendered.as_bytes())
                .map_err(|error| to_error(&AppError::Port(error)))?;
        let entry_count = u32::try_from(stored.entries.len()).unwrap_or(u32::MAX);
        Ok(connection_log_export_dto(
            format,
            &written.file_name,
            written.byte_count,
            entry_count,
            &written.place,
        ))
    }

    /// The OS suspended the app or the BLE stack mid-ride (PLT-22, DEV-06):
    /// the gaps written from now on carry `os_suspended`. A no-op without a
    /// running ride. The shell's platform layer calls this when the OS reports
    /// a suspension and [`Self::note_os_resumed`] when the app is back.
    pub fn note_os_suspended(&self) {
        self.lock().host.note_os_suspended();
    }

    /// The app is back in the foreground after an OS suspension (PLT-22,
    /// DEV-06): later gaps take their cause from the link again.
    pub fn note_os_resumed(&self) {
        self.lock().host.note_os_resumed();
    }

    /// True while the OS is reported to have suspended the stack (PLT-22,
    /// DEV-06).
    pub fn stack_suspended(&self) -> bool {
        self.lock().host.stack_suspended()
    }

    // --- Read side ---------------------------------------------------------

    /// `home_state` (PLT-15, §8.6, WKT-20, DEV-11, WKT-26, DATA-01): the
    /// pre-selected workout (today's first planned entry, else the last workout
    /// ridden, else the first template), the planned entries dated today from
    /// the today-forward list (an entry whose template is gone stays listed
    /// with `available: false`), the device lines of the registry (DEV-05,
    /// BE-15), the unfinished-ride offer (`Resume` / `Start fresh`, BE-27) and
    /// the settings facts. A free ride is offered whenever no ride runs and no
    /// unfinished ride waits for its `Resume` / `Start fresh` decision (WKT-26,
    /// BE-22).
    pub fn home_state(&self) -> Result<HomeDto, ErrorDto> {
        let mut inner = self.lock();
        inner.refresh_linked_devices();
        let today = inner.today()?;
        inner.refresh_preselection(&today)?;
        let planned = planned_from(&inner.runtime.log, &inner.runtime.library, &today)
            .map_err(|error| to_error(&error))?;
        let planned_today = planned
            .iter()
            .filter(|row| row.date == today)
            .map(|row| planned_entry_dto(row, &inner.runtime.library, inner.settings.ftp_w))
            .collect();
        Ok(HomeDto {
            preselected_id: inner.host.preselect_id().map(|id| id.as_str().to_owned()),
            planned_today,
            devices: inner.device_lines(),
            unfinished_ride_id: inner
                .host
                .unfinished_ride_id()
                .map(|id| id.as_str().to_owned()),
            can_free_ride: inner.host.state() != SessionState::Running
                && inner.host.unfinished_ride_id().is_none(),
            ftp_is_default: inner.settings.ftp_is_default,
        })
    }

    /// `workout_library` (UI-09, tap 1): the four slots, user workouts and
    /// the pre-selected row, each with its thumbnail profile.
    pub fn workout_library(&self) -> Result<WorkoutLibraryDto, ErrorDto> {
        let mut inner = self.lock();
        let today = inner.today()?;
        inner.refresh_preselection(&today)?;
        let preselected = inner.host.preselect_id();
        Ok(library_dto(
            inner.host.library(),
            preselected.as_ref(),
            inner.settings.ftp_w,
        ))
    }

    /// `choose_workout` (tap 2): build the session plan and return the
    /// pre-ride check. After a finished ride the host is reset first so the
    /// next workout starts from `Idle` again.
    pub fn choose_workout(&self, workout_id: &str) -> Result<PreRideDto, ErrorDto> {
        let mut inner = self.lock();
        inner.refresh_linked_devices();
        if inner.host.state() == SessionState::Running && !inner.ride_active {
            inner.rebuild_host();
        }
        let view = inner
            .host
            .choose(workout_id)
            .map_err(|error| to_error(&error))?;
        Ok(inner.pre_ride_dto(&view))
    }

    /// `set_repeats` (WKT-06, WKT-08): the repeat stepper before Start.
    pub fn set_repeats(&self, count: u16) -> Result<PreRideDto, ErrorDto> {
        let mut inner = self.lock();
        let view = inner
            .host
            .set_repeats(count)
            .map_err(|error| to_error(&error))?;
        Ok(inner.pre_ride_dto(&view))
    }

    /// `pre_ride_check` (UI-10, tap 3): the pre-ride view of the selected
    /// workout with the device lines and the carried mode.
    pub fn pre_ride_check(&self) -> Result<PreRideDto, ErrorDto> {
        let mut inner = self.lock();
        inner.refresh_linked_devices();
        let view = inner
            .host
            .pre_ride()
            .ok_or_else(|| message_error("no workout is selected"))?;
        Ok(inner.pre_ride_dto(&view))
    }

    /// `ride_summary` (UI-15, WKT-23, RC-03): the summary of the last finished
    /// ride, recomputed from the stored record (BE-05).
    pub fn ride_summary(&self) -> Result<SummaryDto, ErrorDto> {
        let inner = self.lock();
        let finished = inner
            .last_finished
            .as_ref()
            .ok_or_else(|| message_error("no ride has finished yet"))?;
        inner.summary_of(finished).map_err(|error| to_error(&error))
    }

    /// `ride_history` (DATA-03, RC-04, BE-34 use case, BE-35 command): the
    /// finalised rides matching the query — the core computes the 30-day
    /// cutoff from the shell's clock port and applies the template filter and
    /// the sort through `HistoryPort` — mapped to the wire DTO together with
    /// the distinct templates for the chip and `matchedCount`. The range and
    /// sort words are the RC-04 literals (`30d`/`all`, `newest`/`oldest`);
    /// any other value is refused non-retryable before anything is read.
    pub fn ride_history(&self, query: &HistoryQueryDto) -> Result<HistoryDto, ErrorDto> {
        let range = HistoryRange::parse(&query.range).ok_or_else(|| {
            message_error(format!(
                "history range must be \"30d\" or \"all\", got \"{}\"",
                query.range
            ))
        })?;
        let sort = HistorySort::parse(&query.sort).ok_or_else(|| {
            message_error(format!(
                "history sort must be \"newest\" or \"oldest\", got \"{}\"",
                query.sort
            ))
        })?;
        let query = HistoryQuery {
            range,
            workout_id: query.workout_id.clone(),
            sort,
        };
        let inner = self.lock();
        let listing = sb_app::ride_history(&inner.runtime.log, &*inner.runtime.clock, &query)
            .map_err(|error| to_error(&error))?;
        Ok(history_dto(&listing))
    }

    /// `ride_detail` (DATA-04, RC-05, ANA-10, BE-35 command): the summary of
    /// any finalised ride, not only the last one. The use case reads the
    /// stored record, prefers the executed plan stored with it (BE-29, BE-33)
    /// and fills the RC-05 snapshot, workout-name and resolved export
    /// sample-count fields; `summary`/`ride_summary` for the last finished
    /// ride stay unchanged. An unknown or unfinished (unfinalised) ride is a
    /// non-retryable `ErrorDto`.
    pub fn ride_detail(&self, ride_id: &str) -> Result<SummaryDto, ErrorDto> {
        let inner = self.lock();
        let detail = sb_app::ride_detail(&inner.runtime.log, &inner.runtime.log, ride_id)
            .map_err(|error| to_error(&error))?;
        Ok(ride_detail_dto(&detail))
    }

    // --- Data actions: duplicates, retention and delete (RC-07, BE-41, BE-42) ---

    /// `retention_state` (DATA-09, RC-07, Q29 = a, BE-42; UI-31): the durable
    /// retention policy word the settings table stores
    /// (`Settings::load().retention_policy`) and the consequence preview for
    /// that stored policy — the count the Settings route prints, never bytes.
    /// Reading writes nothing and deletes nothing (NFR-15).
    pub fn retention_state(&self) -> Result<RetentionStateDto, ErrorDto> {
        let mut inner = self.lock();
        let policy = {
            let usecase = Settings::new(&mut inner.runtime.log);
            usecase
                .load()
                .map_err(|error| to_error(&error))?
                .retention_policy
        };
        let preview = sb_app::retention_preview(&inner.runtime.log, &*inner.runtime.clock, policy)
            .map_err(|error| to_error(&error))?;
        Ok(retention_state_dto(policy, &preview))
    }

    /// `retention_preview` (DATA-09, RC-07, Q29 = a, BE-42; UI-31): the
    /// consequence count for one policy — the core computes the calendar-month
    /// cutoff from the shell's clock port and the store counts the finalised
    /// rides older than it. A count only, never bytes, and it deletes nothing
    /// (NFR-15).
    pub fn retention_preview(
        &self,
        policy: RetentionPolicyDto,
    ) -> Result<RetentionPreviewDto, ErrorDto> {
        let policy: sb_app::RetentionPolicy = policy.into();
        let inner = self.lock();
        let preview = sb_app::retention_preview(&inner.runtime.log, &*inner.runtime.clock, policy)
            .map_err(|error| to_error(&error))?;
        Ok(retention_preview_dto(&preview))
    }

    /// `save_retention_policy` (DATA-09, RC-07, Q29 = a, BE-42; UI-31
    /// `Apply retention`): store the policy durably through the settings use
    /// case and answer the stored state. A setting, not an action — writing
    /// `months12` or `months6` deletes nothing (NFR-15).
    pub fn save_retention_policy(
        &self,
        policy: RetentionPolicyDto,
    ) -> Result<RetentionStateDto, ErrorDto> {
        let policy: sb_app::RetentionPolicy = policy.into();
        let mut inner = self.lock();
        let stored = {
            let mut usecase = Settings::new(&mut inner.runtime.log);
            usecase
                .set_retention_policy(policy)
                .map_err(|error| to_error(&error))?
        };
        inner.settings = stored.clone();
        let preview = sb_app::retention_preview(
            &inner.runtime.log,
            &*inner.runtime.clock,
            stored.retention_policy,
        )
        .map_err(|error| to_error(&error))?;
        Ok(retention_state_dto(stored.retention_policy, &preview))
    }

    /// `delete_ride` (DATA-09, RC-07, Q29 = a, Q30 = a, BE-42; UI-25, UI-27):
    /// delete one ride through the explicit confirmed path. `confirmed: false`
    /// is refused non-retryable before anything is read or written; with the
    /// confirmation the store writes the `athlete` tombstone and removes the
    /// ride's rows in one transaction at the shell clock's instant. The answer
    /// is the tombstone and never carries an export file.
    pub fn delete_ride(
        &self,
        ride_id: &str,
        confirmed: bool,
    ) -> Result<DeleteRideResultDto, ErrorDto> {
        let mut inner = self.lock();
        let deleted = {
            let ShellInner { runtime, .. } = &mut *inner;
            sb_app::delete_ride(&mut runtime.log, &*runtime.clock, ride_id, confirmed)
                .map_err(|error| to_error(&error))?
        };
        Ok(delete_ride_result_dto(&deleted))
    }

    /// `delete_expired_rides` (DATA-09, Q29 = a, Q30 = a, BE-42; UI-31
    /// `Delete old rides…`): delete every ride the store's own retention
    /// eligibility query names for `policy`, through the explicit confirmed
    /// path with `DeletionReason::Retention` at one clock instant. The ids are
    /// the store's (its `ended_at_ms` order, tombstones and merge state), not
    /// a UI-side guess. `confirmed: false` is refused and changes nothing;
    /// `keepForever` names no ride and deletes nothing (NFR-15). Answers one
    /// tombstone per deleted ride in the store's oldest-first order.
    pub fn delete_expired_rides(
        &self,
        policy: RetentionPolicyDto,
        confirmed: bool,
    ) -> Result<Vec<DeleteRideResultDto>, ErrorDto> {
        let policy: sb_app::RetentionPolicy = policy.into();
        let mut inner = self.lock();
        let deleted = {
            let ShellInner { runtime, .. } = &mut *inner;
            sb_app::delete_expired_rides(&mut runtime.log, &*runtime.clock, policy, confirmed)
                .map_err(|error| to_error(&error))?
        };
        Ok(deleted.iter().map(delete_ride_result_dto).collect())
    }

    /// `duplicate_candidates` (DATA-07, RC-07, Q36 = b, BE-41): the detected
    /// duplicate pair evidence over the finalised rides. No v0.2 screen calls
    /// this — the duplicate dialog is deferred to v0.4 — and nothing is
    /// written.
    pub fn duplicate_candidates(&self) -> Result<Vec<DuplicateCandidateDto>, ErrorDto> {
        let inner = self.lock();
        let candidates =
            sb_app::duplicate_candidates(&inner.runtime.log).map_err(|error| to_error(&error))?;
        Ok(duplicate_candidates_dto(&candidates))
    }

    /// `merge_rides` (DATA-07, RC-07, Q36 = b, BE-41): fold one duplicate
    /// ride into its primary through the one insert-only `ride_merges` row at
    /// the shell clock's instant — neither raw log is deleted, copied or
    /// resampled. The same ride named twice is refused non-retryable.
    pub fn merge_rides(&self, request: &MergeRidesDto) -> Result<MergeResultDto, ErrorDto> {
        let mut inner = self.lock();
        let merge = {
            let ShellInner { runtime, .. } = &mut *inner;
            sb_app::merge_rides(
                &mut runtime.log,
                &*runtime.clock,
                &request.primary_ride_id,
                &request.duplicate_ride_id,
            )
            .map_err(|error| to_error(&error))?
        };
        Ok(merge_result_dto(&merge))
    }

    // --- Export -------------------------------------------------------------

    /// `export_preview` (DATA-05, RC-05, Q32 = c, BE-38): the export choice
    /// state's numbers and the OS save dialog's suggested file name for any
    /// finalised ride, all from the one BE-31 export model over the stored
    /// record. The suggested name's date and wall-clock minute are the ride's
    /// local start, read here at the shell edge (`local_stamp`); the stem, the
    /// workout slug and the format's extension are computed by the core
    /// (`sb_app::export_preview`). An unknown, unfinished or tombstoned ride
    /// is a non-retryable `ErrorDto`.
    pub fn export_preview(
        &self,
        ride_id: &str,
        format: ExportFormatDto,
    ) -> Result<ExportPreviewDto, ErrorDto> {
        let format: ExportFormat = format.into();
        let inner = self.lock();
        let stored = sb_app::read_for_export(&inner.runtime.log, ride_id)
            .map_err(|error| to_error(&error))?;
        let started_local = local_stamp(stored.model.started_at_epoch_ms)
            .ok_or_else(|| message_error("the ride's start time is outside the calendar range"))?;
        Ok(export_preview_dto(&sb_app::export_preview(
            &stored,
            format,
            started_local,
        )))
    }

    /// `export_ride` (DATA-05, RC-05, Q32 = c, BE-38): render the ride in
    /// `format` and write it synchronously to exactly `destination_path` — the
    /// path the athlete chose in the OS save dialog (the suggested name is
    /// only that dialog's default; the athlete may rename it). The write is
    /// atomic: a temp file in the destination's own directory, renamed over
    /// the target, so a failed write leaves no temp or partial file and a
    /// previous export at that path stays whole. Answers with the full path
    /// written as `place`. Non-retryable refusals: an unknown, unfinished or
    /// tombstoned ride, an empty path, a destination whose directory cannot be
    /// written. There is no job, no progress and no cancel-while-writing
    /// (Q32 = c); the `sim` build has no save dialog — this service takes the
    /// path directly. An export reads the stored record and never writes into
    /// the store or mutates the ride.
    pub fn export_ride(
        &self,
        ride_id: &str,
        format: ExportFormatDto,
        destination_path: &str,
    ) -> Result<ExportResultDto, ErrorDto> {
        let format: ExportFormat = format.into();
        if destination_path.trim().is_empty() {
            return Err(message_error("the export destination path is empty"));
        }
        let inner = self.lock();
        let stored = sb_app::read_for_export(&inner.runtime.log, ride_id)
            .map_err(|error| to_error(&error))?;
        let written =
            sb_adapter_export::write_export(&stored.model, format, Path::new(destination_path))
                .map_err(|error| to_error(&AppError::Port(error)))?;
        Ok(export_result_dto(
            format,
            &written.file_name,
            written.byte_count,
            stored.model.sample_count,
            &written.place,
        ))
    }

    // --- Pairing -----------------------------------------------------------

    /// `pair_trainer`: scan, connect, request control through the one port,
    /// recording every DEV-05 state in the device registry (BE-15). The
    /// capabilities the connect answered with are applied to the host
    /// (DEV-01, BE-14): a read-only trainer records without a setpoint write.
    pub fn pair_trainer(&self, timeout_ms: u64) -> Result<PairedDto, ErrorDto> {
        let started = Instant::now();
        let mut inner = self.lock();
        let paired = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            host.pair(&mut ports, Duration::from_millis(timeout_ms))
                .map_err(|error| to_error(&error))?
        };
        let dto = PairedDto {
            device_id: paired.device.as_str().to_owned(),
            control: paired.control,
            power: paired.capabilities.power,
            cadence: paired.capabilities.cadence,
            elapsed_ms: started.elapsed().as_millis() as u64,
        };
        // DEV-11: remember the paired device with the role it holds — the
        // last successful role assignment, restored at the next app start.
        let entry = inner.host.devices().get(&paired.device).cloned();
        if let Some(entry) = entry {
            inner.remember(&entry).map_err(|error| to_error(&error))?;
        }
        inner.paired = Some(paired);
        let snapshot = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            session_state(&host.snapshot(&mut ports))
        };
        drop(inner);
        self.publish(snapshot);
        Ok(dto)
    }

    /// `scan_devices` (BE-48, DEV-01, DEV-02): the manual scan the Pair surface
    /// runs — every advertised peripheral with its kind and paired state. The
    /// scan connects nothing and picks nothing automatically; a scan that finds
    /// nothing answers an empty list, not an error (D-BLE-4). The window is
    /// cancellable through [`Shell::stop_scan`] (ISSUE-235): a stopped scan
    /// answers the devices seen so far.
    pub fn scan_devices(&self, timeout_ms: u64) -> Result<ScanResultDto, ErrorDto> {
        let Some(_claim) = self.scan_slot.acquire() else {
            return Err(ErrorDto {
                message: "a device scan is already running".to_owned(),
                retryable: true,
            });
        };
        // A fresh window starts uncancelled; the handle is cloned so
        // `stop_scan` can reach this call without the shell lock.
        self.scan_cancel.reset();
        let cancel = self.scan_cancel.clone();
        let timeout = Duration::from_millis(timeout_ms);
        let handle = self.lock().runtime.trainer.scan_handle();
        let found = match handle {
            // The radio waits the window out through its handle with no lock
            // held, so every other command answers meanwhile (ISSUE-247).
            Some(handle) => handle.wait(timeout, cancel).map_err(port_error)?,
            // No out-of-band handle (simulator, at-once doubles): the adapter
            // answers at once, so the window stays under the lock.
            None => {
                let mut inner = self.lock();
                let ShellInner { runtime, .. } = &mut *inner;
                runtime
                    .trainer
                    .scan_cancellable(timeout, cancel)
                    .map_err(port_error)?
            }
        };
        let mut inner = self.lock();
        let ShellInner { runtime, host, .. } = &mut *inner;
        let found = host
            .apply_scan_result(&mut runtime.log, found)
            .map_err(|error| to_error(&error))?;
        Ok(scan_result_dto(&found))
    }

    /// `stop_scan` (ISSUE-235): end the manual scan that is running right now.
    /// Never takes the shell lock — the scan waits outside it (ISSUE-247) —
    /// and sends nothing when no scan is in flight (the next `scan_devices`
    /// resets the handle first).
    pub fn stop_scan(&self) {
        self.scan_cancel.cancel();
    }

    /// `pair_device` (BE-48, DEV-01, DEV-02, DEV-11): connect the named device
    /// through the `add_device` path, request FTMS control only for a trainer
    /// with a Control Point (never for a sensor), register its kind and signal
    /// and remember it with the role it holds. Answers the rebuilt
    /// [`DevicesDto`] (state, role, capabilities, `missingCharacteristics`,
    /// priorities, resolved sources and the probe answer) and republishes the
    /// session snapshot so a running ride's poll sees the new device.
    ///
    /// The Tauri command is `async` behind `spawn_blocking` (ISSUE-272), so
    /// the window keeps drawing while the connect runs; this service method
    /// still holds the shell lock for the whole connect — only the
    /// lock-free `session_state` answers meanwhile (see the ISSUE-272 test in
    /// `tests/device_pairing_service.rs`; releasing the lock is a follow-up).
    pub fn pair_device(&self, device_id: &str) -> Result<DevicesDto, ErrorDto> {
        // A running scan holds the BLE worker ahead of this command
        // (ISSUE-247): cancel it first; the scan answers what it saw so far.
        self.scan_cancel.cancel();
        let mut inner = self.lock();
        let entry = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            host.pair_device(
                runtime.trainer.as_mut(),
                &mut runtime.log,
                runtime.clock.as_ref(),
                &DeviceId::new(device_id),
            )
            .map_err(|error| to_error(&error))?
        };
        if entry.role == DeviceRole::Control {
            inner.paired = Some(Paired {
                device: entry.id.clone(),
                capabilities: entry.capabilities,
                control: entry.capabilities.control,
            });
        }
        inner.refresh_linked_devices();
        let dto = inner.devices_dto();
        let snapshot = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            session_state(&host.snapshot(&mut ports))
        };
        drop(inner);
        self.publish(snapshot);
        Ok(dto)
    }

    /// `devices_state` (BE-50, DEV-04, A-BLE-5, UI-34's `L08 Devices`): the
    /// one rebuilt devices read — the host capability probe's answer read per
    /// call, one row per registry entry (role, state, capability flags,
    /// `missingCharacteristics`, `readOnlyReason`, kind and signal word), the
    /// four stored priority rows in the fixed order power, cadence,
    /// heartRate, speed and the four resolved-source rows (`deviceId: null`
    /// where nothing ready supplies the metric). A pure read: nothing connects,
    /// writes or moves, and a running ride is untouched.
    pub fn devices_state(&self) -> DevicesDto {
        let mut inner = self.lock();
        inner.refresh_linked_devices();
        inner.devices_dto()
    }

    /// `device_readings` (Issue #238, E1–E6): the Device overview's live read
    /// — one row per device with the values it delivers, the five value types
    /// in their fixed order and the device the ERG loop regulates on.
    ///
    /// It is the one read that **drains** the port while its route is open:
    /// the pending samples are consumed into the host's readings cache (the
    /// same store the ride pump feeds) and stamped with the monotonic clock.
    /// A drain error is swallowed — this read is not a ride, the screen keeps
    /// what it had and the next successful read decides. `devices_state` stays
    /// the pure structural read beside it.
    pub fn device_readings(&self) -> DeviceReadingsDto {
        let mut inner = self.lock();
        inner.refresh_linked_devices();
        {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            let _ = host.poll_readings(&mut ports);
        }
        let ShellInner { runtime, host, .. } = &*inner;
        device_readings_dto(&host.device_readings(runtime.clock.as_ref()))
    }

    /// `forget_device` (BE-49, DEV-11, DEV-04, DEV-05): forget the named
    /// paired device — disconnect it through the port first when it is
    /// connected, take it out of the registry through the `closed` path, strip
    /// its id from every metric's source priority (saved through
    /// `SettingsPort`), drop its remembered row — and answer the rebuilt
    /// [`DevicesDto`]. Forgetting the paired control trainer clears the
    /// shell's paired trainer too; a running ride keeps its id and its record.
    /// An unknown id is a non-retryable `ErrorDto` and changes nothing.
    pub fn forget_device(&self, device_id: &str) -> Result<DevicesDto, ErrorDto> {
        // A running scan holds the BLE worker ahead of this command
        // (ISSUE-247): cancel it first; the scan answers what it saw so far.
        self.scan_cancel.cancel();
        let mut inner = self.lock();
        let id = DeviceId::new(device_id);
        {
            let ShellInner { runtime, host, .. } = &mut *inner;
            host.forget_device(
                runtime.trainer.as_mut(),
                &mut runtime.log,
                runtime.clock.as_ref(),
                &id,
            )
            .map_err(|error| to_error(&error))?;
        }
        if inner
            .paired
            .as_ref()
            .is_some_and(|paired| paired.device == id)
        {
            inner.paired = None;
        }
        inner.source_priority = inner.host.source_priority().clone();
        inner.refresh_linked_devices();
        let dto = inner.devices_dto();
        let snapshot = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            session_state(&host.snapshot(&mut ports))
        };
        drop(inner);
        self.publish(snapshot);
        Ok(dto)
    }

    /// `connect_device` (DEV-02, DEV-05, BE-15): connect one more device — a
    /// sensor discovery found — beside the trainer. A running ride stays open
    /// with its id and its clock; the device enters the registry (`connecting`
    /// then `ready`, with its role and metrics) and its readings flow on the
    /// next tick. Answers with the registry's device lines, and — while a
    /// ride runs — republishes the session snapshot so the poll sees the new
    /// device. A sensor is never a control source: no setpoint is written.
    pub fn connect_device(&self, device_id: &str) -> Result<Vec<DeviceLineDto>, ErrorDto> {
        // A running scan holds the BLE worker ahead of this command
        // (ISSUE-247): cancel it first; the scan answers what it saw so far.
        self.scan_cancel.cancel();
        let mut inner = self.lock();
        let (lines, snapshot, entry) = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            let entry = host
                .add_device(&mut ports, &DeviceId::new(device_id))
                .map_err(|error| to_error(&error))?;
            let lines: Vec<DeviceLineDto> = host
                .devices()
                .entries()
                .iter()
                .map(device_entry_line)
                .collect();
            let snapshot = session_state(&host.snapshot(&mut ports));
            (lines, snapshot, entry)
        };
        // DEV-11: a sensor that connected is remembered with its role, so it
        // reconnects with the trainer at the next app start.
        inner.remember(&entry).map_err(|error| to_error(&error))?;
        self.publish(snapshot);
        Ok(lines)
    }

    // --- Flow and ride commands -------------------------------------------

    /// `go` (tap 3): write the first target, open the ride record, publish the
    /// running snapshot and start the 1 Hz tick thread. `control_mode` is the
    /// optional pre-start override from the pre-ride check (`"erg"` or
    /// `"sim"`, WKT-17); `None` starts in the carried mode of the mode memory.
    /// The mode the ride started in and its source are written to the ride
    /// header once, at start, and the same start mode is written to the store
    /// as the mode memory at that moment (WKT-17: written at Start, not at
    /// ride end and never by a mid-workout switch). The workout that starts is
    /// also recorded as the **last workout ridden** (WKT-20, §8.6, BE-24), the
    /// fallback the chooser pre-selects when nothing is planned for today. An
    /// unknown word is refused before anything is written and leaves the
    /// selection in place for a retry.
    pub fn go(&self, control_mode: Option<&str>) -> Result<SessionStateDto, ErrorDto> {
        let requested = match control_mode {
            Some(word) => Some(ControlMode::parse(word).ok_or_else(|| {
                message_error(format!(
                    "control mode must be \"erg\" or \"sim\", got \"{word}\""
                ))
            })?),
            None => None,
        };
        // A running scan holds the BLE worker ahead of the start (ISSUE-247):
        // cancel it first; the scan answers what it saw so far.
        self.scan_cancel.cancel();
        let mut inner = self.lock();
        let snapshot = {
            let ShellInner {
                runtime,
                host,
                settings,
                ride_active,
                ..
            } = &mut *inner;
            let started = {
                let mut ports = session_ports(runtime);
                host.go_with_mode(&mut ports, requested)
            };
            let snapshot = started.map_err(|error| to_error(&error))?;
            // WKT-17: mode memory is what the workout started in. The write
            // is durable here — before the first ride tick — and no later
            // event (failure, fallback, mid-workout switch, ride end) touches
            // it.
            let start_mode = host
                .start_mode()
                .map(|(mode, _)| mode)
                .unwrap_or(snapshot.control_mode);
            if start_mode != settings.control_mode {
                let stored = Settings::new(&mut runtime.log)
                    .set_control_mode(start_mode)
                    .map_err(|error| to_error(&error))?;
                *settings = stored;
            }
            // WKT-20, §8.6: the workout that just started is the last workout
            // ridden, written once at Start — before the first ride tick — so
            // the next chooser falls back to it when nothing is planned for
            // today. A free ride has no workout id and never writes it.
            if let Some(workout_id) = snapshot.workout_id.clone() {
                record_last_ridden(&mut runtime.log, &workout_id)
                    .map_err(|error| to_error(&error))?;
            }
            *ride_active = true;
            session_state(&snapshot)
        };
        drop(inner);
        let published = self.publish(snapshot);
        self.tick
            .start(Arc::downgrade(&self.inner), Arc::clone(&self.published));
        Ok(published)
    }

    /// `resume_unfinished_ride` (DATA-01, BE-27): `Resume` on the home banner
    /// continues the ride the store recovered — the same ride id, the same
    /// stored record, the same sample sequence — publishes the running
    /// snapshot and starts the 1 Hz tick thread, exactly like `go`. `ride_id`
    /// must name the unfinished ride the shell recovered; any other id is
    /// refused before anything is written or started.
    pub fn resume_unfinished_ride(&self, ride_id: &str) -> Result<SessionStateDto, ErrorDto> {
        let mut inner = self.lock();
        match inner.host.unfinished_ride_id() {
            Some(unfinished) if unfinished.as_str() == ride_id => {}
            _ => {
                return Err(message_error(format!(
                    "ride {ride_id} is not the unfinished ride"
                )));
            }
        }
        let snapshot = {
            let ShellInner {
                runtime,
                host,
                ride_active,
                ..
            } = &mut *inner;
            let mut ports = session_ports(runtime);
            let snapshot = host
                .resume_unfinished_ride(&mut ports)
                .map_err(|error| to_error(&error))?;
            *ride_active = true;
            session_state(&snapshot)
        };
        drop(inner);
        let published = self.publish(snapshot);
        self.tick
            .start(Arc::downgrade(&self.inner), Arc::clone(&self.published));
        Ok(published)
    }

    /// `start_fresh` (DATA-01, BE-27): `Start fresh` finalises the ride the
    /// store recovered — one `EndedBy(athlete)` mark at the restart moment
    /// plus the finalisation marker — so the next `go` / `start_free_ride`
    /// mints a new ride id, and answers with the summary recomputed from the
    /// raw stored record (DATA-06). Refused when no unfinished ride waits.
    pub fn start_fresh(&self) -> Result<SummaryDto, ErrorDto> {
        let mut inner = self.lock();
        let finalised = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            host.start_fresh(&mut ports)
                .map_err(|error| to_error(&error))?
        };
        let finished = FinishedRide {
            ride: finalised.ride.clone(),
            finalised: true,
        };
        let summary = inner
            .summary_of(&finished)
            .map_err(|error| to_error(&error))?;
        inner.last_finished = Some(finished);
        Ok(summary)
    }

    /// `start_free_ride` (WKT-26, BE-22): the Home entry's free ride — no
    /// plan, SIM with manual resistance and no target. Opens the ride record
    /// (header `free_ride = true`, start mode SIM), publishes the running
    /// snapshot and starts the 1 Hz tick thread exactly like `go`. The WKT-17
    /// mode memory is what a workout started in: a free ride neither reads nor
    /// writes it, and a workout started afterwards gets a new ride id.
    pub fn start_free_ride(&self) -> Result<SessionStateDto, ErrorDto> {
        // A running scan holds the BLE worker ahead of the start (ISSUE-247):
        // cancel it first; the scan answers what it saw so far.
        self.scan_cancel.cancel();
        let mut inner = self.lock();
        let snapshot = {
            let ShellInner {
                runtime,
                host,
                ride_active,
                ..
            } = &mut *inner;
            let started = {
                let mut ports = session_ports(runtime);
                host.start_free_ride(&mut ports)
            };
            let snapshot = started.map_err(|error| to_error(&error))?;
            *ride_active = true;
            session_state(&snapshot)
        };
        drop(inner);
        let published = self.publish(snapshot);
        self.tick
            .start(Arc::downgrade(&self.inner), Arc::clone(&self.published));
        Ok(published)
    }

    /// `set_resistance` (WKT-26, BE-22): the free ride's manual SIM resistance
    /// in percent (0…=100), written through the trainer port's resistance
    /// command and shown from the next snapshot as `live.resistanceLevel`. No
    /// setpoint is written. Refused — changing nothing — on a planned ride, on
    /// a read-only trainer, without the resistance capability or for a value
    /// above 100 %.
    pub fn set_resistance(&self, percent: u8) -> Result<SessionStateDto, ErrorDto> {
        self.update_ride(|host, ports| host.set_resistance(ports, percent))
    }

    /// `set_free_target` (WKT-26, operator decision 2026-12-20): the free
    /// ride's manual ERG watt target in whole watts, validated by the core to
    /// the domain's `25…=1500 W` bounds and written through the existing ERG
    /// setpoint path (retry ladder and diagnosis included). Shown from the
    /// next snapshot as `targetW` / `writtenTargetW`. Refused — changing
    /// nothing — on a planned ride or a free ride in SIM, for a value outside
    /// the bounds, while paused and with no target write on a record-only
    /// ride: there the target is accepted and stays visible with no port
    /// write.
    pub fn set_free_target(&self, target_w: u16) -> Result<SessionStateDto, ErrorDto> {
        self.update_ride(|host, ports| host.set_free_target(ports, target_w))
    }

    /// One tick of the 1 Hz loop (the exact code the thread runs): advance
    /// the lead-in and record at most one sample.
    pub fn tick(&self) -> Result<SessionStateDto, ErrorDto> {
        let mut inner = self.lock();
        if !inner.ride_active {
            return Err(message_error("cannot tick while no ride is running"));
        }
        let dto = inner.one_tick();
        drop(inner);
        Ok(self.publish(dto))
    }

    /// Drain up to `max` readings into one durable batch and publish the
    /// updated snapshot. The tick thread calls it with one sample per second.
    pub fn pump(&self, max: usize) -> Result<usize, ErrorDto> {
        let mut inner = self.lock();
        let (count, dto) = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            let count = host
                .pump(&mut ports, max)
                .map_err(|error| to_error(&error))?;
            (count, session_state(&host.snapshot(&mut ports)))
        };
        drop(inner);
        self.publish(dto);
        Ok(count)
    }

    /// Run one state-changing ride command, publish the snapshot it returns
    /// and hand the DTO back. Every ride command except `go` and `finish_ride`
    /// has this exact shape.
    fn update_ride(
        &self,
        action: impl FnOnce(
            &mut SessionHost,
            &mut SessionPorts<'_>,
        ) -> Result<sb_app::SessionSnapshot, AppError>,
    ) -> Result<SessionStateDto, ErrorDto> {
        let mut inner = self.lock();
        let dto = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            let snapshot = action(host, &mut ports).map_err(|error| to_error(&error))?;
            session_state(&snapshot)
        };
        drop(inner);
        Ok(self.publish(dto))
    }

    /// `pause` (LIVE-12): 20 % of the current target, the clock frozen. One
    /// `Pause` intervention is stored at the frozen ride time and block index;
    /// a second pause while paused is a no-op and stores nothing (WKT-12).
    pub fn pause(&self) -> Result<SessionStateDto, ErrorDto> {
        self.update_ride(|host, ports| host.pause(ports))
    }

    /// `resume` (LIVE-12): the full target immediately and the 5 s lead-in.
    /// One `Resume { lead_in_ms }` intervention is stored at `Continue`, the
    /// ride time still frozen at the value the pause stopped at (WKT-12).
    ///
    /// The tick thread is woken so it re-plans its next wake from the resume
    /// instant: the tick at the lead-in end then lands exactly 5 000 ms after
    /// `Continue` instead of up to a second later on the phase of a former
    /// 1 Hz tick (LIVE-12, 2026-12-20).
    pub fn resume(&self) -> Result<SessionStateDto, ErrorDto> {
        let snapshot = self.update_ride(|host, ports| host.resume(ports))?;
        self.tick.signal_wake();
        Ok(snapshot)
    }

    /// `next_block` (WKT-12): forward only, refused on the last block. One
    /// `NextBlock` intervention is stored carrying the destination block
    /// index; a refused `Next` stores nothing.
    pub fn next_block(&self) -> Result<SessionStateDto, ErrorDto> {
        self.update_ride(|host, ports| host.next_block(ports))
    }

    /// `step_scale` (WKT-19, WKT-29): one press of the in-ride scale stepper.
    /// One `ScaleStep { step_count, effective_ftp_w }` intervention is stored
    /// per change (§8.9 Record); a zero step, a step clamped at the bound and
    /// a step while paused store nothing.
    pub fn step_scale(&self, delta: i16) -> Result<SessionStateDto, ErrorDto> {
        self.update_ride(|host, ports| host.step_scale(ports, delta))
    }

    /// `reopen_notice` (NTC-01): a tap on the standing notice row reopens the
    /// announcement as a new occurrence with its own 8 s; the returned
    /// snapshot carries the fresh `raisedAtMs`/`clearsAtMs` pair. While the
    /// announcement is still visible the deadline is fixed and the command is
    /// a no-op; an unknown or resolved notice id is refused non-retryable
    /// (`AppError::NoticeNotFound` through `error_dto`).
    pub fn reopen_notice(&self, notice_id: &str) -> Result<SessionStateDto, ErrorDto> {
        self.update_ride(|host, ports| host.reopen_notice(ports, notice_id))
    }

    /// `notice_action` (ACT-02, NTC-04, §9.7): activate one of the two fixed
    /// action slots of an actionable notice. `pause` freezes the clock and
    /// writes the 20 % hold with one `Pause` intervention; `sim` sends one
    /// release, switches the ride to SIM with the target as its reference and
    /// records one `ModeSwitch { to: sim }` intervention. Either action
    /// acknowledges the notice as the athlete's without closing it. A
    /// recoverable notice (no slots) is refused `AppError::NoticeNotActionable`
    /// and an unknown or resolved id `AppError::NoticeNotFound`, both
    /// non-retryable through `error_dto`; an unknown action word is refused
    /// before anything is written. A trainer without simulation control
    /// refuses `sim` with the reason and stays in ERG (§8.8 rule 5).
    pub fn notice_action(
        &self,
        notice_id: &str,
        action: &str,
    ) -> Result<SessionStateDto, ErrorDto> {
        let requested = match action {
            "pause" => NoticeAction::Pause,
            "sim" => NoticeAction::Sim,
            other => {
                return Err(message_error(format!(
                    "notice action must be \"pause\" or \"sim\", got \"{other}\""
                )));
            }
        };
        if requested == NoticeAction::Sim && !self.supports_sim() {
            return Err(message_error(sb_app::SIM_UNSUPPORTED_REASON));
        }
        self.update_ride(|host, ports| host.notice_action(ports, notice_id, requested))
    }

    /// `finish_ride` (WKT-22, DATA-02): finalise once, stop the tick thread
    /// and return the summary computed from the stored ride. A second call
    /// returns the same finalisation (the same recomputed summary).
    pub fn finish_ride(&self) -> Result<SummaryDto, ErrorDto> {
        let mut inner = self.lock();
        // A second finish right after the first: the host was reset to Idle
        // and the last finished ride is still the answer (DATA-02, idempotent).
        if inner.host.state() == SessionState::Idle {
            if let Some(finished) = inner.last_finished.as_ref() {
                return inner.summary_of(finished).map_err(|error| to_error(&error));
            }
        }
        let finalised = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            host.finish(&mut ports).map_err(|error| to_error(&error))?
        };
        let finished = FinishedRide {
            ride: finalised.ride.clone(),
            finalised: true,
        };
        let summary = inner
            .summary_of(&finished)
            .map_err(|error| to_error(&error))?;
        inner.last_finished = Some(finished);
        inner.ride_active = false;
        inner.rebuild_host();
        // WKT-20, §8.6: back at Idle, the chooser pre-selects today's first
        // planned entry, else the last workout ridden (the one that just
        // ended), else the first template.
        let today = inner.today()?;
        inner.refresh_preselection(&today)?;
        let idle = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            session_state(&host.snapshot(&mut ports))
        };
        self.tick.signal_stop();
        drop(inner);
        self.publish(idle);
        Ok(summary)
    }

    /// `set_control_mode` (WKT-18, DEV-08, §8.8; ACT-02's notice `Sim`
    /// slot): switch the running ride between ERG and SIM and answer with the
    /// snapshot of the mode now in force. ERG → SIM releases the setpoint in
    /// one release (the target stays as a reference, `writtenTargetW` is
    /// `null`), SIM → ERG re-applies the plan's target at the effective FTP
    /// in force, and both record the `ModeSwitch` intervention. An unknown
    /// word is refused before anything is written; a trainer that does not
    /// expose the simulation control refuses SIM and stays in ERG (§8.8
    /// rule 5).
    pub fn set_control_mode(&self, mode: &str) -> Result<SessionStateDto, ErrorDto> {
        let requested = ControlMode::parse(mode).ok_or_else(|| {
            message_error(format!(
                "control mode must be \"erg\" or \"sim\", got \"{mode}\""
            ))
        })?;
        if requested == ControlMode::Sim && !self.supports_sim() {
            return Err(message_error(sb_app::SIM_UNSUPPORTED_REASON));
        }
        self.update_ride(|host, ports| host.set_control_mode(ports, requested))
    }

    /// §8.8 rule 5: a controllable trainer that does not expose the
    /// simulation control refuses SIM. A shell with no paired trainer
    /// (DEV-05) or a read-only one (DEV-01, no Control Point) has no control
    /// channel at all: nothing is enforced and nothing is written on the
    /// switch, so SIM is allowed and the use case performs the switch as a
    /// pure mode change without a release write.
    fn supports_sim(&self) -> bool {
        let inner = self.lock();
        inner
            .paired
            .as_ref()
            .is_none_or(|paired| !paired.capabilities.control || paired.capabilities.simulation)
    }

    /// `set_ftp` (WKT-16, NFR-33, BE-26): confirm a new base FTP at any point
    /// of a session — before a workout is chosen, on the pre-ride check or
    /// while a ride runs.
    ///
    /// The confirmed value is written first, through `Settings::set_ftp` in one
    /// durable transaction that returns after commit, so a kill right after the
    /// confirmation leaves the new value in the store (NFR-33) and
    /// `ftp_is_default` is cleared from this first confirmed value. Only then is
    /// the session half told: `SessionHost::set_ftp` re-prices a selection at
    /// once and, while a planned ride runs, applies the new base **from the next
    /// segment boundary** — the running interval keeps the target it started
    /// with and no written setpoint is recomputed (the running snapshot keeps
    /// reporting the base in force until that boundary). A store error leaves
    /// the running ride untouched.
    ///
    /// The answer is the session snapshot of the state the shell is in; the
    /// pre-ride stepper of UI-19 keeps using `save_settings`, which answers with
    /// the rebuilt pre-ride check. An unconfirmed edit never reaches this
    /// command: a cancel is decided before anything is written (WKT-16).
    pub fn set_ftp(&self, ftp_w: u16) -> Result<SessionStateDto, ErrorDto> {
        let ftp =
            sb_domain::Watt::new(ftp_w).map_err(|error| to_error(&AppError::Domain(error)))?;
        let mut inner = self.lock();
        let stored = {
            let mut usecase = Settings::new(&mut inner.runtime.log);
            usecase.set_ftp(ftp).map_err(|error| to_error(&error))?
        };
        inner.settings = stored;
        let snapshot = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            let snapshot = host
                .set_ftp(&mut ports, ftp)
                .map_err(|error| to_error(&error))?;
            session_state(&snapshot)
        };
        drop(inner);
        Ok(self.publish(snapshot))
    }

    /// `save_settings` (UI-19, PLT-15, WKT-16): write the athlete FTP the
    /// laptop L02 check edits, durably (NFR-33), and
    /// answer with the rebuilt pre-ride check — the core recomputes
    /// `effectiveFtpW` and `ftpIsDefault` from the stored values. A patch with
    /// no value set, or one sent without a selected workout, is refused and
    /// changes nothing. The pre-ride stepper is the one edit surface of the
    /// screen; an FTP confirmed while a ride runs goes through [`Self::set_ftp`].
    /// BE-40: the patch names only FTP — the stored
    /// max HR and its source are untouched by a `save_settings` write. The
    /// start scale is not a setting (operator rule 2026-12-20): every new ride
    /// starts at 100 %, so the patch carries no scale field.
    pub fn save_settings(&self, patch: &SaveSettingsDto) -> Result<PreRideDto, ErrorDto> {
        if patch.ftp_w.is_none() {
            return Err(message_error("save_settings needs ftpW"));
        }
        let ftp = match patch.ftp_w {
            Some(value) => Some(
                sb_domain::Watt::new(value).map_err(|error| to_error(&AppError::Domain(error)))?,
            ),
            None => None,
        };
        let mut inner = self.lock();
        // Validate the state before writing so a refusal changes nothing.
        if inner.host.pre_ride().is_none() {
            return Err(message_error("no workout is selected"));
        }
        inner
            .apply_settings(ftp)
            .map_err(|error| to_error(&error))?;
        let view = inner
            .host
            .pre_ride()
            .ok_or_else(|| message_error("no workout is selected"))?;
        Ok(inner.pre_ride_dto(&view))
    }

    /// `athlete_settings` (BE-40, RC-06, UI-30, ANA-12): the stored athlete
    /// settings read — FTP, default flag, start scale, effective FTP, control
    /// mode, the three audio flags, the athlete's max HR with its source word
    /// and the five heart-rate bands derived from it (empty when max HR is
    /// unset — no default). Nothing is written.
    pub fn athlete_settings(&self) -> Result<AthleteSettingsDto, ErrorDto> {
        let mut inner = self.lock();
        let view = {
            let usecase = Settings::new(&mut inner.runtime.log);
            usecase
                .athlete_settings()
                .map_err(|error| to_error(&error))?
        };
        Ok(athlete_settings_dto(&view))
    }

    /// `save_max_hr` (BE-40, RC-06, UI-30, ANA-12): store the measured max HR
    /// the athlete typed or stepped (`1…=255` bpm, source `measured`) and
    /// answer with the rebuilt [`AthleteSettingsDto`] carrying the five bands
    /// of the new value. Out of range (`0` or above 255 bpm) is refused
    /// non-retryable before anything is written; a value already stored is
    /// replaced with source `measured`.
    pub fn save_max_hr(&self, request: &SaveMaxHrDto) -> Result<AthleteSettingsDto, ErrorDto> {
        let mut inner = self.lock();
        inner.write_athlete_settings(|usecase| usecase.set_max_hr_measured(u16::from(request.bpm)))
    }

    /// `estimate_max_hr` (BE-40, RC-06, UI-30, ANA-12): derive max HR from
    /// age with `220 − age` (age 20…=90) and store it as `estimated` — never
    /// as a measurement — answering with the rebuilt [`AthleteSettingsDto`].
    /// An age outside 20…=90 is refused with a non-retryable message and
    /// changes nothing.
    pub fn estimate_max_hr(
        &self,
        request: &EstimateMaxHrDto,
    ) -> Result<AthleteSettingsDto, ErrorDto> {
        let mut inner = self.lock();
        inner.write_athlete_settings(|usecase| usecase.set_max_hr_estimate_from_age(request.age))
    }

    /// `save_athlete_name` (operator request 2026-12-20): store the athlete's
    /// own display name through the core's rule (trimmed, at most 40
    /// characters, control characters refused) and answer with the rebuilt
    /// [`AthleteSettingsDto`]. The empty name clears it — no default. An
    /// over-long or control-character name is refused non-retryably before
    /// anything is written.
    pub fn save_athlete_name(
        &self,
        request: &SaveAthleteNameDto,
    ) -> Result<AthleteSettingsDto, ErrorDto> {
        let mut inner = self.lock();
        inner.write_athlete_settings(|usecase| usecase.set_athlete_name(&request.name))
    }

    /// The operator's per-metric source priority in force (DEV-04, BE-16).
    pub fn source_priority(&self) -> SourcePriority {
        self.lock().source_priority.clone()
    }

    /// `set_source_priority` (DEV-04, BE-16): store one metric's ordered
    /// device list durably (BE-01 store, migration 5) and apply it to the
    /// host. While a ride runs, a resolved source that changes is written to
    /// the ride as a `SourceSwitch` intervention and the published snapshot
    /// names the new resolved source at once. `metric` is `power`, `cadence`,
    /// `heartRate` (or `heart_rate`) or `speed`; an unknown metric or a
    /// duplicate device id is refused before anything is stored.
    pub fn set_source_priority(
        &self,
        metric: &str,
        order: &[String],
    ) -> Result<SessionStateDto, ErrorDto> {
        let metric = Metric::parse(metric).ok_or_else(|| {
            message_error(format!(
                "metric must be \"power\", \"cadence\", \"heartRate\" or \"speed\", got \"{metric}\""
            ))
        })?;
        let ids: Vec<DeviceId> = order.iter().map(DeviceId::new).collect();
        let mut inner = self.lock();
        let stored = {
            let mut usecase = Settings::new(&mut inner.runtime.log);
            usecase
                .set_metric_priority(metric, &ids)
                .map_err(|error| to_error(&error))?
        };
        inner.source_priority = stored;
        let snapshot = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let mut ports = session_ports(runtime);
            let snapshot = host
                .set_metric_priority(&mut ports, metric, ids)
                .map_err(|error| to_error(&error))?;
            session_state(&snapshot)
        };
        drop(inner);
        Ok(self.publish(snapshot))
    }

    /// `set_device_role` (DEV-04, BE-16): assign a role to a registered
    /// device. The control role cannot move to a second device and the control
    /// device keeps it; a metric role needs the matching capability. Answers
    /// with the registry's device lines and republishes the snapshot.
    pub fn set_device_role(
        &self,
        device_id: &str,
        role: &str,
    ) -> Result<Vec<DeviceLineDto>, ErrorDto> {
        let word = match role {
            "heartRate" => "heart_rate",
            other => other,
        };
        let role = DeviceRole::parse(word).ok_or_else(|| {
            message_error(format!(
                "role must be \"control\", \"power\", \"cadence\", \"heartRate\" or \"speed\", got \"{role}\""
            ))
        })?;
        let mut inner = self.lock();
        let (lines, snapshot, entry) = {
            let ShellInner { runtime, host, .. } = &mut *inner;
            let entry = host
                .assign_role(&DeviceId::new(device_id), role)
                .map_err(|error| to_error(&error))?;
            let lines: Vec<DeviceLineDto> = host
                .devices()
                .entries()
                .iter()
                .map(device_entry_line)
                .collect();
            let mut ports = session_ports(runtime);
            let snapshot = session_state(&host.snapshot(&mut ports));
            (lines, snapshot, entry)
        };
        // DEV-11: the remembered role is the last assignment that succeeded;
        // a refused assignment returned above and changed nothing.
        inner.remember(&entry).map_err(|error| to_error(&error))?;
        drop(inner);
        self.publish(snapshot);
        Ok(lines)
    }
}

/// The 1 Hz loop: plan the wait, wake, tick, publish, stop once the ride is no
/// longer active or the stop flag is set. The wait is the regular period,
/// shortened to the end of a running resume lead-in (`next_tick_wait`); an
/// early wake (a `resume` re-planning the wait) loops back without ticking.
fn tick_loop(
    inner: Weak<Mutex<ShellInner>>,
    published: Arc<Mutex<SessionStateDto>>,
    stop: Arc<AtomicBool>,
    wake: Arc<(Mutex<()>, Condvar)>,
    period: Duration,
) {
    loop {
        let wait = {
            let Some(source) = inner.upgrade() else {
                break;
            };
            let mut shell = source.lock().unwrap_or_else(poisoned);
            if stop.load(Ordering::SeqCst) || !shell.ride_active {
                break;
            }
            shell.next_tick_wait(period)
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
                // Woken early (`resume` started a lead-in): re-plan the wait
                // instead of ticking in the middle of it.
                continue;
            }
        }
        let Some(source) = inner.upgrade() else {
            break;
        };
        let (snapshot, keep_going) = {
            let mut shell = source.lock().unwrap_or_else(poisoned);
            if !shell.ride_active || stop.load(Ordering::SeqCst) {
                (None, false)
            } else {
                let dto = shell.one_tick();
                (Some(dto), shell.ride_active)
            }
        };
        drop(source);
        if let Some(dto) = snapshot {
            *published.lock().unwrap_or_else(poisoned) = dto;
        }
        if !keep_going {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Shell;

    /// The Tauri `State<AppState>` requires the managed shell to be
    /// `Send + Sync + 'static`; this fails to compile if a field stops being
    /// shareable across the command threads and the tick thread.
    #[test]
    fn the_shell_is_send_sync_for_the_tauri_state() {
        fn assert_send_sync<T: Send + Sync + 'static>() {}
        assert_send_sync::<Shell>();
    }
}
