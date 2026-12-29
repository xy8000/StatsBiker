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
//! `tick()` (the lead-in clock) and `pump(...)` (every reading arrived since
//! the last tick, one durable transaction per tick, NFR-02) and publishes the
//! resulting snapshot. `session_state` reads
//! that published snapshot only, so a poll never blocks on the trainer. The
//! thread stops when the ride finishes, when the shell is shut down and when
//! the last [`Shell`] handle drops (app exit).
//!
//! The 1 Hz rhythm is shortened to the end of a resume lead-in: `resume` wakes
//! the thread, which then plans its next wake on the lead-in end, so the ride
//! clock restarts exactly 5 000 ms after `Continue` instead of up to a second
//! later on the phase of a former tick (LIVE-12, 2026-12-20).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sb_adapter_export::connection_log::ConnectionLogFormat;
use sb_adapter_export::error_reports::ErrorReports;
use sb_adapter_store::{
    DATABASE_FILE_NAME, FullStoreExport, FullStoreRestore, SqliteStore, TemplateFolder,
    WORKOUTS_DIR_NAME,
};
use sb_app::{
    AppError, ConnectionLogExportFormat, DeviceEntry, DeviceMemory, HistoryQuery, ImportRunReport,
    Paired, PreRideView, RemoteCheckPorts, RunCredential, RunStop, SessionHost, SessionPorts,
    SessionSettings, SessionState, Settings, SyncRunPorts, check_remote_rides, planned_from,
    preselect_workout, reconnect_order, record_last_ridden, upload_finalised_ride,
};
use sb_domain::{
    CalendarDate, ControlMode, DeviceFailure, DeviceId, DeviceRole, ExportFormat, Metric,
    NoticeAction, RideId, SourcePriority, external_id, projected_ride_sync_word, remote_check_due,
    summarize_ride,
};
use sb_ipc::{
    AthleteSettingsDto, AthleteValuesDto, BackupPreviewDto, BackupResultDto, ClusterStateDto,
    ConnectionLogExportDto, ConnectionLogPreviewDto, DeleteRideResultDto, DeviceLineDto,
    DeviceReadingsDto, DevicesDto, DiagnosticsDto, DiagnosticsReportDto, DuplicateCandidateDto,
    ErrorDto, ErrorReportsDto, EstimateMaxHrDto, ExportFormatDto, ExportPreviewDto,
    ExportResultDto, FieldMappingDto, HistoryDto, HistoryQueryDto, HomeDto, LibraryImports,
    LibraryRowImport, MergeResultDto, MergeRidesDto, PairedDto, PreRideContext, PreRideDto,
    RestorePreviewDto, RestoreResultDto, RetentionPolicyDto, RetentionPreviewDto,
    RetentionStateDto, RideSyncFacts, SaveAthleteNameDto, SaveMaxHrDto, SaveSettingsAnswerDto,
    SaveSettingsDto, ScanResultDto, SchemaRollbackDto, SchemaStatusDto, SessionStateDto, SetupDto,
    StarterRestoreDto, StatusExtras, SummaryDto, SyncAuditDto, SyncAuditExportDto,
    SyncAuditPreviewDto, SyncConflictDto, SyncProbeDto, SyncStatusDto, SyncSwitchesDto,
    WorkoutLibraryDto, apply_ride_sync, athlete_settings_dto, athlete_values_dto,
    backup_preview_dto, backup_result_dto, connection_log_export_dto, connection_log_preview_dto,
    delete_ride_result_dto, device_entry_line, device_readings_dto, devices_dto, diagnostics_dto,
    diagnostics_report_dto, duplicate_candidates_dto, error_reports_dto, export_preview_dto,
    export_result_dto, field_mapping_dto, history_dto, library_dto_with_imports, merge_result_dto,
    planned_entry_dto, pre_ride_dto, restore_preview_dto, restore_result_dto,
    retention_preview_dto, retention_state_dto, ride_detail_dto, scan_result_dto,
    schema_rollback_dto, schema_status_dto, session_state, setup_view_dto, starter_restore_dto,
    summary_dto, sync_audit_dto, sync_audit_export_dto, sync_audit_preview_dto, sync_conflict_dto,
    sync_probe_dto, sync_status_dto, sync_switches_from,
};
use sb_ports::{
    AppExitPort, AthleteSettings, AthleteValueDirection, ClockPort, ClusterServicePort,
    ErrorReportPort, HistoryRange, HistorySort, HostCapabilities, ImportedTemplatePort,
    KeystoreAvailability, OsRadioSignal, PortError, RememberedDevice, RideLogPort,
    RideRecordingPort, ScanCancel, ScreenAwakePort, Secret, SecretPort, SetupPermissionRow,
    SyncDestination, SyncQueuePort, SyncRemoteCheckPort, SyncSwitchKind, SyncSwitchesPort,
    TrainerGearWattsPort, UploadPort, UploadReport,
};

use crate::clock::{local_backup_stamp, local_date, local_stamp};
#[cfg(test)]
use crate::cluster::ClusterOpener;
use crate::cluster::ClusterRuntime;
use crate::io::{DetachedTrainer, Io, IoCompletion, LaneSink, LaneTrainer};
use crate::wire::{Runtime, SyncUploads, wire};

/// The production tick period: 1 Hz (NFR-09, plan §2.4).
pub const TICK_PERIOD: Duration = Duration::from_secs(1);

/// The per-tick reading budget: every reading that arrived since the previous
/// tick is drained and committed as one batch — one transaction per second
/// (NFR-02, DATA-01). A budget of one dropped one of two 1 Hz sources on every
/// tick (trainer power and strap heart rate are separate `SourceId` ticks).
const SAMPLES_PER_TICK: usize = sb_app::MAX_READINGS_PER_POLL;

/// The background/screen-off window after which a resume with no sample in
/// between is a suspended radio stack (BE-104, PLT-22, DEV-06): twice the
/// 1 Hz expected sample period, the same threshold the DEV-06 gap rule uses.
pub const BACKGROUND_SUSPEND_MS: u64 = 2_000;

/// The destination of the single-destination RC-11 contract (D-V4-2,
/// Q43 = a): Intervals.icu. The status view, the credential command, the
/// probe and the remote check of this build answer this one destination; the
/// sync run and the enqueue path cover every destination of
/// [`SyncDestination::ALL`] (BE-80, SYNC-11).
const SYNC_DESTINATION: SyncDestination = SyncDestination::Intervals;

/// The destination's contract word (RC-11 `destination`).
const SYNC_DESTINATION_WORD: &str = "intervals";

/// The longest the `sb-sync` runner sleeps without re-reading the queue
/// (BE-62, NFR-14 shape): a due instant sooner than this shortens the wait, a
/// longer wait (the 2 h/6 h ladder steps) is re-checked every minute so a
/// switch or a new credential is honoured promptly.
const SYNC_WAIT_CAP: Duration = Duration::from_secs(60);

/// Per-process counter that makes the restore's placeholder and safety
/// directories unique beside a concurrent restore (BE-73).
static NEXT_RESTORE_DIR: AtomicU64 = AtomicU64::new(0);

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
    /// The second connection to the same database for the sync queue, the
    /// switch rows and the credential record (BE-62): the queue writes need
    /// `&mut`, the ride reads borrow `runtime.log`, and one `SqliteStore`
    /// cannot be borrowed both ways at once.
    sync_store: SqliteStore,
    /// The wake handle of the `sb-sync` runner thread (BE-62): `finish_ride`
    /// wakes it after the enqueue, a switch or credential change wakes it too.
    sync_signal: Arc<SyncSignal>,
    host: SessionHost,
    settings: AthleteSettings,
    /// The operator's per-metric source priority (DEV-04, BE-16), read from
    /// the store at start and kept beside the host's copy.
    source_priority: SourcePriority,
    paired: Option<Paired>,
    /// True from a successful `go` until `finish_ride`: the tick thread ticks
    /// only while it is true.
    ride_active: bool,
    /// The ride's sample count when the activity left the foreground (`onStop`,
    /// BE-104, PLT-22, DEV-06): `onResume` after a background/screen-off
    /// window states the suspended stack when no sample arrived in between.
    /// `None` while the app is in the foreground or no ride ran at the stop.
    background_samples: Option<usize>,
    last_finished: Option<FinishedRide>,
    /// The latest snapshot, published on the lane (review #280, A2): the
    /// 100 ms poll reads a clone of `Shell::published` and never enters the
    /// lane.
    published: Arc<Mutex<SessionStateDto>>,
    /// The I/O edge the lane submits tickets and reconnect jobs to.
    io: Arc<Io>,
    /// The error-report directory behind the diagnostics crash section
    /// (PLT-10, DSN-09): `<data-dir>/errors` in production, an
    /// `sb_testkit::InMemoryErrorReports` in the shell tests that prove the
    /// section without a file system.
    error_reports: Arc<dyn ErrorReportPort + Send + Sync>,
}

/// The service the command surface forwards to. Cheap to clone: every method
/// goes through the one session-owner lane (review #280, A2) — no mutex over
/// state exists anymore.
#[derive(Clone)]
pub struct Shell {
    /// Dropped before `lane` so the timer stops before the lane shuts down.
    tick: Arc<TickControl>,
    /// The `sb-sync` runner thread (BE-62); dropped before the engine and
    /// the lane for the same reason — it drives the engine and must stop
    /// first.
    sync_runner: Arc<SyncRunner>,
    /// The sync engine thread (issue 518): every blocking sync, import and
    /// credential-probe pass runs there, never on the session lane, so a
    /// 30 s HTTP timeout can never hold up a boot read (the F1 start hang).
    sync_engine: Arc<SyncEngine>,
    lane: Arc<Lane>,
    /// The latest snapshot, published by the lane. `session_state` returns a
    /// clone of this and never touches the lane or the trainer.
    published: Arc<Mutex<SessionStateDto>>,
    io: Arc<Io>,
    /// The remembered devices whose start reconnect is queued (#281). The
    /// shell build registers them as `connecting` and leaves the device calls
    /// here; [`Shell::start_remembered_devices`] hands them to the device lane
    /// after the window exists (drained once).
    start_remembered: Arc<Mutex<Vec<RememberedDevice>>>,
    /// The cancel handle of the manual scan in flight (ISSUE-235): the scan
    /// waits outside the lane (ISSUE-247) and `stop_scan` must reach it.
    scan_cancel: ScanCancel,
    /// At most one manual scan window at a time (ISSUE-247).
    scan_slot: Arc<ScanSlot>,
    /// The recording foreground service control (BE-100, PLT-22): the
    /// Android service on the phone, the no-service double elsewhere. The
    /// shell calls it on the ride state changes (`go` / `start_free_ride` /
    /// `resume_unfinished_ride` start it, `pause` / `resume` post the state,
    /// `finish_ride` / `start_fresh` stop it) and never starts it without a
    /// ride.
    recording: Arc<dyn RideRecordingPort + Send + Sync>,
    /// The screen-awake window flag (BE-101, PLT-22, D-APK-12 (4)): on the
    /// Android phone the running activity's window carries
    /// `FLAG_KEEP_SCREEN_ON` while the workout screen is visible; the
    /// no-window-flag double answers `false` elsewhere and the laptop path is
    /// untouched. The shell clears nothing on background — the flag holds as
    /// long as the window is visible and the system lets the screen turn off
    /// normally once the app is left (D-APK-12 (4)).
    screen_awake: Arc<dyn ScreenAwakePort + Send + Sync>,
    /// The app exit (issue 437): the Android system back press on the root
    /// route `home` has no route edge, so the shell asks the platform to leave
    /// — on the phone the running activity finishes (`Probe.leaveApp`); the
    /// no-system-back double answers `false` on the laptop and in the host
    /// tests. A refusal is swallowed: the press is a no-op and the next press
    /// asks again.
    app_exit: Arc<dyn AppExitPort + Send + Sync>,
    /// The LAN cluster runtime (Cluster-Sync-MVP, plan §5.6): the cluster
    /// service behind its own `sb-cluster` lane, never the session lane — a
    /// dial or a dead network must not block a ride (PLT-05).
    cluster: Arc<ClusterRuntime>,
}

/// Where the shell's cluster runtime comes from (Cluster-Sync-MVP, plan §5.6).
enum ClusterSource {
    /// The production wiring: `wire::open_cluster` builds the cluster service
    /// from the store, the keystore and the platform discovery (`sb-cluster`
    /// with `mdns-sd` on the desktop, the Android NSD bridge on the phone; the
    /// simulator build's in-process port).
    Wired,
    /// An injected cluster port (`from_runtime_with_cluster`, the tests).
    Service(Arc<dyn ClusterServicePort + Send + Sync>),
    /// No cluster port: every cluster command answers the reason.
    Unavailable,
    /// A reopenable cluster factory (issue 492): a test scripts the first
    /// start failing on the platform permission and a later retry answering
    /// with the fake port.
    #[cfg(test)]
    Retry(ClusterOpener),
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

fn poisoned<T>(error: std::sync::PoisonError<T>) -> T {
    error.into_inner()
}

fn to_error(error: &AppError) -> ErrorDto {
    // #282 A4: a sample batch with a foreign sequence means another
    // StatsBiker window is recording the same ride. Say so plainly and never
    // retry — the store's sequence guard is the owner of the rule.
    if let AppError::Port(PortError::Store(message)) = error
        && message.starts_with("sample sequence ")
    {
        return ErrorDto {
            reason: None,
            copy_key: None,
                message: "this ride is being recorded by another StatsBiker window — the sample was not written"
                    .to_owned(),
                retryable: false,
            };
    }
    ErrorDto::from(error)
}

/// Parse a required destination word of the sync command surface (`intervals`,
/// `strava` or `garmin`); an unknown word is refused non-retryably — there is
/// no hidden Intervals fallback (#455).
fn parse_sync_destination(word: &str) -> Result<SyncDestination, ErrorDto> {
    SyncDestination::parse(word).ok_or_else(|| {
        message_error(format!(
            "unknown sync destination {word:?} (expected \"intervals\", \"strava\" or \"garmin\")"
        ))
    })
}

/// Parse the role word a command carried into the DEV-04 role (`heartRate`
/// is the camel-case contract word for `heart_rate`). An unknown word is
/// refused non-retryably and names the five roles.
fn parse_device_role(role: &str) -> Result<DeviceRole, ErrorDto> {
    let word = match role {
        "heartRate" => "heart_rate",
        other => other,
    };
    DeviceRole::parse(word).ok_or_else(|| {
        message_error(format!(
            "role must be \"control\", \"power\", \"cadence\", \"heartRate\" or \"speed\", got \"{role}\""
        ))
    })
}

fn message_error(message: impl Into<String>) -> ErrorDto {
    ErrorDto {
        reason: None,
        copy_key: None,
        message: message.into(),
        retryable: false,
    }
}

fn port_error(error: PortError) -> ErrorDto {
    ErrorDto::from(&AppError::Port(error))
}

/// Record the adapter's own OS text of a failed pair or connect for the
/// diagnostics (PLT-25, F3): the athlete reads the vocabulary's reason
/// sentence, the raw text stays explainable without a terminal.
fn record_device_failure(device_id: &str, error: &PortError) {
    if let Some(detail) = error.diagnostic_detail() {
        let reason = error
            .failure_reason()
            .map_or("unknown", DeviceFailure::word);
        crate::error_hook::record_device_failure(device_id, reason, detail);
    }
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
    fn prepare_start_free_ride_for_shell(
        &mut self,
    ) -> Result<sb_app::FreeRidePreparation, ErrorDto> {
        let ShellInner { runtime, host, .. } = self;
        let clock = Arc::clone(&runtime.clock);
        host.prepare_start_free_ride(clock.as_ref())
            .map_err(|error| to_error(&error))
    }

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

    /// Sync the port's linked devices and control state into the registry
    /// before a device read (HR-Tracker #236, B1; #334): a strap that is taken
    /// off stops its notification stream without a ride poll noticing it, and
    /// the control trainer's port state is only followed by ride ticks unless
    /// the read asks for it. So `devices_state`, `home_state`,
    /// `pre_ride_check`, `pair_device` and `device_readings` ask the port
    /// which links it still holds and which state the control device is in,
    /// and mark a gone sensor or control link `lost`.
    fn refresh_linked_devices(&mut self) {
        let ShellInner { runtime, host, .. } = self;
        let at_epoch_ms = runtime.clock.epoch_millis() as i64;
        host.sync_control_state(runtime.trainer.state(), at_epoch_ms);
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
        if let Some(plan) = selected_plan
            && host.choose(plan.workout_id.as_str()).is_ok()
            && let Some(repeats) = plan.repeat_count
        {
            let _ = host.set_repeats(repeats);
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
        let mut dto = summary_dto(&summary);
        self.apply_ride_sync_facts(&mut dto, finished.ride.as_str())?;
        Ok(dto)
    }

    /// Fill the summary's `sync` row and `uploads` facts from the ride's
    /// stored per-destination state and queue row (BE-62, RC-10, RC-11): the
    /// state word the core derives for the ride's row
    /// ([`sb_app::ride_summary_sync_state`] — the destination-level
    /// `notConfigured` only while the destination is unconfigured, else the
    /// ride's own word, `localOnly` with no stored row; Operator finding
    /// V17-5, 2026-12-25), the queue row's next attempt instant, and the
    /// remote id and upload instant once written.
    /// The stable `external_id` is the core's `sb_domain::external_id`, passed
    /// in here like `local_stamp` is for the export file name.
    fn apply_ride_sync_facts(&self, dto: &mut SummaryDto, ride_id: &str) -> Result<(), AppError> {
        let ride = RideId::new(ride_id)?;
        let record = self.sync_store.ride_state(&ride, SYNC_DESTINATION)?;
        let job = self.sync_store.queue_row(&ride, SYNC_DESTINATION)?;
        // V17-5: the row's word follows the destination's current sync status
        // and the ride's own stored fact — the same derivation the History
        // list uses (`projected_ride_sync_word`), so an old ride never reads
        // `notConfigured` once the destination is configured.
        let state = sb_app::ride_summary_sync_state(
            &self.sync_store,
            &self.sync_store,
            &self.sync_store,
            self.runtime.secrets.as_ref(),
            &self.runtime.log,
            record.as_ref().map(|record| record.state),
        )?;
        let facts = RideSyncFacts {
            state,
            next_attempt_at_epoch_ms: job.as_ref().and_then(|job| job.next_attempt_at_ms),
            remote_id: record
                .as_ref()
                .and_then(|record| record.remote_id.as_deref()),
            uploaded_at_epoch_ms: record
                .as_ref()
                .and_then(|record| record.uploaded_at_epoch_ms),
            external_id: external_id(&ride),
        };
        apply_ride_sync(dto, &facts);
        Ok(())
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
        // BE-84 (SYNC-15): a confirmed FTP write through the pre-ride check is
        // a local confirmation too — the athlete record names `local` at this
        // instant.
        if let Some(ftp) = ftp {
            let now_ms = self.runtime.clock.epoch_millis() as i64;
            sb_app::record_local_ftp_confirmation(
                &mut self.runtime.log,
                sb_app::ATHLETE_VALUE_DESTINATION,
                ftp,
                now_ms,
            )?;
        }
        if self.host.state() != SessionState::Running {
            self.rebuild_host();
        }
        Ok(stored)
    }

    /// Persist one athlete-settings write through the use case (the max-HR
    /// BE-39 setters, the athlete name) and apply it to the host: a running
    /// ride follows a max-HR change at once (operator rule 2026-12-27 — the
    /// running ride's five HR zones re-derive immediately through the domain
    /// rule), while idle and selected hosts are rebuilt so the next ride (and
    /// the pre-ride check) sees the new value. Answers the rebuilt
    /// [`AthleteSettingsDto`] read model.
    fn write_athlete_settings(
        &mut self,
        write: impl FnOnce(&mut Settings<'_>) -> Result<AthleteSettings, AppError>,
    ) -> Result<AthleteSettingsDto, ErrorDto> {
        let stored = {
            let mut usecase = Settings::new(&mut self.runtime.log);
            write(&mut usecase).map_err(|error| to_error(&error))?
        };
        self.settings = stored;
        if self.host.state() == SessionState::Running {
            self.host.set_max_hr(self.settings.max_hr);
        } else {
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

impl ShellInner {
    /// The host capability answer from the wired probe (BE-47, PLT-12),
    /// read **per call**: nothing is cached at boot, so a probe whose answer
    /// flips is answered flipped on the next call without rebuilding the shell.
    pub(crate) fn host_capabilities(&mut self) -> HostCapabilities {
        self.runtime.probe.host_capabilities()
    }

    /// `export_connection_log` (DEV-10, BE-20): the connection log of the
    /// stored ride `ride_id` rendered in `format` — `json` or `text`. The
    /// export is a store call: it reads the ride record (`RideLogPort::
    /// read_record`) and renders both formats from the same stored rows, so
    /// neither can omit an entry the other contains. v0.1 has no screen entry
    /// for it (diagnostics is PLT-10, v0.4); the service call is the surface.
    pub(crate) fn export_connection_log(
        &mut self,
        ride_id: &str,
        format: &str,
    ) -> Result<String, ErrorDto> {
        let format = ConnectionLogFormat::parse(format).ok_or_else(|| {
            message_error(format!(
                "connection log format must be \"json\" or \"text\", got \"{format}\""
            ))
        })?;
        let ride = RideId::new(ride_id).map_err(|error| to_error(&AppError::Domain(error)))?;
        let record = self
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
    pub(crate) fn connection_log_preview(
        &mut self,
        format: &str,
    ) -> Result<ConnectionLogPreviewDto, ErrorDto> {
        let format = ConnectionLogExportFormat::parse(format).ok_or_else(|| {
            message_error(format!(
                "connection log format must be \"json\" or \"text\", got \"{format}\""
            ))
        })?;
        let found = sb_app::newest_logged_ride(&self.runtime.log, &self.runtime.log)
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
    pub(crate) fn export_connection_log_to(
        &mut self,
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
        let stored = sb_app::read_connection_log_for_export(&self.runtime.log, ride_id)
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

    /// `diagnostics {}` (BE-78, PLT-10, PLT-12, DSN-09): the local diagnostics
    /// answer — the build version (`env!("CARGO_PKG_VERSION")` at this edge),
    /// the schema version, the edge-read storage facts, the capability matrix
    /// read from the probe per call, the BE-51 connection-log preview and the
    /// RC-11 sync summary while a destination is configured — mapped onto the
    /// RC-12 `DiagnosticsDto`. Read-only: nothing is written and nothing is
    /// uploaded.
    pub(crate) fn diagnostics(
        &mut self,
        ignored_adverts: &[sb_ports::IgnoredAdvert],
    ) -> Result<DiagnosticsDto, ErrorDto> {
        Ok(diagnostics_dto(&self.diagnostics_view(ignored_adverts)?))
    }

    /// `error_reports {}` (PLT-10, DSN-09 diagnostics error-report surface): read
    /// the error-report directory back into the newest-first, capped report list
    /// (`ErrorReportsDto`). Read-only: nothing is written and nothing is
    /// uploaded.
    pub(crate) fn read_error_reports(&mut self) -> Result<ErrorReportsDto, ErrorDto> {
        let reports =
            sb_app::error_reports(self.error_reports.as_ref()).map_err(|error| to_error(&error))?;
        Ok(error_reports_dto(&reports))
    }

    /// `clear_error_reports {}` (PLT-10, DSN-09): delete every error report on
    /// the explicit operator action and answer the list after the delete (an
    /// empty list). Never uploads anything.
    pub(crate) fn clear_error_reports(&mut self) -> Result<ErrorReportsDto, ErrorDto> {
        sb_app::clear_error_reports(self.error_reports.as_ref())
            .map_err(|error| to_error(&error))?;
        self.read_error_reports()
    }

    /// `export_diagnostics { format, destinationPath }` (BE-78, PLT-10,
    /// DEV-10): render the one fact list of the diagnostics read as JSON or
    /// plain text and write it synchronously and atomically to exactly
    /// `destination_path` — the path the operator chose in the OS save dialog.
    /// Both formats carry the same entries (DEV-10's parity rule, by
    /// construction). An unknown format word, an empty path and an unwritable
    /// directory are non-retryable refusals that leave no temp or partial
    /// file. Nothing is uploaded (DSN-09 decision 8).
    pub(crate) fn export_diagnostics_to(
        &mut self,
        format: &str,
        destination_path: &str,
        ignored_adverts: &[sb_ports::IgnoredAdvert],
    ) -> Result<DiagnosticsReportDto, ErrorDto> {
        let format = sb_adapter_export::diagnostics::DiagnosticsExportFormat::parse(format)
            .ok_or_else(|| {
                message_error(format!(
                    "diagnostics report format must be \"json\" or \"text\", got \"{format}\""
                ))
            })?;
        if destination_path.trim().is_empty() {
            return Err(message_error("the export destination path is empty"));
        }
        let view = self.diagnostics_view(ignored_adverts)?;
        let entries = sb_app::report_entries(&view);
        let rendered = sb_adapter_export::diagnostics::export_diagnostics_report(&entries, format);
        let written =
            sb_adapter_export::write_export_file(Path::new(destination_path), rendered.as_bytes())
                .map_err(|error| to_error(&AppError::Port(error)))?;
        Ok(diagnostics_report_dto(
            format.word(),
            &written.file_name,
            written.byte_count,
            &written.place,
        ))
    }

    /// The diagnostics view both commands are built from (BE-78): the edge
    /// reads the storage facts and the connection-log preview, the core fills
    /// the capability matrix (probe read per call), the schema version and
    /// the sync summary.
    fn diagnostics_view(
        &mut self,
        ignored_adverts: &[sb_ports::IgnoredAdvert],
    ) -> Result<sb_app::DiagnosticsView, ErrorDto> {
        let data_dir = self.store_data_dir()?;
        let storage = self.storage_health(&data_dir)?;
        let preview = self.diagnostics_connection_log_preview()?;
        let ShellInner {
            runtime,
            sync_store,
            error_reports,
            ..
        } = self;
        // A dropped LAN-cluster advert travels with its reason into the
        // report export (CLU-01, issue 514) — never silently swallowed.
        sb_app::diagnostics(
            runtime.probe.as_ref(),
            env!("CARGO_PKG_VERSION"),
            &storage,
            &runtime.log,
            &preview,
            sb_app::DiagnosticsSyncPorts {
                switches: &*sync_store,
                queue: &*sync_store,
                records: &*sync_store,
                secrets: runtime.secrets.as_ref(),
                log: &runtime.log,
            },
            error_reports.as_ref(),
            ignored_adverts,
        )
        .map_err(|error| to_error(&error))
    }

    /// The storage facts of the diagnostics read (BE-78, PLT-10): the shell
    /// edge reads the filesystem and the store — the database file's size in
    /// bytes, the free space on its volume in bytes (`free_bytes_on_volume`),
    /// the finalised ride count and the template count. A missing database
    /// file or an unreadable volume is a loud non-retryable store error, never
    /// a silent zero.
    fn storage_health(&self, data_dir: &Path) -> Result<sb_app::StorageHealth, ErrorDto> {
        let database_path = data_dir.join(DATABASE_FILE_NAME);
        let database_bytes = std::fs::metadata(&database_path)
            .map_err(|error| {
                to_error(&AppError::Port(PortError::Store(format!(
                    "could not read the size of {}: {error}",
                    database_path.display()
                ))))
            })?
            .len();
        let free_bytes =
            free_bytes_on_volume(data_dir).map_err(|error| to_error(&AppError::Port(error)))?;
        let listing = sb_app::ride_history(
            &self.runtime.log,
            self.runtime.clock.as_ref(),
            &sb_app::HistoryQuery {
                range: HistoryRange::All,
                workout_id: None,
                sort: HistorySort::Newest,
            },
        )
        .map_err(|error| to_error(&error))?;
        let ride_count = u32::try_from(listing.matched_count()).unwrap_or(u32::MAX);
        Ok(sb_app::StorageHealth {
            database_bytes,
            free_bytes,
            ride_count,
            template_count: self.runtime.library.loaded_count(),
        })
    }

    /// The BE-51 connection-log preview the diagnostics read carries (BE-78):
    /// the newest finalised ride with a connection log in the default `json`
    /// format — the shell edge supplies the ride's local start stamp — or the
    /// frozen no-ride shape.
    fn diagnostics_connection_log_preview(&self) -> Result<sb_app::ConnectionLogPreview, ErrorDto> {
        let format = ConnectionLogExportFormat::Json;
        let Some(stored) = sb_app::newest_logged_ride(&self.runtime.log, &self.runtime.log)
            .map_err(|error| to_error(&error))?
        else {
            return Ok(sb_app::no_connection_log_preview(format));
        };
        let started_local = local_stamp(stored.started_at_epoch_ms)
            .ok_or_else(|| message_error("the ride's start time is outside the calendar range"))?;
        Ok(sb_app::connection_log_preview(
            &stored,
            format,
            started_local,
        ))
    }

    /// The OS suspended the app or the BLE stack mid-ride (PLT-22, DEV-06):
    /// the gaps written from now on carry `os_suspended` and the core raises
    /// its one standing `Radio suspended` notice. A no-op without a running
    /// ride. The shell's platform layer calls this when the OS reports a
    /// suspension and [`Self::note_os_resumed`] when the app is back.
    pub(crate) fn note_os_suspended(&mut self) {
        self.host.note_os_suspended();
        self.publish_after_os_signal();
    }

    /// The app is back in the foreground after an OS suspension (PLT-22,
    /// DEV-06): later gaps take their cause from the link again and the
    /// standing `Radio suspended` notice resolves.
    pub(crate) fn note_os_resumed(&mut self) {
        self.host.note_os_resumed();
        self.publish_after_os_signal();
    }

    /// One OS radio signal forwarded from the phone's platform bridge
    /// (BE-104, PLT-22, DEV-06, D-APK-12 (7)): `Suspended` and `Resumed`
    /// forward to the core's `note_os_suspended` / `note_os_resumed`;
    /// `Background` (`onStop`) remembers the ride's sample count and
    /// `Foreground` (`onResume`, after `away_ms`) states the suspension when
    /// the ride was away past twice the expected period with no sample in
    /// between. A signal while no ride runs changes nothing.
    pub(crate) fn os_radio_signal(&mut self, signal: OsRadioSignal) {
        match signal {
            OsRadioSignal::Suspended => self.note_os_suspended(),
            OsRadioSignal::Resumed => self.note_os_resumed(),
            OsRadioSignal::Background => {
                self.background_samples = self.ride_active.then(|| self.host.sample_count());
            }
            OsRadioSignal::Foreground { away_ms } => {
                let before = self.background_samples.take();
                if let Some(before) = before
                    && self.ride_active
                    && away_ms >= BACKGROUND_SUSPEND_MS
                    && self.host.sample_count() == before
                    && !self.host.stack_suspended()
                {
                    // The app was away long enough for a sample and none
                    // arrived: the OS suspended the ride's sources while the
                    // screen was off or the app was in the background.
                    self.note_os_suspended();
                }
            }
        }
    }

    /// Republish the running ride's snapshot after an OS signal (BE-104): the
    /// standing `Radio suspended` notice and the stale flags must reach the
    /// screen on the next poll without waiting for the 1 Hz tick.
    fn publish_after_os_signal(&mut self) {
        if !self.ride_active {
            return;
        }
        let snapshot = {
            let clock = Arc::clone(&self.runtime.clock);
            session_state(&self.host.snapshot_for(clock.as_ref()))
        };
        self.publish(snapshot);
    }

    /// True while the OS is reported to have suspended the stack (PLT-22,
    /// DEV-06).
    pub(crate) fn stack_suspended(&mut self) -> bool {
        self.host.stack_suspended()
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
    pub(crate) fn home_state(&mut self) -> Result<HomeDto, ErrorDto> {
        self.refresh_linked_devices();
        let today = self.today()?;
        self.refresh_preselection(&today)?;
        let planned = planned_from(&self.runtime.log, &self.runtime.library, &today)
            .map_err(|error| to_error(&error))?;
        let planned_today = planned
            .iter()
            .filter(|row| row.date == today)
            .map(|row| planned_entry_dto(row, &self.runtime.library, self.settings.ftp_w))
            .collect();
        Ok(HomeDto {
            preselected_id: self.host.preselect_id().map(|id| id.as_str().to_owned()),
            planned_today,
            devices: self.device_lines(),
            unfinished_ride_id: self
                .host
                .unfinished_ride_id()
                .map(|id| id.as_str().to_owned()),
            can_free_ride: self.host.state() != SessionState::Running
                && self.host.unfinished_ride_id().is_none(),
            ftp_is_default: self.settings.ftp_is_default,
        })
    }

    /// `workout_library` (UI-09, tap 1): the four slots, user workouts and
    /// the pre-selected row, each with its thumbnail profile. An imported
    /// template carries its source word and `source removed` mark and
    /// `importEnabled` mirrors the `template/library download` switch
    /// (SYNC-17, UI-50) — both read from the template folder's own `import`
    /// blocks (BE-86), so the library row and the stored file never disagree.
    pub(crate) fn workout_library(&mut self) -> Result<WorkoutLibraryDto, ErrorDto> {
        let today = self.today()?;
        self.refresh_preselection(&today)?;
        let preselected = self.host.preselect_id();
        let imports = self.library_imports()?;
        Ok(library_dto_with_imports(
            self.host.library(),
            preselected.as_ref(),
            self.settings.ftp_w,
            &imports,
        ))
    }

    /// The import provenance of the library read (SYNC-17, UI-50): each
    /// imported template's source word and `source removed` mark from the
    /// template files' `import` blocks, keyed by template id, plus whether
    /// the intervals `template/library download` switch is on. A starter or
    /// the athlete's own template carries no provenance and no entry here.
    fn library_imports(&mut self) -> Result<LibraryImports, ErrorDto> {
        let enabled = self
            .sync_store
            .sync_switches(SYNC_DESTINATION)
            .map_err(port_error)?
            .is_on(SyncSwitchKind::TemplateLibrary);
        let data_dir = self.store_data_dir()?;
        let folder = TemplateFolder::open_existing_in_data_dir(&data_dir);
        let templates = folder.library_templates().map_err(port_error)?;
        let rows = templates
            .into_iter()
            .filter_map(|entry| {
                let provenance = entry.provenance?;
                Some((
                    entry.template.id.as_str().to_owned(),
                    LibraryRowImport {
                        source: provenance.source.word(),
                        source_removed: provenance.source_removed,
                    },
                ))
            })
            .collect();
        Ok(LibraryImports { rows, enabled })
    }

    /// `restore_starter_workouts` (WKT-25, BE-74, D-V4-14): re-add every
    /// missing starter of the shipped library through the template folder
    /// (the source port owns the folder), leave existing files and edits
    /// untouched and delete nothing; answer the re-added and kept starter
    /// template ids. The in-memory library and the §8.6 pre-selection are
    /// refreshed so the chooser lists a restored starter at once; a running
    /// ride is never rebuilt.
    pub(crate) fn restore_starter_workouts(&mut self) -> Result<StarterRestoreDto, ErrorDto> {
        let data_dir = self.store_data_dir()?;
        let source =
            TemplateFolder::open_in_data_dir(&data_dir, &self.runtime.log).map_err(port_error)?;
        let restored = sb_app::restore_starters(&source).map_err(|error| to_error(&error))?;
        let library = sb_app::WorkoutLibrary::load(&source).map_err(|error| to_error(&error))?;
        let answer = starter_restore_dto(&restored);
        self.runtime.library = library;
        if self.host.state() != SessionState::Running {
            self.rebuild_host();
            let today = self.today()?;
            self.refresh_preselection(&today)?;
        }
        Ok(answer)
    }

    /// `choose_workout` (tap 2): build the session plan and return the
    /// pre-ride check. After a finished ride the host is reset first so the
    /// next workout starts from `Idle` again.
    pub(crate) fn choose_workout(&mut self, workout_id: &str) -> Result<PreRideDto, ErrorDto> {
        self.refresh_linked_devices();
        if self.host.state() == SessionState::Running && !self.ride_active {
            self.rebuild_host();
        }
        let view = self
            .host
            .choose(workout_id)
            .map_err(|error| to_error(&error))?;
        Ok(self.pre_ride_dto(&view))
    }

    /// `set_repeats` (WKT-06, WKT-08): the repeat stepper before Start.
    pub(crate) fn set_repeats(&mut self, count: u16) -> Result<PreRideDto, ErrorDto> {
        let view = self
            .host
            .set_repeats(count)
            .map_err(|error| to_error(&error))?;
        Ok(self.pre_ride_dto(&view))
    }

    /// `pre_ride_check` (UI-10, tap 3): the pre-ride view of the selected
    /// workout with the device lines and the carried mode.
    pub(crate) fn pre_ride_check(&mut self) -> Result<PreRideDto, ErrorDto> {
        self.refresh_linked_devices();
        let view = self
            .host
            .pre_ride()
            .ok_or_else(|| message_error("no workout is selected"))?;
        Ok(self.pre_ride_dto(&view))
    }

    /// `ride_summary` (UI-15, WKT-23, RC-03): the summary of the last finished
    /// ride, recomputed from the stored record (BE-05).
    pub(crate) fn ride_summary(&mut self) -> Result<SummaryDto, ErrorDto> {
        let finished = self
            .last_finished
            .as_ref()
            .ok_or_else(|| message_error("no ride has finished yet"))?;
        self.summary_of(finished).map_err(|error| to_error(&error))
    }

    /// `ride_history` (DATA-03, RC-04, BE-34 use case, BE-35 command): the
    /// finalised rides matching the query — the core computes the 30-day
    /// cutoff from the shell's clock port and applies the template filter and
    /// the sort through `HistoryPort` — mapped to the wire DTO together with
    /// the distinct templates for the chip and `matchedCount`. The range and
    /// sort words are the RC-04 literals (`30d`/`all`, `newest`/`oldest`);
    /// any other value is refused non-retryable before anything is read.
    pub(crate) fn ride_history(&mut self, query: &HistoryQueryDto) -> Result<HistoryDto, ErrorDto> {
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
        let listing = sb_app::ride_history(&self.runtime.log, self.runtime.clock.as_ref(), &query)
            .map_err(|error| to_error(&error))?;
        let mut dto = history_dto(&listing);
        // BE-62, PLT-05, D-V4-9, Q51 = a: the ride's own sync word is the
        // projected stored state — `localOnly` while `ride upload` is off
        // (kept rows included), else the stored state's ride word.
        let upload_on = self
            .sync_store
            .sync_switches(SYNC_DESTINATION)
            .map_err(port_error)?
            .is_on(SyncSwitchKind::RideUpload);
        for row in &mut dto.rides {
            let ride =
                RideId::new(&row.ride_id).map_err(|error| to_error(&AppError::Domain(error)))?;
            let state = self
                .sync_store
                .ride_state(&ride, SYNC_DESTINATION)
                .map_err(port_error)?
                .map(|record| record.state);
            row.sync_state = projected_ride_sync_word(upload_on, state).word();
        }
        Ok(dto)
    }

    /// `ride_detail` (DATA-04, RC-05, ANA-10, BE-35 command): the summary of
    /// any finalised ride, not only the last one. The use case reads the
    /// stored record, prefers the executed plan stored with it (BE-29, BE-33)
    /// and fills the RC-05 snapshot, workout-name and resolved export
    /// sample-count fields; `summary`/`ride_summary` for the last finished
    /// ride stay unchanged. An unknown or unfinished (unfinalised) ride is a
    /// non-retryable `ErrorDto`.
    pub(crate) fn ride_detail(&mut self, ride_id: &str) -> Result<SummaryDto, ErrorDto> {
        let detail = sb_app::ride_detail(&self.runtime.log, &self.runtime.log, ride_id)
            .map_err(|error| to_error(&error))?;
        let mut dto = ride_detail_dto(&detail);
        self.apply_ride_sync_facts(&mut dto, ride_id)
            .map_err(|error| to_error(&error))?;
        Ok(dto)
    }

    // --- Data actions: duplicates, retention and delete (RC-07, BE-41, BE-42) ---

    /// `retention_state` (DATA-09, RC-07, Q29 = a, BE-42; UI-31): the durable
    /// retention policy word the settings table stores
    /// (`Settings::load().retention_policy`) and the consequence preview for
    /// that stored policy — the count the Settings route prints, never bytes.
    /// Reading writes nothing and deletes nothing (NFR-15).
    pub(crate) fn retention_state(&mut self) -> Result<RetentionStateDto, ErrorDto> {
        let policy = {
            let usecase = Settings::new(&mut self.runtime.log);
            usecase
                .load()
                .map_err(|error| to_error(&error))?
                .retention_policy
        };
        let preview =
            sb_app::retention_preview(&self.runtime.log, self.runtime.clock.as_ref(), policy)
                .map_err(|error| to_error(&error))?;
        Ok(retention_state_dto(policy, &preview))
    }

    /// `retention_preview` (DATA-09, RC-07, Q29 = a, BE-42; UI-31): the
    /// consequence count for one policy — the core computes the calendar-month
    /// cutoff from the shell's clock port and the store counts the finalised
    /// rides older than it. A count only, never bytes, and it deletes nothing
    /// (NFR-15).
    pub(crate) fn retention_preview(
        &mut self,
        policy: RetentionPolicyDto,
    ) -> Result<RetentionPreviewDto, ErrorDto> {
        let policy: sb_app::RetentionPolicy = policy.into();
        let preview =
            sb_app::retention_preview(&self.runtime.log, self.runtime.clock.as_ref(), policy)
                .map_err(|error| to_error(&error))?;
        Ok(retention_preview_dto(&preview))
    }

    /// `save_retention_policy` (DATA-09, RC-07, Q29 = a, BE-42; UI-31
    /// `Apply retention`): store the policy durably through the settings use
    /// case and answer the stored state. A setting, not an action — writing
    /// `months12` or `months6` deletes nothing (NFR-15).
    pub(crate) fn save_retention_policy(
        &mut self,
        policy: RetentionPolicyDto,
    ) -> Result<RetentionStateDto, ErrorDto> {
        let policy: sb_app::RetentionPolicy = policy.into();
        let stored = {
            let mut usecase = Settings::new(&mut self.runtime.log);
            usecase
                .set_retention_policy(policy)
                .map_err(|error| to_error(&error))?
        };
        self.settings = stored.clone();
        let preview = sb_app::retention_preview(
            &self.runtime.log,
            self.runtime.clock.as_ref(),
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
    pub(crate) fn delete_ride(
        &mut self,
        ride_id: &str,
        confirmed: bool,
    ) -> Result<DeleteRideResultDto, ErrorDto> {
        let deleted = {
            let ShellInner {
                runtime,
                sync_signal,
                ..
            } = self;
            let deleted =
                sb_app::delete_ride(&mut runtime.log, &*runtime.clock, ride_id, confirmed)
                    .map_err(|error| to_error(&error))?;
            // The confirmed delete cleared the ride's working sync rows in the
            // tombstone's transaction (BE-67); wake the runner so a wait on a
            // removed queue row is recomputed.
            sync_signal.wake();
            deleted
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
    pub(crate) fn delete_expired_rides(
        &mut self,
        policy: RetentionPolicyDto,
        confirmed: bool,
    ) -> Result<Vec<DeleteRideResultDto>, ErrorDto> {
        let policy: sb_app::RetentionPolicy = policy.into();
        let deleted = {
            let ShellInner {
                runtime,
                sync_signal,
                ..
            } = self;
            let deleted =
                sb_app::delete_expired_rides(&mut runtime.log, &*runtime.clock, policy, confirmed)
                    .map_err(|error| to_error(&error))?;
            if !deleted.is_empty() {
                sync_signal.wake();
            }
            deleted
        };
        Ok(deleted.iter().map(delete_ride_result_dto).collect())
    }

    /// `duplicate_candidates` (DATA-07, RC-07, Q36 = b, BE-41): the detected
    /// duplicate pair evidence over the finalised rides. No v0.2 screen calls
    /// this — the duplicate dialog is deferred to v0.4 — and nothing is
    /// written.
    pub(crate) fn duplicate_candidates(&mut self) -> Result<Vec<DuplicateCandidateDto>, ErrorDto> {
        let candidates =
            sb_app::duplicate_candidates(&self.runtime.log).map_err(|error| to_error(&error))?;
        Ok(duplicate_candidates_dto(&candidates))
    }

    /// `merge_rides` (DATA-07, RC-07, Q36 = b, BE-41): fold one duplicate
    /// ride into its primary through the one insert-only `ride_merges` row at
    /// the shell clock's instant — neither raw log is deleted, copied or
    /// resampled. The same ride named twice is refused non-retryable.
    pub(crate) fn merge_rides(
        &mut self,
        request: &MergeRidesDto,
    ) -> Result<MergeResultDto, ErrorDto> {
        let merge = {
            let ShellInner { runtime, .. } = self;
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
    pub(crate) fn export_preview(
        &mut self,
        ride_id: &str,
        format: ExportFormatDto,
    ) -> Result<ExportPreviewDto, ErrorDto> {
        let format: ExportFormat = format.into();
        let stored = sb_app::read_for_export(&self.runtime.log, ride_id)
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
    pub(crate) fn export_ride(
        &mut self,
        ride_id: &str,
        format: ExportFormatDto,
        destination_path: &str,
    ) -> Result<ExportResultDto, ErrorDto> {
        let format: ExportFormat = format.into();
        if destination_path.trim().is_empty() {
            return Err(message_error("the export destination path is empty"));
        }
        let stored = sb_app::read_for_export(&self.runtime.log, ride_id)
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

    /// `backup_preview {}` (UI-44, DATA-10, D-V4-16): the save dialog's default
    /// file name, computed by the core from the shell clock's local backup
    /// stamp (`local_backup_stamp`, as BE-73 built it) —
    /// `statsbiker-backup-YYYYMMDD-HHMMSS.json`. Read-only: no file is opened
    /// and nothing is written; the UI formats no date and builds no name.
    pub(crate) fn backup_preview(&mut self) -> Result<BackupPreviewDto, ErrorDto> {
        let now_ms = self.runtime.clock.epoch_millis();
        let stamp = local_backup_stamp(now_ms)
            .ok_or_else(|| message_error("the wall clock is outside the calendar range"))?;
        Ok(backup_preview_dto(&sb_app::suggested_backup_file_name(
            stamp,
        )))
    }

    /// `restore_preview { sourcePath }` (UI-44, DATA-10): the facts of the
    /// backup document at `source_path` — its `format_version` and how many
    /// rides its `rides` section lists — read before the destructive
    /// confirmation. Reading the facts writes nothing: the document's
    /// `format_version` is validated first (BE-73's `restore_report_from`), so
    /// a document whose version is newer than this app reads is refused
    /// non-retryably, naming the version, and the store is left untouched. An
    /// empty path and an unreadable or malformed file are non-retryable too.
    pub(crate) fn restore_preview(
        &mut self,
        source_path: &str,
    ) -> Result<RestorePreviewDto, ErrorDto> {
        if source_path.trim().is_empty() {
            return Err(message_error("the backup source path is empty"));
        }
        let files = sb_adapter_export::BackupFiles::new();
        let facts =
            sb_app::restore_report_from(&files, source_path).map_err(|error| to_error(&error))?;
        Ok(restore_preview_dto(&facts))
    }

    /// `backup_store` (BE-73, DATA-10): dump the full store through the
    /// documented format (`StoreExportPort`) and write the document
    /// atomically to `destination_path` with the export writer's helper
    /// (`BackupFilesPort`: a temp file beside the target, synced, then renamed
    /// over it). The suggested dialog default is the core's
    /// `statsbiker-backup-YYYYMMDD-HHMMSS.json`; the path is the one the
    /// operator chose. A failed write leaves no partial file and a previous
    /// file at that path stays whole; a refused document and an empty path
    /// are non-retryable. No job, progress or cancel-while-writing.
    pub(crate) fn backup_store(
        &mut self,
        destination_path: &str,
    ) -> Result<BackupResultDto, ErrorDto> {
        if destination_path.trim().is_empty() {
            return Err(message_error("the backup destination path is empty"));
        }
        let data_dir = self.store_data_dir()?;
        let templates =
            TemplateFolder::open_in_data_dir(&data_dir, &self.runtime.log).map_err(port_error)?;
        let export = FullStoreExport::new(&self.runtime.log, &templates);
        let files = sb_adapter_export::BackupFiles::new();
        let written = sb_app::backup_store(&export, &files, destination_path)
            .map_err(|error| to_error(&error))?;
        Ok(backup_result_dto(&written))
    }

    /// `restore_backup` (BE-73, DATA-10): restore the backup document at
    /// `source_path` into this shell's data directory — the fresh instance
    /// the operator chose — and answer the restore report.
    ///
    /// **Refusals before any write:** the command refuses without `confirmed`
    /// (NFR-15); the document's `format_version` is read and validated before
    /// anything else, so a newer version answers a non-retryable refusal and
    /// leaves the store untouched; and the open store must be fresh (no ride
    /// at all — history list and unfinished ride both empty), otherwise the
    /// restore is refused and the live store stays whole.
    ///
    /// A fresh store opened by the shell already holds its empty database
    /// and the seeded starter folder, which the store adapter's restore
    /// refuses as a non-empty target. The fresh store's files are therefore
    /// set aside in a sibling safety directory (the open handles are parked on
    /// a placeholder store in the temp dir first so the files are closed), the
    /// document is restored into the now-empty data directory, and the shell
    /// reopens the restored store, library, settings and session host. A
    /// failed restore puts the fresh store back and reopens it, so the shell
    /// is never left pointing at a half-restored directory.
    pub(crate) fn restore_backup(
        &mut self,
        source_path: &str,
        confirmed: bool,
    ) -> Result<RestoreResultDto, ErrorDto> {
        if !confirmed {
            return Err(to_error(&AppError::RestoreNotConfirmed));
        }
        if source_path.trim().is_empty() {
            return Err(message_error("the backup source path is empty"));
        }
        let files = sb_adapter_export::BackupFiles::new();
        // The document is read and its format version validated before
        // anything is written: a newer version is refused non-retryably here.
        let _facts =
            sb_app::restore_report_from(&files, source_path).map_err(|error| to_error(&error))?;
        // Restore is into a fresh instance only: the open data directory must
        // hold no ride.
        let rides = sb_app::restore_target_rides(&self.runtime.log, &self.runtime.log)
            .map_err(|error| to_error(&error))?;
        if rides > 0 {
            return Err(to_error(&AppError::RestoreTargetNotFresh { rides }));
        }
        let data_dir = self.store_data_dir()?;
        let (placeholder_dir, safety_dir) = restore_scratch_paths(&data_dir);
        let placeholder = SqliteStore::open_in_data_dir(&placeholder_dir).map_err(port_error)?;
        let placeholder_sync = placeholder.reopen().map_err(port_error)?;
        let old_log = std::mem::replace(&mut self.runtime.log, placeholder);
        let old_sync = std::mem::replace(&mut self.sync_store, placeholder_sync);
        drop(old_log);
        drop(old_sync);
        let outcome = match park_fresh_store(&data_dir, &safety_dir) {
            Ok(()) => {
                let mut restore = FullStoreRestore::new(&data_dir);
                sb_app::restore_into_fresh(&mut restore, &files, source_path)
                    .map_err(|error| to_error(&error))
            }
            Err(error) => Err(error),
        };
        match outcome {
            Ok(report) => {
                let _ = std::fs::remove_dir_all(&safety_dir);
                let reloaded = self.reload_store(&data_dir);
                let _ = std::fs::remove_dir_all(&placeholder_dir);
                reloaded?;
                Ok(restore_result_dto(
                    report.format_version,
                    report.rides,
                    report.templates,
                    report.settings,
                    report.skipped_operational,
                ))
            }
            Err(error) => {
                let _ = unpark_fresh_store(&safety_dir, &data_dir);
                let _ = std::fs::remove_dir_all(&safety_dir);
                let _ = self.reload_store(&data_dir);
                let _ = std::fs::remove_dir_all(&placeholder_dir);
                Err(error)
            }
        }
    }

    /// `schema_status {}` (BE-70, PLT-09, DSN-08 item 7): the schema block's
    /// facts — the version the open store runs at, the newest migration run's
    /// from/to and instant, the newest pre-migration backup with the ride
    /// count the backup file itself holds, and whether a rollback is offered
    /// (with the reason when there is no backup). Read-only: nothing is
    /// migrated, written or rolled back. A store the adapter cannot read is a
    /// non-retryable `ErrorDto` naming what is wrong.
    pub(crate) fn schema_status(&mut self) -> Result<SchemaStatusDto, ErrorDto> {
        let view = sb_app::schema_status(&self.runtime.log).map_err(|error| to_error(&error))?;
        Ok(schema_status_dto(&view))
    }

    /// `rollback_schema { confirmed }` (BE-70, PLT-09, D-V4-13, NFR-15): put
    /// the newest pre-migration backup back over the database through
    /// `SchemaPort::rollback_pre_migration` and answer the schema version the
    /// store now runs at.
    ///
    /// **Refused without `confirmed`** — a non-retryable `ErrorDto`, nothing
    /// read or changed. **Refused without a backup** by the port's permanent
    /// `PortError::Store` naming the reason; a corrupt backup is refused with
    /// the live database untouched.
    ///
    /// The second WAL connection of the newer schema (`sync_store`) is parked
    /// on an in-memory placeholder after a successful rollback: the file it
    /// held is no longer the database, and a commit through it could write a
    /// stale page over the restored one. Nothing is reloaded or migrated here
    /// — the running build is newer than the store it now holds, so the
    /// operator closes the app and goes back to the older build
    /// (`docs/architecture/migrations.md` §5); a restart of this build would
    /// migrate the restored store again.
    pub(crate) fn rollback_schema(
        &mut self,
        confirmed: bool,
    ) -> Result<SchemaRollbackDto, ErrorDto> {
        let version = sb_app::rollback_schema(&mut self.runtime.log, confirmed)
            .map_err(|error| to_error(&error))?;
        let placeholder = SqliteStore::open(":memory:").map_err(port_error)?;
        let stale = std::mem::replace(&mut self.sync_store, placeholder);
        drop(stale);
        Ok(schema_rollback_dto(version))
    }

    /// The data directory the open store lives in (BE-73): the parent of the
    /// database file, where the template folder and the restore target sit.
    fn store_data_dir(&self) -> Result<PathBuf, ErrorDto> {
        self.runtime
            .log
            .data_dir()
            .map(Path::to_path_buf)
            .ok_or_else(|| message_error("the open store has no data directory"))
    }

    /// Reopen the store at `data_dir` and rebuild the shell's in-memory views
    /// from it (BE-73, after a restore): the database, the second sync
    /// connection, the template library, the settings, the per-metric source
    /// priority and an idle session host with the recovered unfinished ride
    /// (none in a restored fresh store) and the home pre-selection. The open
    /// handles are replaced (the old ones drop) and the session snapshot is
    /// published again.
    fn reload_store(&mut self, data_dir: &Path) -> Result<(), ErrorDto> {
        let log = SqliteStore::open_in_data_dir(data_dir).map_err(port_error)?;
        self.runtime.log = log;
        self.sync_store = self.runtime.log.reopen().map_err(port_error)?;
        let source =
            TemplateFolder::open_in_data_dir(data_dir, &self.runtime.log).map_err(port_error)?;
        let library = sb_app::WorkoutLibrary::load(&source).map_err(|error| to_error(&error))?;
        self.runtime.library = library;
        let settings = {
            let usecase = Settings::new(&mut self.runtime.log);
            usecase.load().map_err(|error| to_error(&error))?
        };
        let source_priority = {
            let usecase = Settings::new(&mut self.runtime.log);
            usecase
                .load_source_priority()
                .map_err(|error| to_error(&error))?
        };
        let today = local_date(self.runtime.clock.epoch_millis())
            .ok_or_else(|| message_error("the system clock is outside the calendar range"))?;
        let mut host = SessionHost::new(
            self.runtime.library.clone(),
            session_settings(&settings, &source_priority),
        );
        host.set_no_device();
        let preselected = preselect_workout(&self.runtime.log, &self.runtime.library, &today)
            .map_err(|error| to_error(&error))?;
        host.set_preselection(preselected);
        {
            let mut ports = session_ports(&mut self.runtime);
            host.recover(&mut ports).map_err(|error| to_error(&error))?;
        }
        let snapshot = {
            let mut ports = session_ports(&mut self.runtime);
            session_state(&host.snapshot(&mut ports))
        };
        self.host = host;
        self.settings = settings;
        self.source_priority = source_priority;
        self.paired = None;
        self.ride_active = false;
        self.last_finished = None;
        self.publish(snapshot);
        Ok(())
    }

    /// `start_fresh` (DATA-01, BE-27): `Start fresh` finalises the ride the
    /// store recovered — one `EndedBy(athlete)` mark at the restart moment
    /// plus the finalisation marker — so the next `go` / `start_free_ride`
    /// mints a new ride id, and answers with the summary recomputed from the
    /// raw stored record (DATA-06). Refused when no unfinished ride waits.
    pub(crate) fn start_fresh(&mut self) -> Result<SummaryDto, ErrorDto> {
        let finalised = {
            let ShellInner { runtime, host, .. } = self;
            let mut ports = session_ports(runtime);
            host.start_fresh(&mut ports)
                .map_err(|error| to_error(&error))?
        };
        let finished = FinishedRide {
            ride: finalised.ride.clone(),
            finalised: true,
        };
        let summary = self
            .summary_of(&finished)
            .map_err(|error| to_error(&error))?;
        self.last_finished = Some(finished);
        Ok(summary)
    }

    /// Run one state-changing ride command, publish the snapshot it returns
    /// and hand the DTO back. Every ride command except `go` and `finish_ride`
    /// has this exact shape.
    fn update_ride(
        &mut self,
        action: impl FnOnce(
            &mut SessionHost,
            &mut SessionPorts<'_>,
        ) -> Result<sb_app::SessionSnapshot, AppError>,
    ) -> Result<SessionStateDto, ErrorDto> {
        let dto = {
            let ShellInner { runtime, host, .. } = self;
            let mut ports = session_ports(runtime);
            let snapshot = action(host, &mut ports).map_err(|error| to_error(&error))?;
            session_state(&snapshot)
        };
        Ok(self.publish(dto))
    }

    /// `reopen_notice` (NTC-01): a tap on the standing notice row reopens the
    /// announcement as a new occurrence with its own 8 s; the returned
    /// snapshot carries the fresh `raisedAtMs`/`clearsAtMs` pair. While the
    /// announcement is still visible the deadline is fixed and the command is
    /// a no-op; an unknown or resolved notice id is refused non-retryable
    /// (`AppError::NoticeNotFound` through `error_dto`).
    pub(crate) fn reopen_notice(&mut self, notice_id: &str) -> Result<SessionStateDto, ErrorDto> {
        self.update_ride(|host, ports| host.reopen_notice(ports, notice_id))
    }

    /// `finish_ride` (WKT-22, DATA-02): finalise once, stop the tick thread
    /// and return the summary computed from the stored ride. A second call
    /// returns the same finalisation (the same recomputed summary).
    pub(crate) fn finish_ride(&mut self) -> Result<SummaryDto, ErrorDto> {
        // A second finish right after the first: the host was reset to Idle
        // and the last finished ride is still the answer (DATA-02, idempotent).
        if self.host.state() == SessionState::Idle
            && let Some(finished) = self.last_finished.as_ref()
        {
            return self.summary_of(finished).map_err(|error| to_error(&error));
        }
        let finalised = {
            let ShellInner { runtime, host, .. } = self;
            let mut ports = session_ports(runtime);
            host.finish(&mut ports).map_err(|error| to_error(&error))?
        };
        self.persist_gear_watts();
        let finished = FinishedRide {
            ride: finalised.ride.clone(),
            finalised: true,
        };
        // BE-62, SYNC-02, SYNC-16: a finished ride is queued for every
        // destination whose `ride upload` is on (BE-80: one switches row and
        // one queue per destination), then the `sb-sync` runner is woken. The
        // enqueue never fails the finish: the ride is already finalised, and
        // sync stays off the ride's path (SYNC-07).
        let now_ms = self.runtime.clock.epoch_millis() as i64;
        {
            let ShellInner {
                runtime,
                sync_store,
                ..
            } = self;
            for destination in SyncDestination::ALL {
                let _ = sb_app::enqueue_if_enabled(
                    destination,
                    &runtime.log,
                    &runtime.log,
                    &mut *sync_store,
                    finished.ride.as_str(),
                    now_ms,
                );
            }
        }
        self.sync_signal.wake();
        let summary = self
            .summary_of(&finished)
            .map_err(|error| to_error(&error))?;
        self.last_finished = Some(finished);
        self.ride_active = false;
        self.rebuild_host();
        // WKT-20, §8.6: back at Idle, the chooser pre-selects today's first
        // planned entry, else the last workout ridden (the one that just
        // ended), else the first template.
        let today = self.today()?;
        self.refresh_preselection(&today)?;
        let idle = {
            let ShellInner { runtime, host, .. } = self;
            let mut ports = session_ports(runtime);
            session_state(&host.snapshot(&mut ports))
        };
        self.publish(idle);
        Ok(summary)
    }

    /// §8.8 rule 5: a controllable trainer that does not expose the
    /// simulation control refuses SIM. A shell with no paired trainer
    /// (DEV-05) or a read-only one (DEV-01, no Control Point) has no control
    /// channel at all: nothing is enforced and nothing is written on the
    /// switch, so SIM is allowed and the use case performs the switch as a
    /// pure mode change without a release write.
    fn supports_sim(&mut self) -> bool {
        self.paired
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
    /// pre-ride stepper of UI-19 keeps using `save_settings`, which answers
    /// with the rebuilt [`SaveSettingsAnswerDto`] (the athlete settings read
    /// and, while a workout is selected, the rebuilt pre-ride check). An
    /// unconfirmed edit never reaches this
    /// command: a cancel is decided before anything is written (WKT-16).
    pub(crate) fn set_ftp(&mut self, ftp_w: u16) -> Result<SessionStateDto, ErrorDto> {
        let ftp =
            sb_domain::Watt::new(ftp_w).map_err(|error| to_error(&AppError::Domain(error)))?;
        let stored = {
            let mut usecase = Settings::new(&mut self.runtime.log);
            usecase.set_ftp(ftp).map_err(|error| to_error(&error))?
        };
        self.settings = stored;
        // BE-84 (SYNC-15): the athlete record names the source and time of
        // the confirmed value — `local` at this instant — so a `twoWay` run
        // can tell a locally confirmed FTP from the 200 W default and knows
        // when it was confirmed.
        let now_ms = self.runtime.clock.epoch_millis() as i64;
        sb_app::record_local_ftp_confirmation(
            &mut self.runtime.log,
            sb_app::ATHLETE_VALUE_DESTINATION,
            ftp,
            now_ms,
        )
        .map_err(|error| to_error(&error))?;
        let ((), snapshot) = self.ride_intent(move |host, ports| {
            let (_snapshot, ticket) = host.set_ftp_intent(ports, ftp)?;
            Ok(((), ticket))
        })?;
        Ok(snapshot)
    }

    /// `save_settings` (UI-19, PLT-15, WKT-16, issue #461): write the athlete
    /// FTP the laptop L02 check, the Setup screen and the Settings FTP dialog
    /// edit, durably (NFR-33), and answer with the rebuilt reads — the
    /// athlete settings read model (`effectiveFtpW`, `ftpIsDefault`, the power
    /// zones' watt ranges at the new FTP) and, while a workout is selected,
    /// the rebuilt pre-ride check ([`SaveSettingsAnswerDto`]).
    ///
    /// The write needs **no selected workout**: the idle host holds no
    /// selection on Setup and in the Settings FTP dialog, so no
    /// `host.pre_ride().is_none()` refusal gates the write. A `Selected` plan
    /// is re-priced by the rebuild; an FTP confirmed while a ride runs goes
    /// through [`Self::set_ftp`] (ADR-0020) — this path leaves the running
    /// host untouched and answers `preRide: null`. A patch with no value set
    /// is refused before anything is written (and changes nothing), and the
    /// answer is built from the value the write returned — no fallible read
    /// after the commit — so a failed answer can never leave the store
    /// written-but-errored.
    /// BE-40: the patch names only FTP — the stored
    /// max HR and its source are untouched by a `save_settings` write. The
    /// start scale is not a setting (operator rule 2026-12-20): every new ride
    /// starts at 100 %, so the patch carries no scale field.
    pub(crate) fn save_settings(
        &mut self,
        patch: &SaveSettingsDto,
    ) -> Result<SaveSettingsAnswerDto, ErrorDto> {
        if patch.ftp_w.is_none() {
            return Err(message_error("save_settings needs ftpW"));
        }
        let ftp = match patch.ftp_w {
            Some(value) => Some(
                sb_domain::Watt::new(value).map_err(|error| to_error(&AppError::Domain(error)))?,
            ),
            None => None,
        };
        let stored = self.apply_settings(ftp).map_err(|error| to_error(&error))?;
        let settings = athlete_settings_dto(&sb_domain::athlete_settings_view(&stored));
        let pre_ride = self.host.pre_ride().map(|view| self.pre_ride_dto(&view));
        Ok(SaveSettingsAnswerDto { settings, pre_ride })
    }

    /// `athlete_settings` (BE-40, RC-06, UI-30, ANA-12): the stored athlete
    /// settings read — FTP, default flag, start scale, effective FTP, control
    /// mode, the three audio flags, the athlete's max HR with its source word
    /// and the five heart-rate bands derived from it (empty when max HR is
    /// unset — no default). Nothing is written.
    pub(crate) fn athlete_settings(&mut self) -> Result<AthleteSettingsDto, ErrorDto> {
        let view = {
            let usecase = Settings::new(&mut self.runtime.log);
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
    pub(crate) fn save_max_hr(
        &mut self,
        request: &SaveMaxHrDto,
    ) -> Result<AthleteSettingsDto, ErrorDto> {
        self.write_athlete_settings(|usecase| usecase.set_max_hr_measured(u16::from(request.bpm)))
    }

    /// `estimate_max_hr` (BE-40, RC-06, UI-30, ANA-12): derive max HR from
    /// age with `220 − age` (age 20…=90) and store it as `estimated` — never
    /// as a measurement — answering with the rebuilt [`AthleteSettingsDto`].
    /// An age outside 20…=90 is refused with a non-retryable message and
    /// changes nothing.
    pub(crate) fn estimate_max_hr(
        &mut self,
        request: &EstimateMaxHrDto,
    ) -> Result<AthleteSettingsDto, ErrorDto> {
        self.write_athlete_settings(|usecase| usecase.set_max_hr_estimate_from_age(request.age))
    }

    /// `save_athlete_name` (operator request 2026-12-20): store the athlete's
    /// own display name through the core's rule (trimmed, at most 40
    /// characters, control characters refused) and answer with the rebuilt
    /// [`AthleteSettingsDto`]. The empty name clears it — no default. An
    /// over-long or control-character name is refused non-retryably before
    /// anything is written.
    pub(crate) fn save_athlete_name(
        &mut self,
        request: &SaveAthleteNameDto,
    ) -> Result<AthleteSettingsDto, ErrorDto> {
        self.write_athlete_settings(|usecase| usecase.set_athlete_name(&request.name))
    }

    /// `setup_state {}` (BE-79, RC-13, PLT-21, §8.11, Q47 = a): the first-run
    /// flag (the inverse of the stored `first_run_done` setting), the
    /// permission rows the platform probe reports now — read per call, so a
    /// probe double that answers two different lists answers both unchanged;
    /// the Linux laptop answers none — and the athlete block from the stored
    /// settings with the FTP default flagged and max HR with its source. No
    /// store write and no OS dialog.
    pub(crate) fn setup_state(&mut self) -> Result<SetupDto, ErrorDto> {
        let view = {
            let ShellInner { runtime, .. } = self;
            sb_app::setup_state(runtime.probe.as_ref(), &runtime.log)
                .map_err(|error| to_error(&error))?
        };
        Ok(setup_view_dto(&view))
    }

    /// `ask_permission { row }` (BE-79, RC-13, PLT-21): raise that one system
    /// permission dialog through the platform probe and answer the rebuilt
    /// `SetupDto`. An unknown row word is refused non-retryably before the
    /// probe is called. On a platform with no dialog (Q47 = a, the Linux
    /// laptop) the rows do not change and the state the platform reports
    /// comes back; the probe still receives the request.
    pub(crate) fn ask_permission(&mut self, row: &str) -> Result<SetupDto, ErrorDto> {
        let row = SetupPermissionRow::parse(row).ok_or_else(|| {
            message_error(format!(
                "unknown permission row {row:?} (expected \"bluetoothScan\", \"location\", \"notifications\", \"backgroundActivity\" or \"batteryExemption\")"
            ))
        })?;
        let view = {
            let ShellInner { runtime, .. } = self;
            let Runtime { probe, log, .. } = runtime;
            sb_app::ask_permission(probe.as_mut(), log, row).map_err(|error| to_error(&error))?
        };
        Ok(setup_view_dto(&view))
    }

    /// `open_permission_settings { row }` (BE-94, UI-51, PLT-21, §8.11): open
    /// this platform's OS settings screen for one permission row and answer
    /// the rebuilt `SetupDto` — the setup state re-read after the route was
    /// opened. An unknown row word is refused non-retryably before the probe
    /// is called. On a platform with no such route (the Linux laptop, Q47 = a)
    /// the port's `Unavailable` answers as a non-retryable refusal and the
    /// rows stay unchanged.
    pub(crate) fn open_permission_settings(&mut self, row: &str) -> Result<SetupDto, ErrorDto> {
        let row = SetupPermissionRow::parse(row).ok_or_else(|| {
            message_error(format!(
                "unknown permission row {row:?} (expected \"bluetoothScan\", \"location\", \"notifications\", \"backgroundActivity\" or \"batteryExemption\")"
            ))
        })?;
        let view = {
            let ShellInner { runtime, .. } = self;
            let Runtime { probe, log, .. } = runtime;
            sb_app::open_permission_settings(probe.as_mut(), log, row)
                .map_err(|error| to_error(&error))?
        };
        Ok(setup_view_dto(&view))
    }

    /// `complete_setup { ftpW, maxHrBpm, maxHrSource }` (BE-79, RC-13,
    /// PLT-21): validate the athlete values through the existing settings
    /// rules (FTP `150–400 W` of WKT-16; max HR a `1…=255` bpm pair with its
    /// `measured` / `estimated` source word or absent, ANA-12), write them
    /// through [`SettingsPort`] (the same paths as WK-16/ANA-12), mark the
    /// first run done and answer the rebuilt `SetupDto` with
    /// `first_run: false`. A refused value is non-retryable and changes
    /// nothing — no setting, no first-run flag. The stored settings are
    /// re-read into the shell and the host is rebuilt unless a ride runs
    /// (a running ride keeps its header snapshot, ANA-10).
    pub(crate) fn complete_setup(
        &mut self,
        ftp_w: u16,
        max_hr_bpm: Option<u8>,
        max_hr_source: Option<&str>,
    ) -> Result<SetupDto, ErrorDto> {
        let view = {
            let ShellInner { runtime, .. } = self;
            let Runtime { probe, log, .. } = runtime;
            sb_app::complete_setup(probe.as_ref(), log, ftp_w, max_hr_bpm, max_hr_source)
                .map_err(|error| to_error(&error))?
        };
        let stored = {
            let usecase = Settings::new(&mut self.runtime.log);
            usecase.load().map_err(|error| to_error(&error))?
        };
        self.settings = stored;
        if self.host.state() != SessionState::Running {
            self.rebuild_host();
        }
        Ok(setup_view_dto(&view))
    }

    /// The operator's per-metric source priority in force (DEV-04, BE-16).
    pub(crate) fn source_priority(&mut self) -> SourcePriority {
        self.source_priority.clone()
    }

    /// `set_source_priority` (DEV-04, BE-16): store one metric's ordered
    /// device list durably (BE-01 store, migration 5) and apply it to the
    /// host. While a ride runs, a resolved source that changes is written to
    /// the ride as a `SourceSwitch` intervention and the published snapshot
    /// names the new resolved source at once. `metric` is `power`, `cadence`,
    /// `heartRate` (or `heart_rate`) or `speed`; an unknown metric or a
    /// duplicate device id is refused before anything is stored.
    pub(crate) fn set_source_priority(
        &mut self,
        metric: &str,
        order: &[String],
    ) -> Result<SessionStateDto, ErrorDto> {
        let metric = Metric::parse(metric).ok_or_else(|| {
            message_error(format!(
                "metric must be \"power\", \"cadence\", \"heartRate\" or \"speed\", got \"{metric}\""
            ))
        })?;
        let ids: Vec<DeviceId> = order.iter().map(DeviceId::new).collect();
        let stored = {
            let mut usecase = Settings::new(&mut self.runtime.log);
            usecase
                .set_metric_priority(metric, &ids)
                .map_err(|error| to_error(&error))?
        };
        self.source_priority = stored;
        let snapshot = {
            let ShellInner { runtime, host, .. } = self;
            let mut ports = session_ports(runtime);
            let snapshot = host
                .set_metric_priority(&mut ports, metric, ids)
                .map_err(|error| to_error(&error))?;
            session_state(&snapshot)
        };
        Ok(self.publish(snapshot))
    }

    /// The decision half of `set_device_role` (DEV-04, BE-16, issue 554):
    /// apply the role rule and adopt the capabilities of a device that now
    /// holds `control`. Answers whether the port's control link must be
    /// requested on the device lane — the session lane never blocks on device
    /// I/O.
    pub(crate) fn begin_set_device_role(
        &mut self,
        device_id: &str,
        role: &str,
    ) -> Result<bool, ErrorDto> {
        let role = parse_device_role(role)?;
        let entry = self
            .host
            .assign_role(&DeviceId::new(device_id), role)
            .map_err(|error| to_error(&error))?;
        if entry.role == DeviceRole::Control {
            // DEV-04 (issue 554): the port's control link follows the role —
            // the promoted trainer's capabilities are what the ERG loop writes
            // with.
            self.host.set_trainer_capabilities(&entry.capabilities);
        }
        Ok(entry.role == DeviceRole::Control && entry.capabilities.control)
    }

    /// The completion half of `set_device_role`: a refused control request
    /// marks the promoted device `degraded` (BE-14), the role stays; then the
    /// device lines are rebuilt, the snapshot republished and the last
    /// successful assignment remembered (DEV-11).
    pub(crate) fn finish_set_device_role(
        &mut self,
        device_id: &str,
        control: Result<(), PortError>,
    ) -> Result<Vec<DeviceLineDto>, ErrorDto> {
        let id = DeviceId::new(device_id);
        let (lines, snapshot, entry) = {
            let ShellInner { runtime, host, .. } = self;
            let at_epoch_ms = runtime.clock.epoch_millis() as i64;
            host.complete_role_control(&id, control, at_epoch_ms);
            let lines: Vec<DeviceLineDto> = host
                .devices()
                .entries()
                .iter()
                .map(device_entry_line)
                .collect();
            let mut ports = session_ports(runtime);
            let snapshot = session_state(&host.snapshot(&mut ports));
            let entry = host.devices().get(&id).cloned();
            (lines, snapshot, entry)
        };
        if let Some(entry) = &entry {
            self.remember(entry).map_err(|error| to_error(&error))?;
        }
        self.publish(snapshot);
        Ok(lines)
    }

    // --- The sync surface (BE-62, SYNC-01/02/06/07/09, RC-11) --------------

    /// Reload the in-memory library from the template folder after an import
    /// run (SYNC-17, UI-50), and refresh the §8.6 pre-selection when no ride
    /// is running — the same refresh `restore_starter_workouts` does. A
    /// running ride keeps its plan and its host untouched (BE-85's rule). The
    /// import itself ran on the sync engine (issue 518); this reload holds no
    /// network call and stays on the lane.
    pub(crate) fn reload_library_after_import(&mut self) -> Result<(), ErrorDto> {
        let data_dir = self.store_data_dir()?;
        let folder =
            TemplateFolder::open_in_data_dir(&data_dir, &self.runtime.log).map_err(port_error)?;
        let library = sb_app::WorkoutLibrary::load(&folder).map_err(|error| to_error(&error))?;
        self.runtime.library = library;
        if self.host.state() != SessionState::Running {
            self.rebuild_host();
            let today = self.today()?;
            self.refresh_preselection(&today)?;
        }
        Ok(())
    }

    /// `athlete_value_state` (BE-84, SYNC-15): the direction, the athlete
    /// record, the proposal on the table and the conflict statement of the
    /// intervals destination. Nothing is written and no request is made.
    pub(crate) fn athlete_value_state(&mut self) -> Result<sb_app::AthleteValueState, ErrorDto> {
        athlete_value_state_of(&self.runtime.log, &self.sync_store)
    }

    /// `set_athlete_value_direction` (BE-84, SYNC-15): write the direction
    /// word (`off`, `download` or `twoWay`) of the intervals destination and
    /// answer the stored word. An unknown word is refused non-retryably and
    /// changes nothing; turning the direction off deletes nothing.
    pub(crate) fn set_athlete_value_direction(
        &mut self,
        direction: &str,
    ) -> Result<AthleteValueDirection, ErrorDto> {
        let ShellInner { sync_store, .. } = self;
        sb_app::set_athlete_value_direction_by_word(
            sync_store,
            sb_app::ATHLETE_VALUE_DESTINATION,
            direction,
        )
        .map_err(|error| to_error(&error))
    }

    /// Accept the athlete-value proposal (BE-84, SYNC-15): an ordinary
    /// confirmed FTP write through WKT-16's path — the settings half
    /// (`Settings::set_ftp`, `ftp_is_default` cleared) and the session half
    /// (`SessionHost::set_ftp`, which applies the value from the next segment
    /// boundary) — plus the athlete record naming the source and time of the
    /// value and the clearing of the proposal. Nothing changes when there is
    /// no proposal or it was declined.
    pub(crate) fn accept_athlete_value_proposal(
        &mut self,
    ) -> Result<sb_app::AcceptedAthleteValue, ErrorDto> {
        let accepted = {
            let ShellInner {
                runtime,
                sync_store,
                ..
            } = self;
            sb_app::accept_athlete_value_proposal(
                &mut runtime.log,
                sync_store,
                sb_app::ATHLETE_VALUE_DESTINATION,
            )
            .map_err(|error| to_error(&error))?
        };
        self.settings = accepted.settings.clone();
        let snapshot = {
            let ShellInner { runtime, host, .. } = self;
            let mut ports = session_ports(runtime);
            let snapshot = host
                .set_ftp(&mut ports, accepted.record.ftp_w)
                .map_err(|error| to_error(&error))?;
            session_state(&snapshot)
        };
        self.publish(snapshot);
        Ok(accepted)
    }

    /// Decline the athlete-value proposal (BE-84, SYNC-15): the stored FTP,
    /// the athlete record and the direction are untouched; the proposal stays
    /// stored with its identity so the same remote value is not offered again.
    pub(crate) fn decline_athlete_value_proposal(
        &mut self,
    ) -> Result<sb_ports::AthleteValueProposal, ErrorDto> {
        let ShellInner { sync_store, .. } = self;
        sb_app::decline_athlete_value_proposal(sync_store, sb_app::ATHLETE_VALUE_DESTINATION)
            .map_err(|error| to_error(&error))
    }

    /// The athlete-value read as the contract's `AthleteValuesDto` (UI-49,
    /// SYNC-15): the direction, the athlete record, the proposal and the
    /// conflict statement. Nothing is written and no request is made.
    pub(crate) fn athlete_values(&mut self) -> Result<AthleteValuesDto, ErrorDto> {
        let state = self.athlete_value_state()?;
        Ok(athlete_values_dto(&state))
    }

    /// `sync_status {}` (BE-62, SYNC-07, SYNC-09): the destination's status
    /// view over the stored switches, credential record (checked against the
    /// keystore), queue rows, audit log and the ride log's workout names,
    /// mapped to the RC-11 `SyncStatusDto`. The answer carries `lastFour`
    /// and never the key, the destination list of the screen (UI-48: every
    /// outbound destination — Intervals.icu and Strava), the Strava
    /// destination's field mapping with its `3 of 4` count (UI-48, SYNC-12),
    /// the athlete-value read (UI-49, SYNC-15) and the Garmin Connect record
    /// (UI-49, SYNC-10). No request is made; the read stays on the lane.
    pub(crate) fn sync_status(&mut self) -> Result<SyncStatusDto, ErrorDto> {
        let ShellInner {
            runtime,
            sync_store,
            ..
        } = self;
        sync_status_of(&runtime.log, sync_store, runtime.secrets.as_ref())
    }

    /// `set_field_mapping { destination, field, enabled }` (UI-48, SYNC-12;
    /// BE-81): opt one field of one destination's mapping in or out through
    /// the app use case (`FieldMappingSettings::set_field_by_word` — the
    /// contract words `strava`/`intervals` and
    /// `name`/`description`/`privacy`/`sportType`, an unknown word refused
    /// non-retryably and writing nothing) and answer the stored mapping after
    /// commit. A changed mapping applies to the next upload attempt; the
    /// runner keeps its own read per attempt, so nothing is woken and nothing
    /// is uploaded here.
    pub(crate) fn set_field_mapping(
        &mut self,
        destination: &str,
        field: &str,
        enabled: bool,
    ) -> Result<FieldMappingDto, ErrorDto> {
        let ShellInner { sync_store, .. } = self;
        let stored = sb_app::FieldMappingSettings::new(&mut *sync_store)
            .set_field_by_word(destination, field, enabled)
            .map_err(|error| to_error(&error))?;
        Ok(field_mapping_dto(&stored))
    }

    /// `set_sync_switch { kind, enabled }` (BE-62, SYNC-16, D-V4-8): write one
    /// of the destination's four switches through the sync-settings use case
    /// (an unknown kind word is refused non-retryably) and answer the four
    /// rows. Switching `ride upload` on wakes the runner: the rows kept while
    /// it was off resume at once (Q51 = a). Q50 = c's earlier-rides prompt is
    /// the screen's (UI-37); the core's `earlier_ride_count` /
    /// `enqueue_earlier_rides` are the functions it answers with.
    pub(crate) fn set_sync_switch(
        &mut self,
        kind: &str,
        enabled: bool,
    ) -> Result<SyncSwitchesDto, ErrorDto> {
        let stored = {
            let ShellInner { sync_store, .. } = self;
            sb_app::SyncSettings::new(&mut *sync_store)
                .set_sync_switch(SYNC_DESTINATION_WORD, kind, enabled)
                .map_err(|error| to_error(&error))?
        };
        self.sync_signal.wake();
        Ok(sync_switches_from(SYNC_DESTINATION_WORD, &stored))
    }

    /// `sync_earlier_count {}` (Q50 = c): how many finalised rides carry no
    /// sync state for the destination yet — the N of UI-37's switch-on prompt
    /// `Upload the N earlier rides?` (BE-60's `earlier_ride_count`).
    /// Read-only: writes nothing and makes no request.
    pub(crate) fn sync_earlier_count(&mut self) -> Result<u32, ErrorDto> {
        let ShellInner {
            runtime,
            sync_store,
            ..
        } = self;
        sb_app::earlier_ride_count(SYNC_DESTINATION, &runtime.log, &*sync_store)
            .map_err(|error| to_error(&error))
    }

    /// `enqueue_earlier_rides { answer }` (Q50 = c): apply the athlete's answer
    /// to the switch-on prompt — `upload` queues every earlier ride oldest
    /// first (one queue row, the `queued` state row and one audit row with
    /// actor `manual` each, BE-60's `enqueue_earlier_rides`) and wakes the
    /// runner; `keepLocal` queues nothing. Nothing is queued while `ride
    /// upload` is off (SYNC-16). An unknown answer word is refused
    /// non-retryably. Answers the freshly read status.
    pub(crate) fn enqueue_earlier_rides(
        &mut self,
        answer: &str,
    ) -> Result<SyncStatusDto, ErrorDto> {
        let parsed = match answer {
            "upload" => sb_app::EarlierRidesAnswer::Upload,
            "keepLocal" => sb_app::EarlierRidesAnswer::KeepLocal,
            other => {
                return Err(message_error(format!(
                    "unknown earlier-rides answer: {other}"
                )));
            }
        };
        let now_ms = self.runtime.clock.epoch_millis() as i64;
        {
            let ShellInner {
                runtime,
                sync_store,
                ..
            } = self;
            sb_app::enqueue_earlier_rides(
                SYNC_DESTINATION,
                parsed,
                &runtime.log,
                &runtime.log,
                &runtime.log,
                &mut *sync_store,
                now_ms,
            )
            .map_err(|error| to_error(&error))?;
        }
        self.sync_signal.wake();
        self.sync_status()
    }

    /// `set_credential { destination, apiKey }` (BE-62, BE-61, SYNC-09,
    /// D-V4-12; #455): save or rotate `destination`'s key. `destination` is a
    /// required contract word (`intervals`, `strava` or `garmin`) — an unknown
    /// word is refused non-retryably and writes nothing. The key crosses as a
    /// [`Secret`] only and never reaches the store, an audit row, the answer
    /// or an error line; a keystore that is unavailable or a key shorter than
    /// four characters is refused non-retryably and writes nothing (Q41 = a).
    /// Replacing a rejected key resumes the queue with the same `external_id`;
    /// the runner is woken. Answers the freshly read status.
    pub(crate) fn set_credential(
        &mut self,
        destination: &str,
        api_key: &str,
    ) -> Result<SyncStatusDto, ErrorDto> {
        let destination = parse_sync_destination(destination)?;
        let secret = Secret::new(api_key);
        let now_ms = self.runtime.clock.epoch_millis() as i64;
        {
            let ShellInner {
                runtime,
                sync_store,
                ..
            } = self;
            sb_app::set_credential_for(
                destination,
                runtime.secrets.as_mut(),
                &mut *sync_store,
                &secret,
                now_ms,
            )
            .map_err(|error| to_error(&error))?;
        }
        self.sync_signal.wake();
        self.sync_status()
    }

    /// `disconnect { destination }` (Q42 = a, SYNC-16; #455): delete
    /// `destination`'s stored key from the keystore, clear that destination's
    /// credential record and return that destination's four switches to off
    /// through the `sync_disconnect_for` use case. Every other destination's
    /// credential and switches stay untouched; every ride, queue row and audit
    /// row stays and nothing is deleted remotely. The runner is woken so it
    /// sees the switches off and the credential `none`. Answers the freshly
    /// read status (that destination's `credential.state: none`, its switches
    /// off, the queue rows still listed).
    ///
    /// The switch writes run on a short second WAL connection
    /// ([`SqliteStore::reopen`]) so the use case can hold the record port and
    /// the switch port of the one store at once.
    pub(crate) fn disconnect(&mut self, destination: &str) -> Result<SyncStatusDto, ErrorDto> {
        let destination = parse_sync_destination(destination)?;
        {
            let ShellInner {
                runtime,
                sync_store,
                ..
            } = self;
            let mut switches = sync_store.reopen().map_err(port_error)?;
            sb_app::sync_disconnect_for(
                destination,
                runtime.secrets.as_mut(),
                &mut *sync_store,
                &mut switches,
            )
            .map_err(|error| to_error(&error))?;
        }
        self.sync_signal.wake();
        self.sync_status()
    }

    /// `sync_audit { rideId }` (BE-62, SYNC-07): the append-only audit log —
    /// every row, or only one ride's when `rideId` is given — with the total
    /// row count and the redacted error texts (never a key).
    pub(crate) fn sync_audit(&mut self, ride_id: Option<&str>) -> Result<SyncAuditDto, ErrorDto> {
        let view =
            sb_app::sync_audit(&self.sync_store, ride_id).map_err(|error| to_error(&error))?;
        Ok(sync_audit_dto(&view))
    }

    /// `sync_audit_preview { rideId }` (UI-39, SYNC-07): the audit rows the
    /// `Export log` action would write — every row, or only one ride's when
    /// `rideId` is given — their count and the save dialog's suggested file
    /// name `YYYY-MM-DD_HHMM_sync-audit-log.txt`, computed by the core from
    /// the shell clock's local stamp (`local_stamp`, as for the exports of
    /// BE-38). An empty view answers `suggestedFileName: null`: no export is
    /// offered.
    pub(crate) fn sync_audit_preview(
        &mut self,
        ride_id: Option<&str>,
    ) -> Result<SyncAuditPreviewDto, ErrorDto> {
        let view =
            sb_app::sync_audit(&self.sync_store, ride_id).map_err(|error| to_error(&error))?;
        let entry_count = view.entries.len();
        let suggested = if entry_count == 0 {
            None
        } else {
            let now_ms = self.runtime.clock.epoch_millis();
            let stamp = local_stamp(now_ms)
                .ok_or_else(|| message_error("the wall clock is outside the calendar range"))?;
            Some(sb_app::sync_audit_suggested_file_name(stamp))
        };
        Ok(sync_audit_preview_dto(ride_id, entry_count, suggested))
    }

    /// `export_sync_audit { rideId, destinationPath }` (UI-39, SYNC-07):
    /// render the audit rows of the whole log (or of `ride_id`) as the plain
    /// text of `sb-adapter-export::sync_audit` — the connection-log writer's
    /// shape — and write it synchronously and atomically to exactly
    /// `destination_path`, the path the athlete chose in the OS save dialog.
    /// Non-retryable refusals: an empty path, an unknown ride id and a
    /// destination whose directory cannot be written; a failed write leaves
    /// no temp or partial file. The rows carry no credential (D-V4-12).
    pub(crate) fn export_sync_audit_to(
        &mut self,
        ride_id: Option<&str>,
        destination_path: &str,
    ) -> Result<SyncAuditExportDto, ErrorDto> {
        if destination_path.trim().is_empty() {
            return Err(message_error("the export destination path is empty"));
        }
        let log = sb_app::read_sync_audit_for_export(&self.sync_store, ride_id)
            .map_err(|error| to_error(&error))?;
        let ride = ride_id
            .map(RideId::new)
            .transpose()
            .map_err(|error| to_error(&AppError::Domain(error)))?;
        let rendered =
            sb_adapter_export::sync_audit::export_sync_audit_log(ride.as_ref(), &log.entries);
        let written =
            sb_adapter_export::write_export_file(Path::new(destination_path), rendered.as_bytes())
                .map_err(|error| to_error(&AppError::Port(error)))?;
        let entry_count = u32::try_from(log.entries.len()).unwrap_or(u32::MAX);
        Ok(sync_audit_export_dto(
            &written.file_name,
            written.byte_count,
            entry_count,
            &written.place,
        ))
    }

    /// `sync_conflict { rideId }` (BE-66, SYNC-05, RC-11): the stored conflict
    /// record of one ride as the conflict sheet reads it — the reason word,
    /// the differing fields (local value, remote value) and the detection
    /// instant. A ride with no conflict record is a non-retryable `ErrorDto`.
    pub(crate) fn sync_conflict(&mut self, ride_id: &str) -> Result<SyncConflictDto, ErrorDto> {
        let view = sb_app::sync_conflict(&self.sync_store, ride_id, SYNC_DESTINATION)
            .map_err(|error| to_error(&error))?;
        Ok(sync_conflict_dto(&view))
    }

    /// `resolve_conflict { rideId, choice }` (BE-66, SYNC-05, RC-11): close the
    /// open conflict of one ride with `keepLocal`, `keepRemoteMetadata` or
    /// `detach` through `sb_app::resolve`. One audit row with actor `manual`
    /// and the choice as its outcome; the local ride record is never touched
    /// and no request is made to the destination. A closed or missing conflict
    /// and an unknown choice word are non-retryable `ErrorDto`s that write
    /// nothing. Answers the freshly read status after; the runner is woken.
    pub(crate) fn resolve_conflict(
        &mut self,
        ride_id: &str,
        choice: &str,
    ) -> Result<SyncStatusDto, ErrorDto> {
        let now_ms = self.runtime.clock.epoch_millis() as i64;
        sb_app::resolve(
            &mut self.sync_store,
            ride_id,
            SYNC_DESTINATION,
            choice,
            now_ms,
        )
        .map_err(|error| to_error(&error))?;
        self.sync_signal.wake();
        self.sync_status()
    }
}

/// Which rows one shell-triggered sync run attempts (BE-62, BE-64): the
/// automatic due run, every queued row (`sync_now`) or one ride's repair
/// (`Repair`, `repair_ride` — the backoff reset, the queue row and the
/// attempt).
#[derive(Clone, Copy)]
enum SyncRunKind<'a> {
    Due,
    All,
    Repair(&'a str),
}

type LaneJob = Box<dyn FnOnce(&mut ShellInner) + Send>;

enum Msg {
    Job { name: &'static str, job: LaneJob },
    Tick,
    Shutdown,
}

/// The job name the lane reports between jobs.
const LANE_IDLE: &str = "idle";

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
struct Lane {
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
    fn new(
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
    fn call<T: Send + 'static>(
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
    fn current_job(&self) -> &'static str {
        *self.current.lock().unwrap_or_else(poisoned)
    }

    /// Lower or raise the wait of one call (tests prove the timeout without
    /// waiting the production limit; production keeps [`LANE_CALL_TIMEOUT`]).
    #[cfg(test)]
    fn set_timeout(&self, timeout: Duration) {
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
        ErrorDto {
            reason: None,
            copy_key: None,
            message: format!(
                "the session lane stopped while running job '{running}' (call '{name}')"
            ),
            retryable: false,
        }
    }

    fn post_tick(&self) {
        let _ = self.tx.send(Msg::Tick);
    }

    fn shutdown(&self) {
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

/// The shell's receiver of the Android radio signals (BE-104, PLT-22): the
/// Kotlin `Radio` object reports the Bluetooth state changes and the
/// activity's stop/resume over JNI, the adapter bridge calls this sink, and
/// the sink posts the signal to the session lane as a plain job so the
/// Android main thread never blocks on the ride. A signal that arrives after
/// the shell shut its lane down is dropped.
#[cfg(target_os = "android")]
struct LaneRadioSink {
    lane: std::sync::Weak<Lane>,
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

/// Wait at most `grace` for a thread's `done` signal; join it when it
/// finished, drop the handle (detach) when the grace ran out (#281).
fn finish_thread(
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
            .is_some_and(|handle| handle.is_finished()),
    };
    let taken = join.lock().unwrap_or_else(poisoned).take();
    if finished && let Some(handle) = taken {
        let _ = handle.join();
    }
}

fn lane_loop(
    rx: Receiver<Msg>,
    mut inner: ShellInner,
    done_tx: Sender<()>,
    current: Arc<Mutex<&'static str>>,
) {
    while let Ok(msg) = rx.recv() {
        match msg {
            Msg::Job { name, job } => {
                *current.lock().unwrap_or_else(poisoned) = name;
                job(&mut inner);
                *current.lock().unwrap_or_else(poisoned) = LANE_IDLE;
            }
            Msg::Tick => {
                *current.lock().unwrap_or_else(poisoned) = "tick";
                inner.tick_message();
                *current.lock().unwrap_or_else(poisoned) = LANE_IDLE;
            }
            Msg::Shutdown => break,
        }
    }
    let _ = done_tx.send(());
}

/// The completion sink of the I/O lanes: turns one finished lane call into a
/// session-lane job and counts it for the test driver's idle wait.
struct SinkImpl {
    tx: Sender<Msg>,
    enqueued: Arc<AtomicU64>,
    handled: Arc<AtomicU64>,
}

impl LaneSink for SinkImpl {
    fn complete(&self, completion: IoCompletion) {
        self.enqueued.fetch_add(1, Ordering::SeqCst);
        let tx = self.tx.clone();
        let handled = Arc::clone(&self.handled);
        let name = match &completion {
            IoCompletion::Target { .. } => "io target write",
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

impl ShellInner {
    fn publish(&self, snapshot: SessionStateDto) -> SessionStateDto {
        *self.published.lock().unwrap_or_else(poisoned) = snapshot.clone();
        snapshot
    }

    fn apply_io_completion(&mut self, completion: IoCompletion) {
        let (dto, paired_update) = {
            let ShellInner { runtime, host, .. } = self;
            let clock = Arc::clone(&runtime.clock);
            let log = &mut runtime.log;
            match completion {
                IoCompletion::Target { ticket, outcome } => {
                    host.complete_target_write(ticket, outcome, ticket.at, log, clock.as_ref());
                    (session_state(&host.snapshot_for(clock.as_ref())), None)
                }
                IoCompletion::Reconnect { job, result } => {
                    let mut ports =
                        SessionPorts::new(runtime.trainer.as_mut(), log, clock.as_ref());
                    let _ = host.complete_reconnect(job, result, &mut ports);
                    (session_state(&host.snapshot_for(clock.as_ref())), None)
                }
                IoCompletion::Remembered {
                    device,
                    connect,
                    control,
                } => {
                    let at_epoch_ms = clock.epoch_millis() as i64;
                    let outcome = {
                        let mut ports =
                            SessionPorts::new(runtime.trainer.as_mut(), log, clock.as_ref());
                        host.complete_reconnect_remembered(
                            &device,
                            connect,
                            control,
                            at_epoch_ms,
                            &mut ports,
                        )
                    };
                    let paired_update = outcome
                        .ok()
                        .filter(|entry| entry.role == DeviceRole::Control)
                        .map(|entry| Paired {
                            device: entry.id.clone(),
                            capabilities: entry.capabilities,
                            control: entry.capabilities.control,
                        });
                    (
                        session_state(&host.snapshot_for(clock.as_ref())),
                        paired_update,
                    )
                }
            }
        };
        if let Some(paired) = paired_update
            && self.paired.is_none()
        {
            self.paired = Some(paired);
        }
        self.publish(dto);
    }

    /// Load the learned watt-per-gear model of the current control trainer
    /// from the settings store (WKT-26, operator decision 2026-12-23) into the
    /// host before a SIM decision needs it.
    fn load_gear_watts(&mut self) {
        let Some(control) = self
            .host
            .devices()
            .control_entry()
            .map(|entry| entry.id.clone())
        else {
            return;
        };
        if let Ok(model) =
            TrainerGearWattsPort::load_trainer_gear_watts(&self.runtime.log, &control)
        {
            self.host.set_trainer_gear_watts(control, model);
        }
    }

    /// Write the learned gear-wattage updates the core produced in one
    /// transactional call per update (WKT-26, operator decision 2026-12-23).
    fn persist_gear_watts(&mut self) {
        let updates = self.host.take_gear_watt_updates();
        for update in updates {
            if let Err(error) = TrainerGearWattsPort::store_trainer_gear_watts(
                &mut self.runtime.log,
                &update.device_id,
                &update.model,
            ) {
                eprintln!("StatsBiker: learned gear watts not stored: {error:?}");
            }
        }
    }

    fn tick_message(&mut self) {
        if !self.ride_active {
            self.standing_tick();
            return;
        }
        self.one_tick();
    }

    /// The standing (no ride) work of the 1 Hz tick (DEV-11, DEV-07, F1, F5):
    /// reconciles the registry with the port's live links — a remembered
    /// device that dropped at rest moves to `lost` and is armed on the retry
    /// ladder — and hands the remembered devices whose at-rest retry is due to
    /// the device lane. At rest there is no sample, no setpoint and no ride
    /// state.
    fn standing_tick(&mut self) -> SessionStateDto {
        self.io.refresh_reads();
        let now = sb_domain::Millis::from_millis(self.runtime.clock.monotonic_millis() as i64);
        let at_epoch_ms = self.runtime.clock.epoch_millis() as i64;
        {
            let ShellInner { runtime, host, .. } = self;
            let clock = Arc::clone(&runtime.clock);
            let mut ports =
                SessionPorts::new(runtime.trainer.as_mut(), &mut runtime.log, clock.as_ref());
            host.reconcile_at_rest(&mut ports, now, at_epoch_ms);
        }
        let due = self.host.due_remembered_retries(now);
        for device in due {
            self.io.submit_remembered(device);
        }
        let clock = Arc::clone(&self.runtime.clock);
        let snapshot = self.host.snapshot_for(clock.as_ref());
        self.publish(session_state(&snapshot))
    }

    fn one_tick(&mut self) -> SessionStateDto {
        let (snapshot, target, reconnect) = {
            let ShellInner { runtime, host, .. } = self;
            let clock = Arc::clone(&runtime.clock);
            let mut ports =
                SessionPorts::new(runtime.trainer.as_mut(), &mut runtime.log, clock.as_ref());
            let mut target = None;
            // Pump the samples read before this tick first: a sample already
            // on the wire this second must be recorded before the stale rule
            // runs, otherwise a device delivering again would arm and settle
            // its reconnect ladder within the same tick (#467 flap series).
            let (pumped, mut reconnect) = host.pump_detached(&mut ports, SAMPLES_PER_TICK);
            let _ = pumped;
            if let Ok(work) = host.tick_detached(&mut ports) {
                target = work.target;
                // A device due in both halves of the tick is one attempt, not two.
                for job in work.reconnect {
                    if !reconnect.iter().any(|due| due.device_id == job.device_id) {
                        reconnect.push(job);
                    }
                }
            }
            (
                session_state(&host.snapshot_for(clock.as_ref())),
                target,
                reconnect,
            )
        };
        if let Some(ticket) = target {
            self.io.submit_target(ticket);
        }
        for job in reconnect {
            self.io.submit_reconnect(job);
        }
        self.persist_gear_watts();
        self.publish(snapshot)
    }

    fn finish_go(
        &mut self,
        prep: sb_app::GoPreparation,
        result: Result<(), PortError>,
    ) -> Result<SessionStateDto, ErrorDto> {
        let dto = {
            let ShellInner {
                runtime,
                host,
                settings,
                ride_active,
                ..
            } = self;
            let clock = Arc::clone(&runtime.clock);
            let snapshot = host
                .complete_go(prep, result, &mut runtime.log, clock.as_ref())
                .map_err(|error| to_error(&error))?;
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
            if let Some(workout_id) = snapshot.workout_id.clone() {
                record_last_ridden(&mut runtime.log, &workout_id)
                    .map_err(|error| to_error(&error))?;
            }
            *ride_active = true;
            session_state(&snapshot)
        };
        Ok(self.publish(dto))
    }

    fn finish_start_free_ride(
        &mut self,
        prep: sb_app::FreeRidePreparation,
        result: Result<(), AppError>,
    ) -> Result<SessionStateDto, ErrorDto> {
        let dto = {
            let ShellInner {
                runtime,
                host,
                ride_active,
                ..
            } = self;
            let clock = Arc::clone(&runtime.clock);
            let snapshot = host
                .complete_start_free_ride(prep, result, &mut runtime.log, clock.as_ref())
                .map_err(|error| to_error(&error))?;
            *ride_active = true;
            session_state(&snapshot)
        };
        Ok(self.publish(dto))
    }

    fn finish_resume_unfinished(
        &mut self,
        prep: sb_app::ResumePreparation,
        release: Result<(), PortError>,
        target_outcome: Option<Result<sb_ports::Ack, PortError>>,
    ) -> Result<SessionStateDto, ErrorDto> {
        let dto = {
            let ShellInner {
                runtime,
                host,
                ride_active,
                ..
            } = self;
            let clock = Arc::clone(&runtime.clock);
            let snapshot = host
                .complete_resume_unfinished_ride(
                    prep,
                    release,
                    target_outcome,
                    &mut runtime.log,
                    clock.as_ref(),
                )
                .map_err(|error| to_error(&error))?;
            *ride_active = true;
            session_state(&snapshot)
        };
        Ok(self.publish(dto))
    }

    fn ride_intent<T: Send + 'static>(
        &mut self,
        action: impl FnOnce(
            &mut SessionHost,
            &mut SessionPorts<'_>,
        ) -> Result<(T, Option<sb_app::TargetTicket>), AppError>
        + Send
        + 'static,
    ) -> Result<(T, SessionStateDto), ErrorDto> {
        let (value, snapshot, ticket) = {
            let ShellInner { runtime, host, .. } = self;
            let clock = Arc::clone(&runtime.clock);
            let mut ports =
                SessionPorts::new(runtime.trainer.as_mut(), &mut runtime.log, clock.as_ref());
            let (value, ticket) = action(host, &mut ports).map_err(|error| to_error(&error))?;
            let snapshot = session_state(&host.snapshot_for(clock.as_ref()));
            (value, snapshot, ticket)
        };
        if let Some(ticket) = ticket {
            self.io.submit_target(ticket);
        }
        Ok((value, self.publish(snapshot)))
    }
}

/// The handle of the running tick timer thread plus its stop/wake pair.
struct TickHandle {
    stop: Arc<AtomicBool>,
    wake: Arc<(Mutex<()>, Condvar)>,
    handle: JoinHandle<()>,
    done: Receiver<()>,
}

/// The 1 Hz timer (review #280, A3): holds no state, posts `Msg::Tick` to the
/// session lane and is woken by `resume` so it re-plans its next wake.
struct TickControl {
    period: Duration,
    current: Mutex<Option<TickHandle>>,
}

/// How long shutdown waits for the tick thread before detaching it (#281).
const TICK_SHUTDOWN_GRACE: Duration = Duration::from_millis(1_000);

impl TickControl {
    fn new(period: Duration) -> Self {
        Self {
            period,
            current: Mutex::new(None),
        }
    }

    fn start(&self, lane: Arc<Lane>) {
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

    fn signal_stop(&self) {
        if let Some(handle) = self.current.lock().unwrap_or_else(poisoned).as_ref() {
            handle.stop.store(true, Ordering::SeqCst);
            handle.wake.1.notify_all();
        }
    }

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
            stop_tick(handle, TICK_SHUTDOWN_GRACE);
        }
    }
}

/// Signal the tick thread to stop and wait at most `grace`; past the grace
/// the thread is detached so closing the window never hangs (#281).
fn stop_tick(handle: TickHandle, grace: Duration) {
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

/// The wake signal of the `sb-sync` runner (BE-62): the lane wakes it after
/// `finish_ride` enqueued a ride, after `set_sync_switch` and after
/// `set_credential`; the runner sleeps on `wait` for at most the next due
/// instant (capped at [`SYNC_WAIT_CAP`]).
struct SyncSignal {
    signalled: Mutex<bool>,
    condvar: Condvar,
}

impl SyncSignal {
    fn new() -> Self {
        Self {
            signalled: Mutex::new(false),
            condvar: Condvar::new(),
        }
    }

    /// Ask the runner to run a pass at its next loop step (never lost: the
    /// flag is checked before the wait).
    fn wake(&self) {
        *self.signalled.lock().unwrap_or_else(poisoned) = true;
        self.condvar.notify_all();
    }

    /// Wait up to `wait` for a wake; answers whether one was signalled.
    fn wait(&self, wait: Duration) -> bool {
        let mut guard = self.signalled.lock().unwrap_or_else(poisoned);
        if !*guard {
            let (next, _) = self
                .condvar
                .wait_timeout(guard, wait)
                .unwrap_or_else(poisoned);
            guard = next;
        }
        let was = *guard;
        *guard = false;
        was
    }
}

/// The handle of the running `sb-sync` runner thread plus its stop flag.
struct SyncHandle {
    stop: Arc<AtomicBool>,
    wake: Arc<SyncSignal>,
    handle: JoinHandle<()>,
    done: Receiver<()>,
}

/// The dedicated sync runner thread (BE-62): it lives beside the 1 Hz tick
/// (never inside it), waits on a bounded timeout to the next due instant and
/// runs the automatic pass on the sync engine (issue 518 — never on the
/// session lane). `Shell::open` starts it; tests built through `from_runtime`
/// drive `sync_tick` or start it explicitly.
struct SyncRunner {
    engine: Arc<SyncEngine>,
    signal: Arc<SyncSignal>,
    current: Mutex<Option<SyncHandle>>,
}

/// How long shutdown waits for the `sb-sync` thread before detaching it.
const SYNC_SHUTDOWN_GRACE: Duration = Duration::from_millis(1_000);

impl SyncRunner {
    fn new(engine: Arc<SyncEngine>, signal: Arc<SyncSignal>) -> Self {
        Self {
            engine,
            signal,
            current: Mutex::new(None),
        }
    }

    fn start(&self) {
        if let Some(previous) = self.current.lock().unwrap_or_else(poisoned).take() {
            stop_sync(previous, SYNC_SHUTDOWN_GRACE);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stop_in_thread = Arc::clone(&stop);
        let engine = Arc::clone(&self.engine);
        let signal = Arc::clone(&self.signal);
        let (done_tx, done_rx) = mpsc::channel();
        let handle = std::thread::Builder::new()
            .name("sb-sync".into())
            .spawn(move || sync_loop(engine, signal, stop_in_thread, done_tx))
            .expect("the shell spawns its sb-sync runner thread");
        *self.current.lock().unwrap_or_else(poisoned) = Some(SyncHandle {
            stop,
            wake: Arc::clone(&self.signal),
            handle,
            done: done_rx,
        });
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
            stop_sync(handle, SYNC_SHUTDOWN_GRACE);
        }
    }
}

impl Drop for SyncRunner {
    fn drop(&mut self) {
        let handle = self.current.get_mut().unwrap_or_else(poisoned).take();
        if let Some(handle) = handle {
            stop_sync(handle, SYNC_SHUTDOWN_GRACE);
        }
    }
}

/// Signal the `sb-sync` runner to stop and wait at most `grace`; past the
/// grace the thread is detached so closing the window never hangs.
fn stop_sync(handle: SyncHandle, grace: Duration) {
    handle.stop.store(true, Ordering::SeqCst);
    handle.wake.wake();
    let SyncHandle {
        handle: thread,
        done,
        ..
    } = handle;
    match done.recv_timeout(grace) {
        Ok(()) => {
            let _ = thread.join();
        }
        Err(_) => {
            eprintln!("StatsBiker: sb-sync did not stop within {grace:?}; detaching it");
            drop(thread);
        }
    }
}

/// The `sb-sync` loop (BE-62): read the wait to the next due instant, sleep
/// on the wake signal for at most that wait, then run one automatic pass on
/// the sync engine (issue 518 — the pass's HTTP calls never hold the session
/// lane). A zero wait runs at once (a queued ride is due now); a wake shortens
/// the sleep, never a pass in progress on the engine.
fn sync_loop(
    engine: Arc<SyncEngine>,
    signal: Arc<SyncSignal>,
    stop: Arc<AtomicBool>,
    done_tx: Sender<()>,
) {
    loop {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let Ok(wait) = engine.call(|sync| sync.sync_runner_wait()) else {
            break;
        };
        if stop.load(Ordering::SeqCst) {
            break;
        }
        if !wait.is_zero() {
            signal.wait(wait);
        }
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let _ = engine.call(|sync| sync.sync_runner_tick());
    }
    let _ = done_tx.send(());
}

/// The keystore handle shared by the session lane and the sync engine (issue
/// 518): the lane stores and deletes the credential on the athlete's command,
/// the sync engine reads it for a request. It wraps the runtime's original
/// port, so every existing `runtime.secrets` call stays unchanged; the mutex
/// is held for the short keystore call only, never across a request.
#[derive(Clone)]
struct SharedSecrets(Arc<Mutex<Box<dyn SecretPort + Send>>>);

impl SharedSecrets {
    fn new(inner: Box<dyn SecretPort + Send>) -> Self {
        Self(Arc::new(Mutex::new(inner)))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Box<dyn SecretPort + Send>> {
        self.0.lock().unwrap_or_else(poisoned)
    }
}

impl SecretPort for SharedSecrets {
    fn availability(&self) -> KeystoreAvailability {
        self.lock().availability()
    }

    fn store(&mut self, reference: &str, secret: &Secret) -> Result<(), PortError> {
        self.lock().store(reference, secret)
    }

    fn read(&self, reference: &str) -> Result<Option<Secret>, PortError> {
        self.lock().read(reference)
    }

    fn delete(&mut self, reference: &str) -> Result<(), PortError> {
        self.lock().delete(reference)
    }
}

/// The upload-port seam shared with the sync engine (BE-75, PLT-05, D-V4-15):
/// `None` in production, where every upload path builds the destination's
/// client at the sync state's base URL; `Some(double)` when the shell was
/// built through [`Shell::from_runtime_with_upload`], so the one boxed double
/// is reached from the engine thread.
struct SharedUpload(Mutex<Option<Box<dyn UploadPort + Send>>>);

impl SharedUpload {
    fn new(port: Option<Box<dyn UploadPort + Send>>) -> Self {
        Self(Mutex::new(port))
    }

    /// Run `call` with the injected double for the `intervals` destination
    /// when the shell carries one, else with the destination's real client
    /// (`SyncUploads::port`, one `UploadPort` per destination, BE-80).
    fn with<T>(
        &self,
        injected: bool,
        real: &dyn UploadPort,
        call: impl FnOnce(&dyn UploadPort) -> T,
    ) -> T {
        let guard = self.0.lock().unwrap_or_else(poisoned);
        let port: &dyn UploadPort = match (injected, guard.as_deref()) {
            (true, Some(double)) => double,
            _ => real,
        };
        call(port)
    }
}

/// Everything the sync passes read and write, owned by the sync engine thread
/// (issue 518): its own two WAL connections to the one database (the ride
/// log/settings reads and the sync queue writes), the shared keystore and
/// upload seam, the clock, the destination base URL and the runner's wake
/// signal.
///
/// The session lane keeps its own `sync_store` connection for the fast,
/// request-free sync surface (`sync_status`, switches, credentials, the queue
/// enqueue of `finish_ride`, conflict decisions): only the blocking passes
/// moved here, off the lane the boot reads wait on.
struct SyncState {
    log: SqliteStore,
    sync_store: SqliteStore,
    clock: Arc<dyn ClockPort + Send + Sync>,
    upload_base_url: String,
    secrets: SharedSecrets,
    upload: Arc<SharedUpload>,
    sync_signal: Arc<SyncSignal>,
}

/// The `upload`/`switch` status view helpers shared by the lane's
/// request-free reads and the sync engine's answers (one implementation).
fn field_mapping_of_store(
    sync_store: &mut SqliteStore,
    destination: SyncDestination,
) -> Result<sb_app::FieldMapping, ErrorDto> {
    sb_app::FieldMappingSettings::new(sync_store)
        .field_mapping(destination)
        .map_err(|error| to_error(&error))
}

fn athlete_value_state_of(
    log: &SqliteStore,
    sync_store: &SqliteStore,
) -> Result<sb_app::AthleteValueState, ErrorDto> {
    sb_app::athlete_value_state(log, log, sync_store, sb_app::ATHLETE_VALUE_DESTINATION)
        .map_err(|error| to_error(&error))
}

fn garmin_import_state_of(
    sync_store: &SqliteStore,
    secrets: &dyn SecretPort,
) -> Result<sb_app::GarminImportView, ErrorDto> {
    sb_app::garmin_import_state(sync_store, secrets, sync_store).map_err(|error| to_error(&error))
}

fn sync_status_of(
    log: &SqliteStore,
    sync_store: &mut SqliteStore,
    secrets: &dyn SecretPort,
) -> Result<SyncStatusDto, ErrorDto> {
    let mapping = field_mapping_of_store(sync_store, SyncDestination::Strava)?;
    let values = athlete_value_state_of(log, sync_store)?;
    let garmin = garmin_import_state_of(sync_store, secrets)?;
    let view = sb_app::sync_status(&*sync_store, &*sync_store, &*sync_store, secrets, log)
        .map_err(|error| to_error(&error))?;
    let extras = StatusExtras {
        field_mapping: Some(&mapping),
        athlete_values: Some(&values),
        garmin_import: Some(&garmin),
    };
    Ok(sync_status_dto(&view, &extras))
}

impl SyncState {
    fn destination_base_url(&self, destination: SyncDestination) -> String {
        crate::wire::destination_base_url(&self.upload_base_url, destination)
    }

    fn uploads(&self) -> SyncUploads {
        SyncUploads::for_base(&self.upload_base_url)
    }

    fn data_dir(&self) -> Result<PathBuf, ErrorDto> {
        self.log
            .data_dir()
            .map(Path::to_path_buf)
            .ok_or_else(|| message_error("the open store has no data directory"))
    }

    /// The one-shot upload seam (BE-57, SYNC-01, SYNC-03), on the sync engine
    /// (issue 518): build the upload client at the upload base URL, render the
    /// stored ride's FIT through the export adapter and call BE-56's
    /// `upload_finalised_ride` use case — switches, ride gate, `external_id`,
    /// bytes and outcome mapping all live in that use case. The store is the
    /// ride log, the history and the switch port at once. One call is one
    /// attempt: no queue, no state, no retry. A switch-off refusal is the
    /// non-retryable `ErrorDto` and makes zero requests.
    fn upload_ride_once(
        &mut self,
        ride_id: &str,
        api_key: &Secret,
    ) -> Result<UploadReport, ErrorDto> {
        let uploads = self.uploads();
        let files = sb_adapter_export::RideFiles::new();
        // BE-75, PLT-05: the injected port double when the shell carries one.
        let Some(intervals) = uploads.port(SYNC_DESTINATION) else {
            return Err(to_error(&AppError::Port(sb_ports::PortError::Unavailable(
                "the intervals destination has an upload client",
            ))));
        };
        let SyncState { log, upload, .. } = self;
        upload
            .with(true, intervals, |port| {
                upload_finalised_ride(
                    SYNC_DESTINATION,
                    &*log,
                    &*log,
                    &*log,
                    &*log,
                    &files,
                    port,
                    ride_id,
                    api_key,
                )
            })
            .map_err(|error| to_error(&error))
    }

    /// The Garmin Connect import run (BE-83, SYNC-10) over the engine's own
    /// store connections, keystore and the `GarminConnect` client pointed at
    /// the Garmin destination's base URL: one run of `sb_app::run_import`
    /// against the pull-only destination, on the sync engine (issue 518).
    fn import_now(&mut self) -> Result<ImportRunReport, ErrorDto> {
        let now_ms = self.clock.epoch_millis() as i64;
        let source =
            sb_adapter_sync::GarminConnect::new(self.destination_base_url(SyncDestination::Garmin));
        let mut records = self.sync_store.reopen().map_err(port_error)?;
        let mut audit = self.sync_store.reopen().map_err(port_error)?;
        let mut log = self.log.reopen().map_err(port_error)?;
        let mut ports = sb_app::ImportRunPorts {
            switches: &self.log,
            records: &mut records,
            secrets: &self.secrets,
            source: &source,
            audit: &mut audit,
            log: &mut log,
        };
        sb_app::run_import(&mut ports, now_ms).map_err(|error| to_error(&error))
    }

    /// The Intervals.icu structured-workout import run (BE-86, SYNC-17) over
    /// the engine's store connections, keystore, the template folder
    /// (`<data-dir>/workouts/`, which carries the import provenance in each
    /// imported template's file) and the `IntervalsUpload` client pointed at
    /// the intervals destination's base URL. The library reload that shows
    /// the imported templates stays on the session lane (`import_workouts_now`).
    fn import_workouts_now(&mut self) -> Result<sb_app::WorkoutImportRun, ErrorDto> {
        let now_ms = self.clock.epoch_millis() as i64;
        let data_dir = self.data_dir()?;
        let source = sb_adapter_sync::IntervalsUpload::new(
            self.destination_base_url(SyncDestination::Intervals),
        );
        let folder = TemplateFolder::open_in_data_dir(&data_dir, &self.log).map_err(port_error)?;
        let mut records = self.sync_store.reopen().map_err(port_error)?;
        let mut audit = self.sync_store.reopen().map_err(port_error)?;
        let mut ports = sb_app::WorkoutImportPorts {
            switches: &self.log,
            records: &mut records,
            secrets: &self.secrets,
            source: &source,
            library: &folder,
            audit: &mut audit,
        };
        sb_app::run_workout_import(&mut ports, now_ms).map_err(|error| to_error(&error))
    }

    /// The athlete-value sync (BE-84, SYNC-15, NFR-45), on the sync engine
    /// (issue 518): one run of `sb_app::sync_athlete_values` over the engine's
    /// stores, keystore and the `IntervalsUpload` client pointed at the
    /// intervals destination's base URL. The run reads the direction and the
    /// destination's `metadata` switch first (off or switch off → zero
    /// requests), then the credential record and the keystore key. A remote
    /// value only ever arrives as a proposal: the stored FTP is read and never
    /// written by this call.
    fn sync_athlete_values(&mut self) -> Result<sb_app::ValueSyncReport, ErrorDto> {
        let now_ms = self.clock.epoch_millis() as i64;
        let client = sb_adapter_sync::IntervalsUpload::new(
            self.destination_base_url(SyncDestination::Intervals),
        );
        let mut values_store = self.sync_store.reopen().map_err(port_error)?;
        let mut ports = sb_app::ValueSyncPorts {
            switches: &self.log,
            records: &mut self.sync_store,
            values: &mut values_store,
            settings: &self.log,
            secrets: &self.secrets,
            client: &client,
        };
        sb_app::sync_athlete_values(&mut ports, sb_app::ATHLETE_VALUE_DESTINATION, now_ms)
            .map_err(|error| to_error(&error))
    }

    fn athlete_value_state(&mut self) -> Result<sb_app::AthleteValueState, ErrorDto> {
        athlete_value_state_of(&self.log, &self.sync_store)
    }

    fn garmin_import_state(&mut self) -> Result<sb_app::GarminImportView, ErrorDto> {
        garmin_import_state_of(&self.sync_store, &self.secrets)
    }

    fn sync_status(&mut self) -> Result<SyncStatusDto, ErrorDto> {
        sync_status_of(&self.log, &mut self.sync_store, &self.secrets)
    }

    /// `probe_credential { destination }` (Operator finding V17-3,
    /// 2026-12-25; #455), on the sync engine (issue 518): one lightweight
    /// authenticated read of `destination` with its stored key — Intervals.icu's
    /// athlete read, Strava's `GET /api/v3/athlete` bearer check, Garmin
    /// Connect's Personal API key token exchange. No ride is uploaded and no
    /// state is written except `destination`'s `rejected` credential word on a
    /// 401/403 (`sb_app::probe_credential_for`). Answers the status read right
    /// after the probe, the outcome word (`accepted`, `rejected`, `failed`),
    /// the HTTP status and the redacted reason — never the key.
    fn probe_credential(&mut self, destination: &str) -> Result<SyncProbeDto, ErrorDto> {
        let destination = parse_sync_destination(destination)?;
        let view = {
            let base_url = self.destination_base_url(destination);
            match destination {
                SyncDestination::Intervals => {
                    let probe = sb_adapter_sync::IntervalsUpload::new(base_url);
                    let ports = sb_app::CredentialProbePorts {
                        records: &mut self.sync_store,
                        secrets: &self.secrets,
                        probe: &probe,
                    };
                    sb_app::probe_credential_for(destination, ports)
                        .map_err(|error| to_error(&error))?
                }
                SyncDestination::Strava => {
                    let probe = sb_adapter_sync::StravaUpload::new(base_url);
                    let ports = sb_app::CredentialProbePorts {
                        records: &mut self.sync_store,
                        secrets: &self.secrets,
                        probe: &probe,
                    };
                    sb_app::probe_credential_for(destination, ports)
                        .map_err(|error| to_error(&error))?
                }
                SyncDestination::Garmin => {
                    let probe = sb_adapter_sync::GarminConnect::new(base_url);
                    let ports = sb_app::CredentialProbePorts {
                        records: &mut self.sync_store,
                        secrets: &self.secrets,
                        probe: &probe,
                    };
                    sb_app::probe_credential_for(destination, ports)
                        .map_err(|error| to_error(&error))?
                }
            }
        };
        let mapping = field_mapping_of_store(&mut self.sync_store, SyncDestination::Strava)?;
        let values = self.athlete_value_state()?;
        let garmin = self.garmin_import_state()?;
        let status = sb_app::sync_status(
            &self.sync_store,
            &self.sync_store,
            &self.sync_store,
            &self.secrets,
            &self.log,
        )
        .map_err(|error| to_error(&error))?;
        let extras = StatusExtras {
            field_mapping: Some(&mapping),
            athlete_values: Some(&values),
            garmin_import: Some(&garmin),
        };
        Ok(sync_probe_dto(&view, &status, &extras))
    }

    /// `sync_now {}` (BE-62, SYNC-06, SYNC-07), on the sync engine (issue
    /// 518): attempt every queued ride of the destination at once regardless
    /// of its wait, with actor `manual` on the audit rows. The switch (Q51 =
    /// a) and the credential rules still hold. A 401/403 persists the rejected
    /// credential word. Answers the status after the run.
    fn sync_now(&mut self) -> Result<SyncStatusDto, ErrorDto> {
        let now_ms = self.clock.epoch_millis() as i64;
        self.run_sync(now_ms, SyncRunKind::All)?;
        self.sync_status()
    }

    /// `repair_ride { rideId }` (BE-64, SYNC-08), on the sync engine (issue
    /// 518): the manual re-sync and repair of one ride at the destination.
    /// `sb_app::repair` gates the ride (an unknown, unfinished or tombstoned
    /// ride is the non-retryable `RideNotFound`; a merged duplicate
    /// `RideMerged`), resets the backoff (`attempts = 0`, no wait), queues a
    /// never-uploaded finalised ride, appends one audit row with actor
    /// `manual` and attempts the upload at once from the stored record — the
    /// same `external_id` on every repair, so a repeat answers all-dups and
    /// leaves one remote activity, and a ride after a `remoteMissing` conflict
    /// records its new remote id. Answers the status after.
    fn repair_ride(&mut self, ride_id: &str) -> Result<SyncStatusDto, ErrorDto> {
        let now_ms = self.clock.epoch_millis() as i64;
        self.run_sync(now_ms, SyncRunKind::Repair(ride_id))?;
        self.sync_signal.wake();
        self.sync_status()
    }

    /// The credential for one run of `destination` (BE-60's [`RunCredential`]):
    /// the stored state word checked against the keystore (BE-61's
    /// `credential_state_for`), so a restored record without its key reads
    /// `none` (D-V4-12).
    fn sync_credential_for_run(
        &self,
        destination: SyncDestination,
    ) -> Result<RunCredential, AppError> {
        let view = sb_app::credential_state_for(destination, &self.sync_store, &self.secrets)?;
        Ok(RunCredential::new(view.state))
    }

    /// One sync run over the destinations' ports (BE-62, BE-80), on the sync
    /// engine (issue 518): the switch and credential prelude and the outcome
    /// mapping are BE-60's use cases; this wires the ports the engine holds
    /// (the store connections, the keystore, the ride log, the FIT renderer
    /// and the per-destination upload client, [`SyncUploads`]: one
    /// `UploadPort` per destination) and persists the rejected credential word
    /// of the destination that answered 401/403 (BE-61).
    ///
    /// The automatic due run and `sync_now` run every destination of
    /// [`SyncDestination::ALL`] (SYNC-11): each destination reads its own
    /// switches row and its own credential under `statsbiker.sync.<destination>`
    /// and uploads through its own adapter; a destination whose `ride upload`
    /// switch is off makes no request. `repair_ride` is the Intervals.icu
    /// command of the RC-11 contract and repairs that one destination's ride.
    ///
    /// After the automatic due run and on `sync_now` — and only there, never
    /// after a ride's repair — the destination's remote-check cadence runs
    /// ([`Self::run_remote_check_if_due`], BE-65 follow-up).
    fn run_sync(&mut self, now_ms: i64, kind: SyncRunKind<'_>) -> Result<(), ErrorDto> {
        let runs_cadence = !matches!(kind, SyncRunKind::Repair(_));
        let destinations: &[SyncDestination] = match kind {
            SyncRunKind::Repair(_) => &[SYNC_DESTINATION],
            SyncRunKind::Due | SyncRunKind::All => &SyncDestination::ALL,
        };
        for &destination in destinations {
            let mut credential = self
                .sync_credential_for_run(destination)
                .map_err(|error| to_error(&error))?;
            let report = {
                let uploads = self.uploads();
                let port: &dyn UploadPort = match destination {
                    // BE-83: the pull-only Garmin source uploads nothing and
                    // has no upload client — the upload run skips it.
                    SyncDestination::Garmin => continue,
                    destination => {
                        let Some(port) = uploads.port(destination) else {
                            continue;
                        };
                        port
                    }
                };
                let files = sb_adapter_export::RideFiles::new();
                let SyncState {
                    log,
                    sync_store,
                    secrets,
                    upload,
                    ..
                } = self;
                upload
                    .with(destination == SyncDestination::Intervals, port, |port| {
                        let ports = SyncRunPorts {
                            destination,
                            switches: &*log,
                            field_mapping: &*log,
                            queue: &mut *sync_store,
                            secrets: &*secrets,
                            log: &*log,
                            history: &*log,
                            file: &files,
                            upload: port,
                        };
                        match kind {
                            SyncRunKind::Due => sb_app::run_due(ports, &mut credential, now_ms),
                            SyncRunKind::All => sb_app::run_now(ports, &mut credential, now_ms),
                            SyncRunKind::Repair(ride) => {
                                sb_app::repair(ports, &mut credential, ride, now_ms)
                            }
                        }
                    })
                    .map_err(|error| to_error(&error))?
            };
            if report.stop == Some(RunStop::AuthRejected) {
                sb_app::mark_rejected_for(destination, &mut self.sync_store)
                    .map_err(|error| to_error(&error))?;
            }
        }
        if runs_cadence {
            self.run_remote_check_if_due(now_ms)?;
        }
        Ok(())
    }

    /// The remote check on the sync run's cadence (BE-65 follow-up, SYNC-05):
    /// after an automatic due run ([`sb_app::run_due`]) and on `sync_now`, the
    /// destination's `synced` rides are checked through
    /// [`sb_app::check_remote_rides`] when BE-65's cadence is due
    /// ([`remote_check_due`], `REMOTE_CHECK_INTERVAL_MS` = 1 h). The pass runs
    /// on the sync engine (issue 518): one GET per synced ride is exactly the
    /// blocking work that held the session lane at start.
    ///
    /// The last-checked instant is the destination's row of migration 25
    /// ([`SyncRemoteCheckPort`]); `None` — no pass yet — is due, so the first
    /// run checks. A pass the switch and credential prelude stopped (`ride
    /// upload` off, no usable credential, a rejected credential, an
    /// unavailable keystore) makes no request and records no instant, so the
    /// pass runs as soon as the destination is usable again; a due run with
    /// `ride upload` off makes no request at all. The pass itself writes one
    /// audit row per detected conflict with actor `automatic` and never
    /// rewrites a local record (BE-65). No wall clock is read: `now_ms` is the
    /// runtime clock's instant (a `ManualClock` in the tests).
    fn run_remote_check_if_due(&mut self, now_ms: i64) -> Result<(), ErrorDto> {
        let last_checked_at_ms = self
            .sync_store
            .remote_check_last_checked_at(SYNC_DESTINATION)
            .map_err(port_error)?;
        if !remote_check_due(last_checked_at_ms, now_ms) {
            return Ok(());
        }
        let credential = self
            .sync_credential_for_run(SYNC_DESTINATION)
            .map_err(|error| to_error(&error))?;
        let report = {
            let upload = sb_adapter_sync::IntervalsUpload::new(
                self.destination_base_url(SyncDestination::Intervals),
            );
            let ports = RemoteCheckPorts {
                switches: &self.log,
                queue: &mut self.sync_store,
                secrets: &self.secrets,
                log: &self.log,
                remote: &upload,
            };
            check_remote_rides(ports, &credential, now_ms).map_err(|error| to_error(&error))?
        };
        if report.stop.is_none() {
            self.sync_store
                .record_remote_check(SYNC_DESTINATION, now_ms)
                .map_err(port_error)?;
        }
        Ok(())
    }

    /// The runner's wait until the next due attempt (BE-62, BE-80): zero when
    /// a row of any destination is due now, `min(instant − now,
    /// SYNC_WAIT_CAP)` for the earliest scheduled row, and the cap when
    /// nothing can run (every destination's switch off or without a usable
    /// credential, empty queues). A destination is runnable only with its own
    /// `ride upload` on and its own saved credential. Every instant comes from
    /// the runtime clock, so a `ManualClock` test sees the same arithmetic
    /// (NFR-14 shape). It runs on the sync engine thread (issue 518): the wait
    /// is a store read, never a request.
    fn sync_runner_wait(&mut self) -> Duration {
        let now_ms = self.clock.epoch_millis() as i64;
        let mut next: Option<i64> = None;
        for destination in SyncDestination::ALL {
            let Ok(switches) = self.sync_store.sync_switches(destination) else {
                continue;
            };
            if !switches.is_on(SyncSwitchKind::RideUpload) {
                continue;
            }
            let Ok(view) =
                sb_app::credential_state_for(destination, &self.sync_store, &self.secrets)
            else {
                continue;
            };
            if view.state != sb_domain::SyncCredentialState::Saved {
                continue;
            }
            let Ok(rows) = self.sync_store.queue_rows(destination) else {
                continue;
            };
            for row in rows {
                let instant = match row.state {
                    sb_domain::SyncState::Failed => row.next_attempt_at_ms,
                    _ => Some(row.next_attempt_at_ms.unwrap_or(now_ms)),
                };
                if let Some(instant) = instant {
                    next = Some(next.map_or(instant, |current| current.min(instant)));
                }
            }
        }
        let Some(next) = next else {
            return SYNC_WAIT_CAP;
        };
        let wait_ms = next.saturating_sub(now_ms).max(0);
        let wait = Duration::from_millis(u64::try_from(wait_ms).unwrap_or(u64::MAX));
        wait.min(SYNC_WAIT_CAP)
    }

    /// One automatic pass of the `sb-sync` runner thread at the runtime
    /// clock's instant (BE-62), on the sync engine; a failure is not carried
    /// into a command answer (the queue rows and the audit log hold the facts).
    fn sync_runner_tick(&mut self) {
        let now_ms = self.clock.epoch_millis() as i64;
        let _ = self.run_sync(now_ms, SyncRunKind::Due);
    }
}

type SyncJob = Box<dyn FnOnce(&mut SyncState) + Send>;

enum SyncMsg {
    Job(SyncJob),
    Shutdown,
}

/// The sync engine thread (issue 518, the F1 start hang): one thread owns the
/// [`SyncState`] and runs every sync, upload, import and credential-probe pass.
/// Those passes call the blocking HTTP clients (`ureq`, a 30 s whole-request
/// timeout each, one request per queued or synced ride) and ran on the session
/// lane before this: a due pass at start held every boot read behind it, and
/// `Retry` landed in the same wait. Here the lane never runs a request, so the
/// commands and the boot stay answerable while a pass waits on the network.
///
/// The `sb-sync` runner thread ([`SyncRunner`]) and the sync commands post a
/// job and wait for its answer on their own thread; the engine runs one job at
/// a time in arrival order.
struct SyncEngine {
    tx: Mutex<Option<Sender<SyncMsg>>>,
    join: Mutex<Option<JoinHandle<()>>>,
    done: Mutex<Option<Receiver<()>>>,
}

impl SyncEngine {
    fn start(state: SyncState) -> Self {
        let (tx, rx) = mpsc::channel::<SyncMsg>();
        let (done_tx, done_rx) = mpsc::channel();
        let join = std::thread::Builder::new()
            .name("sb-sync-work".into())
            .spawn(move || sync_engine_loop(rx, state, done_tx))
            .expect("the shell spawns its sync engine thread");
        Self {
            tx: Mutex::new(Some(tx)),
            join: Mutex::new(Some(join)),
            done: Mutex::new(Some(done_rx)),
        }
    }

    /// Post one job to the engine thread and wait for its answer (the caller
    /// is a command thread or the `sb-sync` runner, never the session lane).
    fn call<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut SyncState) -> T + Send + 'static,
    ) -> Result<T, ErrorDto> {
        let (reply_tx, reply_rx) = mpsc::channel();
        let sent = {
            let guard = self.tx.lock().unwrap_or_else(poisoned);
            match guard.as_ref() {
                Some(tx) => tx
                    .send(SyncMsg::Job(Box::new(move |state| {
                        let _ = reply_tx.send(job(state));
                    })))
                    .is_ok(),
                None => false,
            }
        };
        if !sent {
            return Err(message_error("the sync engine is not running"));
        }
        reply_rx
            .recv()
            .map_err(|_| message_error("the sync engine stopped before it answered"))
    }

    fn shutdown(&self) {
        let sender = self.tx.lock().unwrap_or_else(poisoned).take();
        if let Some(tx) = sender {
            let _ = tx.send(SyncMsg::Shutdown);
        }
        finish_thread(
            &self.join,
            &self.done,
            Duration::from_millis(1_000),
            "sb-sync-work",
        );
    }
}

impl Drop for SyncEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn sync_engine_loop(rx: Receiver<SyncMsg>, mut state: SyncState, done_tx: Sender<()>) {
    while let Ok(msg) = rx.recv() {
        match msg {
            SyncMsg::Job(job) => job(&mut state),
            SyncMsg::Shutdown => break,
        }
    }
    let _ = done_tx.send(());
}

/// The free space (in bytes) of the volume holding `data_dir` (BE-78,
/// PLT-10): the shell edge reads it through `rustix::fs::statvfs` — a safe
/// wrapper, so this crate stays `forbid(unsafe_code)` — and takes the space
/// available to an unprivileged user (`f_bavail`) at the filesystem block
/// size (`f_frsize`). An unreadable volume is a loud non-retryable store
/// error, never a silent zero.
#[cfg(not(windows))]
fn free_bytes_on_volume(data_dir: &Path) -> Result<u64, PortError> {
    let stat = rustix::fs::statvfs(data_dir).map_err(|error| {
        PortError::Store(format!(
            "could not read the free space of {}: {error}",
            data_dir.display()
        ))
    })?;
    Ok(stat.f_bavail.saturating_mul(stat.f_frsize))
}

/// The Linux laptop is the only shipped target (D-V4-1); `rustix::fs` does
/// not exist on Windows, where the workspace check still compiles this crate.
/// No Windows build ships the diagnostics screen: the read names the
/// platform instead of inventing a zero.
#[cfg(windows)]
fn free_bytes_on_volume(data_dir: &Path) -> Result<u64, PortError> {
    Err(PortError::Store(format!(
        "free space is not read on this platform ({})",
        data_dir.display()
    )))
}

/// Where one restore parks its placeholder store (a fresh database in the temp
/// directory; the open handles move there so the fresh store's files close)
/// and its safety directory beside the data directory (the fresh store's
/// files are moved there while the target is emptied and replaced). The
/// process id and a counter keep concurrent restores' paths apart.
fn restore_scratch_paths(data_dir: &Path) -> (PathBuf, PathBuf) {
    let unique = NEXT_RESTORE_DIR.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let placeholder =
        std::env::temp_dir().join(format!("statsbiker-restore-placeholder-{pid}-{unique}"));
    let parent = data_dir
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = data_dir
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("statsbiker");
    let safety = parent.join(format!(".{name}.restore-old-{pid}-{unique}"));
    (placeholder, safety)
}

/// Move the fresh store's database files and template folder into `safety`
/// so `data_dir` is empty for the restore (BE-73). Only files the fresh open
/// created are moved; any other entry in the directory makes the restore
/// refuse its non-empty target and the caller unparks the store again.
fn park_fresh_store(data_dir: &Path, safety: &Path) -> Result<(), ErrorDto> {
    std::fs::create_dir_all(safety).map_err(|error| {
        message_error(format!(
            "could not prepare the restore staging directory: {error}"
        ))
    })?;
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let name = format!("{DATABASE_FILE_NAME}{suffix}");
        let from = data_dir.join(&name);
        if from.exists() {
            std::fs::rename(&from, safety.join(&name)).map_err(|error| {
                message_error(format!("could not set the fresh store aside: {error}"))
            })?;
        }
    }
    let workouts = data_dir.join(WORKOUTS_DIR_NAME);
    if workouts.exists() {
        std::fs::rename(&workouts, safety.join(WORKOUTS_DIR_NAME)).map_err(|error| {
            message_error(format!("could not set the fresh library aside: {error}"))
        })?;
    }
    Ok(())
}

/// Move the fresh store's files back from `safety` into `data_dir` after a
/// failed restore (BE-73), leaving the fresh open store as it was found.
fn unpark_fresh_store(safety: &Path, data_dir: &Path) -> std::io::Result<()> {
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let name = format!("{DATABASE_FILE_NAME}{suffix}");
        let from = safety.join(&name);
        if from.exists() {
            std::fs::rename(&from, data_dir.join(&name))?;
        }
    }
    let workouts = safety.join(WORKOUTS_DIR_NAME);
    if workouts.exists() {
        std::fs::rename(&workouts, data_dir.join(WORKOUTS_DIR_NAME))?;
    }
    Ok(())
}

impl Shell {
    /// Open the shell at `data_dir`: the one SQLite database under it holds
    /// the settings and every ride (BE-01, BE-03, Q20/ADR-0007). The production
    /// constructor starts the 100 ms read poller beside the lane. It registers
    /// the remembered devices as `connecting` and makes **no** device call:
    /// [`Shell::start_remembered_devices`] queues the background reconnect
    /// after the window exists (#281).
    pub fn open(data_dir: impl AsRef<Path>) -> Result<Self, ErrorDto> {
        let runtime = wire(data_dir).map_err(port_error)?;
        Self::build(
            runtime,
            TICK_PERIOD,
            true,
            true,
            None,
            None,
            None,
            None,
            None,
            ClusterSource::Wired,
        )
    }

    /// Build the shell over an already wired runtime with an explicit tick
    /// period. Tests use this to drive a manual clock and a sub-second tick
    /// without waiting on wall-clock seconds; the read poller stays off and
    /// the test driver polls explicitly (`tick`/`pump`). Like [`Shell::open`]
    /// it makes **no** device call: the remembered devices are listed as
    /// `connecting` until [`Shell::start_remembered_devices`] queues the
    /// background reconnect.
    pub fn from_runtime(runtime: Runtime, tick_period: Duration) -> Result<Self, ErrorDto> {
        Self::build(
            runtime,
            tick_period,
            false,
            false,
            None,
            None,
            None,
            None,
            None,
            ClusterSource::Unavailable,
        )
    }

    /// Build the shell like [`Self::from_runtime`] with an injected upload
    /// port (BE-75, PLT-05, D-V4-15): the offline proof wires a sync-port
    /// double whose `upload` panics if called (or a double that answers
    /// without a socket), so every upload path of the shell — `finish_ride`'s
    /// enqueue, `sync_tick`/`sync_now`/`repair_ride` and the one-shot
    /// `upload_ride_once` — goes through that double instead of the
    /// Intervals.icu client at [`Runtime::upload_base_url`]. Production uses
    /// `open`/`from_runtime`, which build the client per call. The runner
    /// thread is not started here (as in `from_runtime`); `start_sync_runner`
    /// or `sync_tick` drives the passes.
    pub fn from_runtime_with_upload(
        runtime: Runtime,
        tick_period: Duration,
        upload: Box<dyn UploadPort + Send>,
    ) -> Result<Self, ErrorDto> {
        Self::build(
            runtime,
            tick_period,
            false,
            false,
            Some(upload),
            None,
            None,
            None,
            None,
            ClusterSource::Unavailable,
        )
    }

    /// Build the shell with an injected recording-service control (BE-100,
    /// PLT-22): the recording tests drive ride start / pause / resume / finish
    /// over an `sb_testkit::FakeRideRecording` and read back the calls the
    /// shell made. Production uses `open`/`from_runtime`, which select the
    /// Android recording service on the phone and the no-service double
    /// elsewhere.
    pub fn from_runtime_with_recording(
        runtime: Runtime,
        tick_period: Duration,
        recording: Arc<dyn RideRecordingPort + Send + Sync>,
    ) -> Result<Self, ErrorDto> {
        Self::build(
            runtime,
            tick_period,
            false,
            false,
            None,
            Some(recording),
            None,
            None,
            None,
            ClusterSource::Unavailable,
        )
    }

    /// Build the shell with an injected error-report port (PLT-10, DSN-09
    /// diagnostics error-report surface): the shell tests drive the crash section
    /// over an `sb_testkit::InMemoryErrorReports` (no file system), and the
    /// read and the delete are proved without touching `<data-dir>/errors`.
    /// Production uses `open`/`from_runtime`, which read the data dir's
    /// `errors/` directory.
    pub fn from_runtime_with_error_reports(
        runtime: Runtime,
        tick_period: Duration,
        error_reports: Arc<dyn ErrorReportPort + Send + Sync>,
    ) -> Result<Self, ErrorDto> {
        Self::build(
            runtime,
            tick_period,
            false,
            false,
            None,
            None,
            None,
            Some(error_reports),
            None,
            ClusterSource::Unavailable,
        )
    }

    /// Build the shell with an injected screen-awake control (BE-101, PLT-22):
    /// the screen-awake tests drive `set_screen_awake(true/false)` over an
    /// `sb_testkit::FakeScreenAwake` and read back the flag requests the
    /// shell forwarded. Production uses `open`/`from_runtime`, which select
    /// the Android window flag on the phone and the no-window-flag double
    /// elsewhere.
    pub fn from_runtime_with_screen_awake(
        runtime: Runtime,
        tick_period: Duration,
        screen_awake: Arc<dyn ScreenAwakePort + Send + Sync>,
    ) -> Result<Self, ErrorDto> {
        Self::build(
            runtime,
            tick_period,
            false,
            false,
            None,
            None,
            Some(screen_awake),
            None,
            None,
            ClusterSource::Unavailable,
        )
    }

    /// Build the shell with an injected app exit (issue 437): the shell tests
    /// drive `leave_app` over an `sb_testkit::FakeAppExit` and read back the
    /// leave requests the shell forwarded. Production uses `open`/
    /// `from_runtime`, which select the Android activity finish on the phone
    /// and the no-system-back double elsewhere.
    pub fn from_runtime_with_app_exit(
        runtime: Runtime,
        tick_period: Duration,
        app_exit: Arc<dyn AppExitPort + Send + Sync>,
    ) -> Result<Self, ErrorDto> {
        Self::build(
            runtime,
            tick_period,
            false,
            false,
            None,
            None,
            None,
            None,
            Some(app_exit),
            ClusterSource::Unavailable,
        )
    }

    /// Build the shell over a runtime with an injected cluster port
    /// (Cluster-Sync-MVP, plan §6.3): the cluster tests drive the seven
    /// commands over `sb_testkit::FakeClusterService` — deterministic, no
    /// socket, no background lane until [`Shell::start_cluster_runner`].
    /// Production uses `open`, which wires the real cluster runtime.
    pub fn from_runtime_with_cluster(
        runtime: Runtime,
        tick_period: Duration,
        cluster: Arc<dyn ClusterServicePort + Send + Sync>,
    ) -> Result<Self, ErrorDto> {
        Self::build(
            runtime,
            tick_period,
            false,
            false,
            None,
            None,
            None,
            None,
            None,
            ClusterSource::Service(cluster),
        )
    }

    /// Hand the remembered devices registered as `connecting` to the device
    /// lane (#281): control first, one after another on the lane's single
    /// thread, each result recorded on the session lane. Idempotent — the
    /// queue is drained once.
    pub fn start_remembered_devices(&self) {
        let devices = std::mem::take(&mut *self.start_remembered.lock().unwrap_or_else(poisoned));
        for device in devices {
            self.io.submit_remembered(device);
        }
        // The standing 1 Hz loop runs the at-rest retries of remembered
        // devices that do not answer at start (DEV-11, DEV-07, device report
        // F1); it keeps ticking while a remembered device has not settled and
        // exits on its own once every one of them is ready or forgotten.
        self.tick.start(Arc::clone(&self.lane));
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        runtime: Runtime,
        tick_period: Duration,
        poller: bool,
        start_sync_runner: bool,
        upload: Option<Box<dyn UploadPort + Send>>,
        recording: Option<Arc<dyn RideRecordingPort + Send + Sync>>,
        screen_awake: Option<Arc<dyn ScreenAwakePort + Send + Sync>>,
        error_reports: Option<Arc<dyn ErrorReportPort + Send + Sync>>,
        app_exit: Option<Arc<dyn AppExitPort + Send + Sync>>,
        cluster: ClusterSource,
    ) -> Result<Self, ErrorDto> {
        let mut runtime = runtime;
        // Cluster-Sync-MVP (plan §5.6): the cluster runtime is built here, over
        // its own lane — independent of the session lane and of the sync
        // runner, so no network call of the cluster can ever block a ride
        // (PLT-05). A production start that cannot open the service still
        // starts the shell: the cluster commands answer the reason.
        let cluster = Arc::new(match cluster {
            ClusterSource::Wired => {
                crate::wire::open_cluster(&runtime.log, Arc::clone(&runtime.clock))
            }
            ClusterSource::Service(service) => {
                ClusterRuntime::new(service, Arc::clone(&runtime.clock))
            }
            ClusterSource::Unavailable => ClusterRuntime::unavailable(
                crate::cluster::CLUSTER_NOT_WIRED,
                Arc::clone(&runtime.clock),
            ),
            #[cfg(test)]
            ClusterSource::Retry(opener) => {
                ClusterRuntime::retryable(opener, Arc::clone(&runtime.clock))
            }
        });
        let error_reports: Arc<dyn ErrorReportPort + Send + Sync> =
            error_reports.unwrap_or_else(|| match runtime.log.data_dir() {
                Some(dir) => Arc::new(ErrorReports::new(
                    dir.join(sb_adapter_export::ERROR_DIR_NAME),
                )),
                None => Arc::new(sb_adapter_export::NoErrorReports),
            });
        // BE-62: the sync queue, the switches and the credential record are
        // written through `&mut` while the ride reads borrow `runtime.log`;
        // the second connection to the one file carries those writes.
        // Issue 518: `runtime.secrets` keeps its boxed `SecretPort` type but
        // now holds the handle the sync engine shares (the lane stores and
        // deletes, the engine reads; the wrapper's mutex is held for the
        // keystore call only). The injected upload double is shared the same
        // way; production carries none and builds the real client per run.
        let secrets = SharedSecrets::new(std::mem::replace(
            &mut runtime.secrets,
            Box::new(sb_adapter_secret::NoKeystore::new()),
        ));
        runtime.secrets = Box::new(secrets.clone());
        let upload = Arc::new(SharedUpload::new(upload));
        let sync_store = runtime.log.reopen().map_err(port_error)?;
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
        host.set_no_device();
        let today = local_date(runtime.clock.epoch_millis())
            .ok_or_else(|| message_error("the system clock is outside the calendar range"))?;
        let preselected = preselect_workout(&runtime.log, &runtime.library, &today)
            .map_err(|error| to_error(&error))?;
        host.set_preselection(preselected);
        // DEV-11 (BE-17) as amended by #281: the remembered devices are listed
        // from the first frame as `connecting` — no connect happens on this
        // thread. The device lane runs the connects after the shell is built.
        let reconnect_plan = reconnect_order(remembered);
        let at_epoch_ms = runtime.clock.epoch_millis() as i64;
        for device in &reconnect_plan {
            host.begin_reconnect_remembered(device, at_epoch_ms);
        }
        let paired: Option<Paired> = None;
        // DATA-01 (BE-27): a ride a crash or kill left unfinished is recovered
        // before the first frame.
        {
            let mut ports = session_ports(&mut runtime);
            host.recover(&mut ports).map_err(|error| to_error(&error))?;
        }
        let initial = {
            let mut ports = session_ports(&mut runtime);
            session_state(&host.snapshot(&mut ports))
        };
        let _ = initial;

        // Review #280, A2–A5: the session lane, the two I/O lanes, the poll
        // cache and the read-only trainer the lane sees.
        let real = std::mem::replace(&mut runtime.trainer, Box::new(DetachedTrainer));
        let (tx, rx) = mpsc::channel::<Msg>();
        let enqueued = Arc::new(AtomicU64::new(0));
        let handled = Arc::new(AtomicU64::new(0));
        let sink = Arc::new(SinkImpl {
            tx: tx.clone(),
            enqueued: Arc::clone(&enqueued),
            handled: Arc::clone(&handled),
        });
        let io = Arc::new(Io::new(real, sink, poller || tick_period <= TICK_PERIOD));
        runtime.trainer = Box::new(LaneTrainer::new(Arc::clone(&io.cache)));
        let published = Arc::new(Mutex::new(initial));
        let sync_signal = Arc::new(SyncSignal::new());
        // Issue 518: the sync engine owns its own two WAL connections to the
        // one database and runs the blocking sync passes off the session lane,
        // so an offline upload attempt at start can never hold a boot read.
        let sync_state = SyncState {
            log: runtime.log.reopen().map_err(port_error)?,
            sync_store: runtime.log.reopen().map_err(port_error)?,
            clock: Arc::clone(&runtime.clock),
            upload_base_url: runtime.upload_base_url.clone(),
            secrets: secrets.clone(),
            upload: Arc::clone(&upload),
            sync_signal: Arc::clone(&sync_signal),
        };
        let sync_engine = Arc::new(SyncEngine::start(sync_state));
        let inner = ShellInner {
            runtime,
            sync_store,
            sync_signal: Arc::clone(&sync_signal),
            host,
            settings,
            source_priority,
            paired,
            ride_active: false,
            background_samples: None,
            last_finished: None,
            published: Arc::clone(&published),
            io: Arc::clone(&io),
            error_reports,
        };
        let lane_current = Arc::new(Mutex::new(LANE_IDLE));
        let lane_loop_current = Arc::clone(&lane_current);
        let (done_tx, done_rx) = mpsc::channel();
        let join = std::thread::Builder::new()
            .name("sb-session".into())
            .spawn(move || lane_loop(rx, inner, done_tx, lane_loop_current))
            .expect("the shell spawns its session lane");
        let lane = Arc::new(Lane::new(tx, join, done_rx, lane_current));
        // BE-104 (PLT-22, DEV-06, D-APK-12 (7)): on the phone the Kotlin
        // `Radio` object reports the OS suspension signals over JNI
        // (`BluetoothAdapter.ACTION_STATE_CHANGED`, `onStop`/`onResume`); the
        // bridge forwards each one to the shell's sink, which posts it to the
        // session lane as a plain job — the Android main thread never waits
        // for a ride.
        #[cfg(target_os = "android")]
        {
            crate::wire::bind_android_radio();
            sb_adapter_android::install_sink(Arc::new(LaneRadioSink {
                lane: Arc::downgrade(&lane),
            }));
        }
        let sync_runner = Arc::new(SyncRunner::new(Arc::clone(&sync_engine), sync_signal));
        if start_sync_runner {
            sync_runner.start();
            // The production start also starts the `sb-cluster` lane
            // (discovery polling, auto-rejoin every 2 s). A runtime with no
            // cluster port starts no thread.
            cluster.start();
        }
        Ok(Self {
            tick: Arc::new(TickControl::new(tick_period)),
            sync_runner,
            sync_engine,
            lane,
            published,
            io,
            start_remembered: Arc::new(Mutex::new(reconnect_plan)),
            scan_cancel: ScanCancel::new(),
            scan_slot: Arc::new(ScanSlot::new()),
            recording: recording.unwrap_or_else(crate::wire::select_recording),
            screen_awake: screen_awake.unwrap_or_else(crate::wire::select_screen_awake),
            app_exit: app_exit.unwrap_or_else(crate::wire::select_app_exit),
            cluster,
        })
    }

    /// The host capability answer from the wired probe (BE-47, PLT-12).
    pub fn host_capabilities(&self) -> Result<HostCapabilities, ErrorDto> {
        self.lane
            .call("host_capabilities", |inner| inner.host_capabilities())
    }

    /// The latest published snapshot: never enters the lane and never calls
    /// the trainer, so the 100 ms poll cannot block on a device (NFR-09).
    pub fn session_state(&self) -> SessionStateDto {
        self.published.lock().unwrap_or_else(poisoned).clone()
    }

    /// The name of the job the session lane is running right now
    /// ([`LANE_IDLE`] between jobs) — the diagnosis of issue 518 (F1 cause):
    /// the same name a timed-out call answers in its retryable error.
    pub fn session_lane_job(&self) -> String {
        self.lane.current_job().to_owned()
    }

    /// Set the wait of one session-lane call (tests prove the bounded call
    /// without waiting the production limit; production keeps
    /// [`LANE_CALL_TIMEOUT`]).
    #[cfg(test)]
    pub(crate) fn set_lane_timeout(&self, timeout: Duration) {
        self.lane.set_timeout(timeout);
    }

    /// Run a job that panics on the sync engine thread (tests the dead-engine
    /// answer of issue 518).
    #[cfg(test)]
    pub(crate) fn panic_sync_engine(&self) -> Result<(), ErrorDto> {
        self.sync_engine.call(|_sync| -> () {
            panic!("expected test panic — the sync engine job dies");
        })
    }

    /// Stop the tick thread and the I/O lanes and wait for the in-flight work
    /// to be recorded (app exit, tests). Every wait is bounded (#281): a
    /// blocked device call or tick is detached after its grace, so closing
    /// the window ends the process instead of hanging on the BLE worker.
    pub fn shutdown(&self) {
        let _ = self.io.wait_idle(Duration::from_millis(300));
        self.cluster.shutdown();
        self.sync_runner.shutdown();
        self.sync_engine.shutdown();
        self.tick.shutdown();
        self.io.shutdown();
        self.lane.shutdown();
    }

    /// Start the `sb-sync` runner thread (BE-62). `Shell::open` starts it;
    /// tests built through `from_runtime` call this to emulate a restart with
    /// the runner running (a `ManualClock` drives its waits). Idempotent:
    /// restarting stops the previous thread first.
    pub fn start_sync_runner(&self) {
        self.sync_runner.start();
    }

    /// Whether the `sb-sync` runner thread is alive (BE-62, tests).
    pub fn sync_thread_running(&self) -> bool {
        self.sync_runner.is_running()
    }

    /// Start the `sb-cluster` background lane (Cluster-Sync-MVP, plan §5.6).
    /// `Shell::open` starts it; the tests built through
    /// `from_runtime_with_cluster` call this to drive the auto-rejoin.
    pub fn start_cluster_runner(&self) {
        self.cluster.start();
    }

    /// Whether the `sb-cluster` lane is alive (tests).
    pub fn cluster_thread_running(&self) -> bool {
        self.cluster.is_running()
    }

    /// How many times the `sb-cluster` lane was started (tests, issue 492).
    #[cfg(test)]
    fn cluster_lane_starts(&self) -> u64 {
        self.cluster.lane_starts()
    }

    /// `cluster_state {}` (Cluster-Sync-MVP, plan §5.6): the full cluster
    /// state — this device, the discovered peers, the trust list, the refused
    /// rows and the pairing window. Runs off the session lane (PLT-05).
    pub fn cluster_state(&self) -> Result<ClusterStateDto, ErrorDto> {
        self.cluster.state()
    }

    /// `cluster_scan {}`: re-arm the always-on discovery look at once (the
    /// cluster page opened or its Retry, issue 509) and answer the full
    /// cluster state.
    pub fn cluster_scan(&self) -> Result<ClusterStateDto, ErrorDto> {
        self.cluster.scan_discovery()
    }

    /// `cluster_start_pairing {}`: open the admitting side's pairing session
    /// (six-digit code, valid 120 s, rolling every 30 s, CLU-02).
    pub fn cluster_start_pairing(&self) -> Result<ClusterStateDto, ErrorDto> {
        self.cluster.start_pairing()
    }

    /// `cluster_cancel_pairing {}`: close the running pairing session.
    pub fn cluster_cancel_pairing(&self) -> Result<ClusterStateDto, ErrorDto> {
        self.cluster.cancel_pairing()
    }

    /// `cluster_pair_with_code { deviceId, code }`: redeem the code shown on
    /// the other device (the joining side of CLU-02).
    pub fn cluster_pair_with_code(
        &self,
        device_id: &str,
        code: &str,
    ) -> Result<ClusterStateDto, ErrorDto> {
        self.cluster.pair_with_code(device_id, code)
    }

    /// `cluster_connect { deviceId }`: rejoin a paired device without a code.
    pub fn cluster_connect(&self, device_id: &str) -> Result<ClusterStateDto, ErrorDto> {
        self.cluster.connect(device_id)
    }

    /// `cluster_disconnect { deviceId }`: close the link, keep the trust row.
    pub fn cluster_disconnect(&self, device_id: &str) -> Result<ClusterStateDto, ErrorDto> {
        self.cluster.disconnect(device_id)
    }

    /// `cluster_unpair { deviceId }`: remove the trust row, refuse the peer on
    /// the open link and close it (never a remote wipe, PLT-08).
    pub fn cluster_unpair(&self, device_id: &str) -> Result<ClusterStateDto, ErrorDto> {
        self.cluster.unpair(device_id)
    }

    /// Wait until the I/O lanes are idle and every completion they posted has
    /// been recorded (tests: wait for the background start reconnect, #281).
    pub fn wait_io_idle(&self, timeout: Duration) -> bool {
        self.io.wait_idle(timeout)
    }

    pub fn tick_thread_running(&self) -> bool {
        self.tick.is_running()
    }

    pub fn reconnect_attempts(&self) -> Result<Vec<sb_domain::ReconnectAttempt>, ErrorDto> {
        self.lane.call("reconnect_attempts", |inner| {
            inner.host.reconnect_attempts().to_vec()
        })
    }

    pub fn gaps(&self) -> Result<Vec<sb_domain::RideGap>, ErrorDto> {
        self.lane.call("gaps", |inner| inner.host.gaps().to_vec())
    }

    pub fn connection_log(&self) -> Result<Vec<sb_domain::ConnectionLogEntry>, ErrorDto> {
        self.lane.call("connection_log", |inner| {
            inner.host.connection_log().to_vec()
        })
    }

    pub fn export_connection_log(&self, ride_id: &str, format: &str) -> Result<String, ErrorDto> {
        let ride_id = ride_id.to_owned();
        let format = format.to_owned();
        self.lane.call("export_connection_log", move |inner| {
            inner.export_connection_log(&ride_id, &format)
        })?
    }

    pub fn connection_log_preview(
        &self,
        format: &str,
    ) -> Result<ConnectionLogPreviewDto, ErrorDto> {
        let format = format.to_owned();
        self.lane.call("connection_log_preview", move |inner| {
            inner.connection_log_preview(&format)
        })?
    }

    pub fn export_connection_log_to(
        &self,
        ride_id: &str,
        format: &str,
        destination_path: &str,
    ) -> Result<ConnectionLogExportDto, ErrorDto> {
        let ride_id = ride_id.to_owned();
        let format = format.to_owned();
        let destination_path = destination_path.to_owned();
        self.lane.call("export_connection_log_to", move |inner| {
            inner.export_connection_log_to(&ride_id, &format, &destination_path)
        })?
    }

    /// `diagnostics {}` (BE-78, PLT-10, PLT-12, DSN-09): the local diagnostics
    /// read — build version, schema version, storage facts, the capability
    /// matrix, the connection-log entry and the sync summary while a
    /// destination is configured (`DiagnosticsDto`, RC-12).
    pub fn diagnostics(&self) -> Result<DiagnosticsDto, ErrorDto> {
        // A dropped LAN-cluster advert travels with its reason into the
        // report export (CLU-01, issue 514) — never silently swallowed.
        let ignored_adverts = self.cluster.ignored_adverts();
        self.lane.call("diagnostics", move |inner| {
            inner.diagnostics(&ignored_adverts)
        })?
    }

    /// `error_reports {}` (PLT-10, DSN-09 diagnostics error-report surface): read the
    /// error-report directory back into the newest-first, capped report list
    /// (`ErrorReportsDto`). Read-only: nothing is written and nothing is
    /// uploaded.
    pub fn error_reports(&self) -> Result<ErrorReportsDto, ErrorDto> {
        self.lane
            .call("error_reports", |inner| inner.read_error_reports())?
    }

    /// `clear_error_reports {}` (PLT-10, DSN-09): delete every error report on
    /// the explicit operator action and answer the list after the delete (an
    /// empty list). Nothing is uploaded.
    pub fn clear_error_reports(&self) -> Result<ErrorReportsDto, ErrorDto> {
        self.lane
            .call("clear_error_reports", |inner| inner.clear_error_reports())?
    }

    /// `export_diagnostics { format, destinationPath }` (BE-78, PLT-10,
    /// DEV-10): write the diagnostics report as JSON or plain text to
    /// `destination_path` and answer the written state (`DiagnosticsReportDto`,
    /// RC-12). Nothing is uploaded.
    pub fn export_diagnostics(
        &self,
        format: &str,
        destination_path: &str,
    ) -> Result<DiagnosticsReportDto, ErrorDto> {
        let format = format.to_owned();
        let destination_path = destination_path.to_owned();
        let ignored_adverts = self.cluster.ignored_adverts();
        self.lane.call("export_diagnostics", move |inner| {
            inner.export_diagnostics_to(&format, &destination_path, &ignored_adverts)
        })?
    }

    /// `setup_state {}` (BE-79, RC-13, PLT-21): the first-run flag, the
    /// permission rows the platform probe reports now (Q47 = a: none on the
    /// Linux laptop) and the athlete block with its defaults visible.
    pub fn setup_state(&self) -> Result<SetupDto, ErrorDto> {
        self.lane.call("setup_state", |inner| inner.setup_state())?
    }

    /// `ask_permission { row }` (BE-79, RC-13, PLT-21): delegate the one
    /// permission request to the platform probe and answer the rebuilt
    /// `SetupDto`; an unknown row word is refused non-retryably.
    pub fn ask_permission(&self, row: &str) -> Result<SetupDto, ErrorDto> {
        let row = row.to_owned();
        self.lane
            .call("ask_permission", move |inner| inner.ask_permission(&row))?
    }

    /// `open_permission_settings { row }` (BE-94, UI-51, PLT-21): open the
    /// platform's OS settings screen for one permission row and answer the
    /// rebuilt `SetupDto` (the setup state re-read after the route opened); a
    /// platform with no such route refuses non-retryably.
    pub fn open_permission_settings(&self, row: &str) -> Result<SetupDto, ErrorDto> {
        let row = row.to_owned();
        self.lane.call("open_permission_settings", move |inner| {
            inner.open_permission_settings(&row)
        })?
    }

    /// `complete_setup { ftpW, maxHrBpm, maxHrSource }` (BE-79, RC-13,
    /// PLT-21): validate and store the athlete values through the settings
    /// paths, mark the first run done and answer the rebuilt `SetupDto` with
    /// `firstRun: false`.
    pub fn complete_setup(
        &self,
        ftp_w: u16,
        max_hr_bpm: Option<u8>,
        max_hr_source: Option<&str>,
    ) -> Result<SetupDto, ErrorDto> {
        let max_hr_source = max_hr_source.map(str::to_owned);
        self.lane.call("complete_setup", move |inner| {
            inner.complete_setup(ftp_w, max_hr_bpm, max_hr_source.as_deref())
        })?
    }

    pub fn note_os_suspended(&self) -> Result<(), ErrorDto> {
        self.lane
            .call("note_os_suspended", |inner| inner.note_os_suspended())
    }

    pub fn note_os_resumed(&self) -> Result<(), ErrorDto> {
        self.lane
            .call("note_os_resumed", |inner| inner.note_os_resumed())
    }

    /// One OS radio signal forwarded from the phone's platform bridge
    /// (BE-104, PLT-22, DEV-06, D-APK-12 (7)): `Suspended` / `Resumed`
    /// forward to the core's `note_os_suspended` / `note_os_resumed` (the
    /// `os_suspended` gap cause and the standing `Radio suspended` notice);
    /// `Background` / `Foreground { away_ms }` state the suspension on the
    /// resume when the ride's sources stayed silent through the whole away
    /// window. A signal outside a running ride is a no-op.
    pub fn os_radio_signal(&self, signal: OsRadioSignal) {
        // An OS signal is fire-and-forget from the Android JNI callback: a
        // lane that does not answer logs the stall inside `Lane::call`.
        let _ = self.lane.call("os_radio_signal", move |inner| {
            inner.os_radio_signal(signal)
        });
    }

    pub fn stack_suspended(&self) -> Result<bool, ErrorDto> {
        self.lane
            .call("stack_suspended", |inner| inner.stack_suspended())
    }

    // --- Read side ---------------------------------------------------------

    pub fn home_state(&self) -> Result<HomeDto, ErrorDto> {
        self.io.refresh_reads();
        self.lane.call("home_state", |inner| inner.home_state())?
    }

    pub fn workout_library(&self) -> Result<WorkoutLibraryDto, ErrorDto> {
        self.lane
            .call("workout_library", |inner| inner.workout_library())?
    }

    /// `restore_starter_workouts {}` (WKT-25, BE-74, D-V4-14): re-add the
    /// missing starter workouts by starter identity (an edited copy is kept
    /// byte-identical, nothing is deleted or overwritten) and answer the
    /// re-added and kept starter template ids.
    pub fn restore_starter_workouts(&self) -> Result<StarterRestoreDto, ErrorDto> {
        self.lane.call("restore_starter_workouts", |inner| {
            inner.restore_starter_workouts()
        })?
    }

    pub fn choose_workout(&self, workout_id: &str) -> Result<PreRideDto, ErrorDto> {
        self.io.refresh_reads();
        let workout_id = workout_id.to_owned();
        self.lane.call("choose_workout", move |inner| {
            inner.choose_workout(&workout_id)
        })?
    }

    pub fn set_repeats(&self, count: u16) -> Result<PreRideDto, ErrorDto> {
        self.lane
            .call("set_repeats", move |inner| inner.set_repeats(count))?
    }

    pub fn pre_ride_check(&self) -> Result<PreRideDto, ErrorDto> {
        self.io.refresh_reads();
        self.lane
            .call("pre_ride_check", |inner| inner.pre_ride_check())?
    }

    pub fn ride_summary(&self) -> Result<SummaryDto, ErrorDto> {
        self.lane
            .call("ride_summary", |inner| inner.ride_summary())?
    }

    pub fn ride_history(&self, query: &HistoryQueryDto) -> Result<HistoryDto, ErrorDto> {
        let query = query.clone();
        self.lane
            .call("ride_history", move |inner| inner.ride_history(&query))?
    }

    pub fn ride_detail(&self, ride_id: &str) -> Result<SummaryDto, ErrorDto> {
        let ride_id = ride_id.to_owned();
        self.lane
            .call("ride_detail", move |inner| inner.ride_detail(&ride_id))?
    }

    pub fn retention_state(&self) -> Result<RetentionStateDto, ErrorDto> {
        self.lane
            .call("retention_state", |inner| inner.retention_state())?
    }

    pub fn retention_preview(
        &self,
        policy: RetentionPolicyDto,
    ) -> Result<RetentionPreviewDto, ErrorDto> {
        self.lane.call("retention_preview", move |inner| {
            inner.retention_preview(policy)
        })?
    }

    pub fn save_retention_policy(
        &self,
        policy: RetentionPolicyDto,
    ) -> Result<RetentionStateDto, ErrorDto> {
        self.lane.call("save_retention_policy", move |inner| {
            inner.save_retention_policy(policy)
        })?
    }

    pub fn delete_ride(
        &self,
        ride_id: &str,
        confirmed: bool,
    ) -> Result<DeleteRideResultDto, ErrorDto> {
        let ride_id = ride_id.to_owned();
        self.lane.call("delete_ride", move |inner| {
            inner.delete_ride(&ride_id, confirmed)
        })?
    }

    pub fn delete_expired_rides(
        &self,
        policy: RetentionPolicyDto,
        confirmed: bool,
    ) -> Result<Vec<DeleteRideResultDto>, ErrorDto> {
        self.lane.call("delete_expired_rides", move |inner| {
            inner.delete_expired_rides(policy, confirmed)
        })?
    }

    pub fn duplicate_candidates(&self) -> Result<Vec<DuplicateCandidateDto>, ErrorDto> {
        self.lane
            .call("duplicate_candidates", |inner| inner.duplicate_candidates())?
    }

    pub fn merge_rides(&self, request: &MergeRidesDto) -> Result<MergeResultDto, ErrorDto> {
        let request = request.clone();
        self.lane
            .call("merge_rides", move |inner| inner.merge_rides(&request))?
    }

    pub fn export_preview(
        &self,
        ride_id: &str,
        format: ExportFormatDto,
    ) -> Result<ExportPreviewDto, ErrorDto> {
        let ride_id = ride_id.to_owned();
        self.lane.call("export_preview", move |inner| {
            inner.export_preview(&ride_id, format)
        })?
    }

    pub fn export_ride(
        &self,
        ride_id: &str,
        format: ExportFormatDto,
        destination_path: &str,
    ) -> Result<ExportResultDto, ErrorDto> {
        let ride_id = ride_id.to_owned();
        let destination_path = destination_path.to_owned();
        self.lane.call("export_ride", move |inner| {
            inner.export_ride(&ride_id, format, &destination_path)
        })?
    }

    /// `backup_preview {}` (UI-44, DATA-10): the core's suggested file name for
    /// the backup save dialog (`statsbiker-backup-YYYYMMDD-HHMMSS.json`).
    pub fn backup_preview(&self) -> Result<BackupPreviewDto, ErrorDto> {
        self.lane
            .call("backup_preview", |inner| inner.backup_preview())?
    }

    /// `restore_preview { sourcePath }` (UI-44, DATA-10): the backup
    /// document's `format_version` and ride count, read before the destructive
    /// confirmation without writing anything; a newer format version is
    /// refused non-retryably, naming the version.
    pub fn restore_preview(&self, source_path: &str) -> Result<RestorePreviewDto, ErrorDto> {
        let source_path = source_path.to_owned();
        self.lane.call("restore_preview", move |inner| {
            inner.restore_preview(&source_path)
        })?
    }

    /// `backup_store { destinationPath }` (BE-73, DATA-10): dump the full
    /// store to the path the operator chose with `pick_export_destination`
    /// (the dialog default is the core's
    /// `statsbiker-backup-YYYYMMDD-HHMMSS.json`) and answer the written state
    /// (file name, size, ride count, full path). The write is atomic; a
    /// failed write leaves no partial file.
    pub fn backup_store(&self, destination_path: &str) -> Result<BackupResultDto, ErrorDto> {
        let destination_path = destination_path.to_owned();
        self.lane.call("backup_store", move |inner| {
            inner.backup_store(&destination_path)
        })?
    }

    /// `restore_backup { sourcePath, confirmed }` (BE-73, DATA-10): restore
    /// the backup document into a fresh data directory — this shell's own
    /// open data directory, allowed only while it holds no ride — and answer
    /// the restore report. Refused non-retryably without `confirmed`, for a
    /// newer format version (before any write) and for a non-fresh store.
    pub fn restore_backup(
        &self,
        source_path: &str,
        confirmed: bool,
    ) -> Result<RestoreResultDto, ErrorDto> {
        let source_path = source_path.to_owned();
        self.lane.call("restore_backup", move |inner| {
            inner.restore_backup(&source_path, confirmed)
        })?
    }

    /// `schema_status {}` (BE-70, PLT-09, DSN-08 item 7): the schema block's
    /// facts — the version the store runs at, the last migration's from/to
    /// and instant, the newest pre-migration backup with the ride count the
    /// backup holds, and whether a rollback is offered (and why not). No
    /// screen here: UI-43 is the DSN-08 surface.
    pub fn schema_status(&self) -> Result<SchemaStatusDto, ErrorDto> {
        self.lane
            .call("schema_status", |inner| inner.schema_status())?
    }

    /// `rollback_schema { confirmed }` (BE-70, PLT-09, D-V4-13): put the
    /// newest pre-migration backup back over the database and answer the
    /// version the store now runs at. Refused non-retryably without
    /// `confirmed` (NFR-15) and without a backup (the port's reason).
    pub fn rollback_schema(&self, confirmed: bool) -> Result<SchemaRollbackDto, ErrorDto> {
        self.lane.call("rollback_schema", move |inner| {
            inner.rollback_schema(confirmed)
        })?
    }

    /// Upload one finalised ride once to Intervals.icu (BE-57, SYNC-01,
    /// SYNC-03): the service seam of the ungated head. There is **no Tauri
    /// command and no screen** in Phase A (the command surface is BE-62); the
    /// tests are `tests/sync_upload.rs` over the sim build and
    /// `tests/sync_upload_service.rs` in the default build. The credential is
    /// wrapped in the redacted [`Secret`] at this edge and never printed; with
    /// `ride_upload` off the call refuses non-retryably and makes zero
    /// requests.
    pub fn upload_ride_once(&self, ride_id: &str, api_key: &str) -> Result<UploadReport, ErrorDto> {
        let ride_id = ride_id.to_owned();
        let api_key = Secret::new(api_key);
        self.sync_engine
            .call(move |sync| sync.upload_ride_once(&ride_id, &api_key))?
    }

    // --- Sync surface (BE-62, SYNC-01/02/06/07/09, RC-11) ------------------

    /// `sync_status {}` (BE-62, SYNC-07, SYNC-09): the destination's status —
    /// aggregate state word, last upload instant, queue rows, the credential
    /// record (`saved`/`lastFour`/`state`, never the key) and the four
    /// switches.
    pub fn sync_status(&self) -> Result<SyncStatusDto, ErrorDto> {
        self.lane.call("sync_status", |inner| inner.sync_status())?
    }

    /// `probe_credential { destination }` (Operator finding V17-3,
    /// 2026-12-25; #455): one lightweight authenticated read with the stored
    /// key after a key was saved, no ride uploaded; answers the status after
    /// the probe, the outcome word, the HTTP status and the redacted reason.
    /// `destination` is required (`intervals`, `strava` or `garmin`).
    pub fn probe_credential(&self, destination: &str) -> Result<SyncProbeDto, ErrorDto> {
        let destination = destination.to_owned();
        self.sync_engine
            .call(move |sync| sync.probe_credential(&destination))?
    }

    /// `import_now` (BE-83, SYNC-10): one pull of the Garmin Connect import
    /// run over the shell's store, keystore and client, answering the run's
    /// counts and stop reason. No Tauri command, no screen and no DTO in this
    /// card (the import's `importing` state and its commands are the follow-up
    /// card); a service test drives this seam over the fake server.
    pub fn import_now(&self) -> Result<ImportRunReport, ErrorDto> {
        self.sync_engine.call(|sync| sync.import_now())?
    }

    /// `workout_import_now` (BE-86, SYNC-17): one Intervals.icu structured-
    /// workout import run over the shell's store, keystore, template folder and
    /// client, answering the run's counts and stop reason. No Tauri command, no
    /// DTO and no screen in this card (UI-50 owns the library rows and the
    /// refused-count dialog); a service test drives this seam over the fake
    /// server.
    pub fn import_workouts_now(&self) -> Result<sb_app::WorkoutImportRun, ErrorDto> {
        let run = self.sync_engine.call(|sync| sync.import_workouts_now())??;
        // UI-50: the library read right after the run is the one that shows
        // the imported templates and a `source removed` mark — reload the
        // library from the template folder on the lane (no network) so the
        // chooser lists them without a restart.
        self.lane.call("import_workouts_now", |inner| {
            inner.reload_library_after_import()
        })??;
        Ok(run)
    }

    /// `athlete_values_sync` (BE-84, SYNC-15, NFR-45): one athlete-value run
    /// over the shell's store, keystore and the Intervals.icu client — a
    /// remote FTP arrives as a proposal and the stored FTP is never written by
    /// this call. No Tauri command, no DTO and no screen in this card (UI-49
    /// owns the direction control and the proposal dialog); a service test
    /// drives this seam over the fake server.
    pub fn sync_athlete_values(&self) -> Result<sb_app::ValueSyncReport, ErrorDto> {
        self.sync_engine.call(|sync| sync.sync_athlete_values())?
    }

    /// `athlete_value_state` (BE-84, SYNC-15): the direction, the athlete
    /// record, the proposal on the table and the conflict statement of the
    /// intervals destination; nothing is written and no request is made.
    pub fn athlete_value_state(&self) -> Result<sb_app::AthleteValueState, ErrorDto> {
        self.lane
            .call("athlete_value_state", |inner| inner.athlete_value_state())?
    }

    /// `athlete_values {}` (UI-49, SYNC-15): the athlete-value read as the
    /// contract's `AthleteValuesDto` — the direction of the ATHLETE VALUES
    /// control, the athlete record, the proposal on the table and the conflict
    /// statement. Nothing is written and no request is made.
    pub fn athlete_values(&self) -> Result<AthleteValuesDto, ErrorDto> {
        self.lane
            .call("athlete_values", |inner| inner.athlete_values())?
    }

    /// `set_athlete_value_direction { direction }` (BE-84, SYNC-15): write
    /// the direction word (`off`, `download` or `twoWay`) of the intervals
    /// destination; an unknown word is refused non-retryably and nothing is
    /// written. Turning the direction off deletes nothing.
    pub fn set_athlete_value_direction(
        &self,
        direction: &str,
    ) -> Result<AthleteValueDirection, ErrorDto> {
        let direction = direction.to_owned();
        self.lane
            .call("set_athlete_value_direction", move |inner| {
                inner.set_athlete_value_direction(&direction)
            })?
    }

    /// `accept_athlete_value_proposal` (BE-84, SYNC-15, NFR-45): accept the
    /// proposal as an ordinary confirmed FTP write — the settings write, the
    /// athlete record naming `intervals` and the fetch instant, the proposal
    /// cleared — and tell the session half (`SessionHost::set_ftp`), so a
    /// running planned ride applies the value from the next segment boundary.
    pub fn accept_athlete_value_proposal(&self) -> Result<sb_app::AcceptedAthleteValue, ErrorDto> {
        self.lane.call("accept_athlete_value_proposal", |inner| {
            inner.accept_athlete_value_proposal()
        })?
    }

    /// `decline_athlete_value_proposal` (BE-84, SYNC-15): decline the
    /// proposal; the stored FTP, the athlete record and the direction are
    /// untouched and the same remote value is not offered again.
    pub fn decline_athlete_value_proposal(
        &self,
    ) -> Result<sb_ports::AthleteValueProposal, ErrorDto> {
        self.lane.call("decline_athlete_value_proposal", |inner| {
            inner.decline_athlete_value_proposal()
        })?
    }

    /// `set_sync_switch { kind, enabled }` (BE-62, SYNC-16): write one switch
    /// and answer the four rows; an unknown kind word is refused
    /// non-retryably. Switching `ride upload` on wakes the runner (Q51 = a).
    pub fn set_sync_switch(&self, kind: &str, enabled: bool) -> Result<SyncSwitchesDto, ErrorDto> {
        let kind = kind.to_owned();
        self.lane.call("set_sync_switch", move |inner| {
            inner.set_sync_switch(&kind, enabled)
        })?
    }

    /// `set_field_mapping { destination, field, enabled }` (UI-48, SYNC-12;
    /// BE-81): opt one field of one destination's field mapping in or out and
    /// answer the stored mapping after commit (the four fields and the
    /// `3 of 4` count). The words are `strava`/`intervals` and
    /// `name`/`description`/`privacy`/`sportType`; an unknown word is refused
    /// non-retryably and writes nothing. A changed mapping applies to the next
    /// upload attempt; nothing is uploaded here.
    pub fn set_field_mapping(
        &self,
        destination: &str,
        field: &str,
        enabled: bool,
    ) -> Result<FieldMappingDto, ErrorDto> {
        let destination = destination.to_owned();
        let field = field.to_owned();
        self.lane.call("set_field_mapping", move |inner| {
            inner.set_field_mapping(&destination, &field, enabled)
        })?
    }

    /// `sync_earlier_count {}` (Q50 = c): the N of UI-37's switch-on prompt
    /// `Upload the N earlier rides?` — how many finalised rides have no sync
    /// state for the destination yet. Read-only, no request.
    pub fn sync_earlier_count(&self) -> Result<u32, ErrorDto> {
        self.lane
            .call("sync_earlier_count", |inner| inner.sync_earlier_count())?
    }

    /// `enqueue_earlier_rides { answer }` (Q50 = c): apply `upload` /
    /// `keepLocal` to the switch-on prompt, wake the runner and answer the
    /// status after. An unknown answer word is refused non-retryably.
    pub fn enqueue_earlier_rides(&self, answer: &str) -> Result<SyncStatusDto, ErrorDto> {
        let answer = answer.to_owned();
        self.lane.call("enqueue_earlier_rides", move |inner| {
            inner.enqueue_earlier_rides(&answer)
        })?
    }

    /// `set_credential { destination, apiKey }` (BE-62, BE-61, SYNC-09;
    /// #455): save or rotate `destination`'s key; the key is input only and
    /// never echoed in the answer or an error line. `destination` is required
    /// (`intervals`, `strava` or `garmin`); an unknown word is refused
    /// non-retryably. With no keystore the call is refused non-retryably and
    /// saves nothing (Q41 = a). Answers `sync_status`.
    pub fn set_credential(
        &self,
        destination: &str,
        api_key: &str,
    ) -> Result<SyncStatusDto, ErrorDto> {
        let destination = destination.to_owned();
        let api_key = api_key.to_owned();
        self.lane.call("set_credential", move |inner| {
            inner.set_credential(&destination, &api_key)
        })?
    }

    /// `disconnect { destination }` (Q42 = a, SYNC-16; #455): delete
    /// `destination`'s stored key from the keystore, clear that destination's
    /// credential record and return that destination's four switches to off;
    /// the other destinations, the queue and every ride stay and nothing is
    /// deleted remotely. `destination` is required (`intervals`, `strava` or
    /// `garmin`). Answers the status after.
    pub fn disconnect(&self, destination: &str) -> Result<SyncStatusDto, ErrorDto> {
        let destination = destination.to_owned();
        self.lane
            .call("disconnect", move |inner| inner.disconnect(&destination))?
    }

    /// `sync_now {}` (BE-62, SYNC-06): attempt every queued ride now
    /// regardless of its wait, with actor `manual` on the audit rows; answers
    /// the status after the run.
    pub fn sync_now(&self) -> Result<SyncStatusDto, ErrorDto> {
        self.sync_engine.call(|sync| sync.sync_now())?
    }

    /// `repair_ride { rideId }` (BE-64, SYNC-08): the manual re-sync and
    /// repair of one ride at the destination — backoff reset, a queue row for
    /// a never-uploaded ride, one audit row with actor `manual` and an
    /// immediate attempt from the stored record with the same `external_id`
    /// on every repair. Answers the status after the attempt.
    pub fn repair_ride(&self, ride_id: &str) -> Result<SyncStatusDto, ErrorDto> {
        let ride_id = ride_id.to_owned();
        self.sync_engine
            .call(move |sync| sync.repair_ride(&ride_id))?
    }

    /// `sync_audit { rideId }` (BE-62, SYNC-07): the append-only audit log —
    /// all rows, or only one ride's when an id is given — and the total row
    /// count. `None` is the sync screen's entry; a key never appears.
    pub fn sync_audit(&self, ride_id: Option<String>) -> Result<SyncAuditDto, ErrorDto> {
        self.lane.call("sync_audit", move |inner| {
            inner.sync_audit(ride_id.as_deref())
        })?
    }

    /// `sync_audit_preview { rideId }` (UI-39, SYNC-07): the export's row
    /// count and the core's suggested file name for the whole log (`None`) or
    /// one ride's rows. An empty view answers `suggestedFileName: null`.
    pub fn sync_audit_preview(
        &self,
        ride_id: Option<String>,
    ) -> Result<SyncAuditPreviewDto, ErrorDto> {
        self.lane.call("sync_audit_preview", move |inner| {
            inner.sync_audit_preview(ride_id.as_deref())
        })?
    }

    /// `export_sync_audit { rideId, destinationPath }` (UI-39, SYNC-07):
    /// write the audit rows as plain text to `destination_path` and answer
    /// the written state (file name, size, row count, full path).
    pub fn export_sync_audit_to(
        &self,
        ride_id: Option<String>,
        destination_path: &str,
    ) -> Result<SyncAuditExportDto, ErrorDto> {
        let destination_path = destination_path.to_owned();
        self.lane.call("export_sync_audit_to", move |inner| {
            inner.export_sync_audit_to(ride_id.as_deref(), &destination_path)
        })?
    }

    /// `sync_conflict { rideId }` (BE-66, SYNC-05): the stored conflict record
    /// of one ride — the reason word, the differing fields (`field`,
    /// `localValue`, `remoteValue`) and the detection instant. A ride with no
    /// conflict record is a non-retryable `ErrorDto`.
    pub fn sync_conflict(&self, ride_id: &str) -> Result<SyncConflictDto, ErrorDto> {
        let ride_id = ride_id.to_owned();
        self.lane
            .call("sync_conflict", move |inner| inner.sync_conflict(&ride_id))?
    }

    /// `resolve_conflict { rideId, choice }` (BE-66, SYNC-05): close an open
    /// conflict with `keepLocal`, `keepRemoteMetadata` or `detach`; one audit
    /// row with actor `manual` and the choice as its outcome, no request to
    /// the destination and no rewrite of the local record. Answers the status
    /// after the decision.
    pub fn resolve_conflict(&self, ride_id: &str, choice: &str) -> Result<SyncStatusDto, ErrorDto> {
        let ride_id = ride_id.to_owned();
        let choice = choice.to_owned();
        self.lane.call("resolve_conflict", move |inner| {
            inner.resolve_conflict(&ride_id, &choice)
        })?
    }

    /// One automatic due pass at an explicit instant (BE-62, tests with
    /// `ManualClock`): runs the same pass the `sb-sync` runner runs at its
    /// wake — switch and credential prelude, the due rows uploaded, the
    /// rejected word persisted after a 401/403 — and answers the status.
    pub fn sync_tick(&self, now_ms: i64) -> Result<SyncStatusDto, ErrorDto> {
        self.sync_engine.call(move |sync| {
            sync.run_sync(now_ms, SyncRunKind::Due)?;
            sync.sync_status()
        })?
    }

    // --- Pairing and devices ------------------------------------------------

    pub fn pair_trainer(&self, timeout_ms: u64) -> Result<PairedDto, ErrorDto> {
        let started = Instant::now();
        let scan = self.scan_devices(timeout_ms)?;
        let Some(candidate) = scan
            .devices
            .iter()
            .find(|device| device.controllable)
            .or_else(|| scan.devices.first())
            .cloned()
        else {
            return Err(ErrorDto {
                reason: None,
                copy_key: None,
                message: format!("no trainer answered discovery within {timeout_ms} ms"),
                retryable: true,
            });
        };
        let dto = self.pair_device(&candidate.id)?;
        let row = dto
            .devices
            .iter()
            .find(|row| row.line.id == candidate.id)
            .ok_or_else(|| message_error("the paired device is not listed"))?;
        Ok(PairedDto {
            device_id: candidate.id,
            control: row.line.control,
            power: row.line.power,
            cadence: row.line.cadence,
            elapsed_ms: started.elapsed().as_millis() as u64,
        })
    }

    pub fn scan_devices(&self, timeout_ms: u64) -> Result<ScanResultDto, ErrorDto> {
        let Some(_claim) = self.scan_slot.acquire() else {
            return Err(ErrorDto {
                reason: None,
                copy_key: None,
                message: "a device scan is already running".to_owned(),
                retryable: true,
            });
        };
        self.scan_cancel.reset();
        let cancel = self.scan_cancel.clone();
        let timeout = Duration::from_millis(timeout_ms);
        let handle = self.io.access.scan_handle();
        let found = match handle {
            Some(handle) => handle.wait(timeout, cancel).map_err(port_error)?,
            None => self
                .io
                .access
                .with(|trainer| trainer.scan_cancellable(timeout, cancel))
                .map_err(port_error)?,
        };
        self.lane.call("scan_devices", move |inner| {
            let ShellInner { runtime, host, .. } = inner;
            let found = host
                .apply_scan_result(&mut runtime.log, found)
                .map_err(|error| to_error(&error))?;
            Ok(scan_result_dto(&found))
        })?
    }

    pub fn stop_scan(&self) {
        self.scan_cancel.cancel();
    }

    /// `set_screen_awake { awake }` (BE-101, PLT-22, D-APK-12 (4)): ask the
    /// platform to keep the display awake while the workout screen is visible
    /// (`true`) or let the display turn off normally again (`false`). Not
    /// through the session lane (like [`Shell::stop_scan`]): it holds no
    /// shell state and touches neither the trainer nor the store. On the
    /// laptop there is no window flag and the call is a no-op success (the
    /// screen-awake clause of PLT-22 is the phone's); the shell clears nothing
    /// on background — the flag holds as long as the window is visible and the
    /// system lets the screen turn off normally once the app is left
    /// (D-APK-12 (4)). The ride never depends on the answer.
    pub fn set_screen_awake(&self, awake: bool) {
        let _ = self.screen_awake.set_screen_awake(awake);
    }

    /// `leave_app` (issue 437): the Android system back press on the root
    /// route `home` — the one route of the table with no back edge — asks the
    /// platform to leave. On the phone the running activity finishes
    /// (`Probe.leaveApp`, the system's own root back); the laptop has no
    /// Android system back and answers `false`. Not through the session lane
    /// (like [`Shell::set_screen_awake`]): it holds no shell state. The answer
    /// is the platform's acceptance only — a refusal leaves the press a no-op
    /// and the next press asks again.
    pub fn leave_app(&self) -> bool {
        self.app_exit.leave_app()
    }

    /// `pair_device { deviceId }` (BE-48, DEV-01, DEV-02, DEV-11, device report
    /// F1/F3).
    ///
    /// The connect and the FTMS control request run on the device lane (one
    /// connect owner, F1) and both waits are bounded: a pair the lane does not
    /// answer in time answers the named `timeout` reason instead of an endless
    /// spinner. A failed connect answers the vocabulary word the adapter
    /// classified (DEV-01, PLT-19) and its raw OS text goes to the diagnostics
    /// report only (PLT-25).
    pub fn pair_device(&self, device_id: &str) -> Result<DevicesDto, ErrorDto> {
        self.scan_cancel.cancel();
        let id = DeviceId::new(device_id);
        // Device report F1: the explicit connect runs on the device lane and
        // the pairing waits for the lane's answer, never on the access mutex
        // behind a remembered connect.
        let connected = self.io.connect_on_lane(id.clone());
        if let Err(error) = &connected {
            record_device_failure(device_id, error);
        }
        let needs_control = {
            let id = id.clone();
            self.lane
                .call("pair_device", move |inner| -> Result<bool, ErrorDto> {
                    let ShellInner { runtime, host, .. } = inner;
                    let clock = Arc::clone(&runtime.clock);
                    let entry = host
                        .complete_add_device(&mut runtime.log, clock.as_ref(), &id, connected)
                        .map_err(|error| to_error(&error))?;
                    Ok(entry.kind == sb_ports::DeviceKind::Trainer && entry.capabilities.control)
                })??
        };
        let control = if needs_control {
            let control = self.io.request_control_on_lane();
            if let Err(error) = &control {
                record_device_failure(device_id, error);
            }
            control
        } else {
            Ok(())
        };
        self.io.refresh_reads();
        self.lane.call("pair_device", move |inner| {
            let paired_entry = {
                let ShellInner {
                    runtime,
                    host,
                    paired,
                    ..
                } = inner;
                let clock = Arc::clone(&runtime.clock);
                host.complete_pair_control(&mut runtime.log, clock.as_ref(), &id, control)
                    .map_err(|error| to_error(&error))?;
                let entry = host.devices().get(&id).cloned();
                if entry
                    .as_ref()
                    .is_some_and(|e| e.role == DeviceRole::Control)
                    && let Some(entry) = entry.clone()
                {
                    *paired = Some(Paired {
                        device: entry.id.clone(),
                        capabilities: entry.capabilities,
                        control: entry.capabilities.control,
                    });
                    // WKT-26, operator decision 2026-12-23: load the learned
                    // watt-per-gear model of this control trainer.
                    if let Ok(model) =
                        TrainerGearWattsPort::load_trainer_gear_watts(&runtime.log, &entry.id)
                    {
                        host.set_trainer_gear_watts(entry.id.clone(), model);
                    }
                }
                entry
            };
            let _ = paired_entry;
            inner.refresh_linked_devices();
            let dto = inner.devices_dto();
            let snapshot = {
                let ShellInner { runtime, host, .. } = inner;
                let clock = Arc::clone(&runtime.clock);
                session_state(&host.snapshot_for(clock.as_ref()))
            };
            inner.publish(snapshot);
            Ok(dto)
        })?
    }

    pub fn devices_state(&self) -> Result<DevicesDto, ErrorDto> {
        self.io.refresh_reads();
        self.lane.call("devices_state", |inner| {
            inner.refresh_linked_devices();
            inner.devices_dto()
        })
    }

    pub fn device_readings(&self) -> Result<DeviceReadingsDto, ErrorDto> {
        self.io.poll_now(sb_app::MAX_READINGS_PER_POLL, true);
        self.io.refresh_reads();
        self.lane.call("device_readings", |inner| {
            let ShellInner { runtime, host, .. } = inner;
            let clock = Arc::clone(&runtime.clock);
            let at_epoch_ms = clock.epoch_millis() as i64;
            {
                let mut ports =
                    SessionPorts::new(runtime.trainer.as_mut(), &mut runtime.log, clock.as_ref());
                host.sync_control_state(ports.trainer.state(), at_epoch_ms);
                host.sync_linked_devices(&mut *ports.trainer, at_epoch_ms);
                let _ = host.poll_readings(&mut ports);
            }
            device_readings_dto(&host.device_readings(clock.as_ref()))
        })
    }

    pub fn forget_device(&self, device_id: &str) -> Result<DevicesDto, ErrorDto> {
        self.scan_cancel.cancel();
        let id = DeviceId::new(device_id);
        let connected = {
            let id = id.clone();
            self.lane.call("forget_device", move |inner| {
                let ShellInner { runtime, host, .. } = inner;
                host.prepare_forget_device(&mut runtime.log, &id)
                    .map_err(|error| to_error(&error))
            })??
        };
        if connected {
            // DEV-11, DEV-04: only the forgotten device's link is dropped; a
            // linked trainer or sensor keeps streaming.
            self.io
                .access
                .with(|trainer| trainer.disconnect_device(&id))
                .map_err(port_error)?;
        }
        self.io.refresh_reads();
        self.lane.call("forget_device", move |inner| {
            {
                let ShellInner {
                    runtime,
                    host,
                    paired,
                    source_priority,
                    ..
                } = inner;
                let clock = Arc::clone(&runtime.clock);
                host.complete_forget_device(&mut runtime.log, clock.as_ref(), &id)
                    .map_err(|error| to_error(&error))?;
                if paired.as_ref().is_some_and(|paired| paired.device == id) {
                    *paired = None;
                }
                *source_priority = host.source_priority().clone();
            }
            inner.refresh_linked_devices();
            let dto = inner.devices_dto();
            let snapshot = {
                let ShellInner { runtime, host, .. } = inner;
                let clock = Arc::clone(&runtime.clock);
                session_state(&host.snapshot_for(clock.as_ref()))
            };
            inner.publish(snapshot);
            Ok(dto)
        })?
    }

    pub fn connect_device(&self, device_id: &str) -> Result<Vec<DeviceLineDto>, ErrorDto> {
        self.scan_cancel.cancel();
        let id = DeviceId::new(device_id);
        let connected = self.io.connect_on_lane(id.clone());
        self.io.refresh_reads();
        self.lane.call("connect_device", move |inner| {
            let snapshot = {
                let ShellInner { runtime, host, .. } = inner;
                let clock = Arc::clone(&runtime.clock);
                let entry = host
                    .complete_add_device(&mut runtime.log, clock.as_ref(), &id, connected)
                    .map_err(|error| to_error(&error))?;
                host.sync_linked_devices(runtime.trainer.as_mut(), clock.epoch_millis() as i64);
                let lines: Vec<DeviceLineDto> = host
                    .devices()
                    .entries()
                    .iter()
                    .map(device_entry_line)
                    .collect();
                let snapshot = session_state(&host.snapshot_for(clock.as_ref()));
                let entry = host.devices().get(&id).cloned().unwrap_or(entry);
                (lines, snapshot, entry)
            };
            let (lines, snapshot, entry) = snapshot;
            inner.remember(&entry).map_err(|error| to_error(&error))?;
            inner.publish(snapshot);
            Ok(lines)
        })?
    }

    // --- Flow and ride commands ---------------------------------------------

    pub fn go(&self, control_mode: Option<&str>) -> Result<SessionStateDto, ErrorDto> {
        let requested = match control_mode {
            Some(word) => Some(ControlMode::parse(word).ok_or_else(|| {
                message_error(format!(
                    "control mode must be \"erg\" or \"sim\", got \"{word}\""
                ))
            })?),
            None => None,
        };
        self.scan_cancel.cancel();
        let prep = self.lane.call("go", move |inner| {
            // The learned watt-per-gear model of the control trainer is the
            // reference for a SIM start's gear (WKT-26, #346).
            inner.load_gear_watts();
            let ShellInner { runtime, host, .. } = inner;
            let clock = Arc::clone(&runtime.clock);
            host.prepare_go(clock.as_ref(), requested)
                .map_err(|error| to_error(&error))
        })??;
        let result = match prep.write {
            Some(sb_app::GoWrite::Target(target)) => self
                .io
                .access
                .with(|trainer| trainer.set_target(target).map(|_| ())),
            Some(sb_app::GoWrite::ReleaseThenGear { gear }) => self
                .io
                .access
                .with(|trainer| sb_app::release_then_gear(trainer, gear).map(|_| ())),
            None => Ok(()),
        };
        let dto = self
            .lane
            .call("go", move |inner| inner.finish_go(prep, result))??;
        self.io.refresh_reads();
        self.tick.start(Arc::clone(&self.lane));
        // BE-100 (PLT-22): the ride started — promote the recording service.
        let _ = self.recording.start_recording();
        Ok(dto)
    }

    pub fn resume_unfinished_ride(&self, ride_id: &str) -> Result<SessionStateDto, ErrorDto> {
        let ride_id = ride_id.to_owned();
        let prep = self.lane.call("resume_unfinished_ride", move |inner| {
            let ShellInner { runtime, host, .. } = inner;
            match host.unfinished_ride_id() {
                Some(unfinished) if unfinished.as_str() == ride_id => {}
                _ => {
                    return Err(message_error(format!(
                        "ride {ride_id} is not the unfinished ride"
                    )));
                }
            }
            let clock = Arc::clone(&runtime.clock);
            host.prepare_resume_unfinished_ride(&mut runtime.log, clock.as_ref())
                .map_err(|error| to_error(&error))
        })??;
        let mut release = Ok(());
        let mut target_outcome = None;
        match prep.write {
            sb_app::StartWrite::Release => {
                release = self.io.access.with(|trainer| trainer.release());
            }
            sb_app::StartWrite::Target(ticket) => {
                target_outcome = Some(
                    self.io
                        .access
                        .with(|trainer| trainer.set_target(ticket.target)),
                );
            }
            sb_app::StartWrite::None => {}
        }
        let dto = self.lane.call("resume_unfinished_ride", move |inner| {
            inner.finish_resume_unfinished(prep, release, target_outcome)
        })??;
        self.io.refresh_reads();
        self.tick.start(Arc::clone(&self.lane));
        // BE-100 (PLT-22): the resumed ride is running — promote the recording service.
        let _ = self.recording.start_recording();
        Ok(dto)
    }

    pub fn start_fresh(&self) -> Result<SummaryDto, ErrorDto> {
        let summary = self
            .lane
            .call("start_fresh", |inner| inner.start_fresh())??;
        // BE-100 (PLT-22): Start fresh ends the recovered ride — stop the service.
        let _ = self.recording.stop_recording();
        Ok(summary)
    }

    pub fn start_free_ride(&self) -> Result<SessionStateDto, ErrorDto> {
        self.scan_cancel.cancel();
        let prep = self.lane.call("start_free_ride", |inner| {
            inner.load_gear_watts();
            inner.prepare_start_free_ride_for_shell()
        })??;
        let result: Result<(), AppError> = match prep.write {
            Some(sb_app::FreeRideWrite::Release { gear }) => self
                .io
                .access
                .with(|trainer| {
                    trainer.release().and_then(|()| match gear {
                        Some(level) => trainer.set_gear(level).map(|_| ()),
                        None => Ok(()),
                    })
                })
                .map_err(AppError::Port),
            None => Ok(()),
        };
        let dto = self.lane.call("start_free_ride", move |inner| {
            inner.finish_start_free_ride(prep, result)
        })??;
        self.io.refresh_reads();
        self.tick.start(Arc::clone(&self.lane));
        // BE-100 (PLT-22): the free ride started — promote the recording service.
        let _ = self.recording.start_recording();
        Ok(dto)
    }

    pub fn set_gear(&self, gear: u8) -> Result<SessionStateDto, ErrorDto> {
        let prep = self.lane.call("set_gear", move |inner| {
            inner.host.prepare_gear(gear).map_err(|e| to_error(&e))
        })??;
        // On a record-only ride the gear is accepted and shown with no port
        // write (WKT-26, #346).
        let result = prep
            .write
            .then(|| self.io.access.with(|trainer| trainer.set_gear(prep.level)));
        self.lane.call("set_gear", move |inner| {
            let dto = {
                let ShellInner { runtime, host, .. } = inner;
                let clock = Arc::clone(&runtime.clock);
                let snapshot = host
                    .complete_gear(prep, result, &mut runtime.log, clock.as_ref())
                    .map_err(|error| to_error(&error))?;
                session_state(&snapshot)
            };
            inner.persist_gear_watts();
            Ok(inner.publish(dto))
        })?
    }

    pub fn set_free_target(&self, target_w: u16) -> Result<SessionStateDto, ErrorDto> {
        let (_, dto) = self.lane.call("set_free_target", move |inner| {
            inner.ride_intent(move |host, ports| {
                let (_snapshot, ticket) = host.set_free_target_intent(ports, target_w)?;
                Ok(((), ticket))
            })
        })??;
        Ok(dto)
    }

    /// One standing (no ride) tick driven by a test (device report F1): runs
    /// the at-rest work of the 1 Hz thread — submits the remembered retries
    /// due now to the device lane — and waits until their completions are
    /// recorded.
    pub fn standing_tick(&self) -> Result<SessionStateDto, ErrorDto> {
        self.lane.call("standing_tick", |inner| {
            inner.tick_message();
        })?;
        let _ = self.io.wait_idle(Duration::from_secs(10));
        Ok(self.session_state())
    }

    /// One tick of the 1 Hz loop driven by a test: polls one sample into the
    /// read cache, runs the tick on the lane and waits until the work it
    /// handed to the I/O lanes has been recorded.
    pub fn tick(&self) -> Result<SessionStateDto, ErrorDto> {
        self.io.poll_now(1, false);
        self.lane.call("tick", |inner| {
            if !inner.ride_active {
                return Err(message_error("cannot tick while no ride is running"));
            }
            Ok(inner.one_tick())
        })??;
        let _ = self.io.wait_idle(Duration::from_secs(10));
        Ok(self.session_state())
    }

    /// Drain up to `max` readings into one durable batch (test driver): polls
    /// the port into the cache, pumps on the lane and waits for the batch's
    /// I/O to settle.
    pub fn pump(&self, max: usize) -> Result<usize, ErrorDto> {
        self.io.poll_now(max, true);
        let count = self.lane.call("pump", move |inner| {
            let (count, snapshot, reconnect) = {
                let ShellInner { runtime, host, .. } = inner;
                let clock = Arc::clone(&runtime.clock);
                let mut ports =
                    SessionPorts::new(runtime.trainer.as_mut(), &mut runtime.log, clock.as_ref());
                let (pumped, reconnect) = host.pump_detached(&mut ports, max);
                (
                    pumped,
                    session_state(&host.snapshot_for(clock.as_ref())),
                    reconnect,
                )
            };
            let (pumped, snapshot, reconnect) = (count, snapshot, reconnect);
            for job in reconnect {
                inner.io.submit_reconnect(job);
            }
            inner.persist_gear_watts();
            inner.publish(snapshot);
            pumped.map_err(|error| to_error(&error))
        })??;
        let _ = self.io.wait_idle(Duration::from_secs(10));
        Ok(count)
    }

    pub fn pause(&self) -> Result<SessionStateDto, ErrorDto> {
        let (_, dto) = self.lane.call("pause", |inner| {
            inner.ride_intent(|host, ports| {
                let (_snapshot, ticket) = host.pause_intent(ports)?;
                Ok(((), ticket))
            })
        })??;
        // BE-100 (PLT-22): a paused ride keeps the service; the notification says paused.
        let _ = self.recording.set_recording_paused(true);
        Ok(dto)
    }

    pub fn resume(&self) -> Result<SessionStateDto, ErrorDto> {
        let (_, dto) = self.lane.call("resume", |inner| {
            inner.ride_intent(|host, ports| {
                let (_snapshot, ticket) = host.resume_intent(ports)?;
                Ok(((), ticket))
            })
        })??;
        self.tick.signal_wake();
        // BE-100 (PLT-22): recording again — the notification leaves the paused state.
        let _ = self.recording.set_recording_paused(false);
        Ok(dto)
    }

    pub fn next_block(&self) -> Result<SessionStateDto, ErrorDto> {
        let (_, dto) = self.lane.call("next_block", |inner| {
            inner.ride_intent(|host, ports| {
                let (_snapshot, ticket) = host.next_block_intent(ports)?;
                Ok(((), ticket))
            })
        })??;
        Ok(dto)
    }

    pub fn step_scale(&self, delta: i16) -> Result<SessionStateDto, ErrorDto> {
        let (_, dto) = self.lane.call("step_scale", move |inner| {
            inner.ride_intent(move |host, ports| {
                let (_snapshot, ticket) = host.step_scale_intent(ports, delta)?;
                Ok(((), ticket))
            })
        })??;
        Ok(dto)
    }

    pub fn reopen_notice(&self, notice_id: &str) -> Result<SessionStateDto, ErrorDto> {
        let notice_id = notice_id.to_owned();
        self.lane.call("reopen_notice", move |inner| {
            inner.reopen_notice(&notice_id)
        })?
    }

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
        if requested == NoticeAction::Sim
            && !self
                .lane
                .call("notice_action", |inner| inner.supports_sim())?
        {
            return Err(message_error(sb_app::SIM_UNSUPPORTED_REASON));
        }
        let notice_id = notice_id.to_owned();
        let prep = self.lane.call("notice_action", move |inner| {
            let ShellInner { runtime, host, .. } = inner;
            let clock = Arc::clone(&runtime.clock);
            host.prepare_notice_action(&mut runtime.log, clock.as_ref(), &notice_id, requested)
                .map_err(|error| to_error(&error))
        })??;
        let outcome = match prep.write {
            sb_app::NoticeWrite::None => None,
            sb_app::NoticeWrite::ReleaseThenGear { gear } => {
                Some(sb_app::NoticeOutcome::ReleaseThenGear(
                    self.io
                        .access
                        .with(|trainer| sb_app::release_then_gear(trainer, gear)),
                ))
            }
            sb_app::NoticeWrite::Target(ticket) => Some(sb_app::NoticeOutcome::Target(
                self.io
                    .access
                    .with(|trainer| trainer.set_target(ticket.target)),
            )),
        };
        self.lane.call("notice_action", move |inner| {
            let dto = {
                let ShellInner { runtime, host, .. } = inner;
                let clock = Arc::clone(&runtime.clock);
                let snapshot = host
                    .complete_notice_action(prep, outcome, &mut runtime.log, clock.as_ref())
                    .map_err(|error| to_error(&error))?;
                session_state(&snapshot)
            };
            inner.persist_gear_watts();
            Ok(inner.publish(dto))
        })?
    }

    pub fn finish_ride(&self) -> Result<SummaryDto, ErrorDto> {
        let summary = self
            .lane
            .call("finish_ride", |inner| inner.finish_ride())??;
        self.tick.signal_stop();
        // BE-100 (PLT-22): the ride ended — stop the service and release the wake lock.
        let _ = self.recording.stop_recording();
        Ok(summary)
    }

    pub fn set_control_mode(&self, mode: &str) -> Result<SessionStateDto, ErrorDto> {
        let requested = ControlMode::parse(mode).ok_or_else(|| {
            message_error(format!(
                "control mode must be \"erg\" or \"sim\", got \"{mode}\""
            ))
        })?;
        if requested == ControlMode::Sim
            && !self
                .lane
                .call("set_control_mode", |inner| inner.supports_sim())?
        {
            return Err(message_error(sb_app::SIM_UNSUPPORTED_REASON));
        }
        let prep = self.lane.call("set_control_mode", move |inner| {
            inner.load_gear_watts();
            let ShellInner { runtime, host, .. } = inner;
            let clock = Arc::clone(&runtime.clock);
            host.prepare_control_mode(requested, clock.as_ref())
                .map_err(|error| to_error(&error))
        })??;
        let outcome = match prep.write {
            Some(sb_app::ModeWrite::ReleaseThenGear { gear }) => {
                Some(sb_app::ModeOutcome::ReleaseThenGear(
                    self.io
                        .access
                        .with(|trainer| sb_app::release_then_gear(trainer, gear)),
                ))
            }
            Some(sb_app::ModeWrite::EnterErg { ticket, .. }) => {
                Some(sb_app::ModeOutcome::EnterErg(
                    self.io
                        .access
                        .with(|trainer| trainer.set_target(ticket.target)),
                ))
            }
            None => None,
        };
        self.lane.call("set_control_mode", move |inner| {
            let dto = {
                let ShellInner { runtime, host, .. } = inner;
                let clock = Arc::clone(&runtime.clock);
                let snapshot = host
                    .complete_control_mode(prep, outcome, &mut runtime.log, clock.as_ref())
                    .map_err(|error| to_error(&error))?;
                session_state(&snapshot)
            };
            inner.persist_gear_watts();
            Ok(inner.publish(dto))
        })?
    }

    pub fn set_ftp(&self, ftp_w: u16) -> Result<SessionStateDto, ErrorDto> {
        self.lane
            .call("set_ftp", move |inner| inner.set_ftp(ftp_w))?
    }

    pub fn save_settings(
        &self,
        patch: &SaveSettingsDto,
    ) -> Result<SaveSettingsAnswerDto, ErrorDto> {
        let patch = patch.clone();
        self.lane
            .call("save_settings", move |inner| inner.save_settings(&patch))?
    }

    pub fn athlete_settings(&self) -> Result<AthleteSettingsDto, ErrorDto> {
        self.lane
            .call("athlete_settings", |inner| inner.athlete_settings())?
    }

    pub fn save_max_hr(&self, request: &SaveMaxHrDto) -> Result<AthleteSettingsDto, ErrorDto> {
        let request = request.clone();
        self.lane
            .call("save_max_hr", move |inner| inner.save_max_hr(&request))?
    }

    pub fn estimate_max_hr(
        &self,
        request: &EstimateMaxHrDto,
    ) -> Result<AthleteSettingsDto, ErrorDto> {
        let request = request.clone();
        self.lane.call("estimate_max_hr", move |inner| {
            inner.estimate_max_hr(&request)
        })?
    }

    pub fn save_athlete_name(
        &self,
        request: &SaveAthleteNameDto,
    ) -> Result<AthleteSettingsDto, ErrorDto> {
        let request = request.clone();
        self.lane.call("save_athlete_name", move |inner| {
            inner.save_athlete_name(&request)
        })?
    }

    pub fn source_priority(&self) -> Result<SourcePriority, ErrorDto> {
        self.lane
            .call("source_priority", |inner| inner.source_priority())
    }

    pub fn set_source_priority(
        &self,
        metric: &str,
        order: &[String],
    ) -> Result<SessionStateDto, ErrorDto> {
        let metric = metric.to_owned();
        let order = order.to_vec();
        self.lane.call("set_source_priority", move |inner| {
            inner.set_source_priority(&metric, &order)
        })?
    }

    pub fn set_device_role(
        &self,
        device_id: &str,
        role: &str,
    ) -> Result<Vec<DeviceLineDto>, ErrorDto> {
        let id = device_id.to_owned();
        let role = role.to_owned();
        let request_control = self.lane.call("set_device_role", move |inner| {
            inner.begin_set_device_role(&id, &role)
        })??;
        let control = if request_control {
            let control = self.io.request_control_on_lane();
            if let Err(error) = &control {
                record_device_failure(device_id, error);
            }
            control
        } else {
            Ok(())
        };
        let id = device_id.to_owned();
        self.lane.call("set_device_role", move |inner| {
            inner.finish_set_device_role(&id, control)
        })?
    }
}

#[cfg(test)]
mod tests {
    use super::{Shell, TickHandle, finish_thread, stop_tick};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Condvar, Mutex, mpsc};
    use std::time::{Duration, Instant};

    use sb_domain::{
        DeviceId, DeviceRole, DeviceState, GapCause, GearLevel, Metric, Millis, RideId, SourceId,
        Watt,
    };
    use sb_ports::{
        Ack, Capabilities, ClockPort, ClusterPlatform, ClusterServicePort, DiscoveredTrainer,
        OsRadioSignal, PortError, RememberedDevice, RememberedDevicesPort, SampleTick, TrainerPort,
    };
    use sb_testkit::{
        FakeAppExit, FakeClusterService, FakeProbe, FakeRideRecording, FakeScreenAwake,
        FakeTrainer, InMemorySecrets, ManualClock, RecordingCall, fake_this_device,
    };

    /// The testkit trainer behind an `Arc`, so the test can queue the next
    /// second's readings while the shell owns the runtime.
    struct SharedFake(Arc<Mutex<FakeTrainer>>);

    impl TrainerPort for SharedFake {
        fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
            self.0.lock().unwrap().scan(timeout)
        }

        fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError> {
            self.0.lock().unwrap().connect(id)
        }

        fn request_control(&mut self) -> Result<(), PortError> {
            self.0.lock().unwrap().request_control()
        }

        fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
            self.0.lock().unwrap().set_target(target)
        }

        fn release(&mut self) -> Result<(), PortError> {
            self.0.lock().unwrap().release()
        }

        fn set_gear(&mut self, gear: GearLevel) -> Result<Ack, PortError> {
            self.0.lock().unwrap().set_gear(gear)
        }

        fn state(&self) -> sb_domain::DeviceState {
            self.0.lock().unwrap().state()
        }

        fn poll_sample(&mut self, wait: Duration) -> Result<Option<SampleTick>, PortError> {
            self.0.lock().unwrap().poll_sample(wait)
        }

        fn disconnect(&mut self) -> Result<(), PortError> {
            self.0.lock().unwrap().disconnect()
        }

        fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
            self.0.lock().unwrap().disconnect_device(device)
        }

        fn linked_devices(&mut self) -> Vec<DeviceId> {
            self.0.lock().unwrap().linked_devices()
        }
    }

    fn source_trainer() -> SourceId {
        SourceId::new(DeviceId::new("ble:trainer"), Metric::Power)
    }

    fn source_strap() -> SourceId {
        SourceId::new(DeviceId::new("ble:strap"), Metric::HeartRate)
    }

    fn power_tick(power: u16) -> SampleTick {
        SampleTick {
            source: source_trainer(),
            at: Millis::ZERO,
            power: Some(Watt::new(power).unwrap()),
            cadence_rpm: Some(90),
            heart_rate_bpm: None,
            speed_kmh: None,
        }
    }

    /// A trainer power tick from the fake trainer's own device id
    /// (`fake-kickr`, the device `pair_trainer` connects): the live readout
    /// resolves power from that device, so its freshness shows on the DTO.
    fn fake_kickr_power_tick(power: u16) -> SampleTick {
        SampleTick {
            source: SourceId::new(DeviceId::new("fake-kickr"), Metric::Power),
            at: Millis::ZERO,
            power: Some(Watt::new(power).unwrap()),
            cadence_rpm: Some(90),
            heart_rate_bpm: None,
            speed_kmh: None,
        }
    }

    fn heart_rate_tick(bpm: u8) -> SampleTick {
        SampleTick {
            source: source_strap(),
            at: Millis::ZERO,
            power: None,
            cadence_rpm: None,
            heart_rate_bpm: Some(bpm),
            speed_kmh: None,
        }
    }

    /// #323 (DATA-01): trainer power and strap heart rate are separate 1 Hz
    /// sources. One 1 Hz tick must commit every reading that arrived since the
    /// previous tick in a single batch — before this, the budget of one sample
    /// per tick dropped one source every second and the HR line starved.
    #[test]
    fn a_1_hz_tick_commits_both_power_and_heart_rate_sources_in_one_batch() {
        let dir = std::env::temp_dir().join(format!("sb-hr-tick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(ManualClock::new(1_766_000_000_000));
        let shared = Arc::new(Mutex::new(FakeTrainer::new(Capabilities {
            control: true,
            simulation: true,
            resistance: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        })));
        let runtime = crate::wire::Runtime {
            clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
            log: sb_adapter_store::SqliteStore::open_in_data_dir(&dir).expect("the store opens"),
            trainer: Box::new(SharedFake(Arc::clone(&shared))),
            probe: Box::new(FakeProbe::default()),
            library: sb_app::WorkoutLibrary::starter(),
            upload_base_url: crate::wire::DEFAULT_UPLOAD_BASE_URL.to_owned(),
            secrets: Box::new(InMemorySecrets::new()),
        };
        let shell =
            Shell::from_runtime(runtime, Duration::from_secs(600)).expect("the shell opens");
        shell.pair_trainer(50).expect("the fake trainer pairs");
        shell
            .choose_workout("starter-vo2max-30-15")
            .expect("the starter is in the library");
        shell.go(None).expect("GO starts the ride");

        for second in 0..30u16 {
            clock.advance_ms(1_000);
            {
                let mut trainer = shared.lock().unwrap();
                trainer.samples.push_back(power_tick(200 + second % 10));
                trainer
                    .samples
                    .push_back(heart_rate_tick(140 + (second % 5) as u8));
            }
            // The poll cache keeps the newest reading per source (as the
            // production poller does); the 1 Hz tick drains all of them.
            shell.io.poll_now(sb_app::MAX_READINGS_PER_POLL, false);
            let _ = shell.lane.call("one_tick", |inner| inner.one_tick());
        }

        let summary = shell.finish_ride().expect("the ride finalises");
        shell.shutdown();
        assert_eq!(
            summary.graph.points.len(),
            30,
            "one aligned point per second"
        );
        assert!(
            summary
                .graph
                .points
                .iter()
                .all(|point| point.power_w.is_some() && point.heart_rate_bpm.is_some()),
            "every graph point carries both channels"
        );
        assert_eq!(
            summary.avg_heart_rate_bpm,
            Some(142),
            "missing HR samples lower the mean no more"
        );

        let store =
            sb_adapter_store::SqliteStore::open_in_data_dir(&dir).expect("the store reopens");
        let ride_id = RideId::new(summary.ride_id.clone()).expect("a ride id");
        let record = sb_ports::RideLogPort::read_record(&store, &ride_id)
            .expect("the record reads")
            .expect("the ride is stored");
        let power_rows = record
            .samples
            .iter()
            .filter(|sample| sample.source == source_trainer())
            .count();
        let heart_rate_rows = record
            .samples
            .iter()
            .filter(|sample| sample.source == source_strap())
            .count();
        assert_eq!(power_rows, 30, "every trainer tick was committed");
        assert_eq!(heart_rate_rows, 30, "every strap tick was committed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// DEV-11, DEV-04 — forgetting one device is per device in the shell's
    /// devices read too: the forgotten strap leaves the list while the trainer
    /// stays `ready`, linked and controllable, the port keeps its link and the
    /// trainer still resolves power.
    #[test]
    fn forget_one_device_keeps_the_trainer_ready_in_devices_state() {
        let dir = std::env::temp_dir().join(format!("sb-forget-per-device-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(ManualClock::new(1_766_000_000_000));
        let shared = Arc::new(Mutex::new(
            FakeTrainer::new(Capabilities {
                control: true,
                simulation: true,
                resistance: true,
                power: true,
                cadence: true,
                ..Capabilities::default()
            })
            .with_sensor(
                "fake-hr",
                "Fake HR",
                Capabilities {
                    heart_rate: true,
                    ..Capabilities::default()
                },
            ),
        ));
        let runtime = crate::wire::Runtime {
            clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
            log: sb_adapter_store::SqliteStore::open_in_data_dir(&dir).expect("the store opens"),
            trainer: Box::new(SharedFake(Arc::clone(&shared))),
            probe: Box::new(FakeProbe::default()),
            library: sb_app::WorkoutLibrary::starter(),
            upload_base_url: crate::wire::DEFAULT_UPLOAD_BASE_URL.to_owned(),
            secrets: Box::new(InMemorySecrets::new()),
        };
        let shell =
            Shell::from_runtime(runtime, Duration::from_secs(600)).expect("the shell opens");
        shell.pair_device("fake-kickr").expect("the trainer pairs");
        shell.pair_device("fake-hr").expect("the strap pairs");
        let before = shell.devices_state().expect("the devices read answers");
        let listed: Vec<(&str, &str)> = before
            .devices
            .iter()
            .map(|row| (row.line.id.as_str(), row.line.state))
            .collect();
        assert_eq!(listed.len(), 2, "both devices are listed: {listed:?}");
        assert!(
            listed.iter().all(|(_, state)| *state == "ready"),
            "both links are ready before the forget: {listed:?}"
        );

        let after = shell
            .forget_device("fake-hr")
            .expect("the strap is forgotten");
        let listed: Vec<(&str, &str)> = after
            .devices
            .iter()
            .map(|row| (row.line.id.as_str(), row.line.state))
            .collect();
        assert_eq!(
            listed,
            vec![("fake-kickr", "ready")],
            "the trainer stays ready in the devices read"
        );
        let trainer = after
            .devices
            .iter()
            .find(|row| row.line.id == "fake-kickr")
            .expect("the trainer row");
        assert!(
            trainer.line.control && trainer.line.ready,
            "the trainer keeps its control role and reads ready: {:?}",
            trainer.line
        );
        let power = after
            .resolved
            .iter()
            .find(|row| row.metric == "power")
            .expect("a power row");
        assert_eq!(
            power.device_id.as_deref(),
            Some("fake-kickr"),
            "the trainer still resolves power"
        );
        {
            let mut port = shared.lock().unwrap();
            assert_eq!(
                port.state(),
                DeviceState::Ready,
                "the port keeps the trainer link"
            );
            assert_eq!(
                port.linked_devices(),
                vec![DeviceId::new("fake-kickr")],
                "only the strap's link was dropped"
            );
        }
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Tauri `State<AppState>` requires the managed shell to be
    /// `Send + Sync + 'static`; this fails to compile if a field stops being
    /// shareable across the command threads and the tick thread.
    #[test]
    fn the_shell_is_send_sync_for_the_tauri_state() {
        fn assert_send_sync<T: Send + Sync + 'static>() {}
        assert_send_sync::<Shell>();
    }

    const CLUSTER_PERMISSION_REASON: &str = "unavailable: Android NSD: local network permission required (step permission: denied: android.permission.ACCESS_LOCAL_NETWORK is not granted)";

    /// A shell whose cluster runtime is a scripted reopen factory (issue 492):
    /// `start_sync_runner` is off, so only the test's commands drive the lane.
    fn shell_with_cluster_opener(
        dir: &std::path::Path,
        opener: crate::cluster::ClusterOpener,
    ) -> Shell {
        let clock = Arc::new(ManualClock::new(1_766_000_000_000));
        let runtime = crate::wire::Runtime {
            clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
            log: sb_adapter_store::SqliteStore::open_in_data_dir(dir).expect("the store opens"),
            trainer: Box::new(FakeTrainer::new(Capabilities::default())),
            probe: Box::new(FakeProbe::default()),
            library: sb_app::WorkoutLibrary::starter(),
            upload_base_url: crate::wire::DEFAULT_UPLOAD_BASE_URL.to_owned(),
            secrets: Box::new(InMemorySecrets::new()),
        };
        Shell::build(
            runtime,
            Duration::from_secs(600),
            false,
            false,
            None,
            None,
            None,
            None,
            None,
            super::ClusterSource::Retry(opener),
        )
        .expect("the shell opens")
    }

    fn fake_cluster_device() -> sb_ports::ThisDevice {
        fake_this_device(
            "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c",
            "LP-XPS 15",
            ClusterPlatform::Laptop,
        )
    }

    #[test]
    fn a_failed_cluster_start_reopens_on_the_next_cluster_command_issue_492() {
        let dir = std::env::temp_dir().join(format!("sb-cluster-reopen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let attempts = Arc::new(AtomicU64::new(0));
        let attempts_in_opener = Arc::clone(&attempts);
        let opener: crate::cluster::ClusterOpener = Box::new(move || {
            let attempt = attempts_in_opener.fetch_add(1, Ordering::SeqCst) + 1;
            if attempt == 1 {
                return Err(CLUSTER_PERMISSION_REASON.to_string());
            }
            let service = FakeClusterService::new(fake_cluster_device(), 1_766_000_000_000);
            Ok(Arc::new(service) as Arc<dyn ClusterServicePort + Send + Sync>)
        });
        let shell = shell_with_cluster_opener(&dir, opener);
        // The first open (at shell build) failed; no lane is running yet.
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
        assert!(!shell.cluster_thread_running());
        // The Cluster screen's Retry re-runs `cluster_state`: the open is tried
        // again and the runtime reaches the ready state.
        let state = shell.cluster_state().expect("the retry opens the service");
        assert_eq!(state.this_device.short_id, "8f3c");
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
        assert!(shell.cluster_thread_running());
        assert_eq!(shell.cluster_lane_starts(), 1, "exactly one lane");
        // Later commands reuse the standing service: no further open, no
        // second lane.
        shell.cluster_state().expect("the service stays up");
        shell
            .cluster_cancel_pairing()
            .expect("a command after the open");
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
        assert_eq!(
            shell.cluster_lane_starts(),
            1,
            "a retry starts no second lane"
        );
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_permission_keeps_naming_the_permission_on_every_retry_issue_492() {
        let dir =
            std::env::temp_dir().join(format!("sb-cluster-permission-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let attempts = Arc::new(AtomicU64::new(0));
        let attempts_in_opener = Arc::clone(&attempts);
        let opener: crate::cluster::ClusterOpener = Box::new(move || {
            attempts_in_opener.fetch_add(1, Ordering::SeqCst);
            Err(CLUSTER_PERMISSION_REASON.to_string())
        });
        let shell = shell_with_cluster_opener(&dir, opener);
        let expected = format!("the cluster service could not start: {CLUSTER_PERMISSION_REASON}");
        for _ in 0..2 {
            let error = shell.cluster_state().unwrap_err();
            assert!(error.retryable);
            assert_eq!(error.message, expected);
        }
        assert_eq!(
            attempts.load(Ordering::SeqCst),
            3,
            "the initial open plus one retry per command"
        );
        assert!(!shell.cluster_thread_running(), "no service, no lane");
        assert_eq!(shell.cluster_lane_starts(), 0);
        let error = shell.cluster_start_pairing().unwrap_err();
        assert!(error.retryable);
        assert_eq!(error.message, expected);
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A runtime over a temporary data dir for the BE-100 recording-service
    /// tests: the shell owns the fake trainer behind `SharedFake`, so the
    /// test can queue readings while the shell holds the runtime.
    fn recording_runtime(
        dir: &std::path::Path,
        clock: Arc<ManualClock>,
    ) -> (crate::wire::Runtime, Arc<Mutex<FakeTrainer>>) {
        let shared = Arc::new(Mutex::new(FakeTrainer::new(Capabilities {
            control: true,
            simulation: true,
            resistance: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        })));
        let runtime = crate::wire::Runtime {
            clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
            log: sb_adapter_store::SqliteStore::open_in_data_dir(dir).expect("the store opens"),
            trainer: Box::new(SharedFake(Arc::clone(&shared))),
            probe: Box::new(FakeProbe::default()),
            library: sb_app::WorkoutLibrary::starter(),
            upload_base_url: crate::wire::DEFAULT_UPLOAD_BASE_URL.to_owned(),
            secrets: Box::new(InMemorySecrets::new()),
        };
        (runtime, shared)
    }

    /// Leave one unfinished ride in `dir`: pair, choose, GO, then the shell
    /// shuts down without finishing. The epoch is the ride id's origin, so
    /// two error reports need two epochs.
    fn crash_one_ride(dir: &std::path::Path, epoch_ms: u64) {
        let clock = Arc::new(ManualClock::new(epoch_ms));
        let (runtime, _shared) = recording_runtime(dir, clock);
        let recording = FakeRideRecording::new();
        let shell = Shell::from_runtime_with_recording(
            runtime,
            Duration::from_secs(600),
            Arc::new(recording),
        )
        .expect("the shell opens");
        shell.pair_trainer(50).expect("the fake trainer pairs");
        shell
            .choose_workout("starter-vo2max-30-15")
            .expect("the starter is in the library");
        shell.go(None).expect("GO starts the ride");
        shell.shutdown();
        drop(shell);
    }

    /// Leave one unfinished ride with `samples` committed 1 Hz samples in
    /// `dir`: pair, choose, GO, commit the samples, then the shell shuts down
    /// without finishing the ride — the last committed batch a system kill
    /// leaves behind (BE-103, DATA-01).
    fn crash_one_ride_with_samples(dir: &std::path::Path, epoch_ms: u64, samples: usize) {
        let clock = Arc::new(ManualClock::new(epoch_ms));
        let (runtime, shared) = recording_runtime(dir, Arc::clone(&clock));
        let recording = FakeRideRecording::new();
        let shell = Shell::from_runtime_with_recording(
            runtime,
            Duration::from_secs(600),
            Arc::new(recording),
        )
        .expect("the shell opens");
        shell.pair_trainer(50).expect("the fake trainer pairs");
        shell
            .choose_workout("starter-vo2max-30-15")
            .expect("the starter is in the library");
        shell.go(None).expect("GO starts the ride");
        for index in 0..samples {
            if index > 0 {
                clock.advance_ms(1_000);
            }
            shared.lock().unwrap().samples.push_back(power_tick(200));
            assert_eq!(shell.pump(1).expect("a sample commits"), 1);
        }
        shell.shutdown();
        drop(shell);
    }

    /// BE-100 (PLT-22): the shell drives the recording foreground service over
    /// the port — a ride start promotes it, nothing starts before a ride, a
    /// paused ride posts the paused state and keeps the service, resuming
    /// returns it to recording, and the ride end stops it.
    #[test]
    fn the_recording_service_starts_on_a_ride_follows_pause_and_stops_on_finish() {
        let dir = std::env::temp_dir().join(format!("sb-recording-ride-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(ManualClock::new(1_766_000_000_000));
        let (runtime, _shared) = recording_runtime(&dir, Arc::clone(&clock));
        let recording = FakeRideRecording::new();
        let shell = Shell::from_runtime_with_recording(
            runtime,
            Duration::from_secs(600),
            Arc::new(recording.clone()),
        )
        .expect("the shell opens");

        // Nothing starts without a ride: opening, pairing and choosing start
        // no service.
        assert!(recording.calls().is_empty());
        assert!(!recording.is_active());
        shell.pair_trainer(50).expect("the fake trainer pairs");
        shell
            .choose_workout("starter-vo2max-30-15")
            .expect("the starter is in the library");
        assert!(
            recording.calls().is_empty(),
            "BE-100: nothing starts the recording service without a ride"
        );

        shell.go(None).expect("GO starts the ride");
        assert_eq!(recording.calls(), [RecordingCall::Start]);
        assert!(recording.is_active() && !recording.is_paused());

        shell.pause().expect("pause");
        assert_eq!(
            recording.calls(),
            [RecordingCall::Start, RecordingCall::SetPaused(true)]
        );
        assert!(recording.is_active(), "a paused ride keeps the service");
        assert!(recording.is_paused(), "the notification says paused");

        shell.resume().expect("resume");
        assert_eq!(
            recording.calls(),
            [
                RecordingCall::Start,
                RecordingCall::SetPaused(true),
                RecordingCall::SetPaused(false)
            ]
        );
        assert!(!recording.is_paused(), "recording again after resume");

        shell.finish_ride().expect("the ride finalises");
        assert_eq!(recording.calls().last(), Some(&RecordingCall::Stop));
        assert!(!recording.is_active(), "the ride end stops the service");

        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BE-100 (PLT-22): a free ride promotes the recording service and its
    /// finish stops it too (the card's `start_free_ride` start path).
    #[test]
    fn a_free_ride_starts_the_recording_service_and_finish_stops_it() {
        let dir = std::env::temp_dir().join(format!("sb-recording-free-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(ManualClock::new(1_766_100_000_000));
        let (runtime, _shared) = recording_runtime(&dir, clock);
        let recording = FakeRideRecording::new();
        let shell = Shell::from_runtime_with_recording(
            runtime,
            Duration::from_secs(600),
            Arc::new(recording.clone()),
        )
        .expect("the shell opens");
        assert!(recording.calls().is_empty());
        shell.start_free_ride().expect("the free ride starts");
        assert_eq!(recording.calls(), [RecordingCall::Start]);
        assert!(recording.is_active());
        shell.finish_ride().expect("the free ride finalises");
        assert_eq!(
            recording.calls(),
            [RecordingCall::Start, RecordingCall::Stop]
        );
        assert!(!recording.is_active());
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BE-100 (PLT-22): resuming the recovered unfinished ride promotes the
    /// service and finishing that ride stops it; Start fresh ends the
    /// recovered ride and stops the service too.
    #[test]
    fn a_resumed_ride_starts_the_recording_service_and_start_fresh_stops_it() {
        let dir = std::env::temp_dir().join(format!("sb-recording-resume-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crash_one_ride(&dir, 1_766_000_000_000);

        // Resume the recovered ride: the service starts with it.
        let clock = Arc::new(ManualClock::new(1_766_000_010_000));
        let (runtime, _shared) = recording_runtime(&dir, clock);
        let recording = FakeRideRecording::new();
        let shell = Shell::from_runtime_with_recording(
            runtime,
            Duration::from_secs(600),
            Arc::new(recording.clone()),
        )
        .expect("the shell reopens");
        let home = shell.home_state().expect("home reads");
        let ride_id = home
            .unfinished_ride_id
            .clone()
            .expect("the unfinished ride is recovered");
        assert!(
            recording.calls().is_empty(),
            "opening the shell starts no service until the ride is resumed"
        );
        shell
            .resume_unfinished_ride(&ride_id)
            .expect("Resume continues the same ride");
        assert_eq!(recording.calls(), [RecordingCall::Start]);
        assert!(recording.is_active());
        shell.finish_ride().expect("the resumed ride finalises");
        assert_eq!(recording.calls().last(), Some(&RecordingCall::Stop));
        assert!(!recording.is_active());
        shell.shutdown();
        drop(shell);

        // A second crash: Start fresh finalises the recovered ride and stops
        // the recording service.
        crash_one_ride(&dir, 1_766_000_030_000);
        let clock = Arc::new(ManualClock::new(1_766_000_040_000));
        let (runtime, _shared) = recording_runtime(&dir, clock);
        let recording = FakeRideRecording::new();
        let shell = Shell::from_runtime_with_recording(
            runtime,
            Duration::from_secs(600),
            Arc::new(recording.clone()),
        )
        .expect("the shell reopens");
        shell
            .start_fresh()
            .expect("Start fresh finalises the recovered ride");
        assert_eq!(recording.calls(), [RecordingCall::Stop]);
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BE-103 (DATA-01, DEV-06, PLT-22, CAP-07 AC5): the shared shell the
    /// phone runs reopens a store that holds an unfinished ride with committed
    /// samples. The restart gap is exactly one `app_restart` from the last
    /// committed sample to the restart; `go` and `start_free_ride` refuse
    /// while it waits; `Resume` answers the same ride id and continues at the
    /// restart time; the next sample lands after the gap — never inside it,
    /// never interpolated.
    #[test]
    fn a_killed_ride_resumes_after_the_restart_gap_and_never_interpolates() {
        let dir = std::env::temp_dir().join(format!("sb-reopen-kill-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let epoch_ms = 1_766_000_000_000u64;
        let ride_id = format!("ride-{epoch_ms}");
        let ride = RideId::new(ride_id.clone()).expect("a ride id");
        crash_one_ride_with_samples(&dir, epoch_ms, 3);

        // The restarted process: 10 s after the ride started.
        let restart_clock = Arc::new(ManualClock::new(epoch_ms + 10_000));
        let (runtime, shared) = recording_runtime(&dir, Arc::clone(&restart_clock));
        let recording = FakeRideRecording::new();
        let shell = Shell::from_runtime_with_recording(
            runtime,
            Duration::from_secs(600),
            Arc::new(recording.clone()),
        )
        .expect("the shell reopens");
        shell.start_remembered_devices();
        assert!(
            shell.wait_io_idle(Duration::from_secs(5)),
            "the start reconnect completed"
        );

        let home = shell.home_state().expect("home reads");
        assert_eq!(home.unfinished_ride_id.as_deref(), Some(ride_id.as_str()));
        assert!(
            !home.can_free_ride,
            "the free-ride entry waits for the Resume / Start fresh decision"
        );
        assert_eq!(
            home.devices.len(),
            1,
            "the remembered trainer reconnects at start (DEV-11)"
        );
        {
            let store =
                sb_adapter_store::SqliteStore::open_in_data_dir(&dir).expect("the store reopens");
            let record = sb_ports::RideLogPort::read_record(&store, &ride)
                .expect("the record reads back")
                .expect("the ride is stored");
            assert_eq!(
                record.samples.len(),
                3,
                "recovered to the last committed sample"
            );
            assert_eq!(record.gaps.len(), 1, "exactly one restart gap");
            let gap = &record.gaps[0];
            assert_eq!(gap.cause, sb_domain::GapCause::AppRestart);
            assert_eq!(
                gap.start.as_millis(),
                2_000,
                "from the last committed sample"
            );
            assert_eq!(gap.end.as_millis(), 10_000, "to the restart");
            assert_eq!(gap.missed_count(), 7);
        }
        assert!(
            recording.calls().is_empty(),
            "opening the shell starts no recording service until the ride is resumed"
        );

        // go and start_free_ride refuse while the unfinished ride waits.
        shell
            .choose_workout("starter-vo2max-30-15")
            .expect("the chooser still works");
        let refused = shell.go(None).expect_err("GO is refused");
        assert!(
            refused.message.contains("unfinished ride") && !refused.retryable,
            "{:?}",
            refused
        );
        let refused_free = shell.start_free_ride().expect_err("a free ride is refused");
        assert!(
            refused_free.message.contains("unfinished ride") && !refused_free.retryable,
            "{:?}",
            refused_free
        );

        // Resume answers the same ride id at the restart time and promotes
        // the phone's recording service.
        let running = shell
            .resume_unfinished_ride(&ride_id)
            .expect("Resume continues the ride");
        assert_eq!(running.state, "running");
        assert_eq!(running.ride_id.as_deref(), Some(ride_id.as_str()));
        assert_eq!(running.samples, 3, "the recovered samples are the ride's");
        assert_eq!(
            running.elapsed_ms, 10_000,
            "the ride clock continues at the restart"
        );
        assert_eq!(recording.calls(), [RecordingCall::Start]);

        // The next second records on the same ride, after the gap's end: no
        // sample is written inside the gap and none is interpolated.
        restart_clock.advance_ms(1_000);
        shared.lock().unwrap().samples.push_back(power_tick(210));
        assert_eq!(shell.pump(1).expect("a sample commits"), 1);
        {
            let store =
                sb_adapter_store::SqliteStore::open_in_data_dir(&dir).expect("the store reopens");
            let record = sb_ports::RideLogPort::read_record(&store, &ride)
                .expect("the record reads back")
                .expect("the ride is stored");
            assert_eq!(
                record.samples.len(),
                4,
                "no sample was interpolated into the gap"
            );
            let times: Vec<i64> = record.samples.iter().map(|s| s.at.as_millis()).collect();
            assert_eq!(
                times,
                vec![0, 1_000, 2_000, 11_000],
                "the next sample lands after the gap, never inside it"
            );
            assert_eq!(record.samples[3].seq, 4, "the sequence carries on");
            assert_eq!(
                record.gaps.len(),
                1,
                "the resumed sample closes no second gap"
            );
        }
        shell.shutdown();
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BE-101 (PLT-22, D-APK-12 (4)): `set_screen_awake { awake }` forwards
    /// the argument to the platform's window flag — `true` while the workout
    /// screen is visible, `false` once it is left — and clears nothing on its
    /// own (the flag holds as long as the window is visible and the system
    /// lets the screen turn off normally once the app is backgrounded).
    #[test]
    fn set_screen_awake_forwards_the_awake_argument_to_the_platform() {
        let dir = std::env::temp_dir().join(format!("sb-screen-awake-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(ManualClock::new(1_766_100_000_000));
        let (runtime, _shared) = recording_runtime(&dir, clock);
        let screen_awake = FakeScreenAwake::new();
        let shell = Shell::from_runtime_with_screen_awake(
            runtime,
            Duration::from_secs(600),
            Arc::new(screen_awake.clone()),
        )
        .expect("the shell opens");
        assert!(screen_awake.calls().is_empty(), "no flag at open");
        shell.set_screen_awake(true);
        assert!(
            screen_awake.is_awake(),
            "the workout screen holds the display awake"
        );
        shell.set_screen_awake(false);
        assert!(
            !screen_awake.is_awake(),
            "leaving the screen clears the flag"
        );
        assert_eq!(
            screen_awake.calls(),
            [true, false],
            "BE-101: the awake argument is forwarded exactly as given"
        );
        shell.shutdown();
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BE-101 (PLT-22): on a platform with no window flag (the laptop) the
    /// command is a no-op success — the shell answers both calls without a
    /// device, a store write or an error.
    #[test]
    fn the_non_android_path_answers_ok_without_a_window_flag() {
        let dir = std::env::temp_dir().join(format!("sb-screen-noop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(ManualClock::new(1_766_100_010_000));
        let (runtime, _shared) = recording_runtime(&dir, clock);
        let shell =
            Shell::from_runtime(runtime, Duration::from_secs(600)).expect("the shell opens");
        shell.set_screen_awake(true);
        shell.set_screen_awake(false);
        assert!(
            shell.home_state().is_ok(),
            "the no-op screen flag leaves the shell serving commands"
        );
        #[cfg(not(target_os = "android"))]
        assert!(
            !crate::wire::select_screen_awake().set_screen_awake(true),
            "the laptop has no window flag: the port changes nothing"
        );
        shell.shutdown();
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Issue 437: `leave_app` — the Android system back press on `home` —
    /// forwards the one leave request to the platform; the shell itself
    /// neither navigates nor throws, and a refusal is simply `false`.
    #[test]
    fn leave_app_forwards_the_leave_request_to_the_platform() {
        let dir = std::env::temp_dir().join(format!("sb-app-exit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(ManualClock::new(1_766_100_020_000));
        let (runtime, _shared) = recording_runtime(&dir, clock);
        let app_exit = FakeAppExit::new();
        let shell = Shell::from_runtime_with_app_exit(
            runtime,
            Duration::from_secs(600),
            Arc::new(app_exit.clone()),
        )
        .expect("the shell opens");
        assert_eq!(app_exit.calls(), 0, "no leave request at open");

        assert!(shell.leave_app(), "the platform accepts the leave request");
        assert_eq!(
            app_exit.calls(),
            1,
            "issue 437: the leave request reaches the platform once"
        );

        // A refusal is the answer `false` — never a panic and no second call.
        app_exit.refuse();
        assert!(!shell.leave_app());
        assert_eq!(app_exit.calls(), 2);
        shell.shutdown();
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Issue 437: on a platform with no Android system back (the laptop) the
    /// port changes nothing and answers `false` — the press has already been
    /// decided by the shell before this point.
    #[cfg(not(target_os = "android"))]
    #[test]
    fn the_non_android_platform_has_no_app_exit() {
        assert!(
            !crate::wire::select_app_exit().leave_app(),
            "the laptop has no Android system back: the port changes nothing"
        );
    }

    /// BE-104 (PLT-22, DEV-06, D-APK-12 (7)): the shell forwards the OS radio
    /// signals to the core — the published live readout carries the standing
    /// `Radio suspended` notice, the gaps read `os_suspended` and the stale
    /// value stays stale; the resume signal and a sample arriving again both
    /// resolve the notice, and a resume from a background window in which the
    /// ride's sources stayed silent states the suspension. A signal outside a
    /// running ride changes nothing.
    #[test]
    fn os_radio_signals_forward_to_the_core_and_state_the_radio_suspended_notice() {
        let dir = std::env::temp_dir().join(format!("sb-radio-suspended-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(ManualClock::new(1_766_200_000_000));
        let (runtime, shared) = recording_runtime(&dir, Arc::clone(&clock));
        let shell =
            Shell::from_runtime(runtime, Duration::from_secs(600)).expect("the shell opens");

        // Outside a running ride the signals change nothing.
        shell.os_radio_signal(OsRadioSignal::Suspended);
        assert!(!shell.stack_suspended().expect("the stack state answers"));
        shell.os_radio_signal(OsRadioSignal::Background);
        shell.os_radio_signal(OsRadioSignal::Foreground { away_ms: 30_000 });
        assert!(
            !shell.stack_suspended().expect("the stack state answers"),
            "no ride, no suspended stack"
        );
        assert!(shell.session_state().live.is_none());
        shell.os_radio_signal(OsRadioSignal::Resumed);
        assert!(shell.gaps().expect("the ride gaps answer").is_empty());

        // A recording ride with two committed 1 Hz samples.
        shell.pair_trainer(50).expect("the fake trainer pairs");
        shell
            .choose_workout("starter-vo2max-30-15")
            .expect("the starter is in the library");
        shell.go(None).expect("GO starts the ride");
        for _ in 0..2 {
            clock.advance_ms(1_000);
            shared
                .lock()
                .unwrap()
                .samples
                .push_back(fake_kickr_power_tick(200));
            assert_eq!(shell.pump(1).expect("a sample commits"), 1);
        }
        let start = shell.session_state();
        let live = start.live.expect("a running ride has a live readout");
        assert!(
            live.notices.is_empty(),
            "no notice while the radio delivers"
        );

        // Bluetooth turned off mid-ride: the bridge forwards the OS signal to
        // the core and the published readout states the suspended radio.
        shell.os_radio_signal(OsRadioSignal::Suspended);
        assert!(shell.stack_suspended().expect("the stack state answers"));
        let suspended = shell.session_state();
        let live = suspended.live.expect("a running ride has a live readout");
        let notice = live
            .notices
            .iter()
            .find(|notice| notice.title == "Radio suspended")
            .expect("the live readout states the suspended radio");
        assert_eq!(notice.state, "raised");
        assert!(notice.standing, "the standing row stays");
        assert_eq!(notice.actionability, "recoverable");
        assert_eq!(notice.actions, None, "no Pause/Sim slots (NTC-04)");
        assert_eq!(
            notice.body,
            "Uploads are paused while the radio is off — nothing is dropped and no samples were invented."
        );

        // 5 s on with no sample: the stale value is never shown as live.
        clock.advance_ms(5_000);
        let stale = shell.tick().expect("a tick runs");
        let live = stale.live.expect("a running ride has a live readout");
        assert!(live.power_stale, "the stale value stays stale (LIVE-06)");
        assert_eq!(live.power_w, Some(200), "the last value, marked stale");
        assert_eq!(live.power_age_ms, Some(5_000));

        // Bluetooth on again: the resume resolves the standing notice.
        shell.os_radio_signal(OsRadioSignal::Resumed);
        assert!(!shell.stack_suspended().expect("the stack state answers"));
        let resumed = shell.session_state();
        let notice = resumed
            .live
            .expect("a running ride has a live readout")
            .notices
            .into_iter()
            .find(|notice| notice.title == "Radio suspended")
            .expect("the record stays in the ride's notice list");
        assert_eq!(notice.state, "resolved");
        assert!(!notice.standing);

        // The sample at 8 s closes the gap the suspension opened: it reads
        // `os_suspended` and the ride carries on.
        shared
            .lock()
            .unwrap()
            .samples
            .push_back(fake_kickr_power_tick(205));
        assert_eq!(shell.pump(1).expect("a sample commits"), 1);
        let gaps = shell.gaps().expect("the ride gaps answer");
        assert_eq!(gaps.len(), 1);
        assert_eq!(gaps[0].cause, GapCause::OsSuspended);

        // Bluetooth off again, and the sample arriving again resumes the
        // stack without a separate resume signal.
        shell.os_radio_signal(OsRadioSignal::Suspended);
        clock.advance_ms(5_000);
        let _ = shell.tick().expect("a tick runs");
        shared
            .lock()
            .unwrap()
            .samples
            .push_back(fake_kickr_power_tick(210));
        assert_eq!(shell.pump(1).expect("a sample commits"), 1);
        assert!(
            !shell.stack_suspended().expect("the stack state answers"),
            "a sample arriving again resumes the suspended stack"
        );
        let after_sample = shell.session_state();
        assert!(
            after_sample
                .live
                .expect("a running ride has a live readout")
                .notices
                .iter()
                .all(|notice| !(notice.title == "Radio suspended" && notice.standing)),
            "the standing notice resolves on the first sample"
        );
        assert_eq!(
            shell
                .gaps()
                .expect("the ride gaps answer")
                .iter()
                .filter(|gap| gap.cause == GapCause::OsSuspended)
                .count(),
            2
        );

        // A background window in which the sources stayed silent suspends on
        // the resume; a short window or one with a sample does not.
        shell.os_radio_signal(OsRadioSignal::Background);
        clock.advance_ms(1_000);
        shell.os_radio_signal(OsRadioSignal::Foreground { away_ms: 1_000 });
        assert!(
            !shell.stack_suspended().expect("the stack state answers"),
            "an away window shorter than twice the sample period is no suspension"
        );
        shell.os_radio_signal(OsRadioSignal::Background);
        clock.advance_ms(5_000);
        shell.os_radio_signal(OsRadioSignal::Foreground { away_ms: 5_000 });
        assert!(
            shell.stack_suspended().expect("the stack state answers"),
            "a 5 s background window with no sample is a suspended stack"
        );
        let background = shell.session_state();
        assert!(
            background
                .live
                .expect("a running ride has a live readout")
                .notices
                .iter()
                .any(|notice| notice.title == "Radio suspended" && notice.standing),
            "the resume states the suspended radio"
        );
        // The first sample after the background window resumes it.
        clock.advance_ms(1_000);
        shared
            .lock()
            .unwrap()
            .samples
            .push_back(fake_kickr_power_tick(215));
        assert_eq!(shell.pump(1).expect("a sample commits"), 1);
        assert!(!shell.stack_suspended().expect("the stack state answers"));
        // With samples arriving while backgrounded the resume suspends nothing.
        shell.os_radio_signal(OsRadioSignal::Background);
        clock.advance_ms(3_000);
        shared
            .lock()
            .unwrap()
            .samples
            .push_back(fake_kickr_power_tick(220));
        assert_eq!(shell.pump(1).expect("a sample commits"), 1);
        shell.os_radio_signal(OsRadioSignal::Foreground { away_ms: 3_000 });
        assert!(
            !shell.stack_suspended().expect("the stack state answers"),
            "a background window with a sample is not a suspended stack"
        );

        // The ride end removes the standing notice.
        shell.os_radio_signal(OsRadioSignal::Suspended);
        shell.finish_ride().expect("the ride finalises");
        let ended = shell.session_state();
        assert!(ended.live.is_none(), "no live readout after the ride end");
        shell.os_radio_signal(OsRadioSignal::Suspended);
        assert!(
            !shell.stack_suspended().expect("the stack state answers"),
            "no suspended stack without a ride"
        );
        shell.os_radio_signal(OsRadioSignal::Resumed);

        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #281: the grace runs out and the thread is detached instead of joined.
    /// Pinned by a test so the two lines do not depend on a slow CI machine:
    /// they were covered by luck and flapped Coveralls by 0.004 % between two
    /// runs of the same Rust tree.
    #[test]
    fn finish_thread_detaches_a_thread_that_says_nothing_within_the_grace() {
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let join = Mutex::new(Some(std::thread::spawn(move || {
            let _ = release_rx.recv();
            let _ = done_tx.send(());
        })));
        let done = Mutex::new(Some(done_rx));

        let started = Instant::now();
        finish_thread(&join, &done, Duration::from_millis(20), "test-thread");
        let elapsed = started.elapsed();

        assert!(
            elapsed < Duration::from_secs(5),
            "the wait is bounded by the grace: {elapsed:?}"
        );
        assert!(
            join.lock().unwrap_or_else(|p| p.into_inner()).is_none(),
            "the handle is detached, not joined"
        );
        let _ = release_tx.send(());
    }

    /// #281: the same bounded wait for the 1 Hz tick thread.
    #[test]
    fn stop_tick_detaches_a_tick_thread_that_says_nothing_within_the_grace() {
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let thread = std::thread::spawn(move || {
            let _ = release_rx.recv();
            let _ = done_tx.send(());
        });
        let handle = TickHandle {
            stop: Arc::new(AtomicBool::new(false)),
            wake: Arc::new((Mutex::new(()), Condvar::new())),
            handle: thread,
            done: done_rx,
        };

        let started = Instant::now();
        stop_tick(handle, Duration::from_millis(20));
        let elapsed = started.elapsed();

        assert!(
            elapsed < Duration::from_secs(5),
            "the wait is bounded by the grace: {elapsed:?}"
        );
        let _ = release_tx.send(());
    }

    /// PLT-25, DSN-09: the shell's error-report read and delete over the fake
    /// port (no file system behind the port), and the same reports reaching
    /// the diagnostics export as `errors` entries in both formats.
    #[test]
    fn error_reports_read_clear_and_reach_the_diagnostics_export_over_the_fake_port() {
        use sb_ports::{ERROR_KIND_LAUNCH, ERROR_KIND_RUST_PANIC, ErrorReportFile};
        use sb_testkit::InMemoryErrorReports;

        let dir = std::env::temp_dir().join(format!(
            "sb-shell-error-reports-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the temp dir is created");
        let clock = Arc::new(ManualClock::new(1_000));
        let (runtime, _shared) = recording_runtime(&dir, clock);
        let port = InMemoryErrorReports::new(vec![
            ErrorReportFile {
                file_name: "rust-panic-2000.txt".to_owned(),
                kind: ERROR_KIND_RUST_PANIC,
                timestamp_ms: Some(2_000),
                text: "kind: rust-panic\ntimestamp: 2000\nmessage: boom\n".to_owned(),
            },
            ErrorReportFile {
                file_name: "launch.log".to_owned(),
                kind: ERROR_KIND_LAUNCH,
                timestamp_ms: Some(1_000),
                text: "1000 launch pid=1 version=0.1.19\n".to_owned(),
            },
        ]);
        let shell = Shell::from_runtime_with_error_reports(
            runtime,
            Duration::from_secs(600),
            Arc::new(port.clone()),
        )
        .expect("the shell opens");

        // Read: newest first, over the port (no files written to the store dir).
        let answer = shell.error_reports().expect("the read answers");
        assert_eq!(answer.reports.len(), 2);
        assert_eq!(answer.reports[0].file_name, "rust-panic-2000.txt");
        assert_eq!(answer.reports[0].kind, "rust-panic");
        assert_eq!(answer.reports[1].file_name, "launch.log");
        assert_eq!(answer.reports[1].kind, "launch");

        // Export diagnostics (JSON + text) carries the reports as `errors`.
        let json_path = dir.join("diagnostics.json");
        let written = shell
            .export_diagnostics("json", json_path.to_str().expect("a path"))
            .expect("the json export writes");
        assert_eq!(written.format, "json");
        let json = std::fs::read_to_string(&json_path).expect("the json export is readable");
        assert!(json.contains("\"entry\":\"errors\""));
        assert!(json.contains("message: boom"));
        assert!(json.contains("launch pid=1 version=0.1.19"));

        let text_path = dir.join("diagnostics.txt");
        shell
            .export_diagnostics("text", text_path.to_str().expect("a path"))
            .expect("the text export writes");
        let text = std::fs::read_to_string(&text_path).expect("the text export is readable");
        assert!(text.contains("errors\tfile_name=rust-panic-2000.txt"));
        assert!(text.contains("errors\tfile_name=launch.log"));

        // Delete: one clear call on the port, the answer after it is empty.
        let after = shell.clear_error_reports().expect("the delete answers");
        assert!(after.reports.is_empty());
        assert_eq!(port.clear_calls(), 1);
        assert!(
            shell
                .error_reports()
                .expect("the re-read answers")
                .reports
                .is_empty()
        );

        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The runtime of the issue-518 tests: a throwaway store, a manual clock
    /// and the given trainer and upload base URL.
    fn issue_518_runtime(
        dir: &std::path::Path,
        trainer: Box<dyn TrainerPort + Send>,
        upload_base_url: &str,
    ) -> crate::wire::Runtime {
        crate::wire::Runtime {
            clock: Arc::new(ManualClock::new(1_766_000_000_000))
                as Arc<dyn ClockPort + Send + Sync>,
            log: sb_adapter_store::SqliteStore::open_in_data_dir(dir).expect("the store opens"),
            trainer,
            probe: Box::new(FakeProbe::default()),
            library: sb_app::WorkoutLibrary::starter(),
            upload_base_url: upload_base_url.to_owned(),
            secrets: Box::new(InMemorySecrets::new()),
        }
    }

    /// An upload double that blocks until the test releases it (issue 518):
    /// proves the sync pass waits on the engine thread while the session lane
    /// stays answerable.
    struct BlockingUpload {
        entered: Mutex<Option<mpsc::Sender<()>>>,
        release: Mutex<mpsc::Receiver<()>>,
    }

    impl sb_ports::UploadPort for BlockingUpload {
        fn upload(
            &self,
            _request: &sb_ports::UploadRequest,
        ) -> Result<sb_ports::UploadReport, PortError> {
            if let Some(tx) = self.entered.lock().unwrap().take() {
                let _ = tx.send(());
            }
            let _ = self.release.lock().unwrap().recv();
            Ok(sb_ports::UploadReport {
                outcome: sb_domain::UploadOutcome::Uploaded,
                http_status: Some(200),
                remote_id: Some("remote-upload-1".to_owned()),
                retry_after_s: None,
                error_text: None,
            })
        }
    }

    /// Issue 518 (the F1 start hang): a lane job that blocks past the call
    /// limit answers a retryable error naming the blocking job — no endless
    /// wait — and the lane answers again once the job returns.
    #[test]
    fn a_blocked_lane_call_answers_retryable_naming_the_blocking_job() {
        let dir = std::env::temp_dir().join(format!("sb-lane-timeout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let runtime = issue_518_runtime(
            &dir,
            Box::new(FakeTrainer::new(Capabilities::default())),
            crate::wire::DEFAULT_UPLOAD_BASE_URL,
        );
        let shell =
            Shell::from_runtime(runtime, Duration::from_secs(600)).expect("the shell opens");
        shell.set_lane_timeout(Duration::from_millis(80));
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let blocker = {
            let lane = Arc::clone(&shell.lane);
            std::thread::spawn(move || {
                let _ = lane.call("stuck job", move |_inner| {
                    let _ = entered_tx.send(());
                    let _ = release_rx.recv();
                });
            })
        };
        entered_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("the blocking job entered the lane");
        assert_eq!(shell.session_lane_job(), "stuck job");
        let error = match shell.athlete_settings() {
            Ok(_) => panic!("the call past the limit must answer an error"),
            Err(error) => error,
        };
        assert!(error.retryable, "the timeout is retryable: {error:?}");
        assert!(
            error.message.contains("stuck job"),
            "the error names the blocking job: {}",
            error.message
        );
        release_tx.send(()).expect("the blocking job is released");
        blocker.join().expect("the blocking job ends");
        let reset = Instant::now();
        while shell.session_lane_job() != super::LANE_IDLE
            && reset.elapsed() < Duration::from_secs(1)
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(shell.session_lane_job(), super::LANE_IDLE);
        shell.athlete_settings().expect("the lane answers again");
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Issue 518: a job that panics stops the lane; the call and every later
    /// call answer a non-retryable error naming the job that died instead of
    /// waiting forever.
    #[test]
    fn a_stopped_lane_names_the_job_that_died() {
        let dir = std::env::temp_dir().join(format!("sb-lane-dead-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let runtime = issue_518_runtime(
            &dir,
            Box::new(FakeTrainer::new(Capabilities::default())),
            crate::wire::DEFAULT_UPLOAD_BASE_URL,
        );
        let shell =
            Shell::from_runtime(runtime, Duration::from_secs(600)).expect("the shell opens");
        let failed = shell.lane.call("panicking job", |_inner| {
            panic!("expected test panic — the lane job dies");
        });
        assert!(failed.is_err(), "the panicking job answers an error");
        let error = match shell.athlete_settings() {
            Ok(_) => panic!("the dead lane must answer an error"),
            Err(error) => error,
        };
        assert!(!error.retryable, "a dead lane is not retryable: {error:?}");
        assert!(
            error.message.contains("panicking job"),
            "the error names the job that died: {}",
            error.message
        );
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Issue 518 (F1 cause): the sync pass runs on the engine thread, never
    /// on the session lane. A due upload that blocks in the HTTP client leaves
    /// the lane answering boot reads meanwhile, and the pass answers once the
    /// upload is released.
    #[test]
    fn a_blocked_sync_pass_does_not_hold_the_session_lane() {
        let dir = std::env::temp_dir().join(format!("sb-sync-engine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(ManualClock::new(1_766_000_000_000));
        let shared = Arc::new(Mutex::new(FakeTrainer::new(Capabilities {
            control: true,
            simulation: true,
            resistance: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        })));
        let runtime = crate::wire::Runtime {
            clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
            log: sb_adapter_store::SqliteStore::open_in_data_dir(&dir).expect("the store opens"),
            trainer: Box::new(SharedFake(Arc::clone(&shared))),
            probe: Box::new(FakeProbe::default()),
            library: sb_app::WorkoutLibrary::starter(),
            // The remote check of the pass answers a refused loopback port at
            // once: no real network from a unit test.
            upload_base_url: "http://127.0.0.1:9".to_owned(),
            secrets: Box::new(InMemorySecrets::new()),
        };
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let shell = Shell::from_runtime_with_upload(
            runtime,
            Duration::from_secs(600),
            Box::new(BlockingUpload {
                entered: Mutex::new(Some(entered_tx)),
                release: Mutex::new(release_rx),
            }),
        )
        .expect("the shell opens");
        shell
            .set_sync_switch("rideUpload", true)
            .expect("the upload switch writes");
        shell
            .set_credential("intervals", "unit-test-key")
            .expect("the credential saves");
        shell.pair_trainer(50).expect("the fake trainer pairs");
        shell
            .choose_workout("starter-vo2max-30-15")
            .expect("the starter is in the library");
        shell.go(None).expect("GO starts the ride");
        clock.advance_ms(1_000);
        {
            let mut trainer = shared.lock().unwrap();
            trainer.samples.push_back(power_tick(200));
        }
        assert_eq!(shell.pump(1).expect("one sample records"), 1);
        let summary = shell.finish_ride().expect("the ride finalises");
        assert_eq!(
            summary.sync[0].state, "pending",
            "the finished ride is queued for the upload"
        );

        let now_ms = clock.epoch_millis() as i64;
        let ticker = {
            let shell = shell.clone();
            std::thread::spawn(move || shell.sync_tick(now_ms))
        };
        entered_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the upload attempt started on the sync engine");
        // The upload blocks in the engine thread: the lane is free and answers
        // a boot read at once (before issue 518 this read waited the 30 s
        // HTTP timeout).
        let started = Instant::now();
        shell
            .athlete_settings()
            .expect("the lane answers while the upload blocks");
        let answered = started.elapsed();
        // The blocked job runs on the engine thread: the lane is idle again as
        // soon as its own call returned (the name resets right after the reply).
        let idle = Instant::now();
        while shell.session_lane_job() != super::LANE_IDLE
            && idle.elapsed() < Duration::from_secs(1)
        {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(shell.session_lane_job(), super::LANE_IDLE);
        assert!(
            answered < Duration::from_secs(1),
            "the lane answered in {answered:?}"
        );
        release_tx.send(()).expect("the upload is released");
        let status = ticker
            .join()
            .expect("the tick thread ends")
            .expect("sync_tick answers");
        assert!(
            status.queue.is_empty(),
            "the queued ride was uploaded: {:?}",
            status.queue
        );
        // The keystore wrapper's delete path rides the same disconnect command.
        shell
            .disconnect("intervals")
            .expect("the credential disconnects");
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Issue 518: a sync call after shutdown answers a non-retryable "engine
    /// is not running" error; a panicking engine job answers without a wait.
    #[test]
    fn the_sync_engine_answers_when_it_is_gone() {
        let dir = std::env::temp_dir().join(format!("sb-sync-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let runtime = issue_518_runtime(
            &dir,
            Box::new(FakeTrainer::new(Capabilities::default())),
            crate::wire::DEFAULT_UPLOAD_BASE_URL,
        );
        let shell =
            Shell::from_runtime(runtime, Duration::from_secs(600)).expect("the shell opens");
        let died = shell.panic_sync_engine();
        assert!(died.is_err(), "the panicking engine job answers an error");
        let after = shell
            .sync_now()
            .expect_err("a call on the dead engine answers an error");
        assert!(!after.retryable);
        assert!(
            after.message.contains("sync engine"),
            "the error names the engine: {}",
            after.message
        );
        shell.shutdown();
        let again = shell
            .sync_now()
            .expect_err("a call on the stopped engine answers an error");
        assert!(!again.retryable);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Testkit helper of the F1 start-auto-connect tests: a shell whose store
    /// remembers `remembered`, over a shared `FakeTrainer` the test keeps to
    /// script the answers and inspect the connect calls.
    fn shell_with_remembered(
        tag: &str,
        remembered: &[(&str, &str, DeviceRole)],
        trainer: FakeTrainer,
    ) -> (
        std::path::PathBuf,
        Shell,
        Arc<ManualClock>,
        Arc<Mutex<FakeTrainer>>,
    ) {
        let dir = std::env::temp_dir().join(format!("sb-remembered-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        {
            let mut store =
                sb_adapter_store::SqliteStore::open_in_data_dir(&dir).expect("the store opens");
            for (id, name, role) in remembered {
                store
                    .remember_device(&RememberedDevice::new(DeviceId::new(*id), *name, *role))
                    .expect("the device is remembered");
            }
        }
        let clock = Arc::new(ManualClock::new(1_766_000_000_000));
        let shared = Arc::new(Mutex::new(trainer));
        let runtime = crate::wire::Runtime {
            clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
            log: sb_adapter_store::SqliteStore::open_in_data_dir(&dir).expect("the store opens"),
            trainer: Box::new(SharedFake(Arc::clone(&shared))),
            probe: Box::new(FakeProbe::default()),
            library: sb_app::WorkoutLibrary::starter(),
            upload_base_url: crate::wire::DEFAULT_UPLOAD_BASE_URL.to_owned(),
            secrets: Box::new(sb_testkit::InMemorySecrets::new()),
        };
        let shell =
            Shell::from_runtime(runtime, Duration::from_secs(600)).expect("the shell opens");
        (dir, shell, clock, shared)
    }

    fn device_state_of(shell: &Shell, id: &str) -> String {
        shell
            .home_state()
            .expect("home reads")
            .devices
            .iter()
            .find(|line| line.id == id)
            .map(|line| line.state.to_owned())
            .unwrap_or_else(|| panic!("{id} is listed"))
    }

    /// DEV-11 + DEV-07 (device report F1): the start reconnect of one
    /// remembered device that does not answer leaves the other remembered
    /// device `ready` and linked, keeps the missing one in the retried state
    /// and connects it on a later backoff attempt once it answers — without
    /// reconnecting the device that was already ready.
    #[test]
    fn start_reconnect_of_one_device_leaves_the_other_ready() {
        let heart_rate = Capabilities {
            heart_rate: true,
            ..Capabilities::default()
        };
        let trainer = FakeTrainer::new(Capabilities {
            control: true,
            simulation: true,
            resistance: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        })
        .with_sensor("fake-hr", "Fake HR", heart_rate)
        .with_missing("fake-hr");
        let (dir, shell, clock, shared) = shell_with_remembered(
            "one-missing",
            &[
                ("fake-kickr", "Fake Kickr", DeviceRole::Control),
                ("fake-hr", "Fake HR", DeviceRole::HeartRate),
            ],
            trainer,
        );
        shell.start_remembered_devices();
        assert!(
            shell.wait_io_idle(Duration::from_secs(5)),
            "the start reconnect completed"
        );
        assert_eq!(device_state_of(&shell, "fake-kickr"), "ready");
        assert_eq!(
            device_state_of(&shell, "fake-hr"),
            "reconnecting",
            "the failed remembered connect keeps the retried state (DEV-11)"
        );
        {
            let trainer = shared.lock().expect("trainer lock");
            assert!(
                trainer.linked.iter().any(|id| id.as_str() == "fake-kickr"),
                "the failed connect of the strap did not drop the trainer's link"
            );
            assert_eq!(
                trainer
                    .connect_calls
                    .iter()
                    .filter(|id| id.as_str() == "fake-kickr")
                    .count(),
                1
            );
        }

        // The strap answers again: the next due retry connects it.
        shared.lock().expect("trainer lock").missing.clear();
        clock.advance_ms(1_000);
        shell
            .standing_tick()
            .expect("the standing tick runs the due retry");
        assert_eq!(device_state_of(&shell, "fake-hr"), "ready");
        assert_eq!(device_state_of(&shell, "fake-kickr"), "ready");
        assert_eq!(
            shared
                .lock()
                .expect("trainer lock")
                .connect_calls
                .iter()
                .filter(|id| id.as_str() == "fake-kickr")
                .count(),
            1,
            "the ready trainer is not reconnected by the other device's retry"
        );
        shell.shutdown();
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// DEV-11, DEV-07 (device report F5): a remembered strap that drops while
    /// no ride runs is moved to `lost` and retried by the standing tick — not
    /// left `ready` until a read — and the next due attempt brings it back
    /// `ready`.
    #[test]
    fn a_dropped_sensor_at_rest_is_retried_by_the_standing_tick() {
        let heart_rate = Capabilities {
            heart_rate: true,
            ..Capabilities::default()
        };
        let trainer = FakeTrainer::new(Capabilities {
            control: true,
            simulation: true,
            resistance: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        })
        .with_sensor("fake-hr", "Fake HR", heart_rate);
        let (dir, shell, clock, shared) = shell_with_remembered(
            "drop-at-rest",
            &[
                ("fake-kickr", "Fake Kickr", DeviceRole::Control),
                ("fake-hr", "Fake HR", DeviceRole::HeartRate),
            ],
            trainer,
        );
        shell.start_remembered_devices();
        assert!(
            shell.wait_io_idle(Duration::from_secs(5)),
            "the start reconnect completed"
        );
        assert_eq!(device_state_of(&shell, "fake-hr"), "ready");

        // The strap is taken off at rest: the port's live links drop it.
        shared
            .lock()
            .expect("trainer lock")
            .linked
            .retain(|id| id.as_str() != "fake-hr");
        shell.io.poll_now(0, false);
        clock.advance_ms(100);
        shell
            .standing_tick()
            .expect("the standing tick reconciles the dropped link");
        assert_eq!(
            device_state_of(&shell, "fake-hr"),
            "reconnecting",
            "a dropped strap is lost and armed, not ready until a read"
        );

        // The first retry is due 1 s after the drop; it reconnects the strap.
        clock.advance_ms(1_000);
        shell
            .standing_tick()
            .expect("the standing tick runs the due retry");
        assert_eq!(device_state_of(&shell, "fake-hr"), "ready");
        assert!(
            shared
                .lock()
                .expect("trainer lock")
                .linked
                .iter()
                .any(|id| id.as_str() == "fake-hr"),
            "the strap is linked again"
        );
        shell.shutdown();
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// DEV-11 + F1 (one connect owner): a pair of a device whose remembered
    /// start reconnect is still queued on the device lane replaces that queued
    /// job — the device is connected once, not once per owner, and the pairing
    /// waits on the lane instead of racing it on the access mutex.
    #[test]
    fn a_pair_while_a_remembered_connect_is_queued_connects_once() {
        let heart_rate = Capabilities {
            heart_rate: true,
            ..Capabilities::default()
        };
        let trainer = FakeTrainer::new(Capabilities {
            control: true,
            simulation: true,
            resistance: true,
            power: true,
            cadence: true,
            ..Capabilities::default()
        })
        .with_sensor("fake-hr", "Fake HR", heart_rate);
        let (dir, shell, _clock, shared) = shell_with_remembered(
            "coalesce",
            &[
                ("fake-kickr", "Fake Kickr", DeviceRole::Control),
                ("fake-hr", "Fake HR", DeviceRole::HeartRate),
            ],
            trainer,
        );

        // Hold the trainer: the lane blocks in the first remembered connect
        // (the control trainer) while the strap's job waits in the queue.
        let held = shared.lock().expect("trainer lock");
        shell.start_remembered_devices();
        let pairing = {
            let shell = shell.clone();
            std::thread::spawn(move || shell.pair_device("fake-hr"))
        };
        // The pair's connect job replaces the queued remembered job for the
        // strap; only then is the lane released.
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline && !shell.io.has_queued_connect("fake-hr") {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            shell.io.has_queued_connect("fake-hr"),
            "the pair queued its connect on the device lane while the remembered connect was queued"
        );
        drop(held);
        let dto = pairing
            .join()
            .expect("the pairing thread finishes")
            .expect("the strap pairs");
        assert!(
            shell.wait_io_idle(Duration::from_secs(5)),
            "the start reconnect completed"
        );
        let row = dto
            .devices
            .iter()
            .find(|row| row.line.id == "fake-hr")
            .expect("the strap row");
        assert_eq!(row.line.state, "ready");
        let trainer = shared.lock().expect("trainer lock");
        assert_eq!(
            trainer
                .connect_calls
                .iter()
                .filter(|id| id.as_str() == "fake-hr")
                .count(),
            1,
            "the queued remembered connect and the pair connected the strap once"
        );
        assert!(trainer.linked.iter().any(|id| id.as_str() == "fake-hr"));
        drop(trainer);
        shell.shutdown();
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
