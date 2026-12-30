//! Tauri commands (feature `shell`).
//!
//! Thin by construction: a command parses an argument, calls one method of the
//! service layer ([`crate::Shell`]) and returns a DTO from `sb-ipc`. No domain
//! rule, no arithmetic and no copy lives here, and no adapter is named here —
//! the composition root did that. Errors leave as `ErrorDto` (`retryable` from
//! `AppError`), which is the shape `ui/src/ipc.ts` already normalises.
//!
//! Every handler is `async` and runs its work on the blocking pool through
//! `run_blocking(...)` (review #280, A1/ADR-0022): a synchronous Tauri command
//! runs on the main thread and blocks IPC dispatch and repaint for its whole
//! duration. `scripts/check-command-registry.py` fails a synchronous handler.
//!
//! The whole flow is implemented and tested in `service.rs` and
//! `tests/flow_commands.rs` without this module (no webview), so these
//! forwarders hold no behaviour of their own.

use sb_ipc::{
    AthleteSettingsDto, AthleteValueRunDto, AthleteValuesDto, BackupPreviewDto, BackupResultDto,
    BatchDeleteResultDto, BootFailureDto, CapabilitiesDto, ClusterStateDto, ConnectionLogExportDto,
    ConnectionLogPreviewDto, DeleteRideResultDto, DeviceReadingsDto, DevicesDto, DiagnosticsDto,
    DiagnosticsReportDto, DuplicateCandidateDto, EndDecisionAnswerDto, EndDecisionDto,
    EndWorkoutDto, ErrorDto, ErrorReportsDto, EstimateMaxHrDto, ExportFormatDto, ExportPreviewDto,
    ExportResultDto, FieldMappingDto, HistoryDto, HistoryQueryDto, HomeDto, MergeResultDto,
    MergeRidesDto, PreRideDto, RestorePreviewDto, RestoreResultDto, RetentionPolicyDto,
    RetentionPreviewDto, RetentionStateDto, SaveAthleteNameDto, SaveMaxHrDto,
    SaveSettingsAnswerDto, SaveSettingsDto, ScanResultDto, SchemaRollbackDto, SchemaStatusDto,
    SessionStateDto, SetupDto, StarterRestoreDto, SummaryDto, SyncAuditDto, SyncAuditExportDto,
    SyncAuditPreviewDto, SyncConflictDto, SyncProbeDto, SyncRidesResultDto, SyncStatusDto,
    SyncSwitchesDto, WorkoutImportRunDto, WorkoutLibraryDto, athlete_value_run_dto,
    workout_import_run_dto,
};
use tauri::State;

use crate::error_store::ErrorReportsState;
use crate::service::Shell;
use crate::startup::{STARTUP_WAIT, Startup};

/// The start state the app is managed with (#281, #282): the shell when it
/// is ready, the opening slot while it opens, or the readable startup error.
/// Every command waits at most [`STARTUP_WAIT`] for the shell on its own
/// blocking-pool thread — never on the main thread.
pub struct AppState(pub Startup);

/// Run one command's work on the blocking pool (review #280, A1): no
/// `#[tauri::command]` handler runs on the Tauri main thread, so the IPC
/// dispatcher and the webview's events stay responsive while a command waits
/// on the store or on the session lane.
async fn run_blocking<T, F>(job: F) -> Result<T, ErrorDto>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, ErrorDto> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(job)
        .await
        .unwrap_or_else(|_| {
            Err(ErrorDto {
                reason: None,
                copy_key: None,
                message: "the command task did not finish".to_owned(),
                retryable: true,
            })
        })
}

/// The host capability read (BE-47, PLT-12), answered on the blocking pool.
#[tauri::command]
pub async fn capabilities(state: State<'_, AppState>) -> Result<CapabilitiesDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        let host = shell.host_capabilities()?;
        Ok(CapabilitiesDto {
            ble: host.ble,
            ant: host.ant,
            platform: std::env::consts::OS.to_owned(),
        })
    })
    .await
}

/// Scan for nearby devices (BE-48, DEV-01): the Pair surface's manual scan.
/// It lists every advertised peripheral with its kind and paired state and
/// connects nothing; a scan that finds nothing answers an empty list. The JS
/// payload is `{ timeoutMs }` (Tauri maps it to `timeout_ms`).
///
/// `async` behind `run_blocking` (ISSUE-247, review #280 A1): a synchronous
/// command runs on the Tauri main thread, which would freeze the whole window
/// for the scan window. The scan waits on the radio without holding any shell
/// state (the session lane answers every other command meanwhile).
#[tauri::command]
pub async fn scan_devices(
    state: State<'_, AppState>,
    timeout_ms: u64,
) -> Result<ScanResultDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.scan_devices(timeout_ms)
    })
    .await
}

/// Stop the scan that is running (`Stop scan`, ISSUE-235): sets the cancel
/// handle the waiting `scan_devices` call observes and returns at once — it
/// never waits for the scan and takes no shell state. The pending
/// `scan_devices` answers with the devices seen so far.
#[tauri::command]
pub async fn stop_scan(state: State<'_, AppState>) -> Result<(), ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.stop_scan();
        Ok(())
    })
    .await
}

/// Pair the device the operator picked (BE-48, DEV-01, DEV-02): connects the
/// named device, requests control only for a trainer with a Control Point and
/// answers the rebuilt [`DevicesDto`]. The JS payload is `{ deviceId }` (Tauri
/// maps it to `device_id`); an unknown id is a non-retryable `ErrorDto`.
///
/// `async` behind `run_blocking` (ISSUE-247, ISSUE-272, review #280 A1/A2): a
/// synchronous command runs on the Tauri main thread, which freezes the whole
/// window for the connect. The connect runs on the device lane (or the
/// command's own blocking thread); no shell state mutex is held, so every
/// other command answers while the link handshake waits.
#[tauri::command]
pub async fn pair_device(
    state: State<'_, AppState>,
    device_id: String,
) -> Result<DevicesDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.pair_device(&device_id)
    })
    .await
}

/// Forget a paired device (BE-49, DEV-11): disconnects it first when it is
/// connected, removes it from the registry, from every metric's source
/// priority and from the remembered store, and answers the rebuilt
/// [`DevicesDto`]. The JS payload is `{ deviceId }` (Tauri maps it to
/// `device_id`); an unknown id is a non-retryable `ErrorDto`.
#[tauri::command]
pub async fn forget_device(
    state: State<'_, AppState>,
    device_id: String,
) -> Result<DevicesDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.forget_device(&device_id)
    })
    .await
}

/// The devices read (BE-50, DEV-04, A-BLE-5): one rebuilt [`DevicesDto`] of
/// the whole device surface — probe answer, registry rows, the four fixed
/// priority rows and the four resolved-source rows. Takes no arguments
/// (`devices_state {}`); the screen keeps no device state of its own.
#[tauri::command]
pub async fn devices_state(state: State<'_, AppState>) -> Result<DevicesDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.devices_state()
    })
    .await
}

/// The device surface's live readings (Issue #238, E1–E6): one rebuilt
/// [`DeviceReadingsDto`] — per device the values it delivers, the five value
/// types with the device that resolves each and the ERG-regulates key. Takes
/// no arguments (`device_readings {}`); it drains the port's pending samples
/// into the host's readings cache, so it is a read of its own beside the pure
/// `devices_state`.
#[tauri::command]
pub async fn device_readings(state: State<'_, AppState>) -> Result<DeviceReadingsDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.device_readings()
    })
    .await
}

#[tauri::command]
pub async fn home_state(state: State<'_, AppState>) -> Result<HomeDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.home_state()
    })
    .await
}

#[tauri::command]
pub async fn workout_library(state: State<'_, AppState>) -> Result<WorkoutLibraryDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.workout_library()
    })
    .await
}

/// Restore the missing starter workouts of the library (WKT-25, BE-74,
/// D-V4-14). The JS payload is `{}`; the use case re-adds each missing
/// starter by starter identity, keeps every existing file (an edited copy
/// included) untouched and deletes nothing. Answers the re-added and kept
/// starter template ids — the screen shows their counts (`added` / `kept`).
#[tauri::command]
pub async fn restore_starter_workouts(
    state: State<'_, AppState>,
) -> Result<StarterRestoreDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.restore_starter_workouts()
    })
    .await
}

/// Import the Intervals.icu structured workouts into the library (SYNC-17,
/// UI-50; BE-86's run). The JS payload is `{}`. The run reads the
/// `template/library download` switch first — off means zero requests and no
/// imported template — and answers the run's counts and the word of an early
/// stop. The refused workouts are a count only (WKT-13): no per-workout
/// reason, no key. The library read right after this command lists the
/// imported rows.
#[tauri::command]
pub async fn import_workouts_now(
    state: State<'_, AppState>,
) -> Result<WorkoutImportRunDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        let run = shell.import_workouts_now()?;
        Ok(workout_import_run_dto(&run))
    })
    .await
}

#[tauri::command]
pub async fn choose_workout(
    state: State<'_, AppState>,
    workout_id: String,
) -> Result<PreRideDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.choose_workout(&workout_id)
    })
    .await
}

#[tauri::command]
pub async fn set_repeats(state: State<'_, AppState>, count: u16) -> Result<PreRideDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.set_repeats(count)
    })
    .await
}

#[tauri::command]
pub async fn pre_ride_check(state: State<'_, AppState>) -> Result<PreRideDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.pre_ride_check()
    })
    .await
}

#[tauri::command]
pub async fn go(
    state: State<'_, AppState>,
    control_mode: Option<String>,
) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.go(control_mode.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn session_state(state: State<'_, AppState>) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        Ok(shell.session_state())
    })
    .await
}

#[tauri::command]
pub async fn pause(state: State<'_, AppState>) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.pause()
    })
    .await
}

#[tauri::command]
pub async fn resume(state: State<'_, AppState>) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.resume()
    })
    .await
}

#[tauri::command]
pub async fn next_block(state: State<'_, AppState>) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.next_block()
    })
    .await
}

#[tauri::command]
pub async fn step_scale(
    state: State<'_, AppState>,
    delta: i16,
) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.step_scale(delta)
    })
    .await
}

/// Reopen the standing notice's announcement as a fresh occurrence (NTC-01).
/// The JS payload is `{ noticeId }` (Tauri maps it to `notice_id`).
#[tauri::command]
pub async fn reopen_notice(
    state: State<'_, AppState>,
    notice_id: String,
) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.reopen_notice(&notice_id)
    })
    .await
}

#[tauri::command]
pub async fn set_control_mode(
    state: State<'_, AppState>,
    mode: String,
) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.set_control_mode(&mode)
    })
    .await
}

/// Activate one of a notice's two fixed action slots (ACT-02, NTC-04). The JS
/// payload is `{ noticeId, action }` (Tauri maps `noticeId` to `notice_id`);
/// `action` is `pause` or `sim`.
#[tauri::command]
pub async fn notice_action(
    state: State<'_, AppState>,
    notice_id: String,
    action: String,
) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.notice_action(&notice_id, &action)
    })
    .await
}

/// Start a free ride (WKT-26, BE-22): no plan, SIM with gear 0.
#[tauri::command]
pub async fn start_free_ride(state: State<'_, AppState>) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.start_free_ride()
    })
    .await
}

/// Set the SIM gear of a running free ride, 0…=9 (WKT-26, operator decision
/// 2026-12-23): 0 = no resistance.
#[tauri::command]
pub async fn set_gear(state: State<'_, AppState>, gear: u8) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.set_gear(gear)
    })
    .await
}

/// Set the manual ERG watt target of a running free ride (WKT-26, operator
/// decision 2026-12-20): the value is validated by the core against the
/// domain's `25…=1500 W` bounds and written through the existing ERG setpoint
/// path; the answer is the snapshot with `targetW` / `writtenTargetW`. The JS
/// payload is `{ targetW }` (Tauri maps it to `target_w`).
#[tauri::command]
pub async fn set_free_target(
    state: State<'_, AppState>,
    target_w: u16,
) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.set_free_target(target_w)
    })
    .await
}

#[tauri::command]
pub async fn finish_ride(state: State<'_, AppState>) -> Result<SummaryDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.finish_ride()
    })
    .await
}

/// The explicit `End workout` action of the Paused card (SYNC-18, operator
/// decision 2026-12-29). The JS payload is empty `{}`; the core decides from
/// the ride's wall clock (start to the tap, pauses included) and the answer
/// is the tagged `EndWorkoutDto`: `{ outcome: "decisionRequired" }` for a
/// ride strictly under five minutes (nothing finalised yet — answer with
/// `resolve_end_decision`), or `{ outcome: "finished", summary }` for a ride
/// of five minutes or more (today's finish path).
#[tauri::command]
pub async fn end_workout(state: State<'_, AppState>) -> Result<EndWorkoutDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.end_workout()
    })
    .await
}

/// The athlete's answer to the SYNC-18 end dialog. The JS payload is
/// `{ decision }` with the `EndDecisionDto` word (`discard` or `save`); the
/// answer is the tagged `EndDecisionAnswerDto`: `{ outcome: "saved", summary }`
/// (the ride finalised like any other) or `{ outcome: "discarded", session }`
/// (the ride dropped with no trace, the session back at `idle`).
#[tauri::command]
pub async fn resolve_end_decision(
    state: State<'_, AppState>,
    decision: EndDecisionDto,
) -> Result<EndDecisionAnswerDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.resolve_end_decision(decision)
    })
    .await
}

#[tauri::command]
pub async fn ride_summary(state: State<'_, AppState>) -> Result<SummaryDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.ride_summary()
    })
    .await
}

/// The ride history (DATA-03, RC-04, BE-35): the finalised rides matching the
/// query's range, template filter and sort, with the templates for the chip.
/// The JS payload is `{ query }` (`HistoryQueryDto`); the range and sort
/// words are validated by the service before anything is read.
#[tauri::command]
pub async fn ride_history(
    state: State<'_, AppState>,
    query: HistoryQueryDto,
) -> Result<HistoryDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.ride_history(&query)
    })
    .await
}

/// The detail of any finalised ride (DATA-04, RC-05, BE-35): the summary
/// recomputed from the stored record with the stored plan, its snapshot fields
/// and the export's sample count. The JS payload is `{ rideId }` (Tauri maps
/// it to `ride_id`); an unknown or unfinished ride answers a non-retryable
/// `ErrorDto`.
#[tauri::command]
pub async fn ride_detail(
    state: State<'_, AppState>,
    ride_id: String,
) -> Result<SummaryDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.ride_detail(&ride_id)
    })
    .await
}

/// The export choice state's preview of any finalised ride (DATA-05, RC-05,
/// Q32 = c, BE-38): the export numbers from the BE-31 export model and the
/// save dialog's suggested file name. The JS payload is `{ rideId, format }`
/// — `format` is the RC-05 `ExportFormatDto` word (`fit`/`tcx`/`csv`); an
/// unknown or unfinished ride answers a non-retryable `ErrorDto`.
#[tauri::command]
pub async fn export_preview(
    state: State<'_, AppState>,
    ride_id: String,
    format: ExportFormatDto,
) -> Result<ExportPreviewDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.export_preview(&ride_id, format)
    })
    .await
}

/// Render the ride's export and write it synchronously to the path the
/// athlete chose (DATA-05, RC-05, Q32 = c, BE-38). The JS payload is
/// `{ rideId, format, destinationPath }` (Tauri maps them to the snake-case
/// parameters). The write is atomic — a temp file beside the target, then a
/// rename — and answers with what was written (file name, size, sample
/// count, full path as `place`). No job, no progress and no
/// cancel-while-writing; every refusal is a non-retryable `ErrorDto`.
#[tauri::command]
pub async fn export_ride(
    state: State<'_, AppState>,
    ride_id: String,
    format: ExportFormatDto,
    destination_path: String,
) -> Result<ExportResultDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.export_ride(&ride_id, format, &destination_path)
    })
    .await
}

/// The save dialog's default file name for a backup (UI-44, DATA-10,
/// D-V4-16): the core computes `statsbiker-backup-YYYYMMDD-HHMMSS.json` from
/// the shell clock's local backup stamp. The JS payload is `{}`; the UI passes
/// the returned name to `pick_export_destination { suggestedFileName }` and
/// builds no name itself. Read-only.
#[tauri::command]
pub async fn backup_preview(state: State<'_, AppState>) -> Result<BackupPreviewDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.backup_preview()
    })
    .await
}

/// The facts of a backup document before the destructive confirmation (UI-44,
/// DATA-10): the document's `format_version` and how many rides it lists. The
/// JS payload is `{ sourcePath }`; reading the facts writes nothing — a
/// document whose `format_version` is newer than this app knows is refused
/// non-retryably, naming the version, and the store is left untouched.
#[tauri::command]
pub async fn restore_preview(
    state: State<'_, AppState>,
    source_path: String,
) -> Result<RestorePreviewDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.restore_preview(&source_path)
    })
    .await
}

/// Backup the full store to the path the operator chose (BE-73, DATA-10).
/// The JS payload is `{ destinationPath }`; the save dialog is the existing
/// `pick_export_destination` with the core's suggested file name
/// `statsbiker-backup-YYYYMMDD-HHMMSS.json`. The write is atomic — a temp
/// file beside the target, then a rename — and answers the written state
/// (file name, size, ride count, full path as `place`); an empty path and an
/// unwritable destination are non-retryable `ErrorDto`s that leave no temp or
/// partial file. No screen is carded here (UI-44 is DSN-08-gated).
#[tauri::command]
pub async fn backup_store(
    state: State<'_, AppState>,
    destination_path: String,
) -> Result<BackupResultDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.backup_store(&destination_path)
    })
    .await
}

/// Restore a backup document into a fresh data directory (BE-73, DATA-10).
/// The JS payload is `{ sourcePath, confirmed }`; the open file dialog uses
/// the existing `pick_export_destination` pattern (the screen card UI-44 is
/// DSN-08-gated and not carded). Without `confirmed` the command refuses; a
/// document whose `format_version` is newer than this app knows is refused
/// non-retryably before any write; restoring into a live store that holds
/// rides is refused. A successful restore answers the restore report.
#[tauri::command]
pub async fn restore_backup(
    state: State<'_, AppState>,
    source_path: String,
    confirmed: bool,
) -> Result<RestoreResultDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.restore_backup(&source_path, confirmed)
    })
    .await
}

/// Read the schema block's facts (BE-70, PLT-09, DSN-08 item 7): the schema
/// version the store runs at, the newest migration run's from/to and instant,
/// the newest pre-migration backup with the ride count the backup file holds,
/// and whether a rollback is offered — with the reason when there is no
/// backup (the action is disabled and says why, never hidden). The JS payload
/// is `{}`. Read-only; a store the adapter cannot read is a non-retryable
/// `ErrorDto`. No screen is carded here (UI-43 is the DSN-08 surface).
#[tauri::command]
pub async fn schema_status(state: State<'_, AppState>) -> Result<SchemaStatusDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.schema_status()
    })
    .await
}

/// Roll the store back to its newest pre-migration backup (BE-70, PLT-09,
/// D-V4-13). The JS payload is `{ confirmed }`; without `confirmed` the
/// command refuses non-retryably and changes nothing (NFR-15), and without a
/// backup the store refuses with the reason. With `confirmed` the newest
/// backup file is put back over the database and the command answers the
/// schema version the store now runs at — the operator closes the app and
/// goes back to the older build (`docs/architecture/migrations.md` §5).
#[tauri::command]
pub async fn rollback_schema(
    state: State<'_, AppState>,
    confirmed: bool,
) -> Result<SchemaRollbackDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.rollback_schema(confirmed)
    })
    .await
}

/// The connection-log export preview (RC-09, A-BLE-6, BE-51): the newest
/// finalised ride that carries a connection log — its ride id, entry count and
/// the save dialog's suggested file name for `format` (`json` or `text`). The
/// JS payload is `{ format }`; the no-ride answer carries `rideId: null`,
/// `entryCount: 0` and `suggestedFileName: null` — the frozen `No ride logged
/// yet` state, not an error. An unknown format word answers a non-retryable
/// `ErrorDto`.
#[tauri::command]
pub async fn connection_log_preview(
    state: State<'_, AppState>,
    format: String,
) -> Result<ConnectionLogPreviewDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.connection_log_preview(&format)
    })
    .await
}

/// Write the stored connection log of `ride_id` to the path the athlete chose
/// in the save dialog (RC-09, A-BLE-6, BE-51). The JS payload is `{ rideId,
/// format, destinationPath }` (Tauri maps them to the snake-case parameters);
/// the save dialog is the existing `pick_export_destination`. The write is
/// atomic — a temp file beside the target, then a rename — and answers with
/// what was written (file name, size, entry count, full path as `place`); an
/// unknown ride, an empty path and an unwritable directory are non-retryable
/// `ErrorDto`s that leave no temp or partial file.
#[tauri::command]
pub async fn export_connection_log(
    state: State<'_, AppState>,
    ride_id: String,
    format: String,
    destination_path: String,
) -> Result<ConnectionLogExportDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.export_connection_log_to(&ride_id, &format, &destination_path)
    })
    .await
}

/// Open the native OS save dialog with `suggested_file_name` as its default
/// (DATA-05, Q32 = c, BE-38): returns the path the athlete chose, or `None`
/// when the dialog was cancelled — a cancelled dialog writes nothing and is
/// not an error. The command body exists only in the `shell` build
/// (`tauri-plugin-dialog`, registered by `run(context)`); the `sim` build has no
/// dialog command and the service takes the path directly.
#[cfg(feature = "shell")]
#[tauri::command]
pub async fn pick_export_destination<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    suggested_file_name: String,
) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        app.dialog()
            .file()
            .set_file_name(suggested_file_name)
            .blocking_save_file()
            .map(|path| path.to_string())
    })
    .await
    .unwrap_or(None)
}

/// Open the native OS open dialog for a backup document (UI-44, DATA-10): the
/// restore flow's source picker, filtered to the documented JSON documents.
/// Returns the path the operator chose, or `None` when the dialog was
/// cancelled — a cancelled dialog reads nothing and is not an error. The
/// command body exists only in the `shell` build (`tauri-plugin-dialog`,
/// registered by `run(context)`); the `sim` build has no dialog command and the
/// service takes the path directly.
#[cfg(feature = "shell")]
#[tauri::command]
pub async fn pick_backup_file<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        app.dialog()
            .file()
            .add_filter("StatsBiker backup", &["json"])
            .blocking_pick_file()
            .map(|path| path.to_string())
    })
    .await
    .unwrap_or(None)
}

/// Continue the ride a crash or kill left unfinished (DATA-01, BE-27): the
/// home banner's `Resume`. The JS payload is `{ rideId }` (Tauri maps it to
/// `ride_id`); the answer is the running snapshot of the same ride id.
#[tauri::command]
pub async fn resume_unfinished_ride(
    state: State<'_, AppState>,
    ride_id: String,
) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.resume_unfinished_ride(&ride_id)
    })
    .await
}

/// Finalise the ride a crash or kill left unfinished and let the next ride
/// start new (DATA-01, BE-27): the home banner's `Start fresh`. Answers with
/// the summary recomputed from the stored record.
#[tauri::command]
pub async fn start_fresh(state: State<'_, AppState>) -> Result<SummaryDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.start_fresh()
    })
    .await
}

#[tauri::command]
pub async fn save_settings(
    state: State<'_, AppState>,
    patch: SaveSettingsDto,
) -> Result<SaveSettingsAnswerDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.save_settings(&patch)
    })
    .await
}

/// The athlete settings read behind the minimal settings route (BE-40, RC-06,
/// UI-30, ANA-12): the stored FTP/start scale/mode/audio values, the athlete's
/// max HR with its source word and the five heart-rate bands derived from it
/// (empty when max HR is unset). The JS payload is empty `{}`.
#[tauri::command]
pub async fn athlete_settings(state: State<'_, AppState>) -> Result<AthleteSettingsDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.athlete_settings()
    })
    .await
}

/// Store the measured max HR typed or stepped on the settings screen (BE-40,
/// RC-06, UI-30): answers the rebuilt [`AthleteSettingsDto`]. The JS payload
/// is `{ request: { bpm } }` (the `SaveMaxHrDto` shape).
#[tauri::command]
pub async fn save_max_hr(
    state: State<'_, AppState>,
    request: SaveMaxHrDto,
) -> Result<AthleteSettingsDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.save_max_hr(&request)
    })
    .await
}

/// Estimate max HR from the athlete's age (`220 − age`, stored as
/// `estimated`, BE-40, RC-06, UI-30) and answer the rebuilt
/// [`AthleteSettingsDto`]. The JS payload is `{ request: { age } }` (the
/// `EstimateMaxHrDto` shape).
#[tauri::command]
pub async fn estimate_max_hr(
    state: State<'_, AppState>,
    request: EstimateMaxHrDto,
) -> Result<AthleteSettingsDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.estimate_max_hr(&request)
    })
    .await
}

/// Store the athlete's own display name typed on the settings screen
/// (operator request 2026-12-20) and answer the rebuilt
/// [`AthleteSettingsDto`]. The JS payload is `{ request: { name } }` (the
/// `SaveAthleteNameDto` shape); the empty name clears it.
#[tauri::command]
pub async fn save_athlete_name(
    state: State<'_, AppState>,
    request: SaveAthleteNameDto,
) -> Result<AthleteSettingsDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.save_athlete_name(&request)
    })
    .await
}

/// The stored retention settings (DATA-09, RC-07, Q29 = a, BE-42; UI-31):
/// the durable policy word and its consequence preview in one read. The JS
/// payload is empty `{}`; reading writes nothing and deletes nothing (NFR-15).
#[tauri::command]
pub async fn retention_state(state: State<'_, AppState>) -> Result<RetentionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.retention_state()
    })
    .await
}

/// The consequence count for one retention policy (DATA-09, RC-07, Q29 = a,
/// BE-42; UI-31): a count only, never bytes, and it deletes nothing (NFR-15).
/// The JS payload is `{ policy }` (the RC-07 `RetentionPolicyDto` word).
#[tauri::command]
pub async fn retention_preview(
    state: State<'_, AppState>,
    policy: RetentionPolicyDto,
) -> Result<RetentionPreviewDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.retention_preview(policy)
    })
    .await
}

/// Persist the chosen retention policy (DATA-09, RC-07, Q29 = a, BE-42;
/// UI-31 `Apply retention`) and answer the stored state. A setting, not an
/// action: writing a policy deletes nothing (NFR-15). The JS payload is
/// `{ policy }`.
#[tauri::command]
pub async fn save_retention_policy(
    state: State<'_, AppState>,
    policy: RetentionPolicyDto,
) -> Result<RetentionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.save_retention_policy(policy)
    })
    .await
}

/// Delete one ride after the explicit confirmation (DATA-09, RC-07, Q29 = a,
/// Q30 = a, BE-42; UI-25, UI-27; SYNC-13, Q48 = c, issue 417): the store
/// writes the `athlete` tombstone and removes the ride's rows in one
/// transaction. The JS payload is `{ rideId, confirmed, remote? }`; `remote`
/// is the list of destinations the athlete asked to delete the uploaded copy
/// at (`["intervals"]`), default/omitted = the local delete only, which makes
/// **zero** remote calls. Without `confirmed: true` the command refuses and
/// nothing changes. The answer never carries an export file.
#[tauri::command]
pub async fn delete_ride(
    state: State<'_, AppState>,
    ride_id: String,
    confirmed: bool,
    remote: Option<Vec<String>>,
) -> Result<DeleteRideResultDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        let remote = remote.unwrap_or_default();
        if remote.is_empty() {
            shell.delete_ride(&ride_id, confirmed)
        } else {
            shell.delete_ride_with_remote(&ride_id, confirmed, &remote)
        }
    })
    .await
}

/// Delete the selected rides after the explicit confirmation (DATA-09,
/// SYNC-13, issue 419; UI-26 batch `Delete N…`): one command for the whole
/// selection — the core loops over the ids and applies the #417 delete path
/// per ride (requested remote deletes first, then the local tombstone, one
/// audit row per remote delete attempt with actor `manual`). The JS payload is
/// `{ rideIds, confirmed, remote? }`; `remote` is the list of destinations the
/// athlete asked to delete the uploaded copy at (`["intervals"]`),
/// default/omitted = the local delete only, which makes **zero** remote calls.
/// Without `confirmed: true` the command refuses and nothing changes. One
/// failing ride is a `failed` entry of the answer and never aborts the other
/// rides; the answer never carries an export file.
#[tauri::command]
pub async fn delete_rides(
    state: State<'_, AppState>,
    ride_ids: Vec<String>,
    confirmed: bool,
    remote: Option<Vec<String>>,
) -> Result<BatchDeleteResultDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        let remote = remote.unwrap_or_default();
        shell.delete_rides(&ride_ids, confirmed, &remote)
    })
    .await
}

/// Delete every ride the store's own retention eligibility query names for
/// `policy` (DATA-09, Q29 = a, Q30 = a, BE-42; UI-31 `Delete old rides…`),
/// through the explicit confirmed path with `DeletionReason::Retention`. The
/// JS payload is `{ policy, confirmed }`; without `confirmed: true` the
/// command refuses and nothing changes. Answers one tombstone per deleted
/// ride, oldest first, and never carries an export file.
#[tauri::command]
pub async fn delete_expired_rides(
    state: State<'_, AppState>,
    policy: RetentionPolicyDto,
    confirmed: bool,
) -> Result<Vec<DeleteRideResultDto>, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.delete_expired_rides(policy, confirmed)
    })
    .await
}

/// The detected duplicate candidate pairs (DATA-07, RC-07, Q36 = b, BE-41).
/// No v0.2 screen calls this — the duplicate dialog is deferred to v0.4 —
/// and nothing is written. The JS payload is empty `{}`.
#[tauri::command]
pub async fn duplicate_candidates(
    state: State<'_, AppState>,
) -> Result<Vec<DuplicateCandidateDto>, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.duplicate_candidates()
    })
    .await
}

/// Merge one duplicate ride into its primary (DATA-07, RC-07, Q36 = b,
/// BE-41): one insert-only `ride_merges` row, neither raw log touched. The JS
/// payload is `{ request }` (the `MergeRidesDto` shape: `primaryRideId`,
/// `duplicateRideId`).
#[tauri::command]
pub async fn merge_rides(
    state: State<'_, AppState>,
    request: MergeRidesDto,
) -> Result<MergeResultDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.merge_rides(&request)
    })
    .await
}

/// Confirm a new base FTP at any point of a session (WKT-16, NFR-33, BE-26):
/// persisted at once, applied to every `% FTP` target from the next segment
/// boundary while a ride runs. The JS payload is `{ ftpW }` (Tauri maps it to
/// `ftp_w`); the answer is the session snapshot of the state the shell is in.
#[tauri::command]
pub async fn set_ftp(state: State<'_, AppState>, ftp_w: u16) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.set_ftp(ftp_w)
    })
    .await
}

/// Store and apply one metric's ordered source priority (DEV-04, BE-16).
#[tauri::command]
pub async fn set_source_priority(
    state: State<'_, AppState>,
    metric: String,
    order: Vec<String>,
) -> Result<SessionStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.set_source_priority(&metric, &order)
    })
    .await
}

/// Assign a role to a registered device (DEV-04, BE-16).
#[tauri::command]
pub async fn set_device_role(
    state: State<'_, AppState>,
    device_id: String,
    role: String,
) -> Result<Vec<sb_ipc::DeviceLineDto>, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.set_device_role(&device_id, &role)
    })
    .await
}

// --- Sync surface (BE-62, RC-11, SYNC-01/02/06/07/09) ----------------------

/// The destination's sync status (BE-62, SYNC-07, SYNC-09): aggregate state
/// word, last upload instant, queue rows, the credential record
/// (`saved`/`lastFour`/`state` — never the key) and the four switches. Takes
/// no arguments (`sync_status {}`).
#[tauri::command]
pub async fn sync_status(state: State<'_, AppState>) -> Result<SyncStatusDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.sync_status()
    })
    .await
}

/// Write one of the destination's four switches (BE-62, SYNC-16). The JS
/// payload is `{ kind, enabled }`; `kind` is `metadata`, `plannedWorkouts`,
/// `templateLibrary` or `rideUpload` and the answer is the four stored rows.
/// An unknown kind is refused non-retryably.
#[tauri::command]
pub async fn set_sync_switch(
    state: State<'_, AppState>,
    kind: String,
    enabled: bool,
) -> Result<SyncSwitchesDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.set_sync_switch(&kind, enabled)
    })
    .await
}

/// Opt one field of a destination's field mapping in or out (UI-48, SYNC-12,
/// BE-81). The JS payload is `{ destination, field, enabled }`:
/// `destination` is `strava` (or `intervals`), `field` is `name`,
/// `description`, `privacy` or `sportType`; an unknown word is refused
/// non-retryably and writes nothing. The answer is the stored mapping after
/// commit — the four fields with their source values and opt-outs and the
/// `3 of 4` count.
#[tauri::command]
pub async fn set_field_mapping(
    state: State<'_, AppState>,
    destination: String,
    field: String,
    enabled: bool,
) -> Result<FieldMappingDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.set_field_mapping(&destination, &field, enabled)
    })
    .await
}

/// Save or rotate `destination`'s key (BE-62, SYNC-09, #455). The JS payload
/// is `{ destination, apiKey }` (Tauri maps `apiKey` to `api_key`);
/// `destination` is required — `intervals`, `strava` or `garmin` — and an
/// unknown word is refused non-retryably. The key is input only and never
/// returned, logged or stored in SQLite. The answer is the freshly read sync
/// status (`saved`/`lastFour`/`state`); with no keystore the call is refused
/// non-retryably and saves nothing.
#[tauri::command]
pub async fn set_credential(
    state: State<'_, AppState>,
    destination: String,
    api_key: String,
) -> Result<SyncStatusDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.set_credential(&destination, &api_key)
    })
    .await
}

/// Write the athlete-value direction of the Intervals.icu destination (UI-49,
/// SYNC-15; BE-84). The JS payload is `{ direction }` — the ATHLETE VALUES
/// control's words `off`, `download` (`intervals → local`, the default when
/// enabled) or `twoWay`; an unknown word is refused non-retryably and writes
/// nothing. The answer is the athlete-value state read after the write: the
/// stored direction, the `metadata` switch, the stored FTP, the athlete record,
/// the proposal on the table and the conflict statement. Nothing is requested
/// and turning the direction off deletes nothing.
#[tauri::command]
pub async fn set_athlete_value_direction(
    state: State<'_, AppState>,
    direction: String,
) -> Result<AthleteValuesDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.set_athlete_value_direction(&direction)?;
        shell.athlete_values()
    })
    .await
}

/// Accept the athlete-value proposal on the table (UI-49, SYNC-15, NFR-45;
/// BE-84): an ordinary confirmed FTP write through WKT-16's path — the stored
/// FTP becomes the proposed value, the athlete record names `intervals` and the
/// fetch instant, the proposal is cleared and a running ride applies the value
/// from the next segment boundary. Takes no arguments
/// (`accept_athlete_value_proposal {}`); the answer is the athlete-value state
/// after the write. A refused accept (no proposal, a declined one, a value out
/// of the WKT-16 range) changes nothing and leaves the stored FTP as it was.
#[tauri::command]
pub async fn accept_athlete_value_proposal(
    state: State<'_, AppState>,
) -> Result<AthleteValuesDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.accept_athlete_value_proposal()?;
        shell.athlete_values()
    })
    .await
}

/// Decline the athlete-value proposal on the table (UI-49, SYNC-15; BE-84):
/// the stored FTP, the athlete record and the direction are untouched and the
/// same remote value is not offered again. Takes no arguments
/// (`decline_athlete_value_proposal {}`); the answer is the athlete-value state
/// after the decline (`proposal: null`).
#[tauri::command]
pub async fn decline_athlete_value_proposal(
    state: State<'_, AppState>,
) -> Result<AthleteValuesDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.decline_athlete_value_proposal()?;
        shell.athlete_values()
    })
    .await
}

/// One athlete-value run of the Intervals.icu destination (UI-49, SYNC-15;
/// BE-84): the documented athlete read behind the direction and the
/// `metadata` switch. A remote FTP arrives as a proposal and the stored FTP is
/// never written by this call. Takes no arguments (`sync_athlete_values {}`);
/// the answer carries the run's outcome word, the redacted reason (never a key)
/// and the athlete-value state read right after the run.
#[tauri::command]
pub async fn sync_athlete_values(
    state: State<'_, AppState>,
) -> Result<AthleteValueRunDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        let report = shell.sync_athlete_values()?;
        let values = shell.athlete_values()?;
        Ok(athlete_value_run_dto(&report, values))
    })
    .await
}

/// Probe `destination` with its stored key (Operator finding V17-3,
/// 2026-12-25; #455): the lightweight authenticated read the sync screen makes
/// right after a key was saved — no ride uploaded, no state written except the
/// `rejected` credential word on a 401/403. The JS payload is `{ destination }`
/// (`intervals`, `strava` or `garmin`, required); the answer carries the status
/// after the probe, the outcome word (`accepted`, `rejected`, `failed`), the
/// HTTP status and the redacted reason — never the key.
#[tauri::command]
pub async fn probe_credential(
    state: State<'_, AppState>,
    destination: String,
) -> Result<SyncProbeDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.probe_credential(&destination)
    })
    .await
}

/// Disconnect one sync destination (Q42 = a, SYNC-16; #455): delete that
/// destination's stored key, clear its credential record and return its four
/// switches to off. Every other destination, the queue and every ride stay;
/// nothing is deleted locally or remotely. The JS payload is `{ destination }`
/// (`intervals`, `strava` or `garmin`, required); the answer is the status
/// after, with that destination's `credential.state: none` and its switches
/// off.
#[tauri::command]
pub async fn disconnect(
    state: State<'_, AppState>,
    destination: String,
) -> Result<SyncStatusDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.disconnect(&destination)
    })
    .await
}

/// Attempt every queued ride of the destination now (BE-62, SYNC-06),
/// regardless of its wait, with actor `manual` on the audit rows. Takes no
/// arguments (`sync_now {}`); the answer is the status after the run.
#[tauri::command]
pub async fn sync_now(state: State<'_, AppState>) -> Result<SyncStatusDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.sync_now()
    })
    .await
}

/// Queue or repair the selected rides (SYNC-08 §6, issue 419; UI-26 batch
/// `Sync N`): one command for the whole selection — the core queues the
/// `localOnly` rides, resets the backoff of the `failed` rides, leaves pending
/// ones alone, skips `synced`/`conflict`/`merged`/`notFound` with their
/// reason word and stops with `switchOff`/`authRejected` when nothing may be
/// queued. Nothing is uploaded in the call; the runner loads the due rows.
/// The JS payload is `{ rideIds }` (Tauri maps it to `ride_ids`); the answer
/// is the batch result.
#[tauri::command]
pub async fn sync_rides(
    state: State<'_, AppState>,
    ride_ids: Vec<String>,
) -> Result<SyncRidesResultDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.sync_rides(&ride_ids)
    })
    .await
}

/// Manual re-sync and repair of one ride at the destination (BE-64, SYNC-08):
/// reset the backoff, queue a never-uploaded ride, audit with actor `manual`
/// and attempt the upload at once. The JS payload is `{ rideId }` (Tauri maps
/// it to `ride_id`); the answer is the status after the repair.
#[tauri::command]
pub async fn repair_ride(
    state: State<'_, AppState>,
    ride_id: String,
) -> Result<SyncStatusDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.repair_ride(&ride_id)
    })
    .await
}

/// Read the append-only sync audit log (BE-62, SYNC-07). The JS payload is
/// `{ rideId }` (Tauri maps it to `ride_id`): `null` for every row, a ride id
/// for that ride's rows only. The answer carries the entries and the log's
/// total count; a key never appears.
#[tauri::command]
pub async fn sync_audit(
    state: State<'_, AppState>,
    ride_id: Option<String>,
) -> Result<SyncAuditDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.sync_audit(ride_id)
    })
    .await
}

/// The sync audit log export preview (UI-39, SYNC-07): the rows an
/// `Export log` would write for `ride_id` (`None` for the whole log), their
/// count and the save dialog's suggested file name. The JS payload is
/// `{ rideId }`; `entryCount: 0` with `suggestedFileName: null` is the
/// empty-log shape — no export is offered.
#[tauri::command]
pub async fn sync_audit_preview(
    state: State<'_, AppState>,
    ride_id: Option<String>,
) -> Result<SyncAuditPreviewDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.sync_audit_preview(ride_id)
    })
    .await
}

/// Write the sync audit log (the whole log or `ride_id`'s rows) as plain text
/// to the path the athlete chose in the save dialog (UI-39, SYNC-07). The JS
/// payload is `{ rideId, destinationPath }` (Tauri maps them to the snake-case
/// parameters); the save dialog is the existing `pick_export_destination`.
/// The write is atomic — a temp file beside the target, then a rename — and
/// answers the written state (file name, size, row count, full path). An
/// empty path, an unknown ride id and an unwritable directory are
/// non-retryable `ErrorDto`s that leave no temp or partial file.
#[tauri::command]
pub async fn export_sync_audit(
    state: State<'_, AppState>,
    ride_id: Option<String>,
    destination_path: String,
) -> Result<SyncAuditExportDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.export_sync_audit_to(ride_id, &destination_path)
    })
    .await
}

/// Read one ride's conflict record (BE-66, SYNC-05): the reason word, the
/// differing fields (`field`, `localValue`, `remoteValue`) and the detection
/// instant. The JS payload is `{ rideId }` (Tauri maps it to `ride_id`); a
/// ride with no conflict record is a non-retryable `ErrorDto`.
#[tauri::command]
pub async fn sync_conflict(
    state: State<'_, AppState>,
    ride_id: String,
) -> Result<SyncConflictDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.sync_conflict(&ride_id)
    })
    .await
}

/// Close an open conflict with the athlete's choice (BE-66, SYNC-05). The JS
/// payload is `{ rideId, choice }` (Tauri maps `rideId` to `ride_id`):
/// `choice` is `keepLocal`, `keepRemoteMetadata` or `detach`. The answer is
/// the freshly read sync status; a closed or missing conflict and an unknown
/// choice word are non-retryable `ErrorDto`s that write nothing.
#[tauri::command]
pub async fn resolve_conflict(
    state: State<'_, AppState>,
    ride_id: String,
    choice: String,
) -> Result<SyncStatusDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.resolve_conflict(&ride_id, &choice)
    })
    .await
}

/// How many finalised rides carry no sync state for the destination yet
/// (Q50 = c): the N of UI-37's switch-on prompt `Upload the N earlier
/// rides?`. Takes no arguments (`sync_earlier_count {}`); read-only.
#[tauri::command]
pub async fn sync_earlier_count(state: State<'_, AppState>) -> Result<u32, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.sync_earlier_count()
    })
    .await
}

/// Apply the athlete's answer to the switch-on prompt (Q50 = c). The JS
/// payload is `{ answer }`: `upload` queues every earlier ride oldest first
/// and wakes the runner; `keepLocal` queues nothing. An unknown answer word
/// is refused non-retryably. Answers the status after.
#[tauri::command]
pub async fn enqueue_earlier_rides(
    state: State<'_, AppState>,
    answer: String,
) -> Result<SyncStatusDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.enqueue_earlier_rides(&answer)
    })
    .await
}

/// The local diagnostics read (BE-78, PLT-10, PLT-12, DSN-09): build version,
/// schema version, storage health, the four-row capability matrix, the
/// connection-log entry and the sync summary while a destination is
/// configured. Takes no arguments (`diagnostics {}`); read-only, and nothing
/// is uploaded.
#[tauri::command]
pub async fn diagnostics(state: State<'_, AppState>) -> Result<DiagnosticsDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.diagnostics()
    })
    .await
}

/// Write the diagnostics report as JSON or plain text to the path the
/// operator chose in the save dialog (BE-78, PLT-10, DEV-10). The JS payload
/// is `{ format, destinationPath }` (Tauri maps them to the snake-case
/// parameters); the dialog is the existing `pick_export_destination`. Both
/// formats carry the same entries; the write is atomic; an unknown format,
/// an empty path and an unwritable directory are non-retryable `ErrorDto`s
/// that leave no temp or partial file. Nothing is uploaded.
#[tauri::command]
pub async fn export_diagnostics(
    state: State<'_, AppState>,
    format: String,
    destination_path: String,
) -> Result<DiagnosticsReportDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.export_diagnostics(&format, &destination_path)
    })
    .await
}

/// The error-report read (PLT-25, DSN-09 Error reports screen): the
/// error-report directory's reports, newest first, at most ten and at most
/// 256 KB of text. Takes no arguments (`error_reports {}`); read-only, and
/// nothing is uploaded. Reads the directory port directly, so the screen
/// opens while `Startup::Failed` (the store could not open).
#[tauri::command]
pub async fn error_reports(
    state: State<'_, ErrorReportsState>,
) -> Result<ErrorReportsDto, ErrorDto> {
    let reports = state.inner().clone();
    run_blocking(move || reports.read()).await
}

/// Delete every error report on the explicit operator action
/// (`clear_error_reports {}`, PLT-25, DSN-09) and answer the list after the
/// delete (an empty list). Takes no arguments; nothing is uploaded. Works
/// while the store failed to start, like [`error_reports`].
#[tauri::command]
pub async fn clear_error_reports(
    state: State<'_, ErrorReportsState>,
) -> Result<ErrorReportsDto, ErrorDto> {
    let reports = state.inner().clone();
    run_blocking(move || reports.clear()).await
}

/// Export one error report (or all of them as one text file) to the path the
/// operator chose in the save dialog (PLT-25, DSN-09). The JS payload is
/// `{ reportFileName, destinationPath }`; `reportFileName` absent or null
/// exports every report. The answer is the written state (`format: "text"`),
/// rendered like the diagnostics export's written line. Nothing is uploaded.
#[tauri::command]
pub async fn export_error_reports(
    state: State<'_, ErrorReportsState>,
    report_file_name: Option<String>,
    destination_path: String,
) -> Result<DiagnosticsReportDto, ErrorDto> {
    let reports = state.inner().clone();
    run_blocking(move || reports.export(report_file_name.as_deref(), &destination_path)).await
}

/// Record one failed app-shell start as an error report (PLT-25, DSN-09): the
/// JS payload is `{ failure: BootFailureDto }` — the error message, the action
/// (the start read that did not answer or failed), the route, the version, the
/// failure time and the boot phase trail. The core writes one
/// `start-error-<epoch>.txt` into the error-report directory under the same
/// ten-file / 256 KB cap as every other report, so the Error reports screen
/// and the diagnostics export carry it. Nothing is uploaded and no report
/// carries a credential or ride data; the write does not wait for the store,
/// like [`error_reports`].
#[tauri::command]
pub async fn record_boot_failure(
    state: State<'_, ErrorReportsState>,
    failure: BootFailureDto,
) -> Result<(), ErrorDto> {
    let reports = state.inner().clone();
    run_blocking(move || reports.record_boot_failure(&failure)).await
}

/// The setup screen read (BE-79, RC-13, PLT-21, §8.11, Q47 = a): the
/// first-run flag, the permission rows the platform probe reports — none on
/// the Linux laptop — and the athlete block with its defaults visible. Takes
/// no arguments (`setup_state {}`); read-only and raises no OS dialog.
#[tauri::command]
pub async fn setup_state(state: State<'_, AppState>) -> Result<SetupDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.setup_state()
    })
    .await
}

/// Ask the platform for one permission row (BE-79, RC-13, PLT-21). The JS
/// payload is `{ row }` (one of the five PLT-21 row words); the answer is the
/// rebuilt `SetupDto`. On a platform with no dialog (the Linux laptop) the
/// rows do not change and the state the platform reports comes back; an
/// unknown row word is a non-retryable `ErrorDto`.
#[tauri::command]
pub async fn ask_permission(state: State<'_, AppState>, row: String) -> Result<SetupDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.ask_permission(&row)
    })
    .await
}

/// Open this app's OS settings screen for one permission row (BE-94, UI-51,
/// PLT-21, §8.11): the route a denied setup row offers beside `Retry`. The JS
/// payload is `{ row }` (one of the five PLT-21 row words); the answer is the
/// rebuilt `SetupDto`, re-read after the route was opened. An unknown row word
/// and a platform with no such route (the Linux laptop, Q47 = a) are
/// non-retryable `ErrorDto`s.
#[tauri::command]
pub async fn open_permission_settings(
    state: State<'_, AppState>,
    row: String,
) -> Result<SetupDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.open_permission_settings(&row)
    })
    .await
}

/// Finish the first-run setup (BE-79, RC-13, PLT-21): validate the athlete
/// values through the settings rules, write them through the settings paths
/// and mark the first run done, answering the rebuilt `SetupDto` with
/// `firstRun: false`. The JS payload is `{ ftpW, maxHrBpm, maxHrSource }`
/// (Tauri maps them to the snake-case parameters); `maxHrSource` is
/// `"measured"`, `"estimated"` or `null` together with `maxHrBpm` null. An
/// invalid FTP or max HR is a non-retryable `ErrorDto` that changes nothing.
#[tauri::command]
pub async fn complete_setup(
    state: State<'_, AppState>,
    ftp_w: u16,
    max_hr_bpm: Option<u8>,
    max_hr_source: Option<String>,
) -> Result<SetupDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.complete_setup(ftp_w, max_hr_bpm, max_hr_source.as_deref())
    })
    .await
}

/// Keep the display awake while the workout screen is visible (BE-101,
/// PLT-22, D-APK-12 (4)): the JS payload is `{ awake }`. On the Android phone
/// the shell's bridge sets or clears `FLAG_KEEP_SCREEN_ON` on the running
/// activity's window; on the Linux laptop the desktop session's D-Bus
/// inhibition holds the display awake (issue 659: `org.freedesktop.ScreenSaver`,
/// then `org.gnome.SessionManager`), and every other desktop target changes
/// nothing. No DTO: the answer is `()`. `async`
/// behind `run_blocking` like `stop_scan`; the call holds no shell state and
/// never waits on a device.
#[tauri::command]
pub async fn set_screen_awake(state: State<'_, AppState>, awake: bool) -> Result<(), ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.set_screen_awake(awake);
        Ok(())
    })
    .await
}

/// Leave the app from the root route (issue 437): the Android system back
/// press on `home` — the one route of the table with no back edge — finishes
/// the running activity on the phone (the system's own root back) instead of
/// the press being swallowed. No payload and no DTO: the answer is `()`.
/// `async` behind `run_blocking` like `set_screen_awake`; the call holds no
/// shell state and never waits on a device. A platform with no Android system
/// back (the laptop) refuses with a non-retryable `ErrorDto` — the laptop has
/// no system back key that would ever ask.
#[tauri::command]
pub async fn leave_app(state: State<'_, AppState>) -> Result<(), ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        if shell.leave_app() {
            Ok(())
        } else {
            Err(ErrorDto {
                reason: None,
                copy_key: None,
                message: "this platform has no Android system back to leave from".to_owned(),
                retryable: false,
            })
        }
    })
    .await
}

/// Toggle OS fullscreen on the desktop window (issue 658): the laptop ride
/// screen's fullscreen button; the JS payload is `{ fullscreen }` (Tauri maps
/// it to the `fullscreen` parameter) and `window` is the calling webview window
/// Tauri injects. No DTO: the answer is `()` when the window accepted the state
/// change. The shell owns no window — the calling window arrives as the
/// `sb_ports::FullscreenPort` seam (`crate::window::TauriWindow`, Tauri's own
/// `WebviewWindow::set_fullscreen`), so host tests drive the same shell method
/// over a double. A platform with no desktop window (the Android phone) has
/// nothing to toggle and refuses with a non-retryable `ErrorDto`, the way
/// `leave_app` does; the phone never calls it. `async` behind `run_blocking`
/// like `set_screen_awake`; the call holds no shell state and never waits on a
/// device.
#[tauri::command]
pub async fn set_fullscreen<R: tauri::Runtime>(
    state: State<'_, AppState>,
    window: tauri::WebviewWindow<R>,
    fullscreen: bool,
) -> Result<(), ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        let window = crate::window::TauriWindow::new(window);
        if shell.set_fullscreen(&window, fullscreen) {
            Ok(())
        } else {
            Err(ErrorDto {
                reason: None,
                copy_key: None,
                message: "this platform has no desktop window to go fullscreen".to_owned(),
                retryable: false,
            })
        }
    })
    .await
}

/// The LAN cluster state (Cluster-Sync-MVP, plan §5.5/§5.6): this device, the
/// discovered peers, the trust list, the refused rows and the pairing window.
/// The answer is the full `ClusterStateDto`, never a delta, and the work runs
/// on the blocking pool and off the session lane (PLT-05).
#[tauri::command]
pub async fn cluster_state(state: State<'_, AppState>) -> Result<ClusterStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.cluster_state()
    })
    .await
}

/// Re-arm the discovery look at once (`cluster_scan`): the cluster page
/// mounted or its Retry was pressed, so the look starts again now instead of
/// waiting for the core's background interval (issue 509). The JS payload is
/// empty; the answer is the full `ClusterStateDto`.
#[tauri::command]
pub async fn cluster_scan(state: State<'_, AppState>) -> Result<ClusterStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.cluster_scan()
    })
    .await
}

/// Open the admitting side's pairing session (`cluster_start_pairing`, CLU-02):
/// six-digit code, valid 120 s, rolling every 30 s. The JS payload is empty.
#[tauri::command]
pub async fn cluster_start_pairing(
    state: State<'_, AppState>,
) -> Result<ClusterStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.cluster_start_pairing()
    })
    .await
}

/// Close the running pairing session (`cluster_cancel_pairing`): the answered
/// state carries `pairing: null`. The JS payload is empty.
#[tauri::command]
pub async fn cluster_cancel_pairing(
    state: State<'_, AppState>,
) -> Result<ClusterStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.cluster_cancel_pairing()
    })
    .await
}

/// Redeem the six-digit code shown on the other device
/// (`cluster_pair_with_code`). The JS payload is `{ deviceId, code }` (Tauri
/// maps it to the snake-case parameters). A wrong code is a state (the running
/// session stays, the attempt budget drops), a malformed code or an unknown
/// device is a non-retryable `ErrorDto`.
#[tauri::command]
pub async fn cluster_pair_with_code(
    state: State<'_, AppState>,
    device_id: String,
    code: String,
) -> Result<ClusterStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.cluster_pair_with_code(&device_id, &code)
    })
    .await
}

/// Rejoin a paired device without a code (`cluster_connect`). The JS payload
/// is `{ deviceId }`.
#[tauri::command]
pub async fn cluster_connect(
    state: State<'_, AppState>,
    device_id: String,
) -> Result<ClusterStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.cluster_connect(&device_id)
    })
    .await
}

/// Close the trusted link to a paired device, keeping the trust row
/// (`cluster_disconnect`). The JS payload is `{ deviceId }`.
#[tauri::command]
pub async fn cluster_disconnect(
    state: State<'_, AppState>,
    device_id: String,
) -> Result<ClusterStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.cluster_disconnect(&device_id)
    })
    .await
}

/// Remove a device from the trust list (`cluster_unpair`, CLU-02, PLT-08): the
/// open link is refused and closed at once, the other device keeps its own
/// store (never a remote wipe). The JS payload is `{ deviceId }`.
#[tauri::command]
pub async fn cluster_unpair(
    state: State<'_, AppState>,
    device_id: String,
) -> Result<ClusterStateDto, ErrorDto> {
    let startup = state.0.clone();
    run_blocking(move || {
        let shell = startup.shell(STARTUP_WAIT)?;
        shell.cluster_unpair(&device_id)
    })
    .await
}

/// Build the state the app is started with synchronously (`shell` feature
/// tests); `main` uses [`crate::startup::Startup::open_bounded`] instead.
pub fn state(data_dir: std::path::PathBuf) -> Result<AppState, String> {
    let shell = Shell::open(data_dir).map_err(|error| error.message)?;
    shell.start_remembered_devices();
    Ok(AppState(Startup::Ready(shell)))
}
