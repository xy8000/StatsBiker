//! Tauri commands (feature `shell`).
//!
//! Thin by construction: a command parses an argument, calls one method of the
//! service layer ([`crate::Shell`]) and returns a DTO from `sb-ipc`. No domain
//! rule, no arithmetic and no copy lives here, and no adapter is named here —
//! the composition root did that. Errors leave as `ErrorDto` (`retryable` from
//! `AppError`), which is the shape `ui/src/ipc.ts` already normalises.
//!
//! The whole flow is implemented and tested in `service.rs` and
//! `tests/flow_commands.rs` without this module (no webview), so these
//! forwarders hold no behaviour of their own.

use sb_ipc::{
    AthleteSettingsDto, CapabilitiesDto, ConnectionLogExportDto, ConnectionLogPreviewDto,
    DeleteRideResultDto, DeviceReadingsDto, DevicesDto, DuplicateCandidateDto, ErrorDto,
    EstimateMaxHrDto, ExportFormatDto, ExportPreviewDto, ExportResultDto, HistoryDto,
    HistoryQueryDto, HomeDto, MergeResultDto, MergeRidesDto, PreRideDto, RetentionPolicyDto,
    RetentionPreviewDto, RetentionStateDto, SaveAthleteNameDto, SaveMaxHrDto, SaveSettingsDto,
    ScanResultDto, SessionStateDto, SummaryDto, WorkoutLibraryDto,
};
use tauri::State;

use crate::service::Shell;

/// The runtime the app was started with, held for the process lifetime. The
/// tick thread stops and joins when the shell drops (app exit) or on an
/// explicit [`Shell::shutdown`].
pub struct AppState(pub Shell);

#[tauri::command]
pub fn capabilities(state: State<'_, AppState>) -> CapabilitiesDto {
    let host = state.0.host_capabilities();
    CapabilitiesDto {
        ble: host.ble,
        ant: host.ant,
        platform: std::env::consts::OS.to_owned(),
    }
}

/// Scan for nearby devices (BE-48, DEV-01): the Pair surface's manual scan.
/// It lists every advertised peripheral with its kind and paired state and
/// connects nothing; a scan that finds nothing answers an empty list. The JS
/// payload is `{ timeoutMs }` (Tauri maps it to `timeout_ms`).
///
/// `async` behind `spawn_blocking` (ISSUE-247): a synchronous command runs on
/// the Tauri main thread, which would freeze the whole window for the scan
/// window. The service drops the shell lock while the radio waits, so every
/// other command answers meanwhile.
#[tauri::command]
pub async fn scan_devices(
    state: State<'_, AppState>,
    timeout_ms: u64,
) -> Result<ScanResultDto, ErrorDto> {
    let shell = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || shell.scan_devices(timeout_ms))
        .await
        .unwrap_or_else(|_| {
            Err(ErrorDto {
                message: "the device scan task did not finish".to_owned(),
                retryable: true,
            })
        })
}

/// Stop the scan that is running (`Stop scan`, ISSUE-235): sets the cancel
/// handle the waiting `scan_devices` call observes and returns at once — it
/// never waits for the scan or takes the shell lock. The pending
/// `scan_devices` answers with the devices seen so far.
#[tauri::command]
pub fn stop_scan(state: State<'_, AppState>) {
    state.0.stop_scan();
}

/// Pair the device the operator picked (BE-48, DEV-01, DEV-02): connects the
/// named device, requests control only for a trainer with a Control Point and
/// answers the rebuilt [`DevicesDto`]. The JS payload is `{ deviceId }` (Tauri
/// maps it to `device_id`); an unknown id is a non-retryable `ErrorDto`.
///
/// `async` behind `spawn_blocking` (ISSUE-247, ISSUE-272): a synchronous
/// command runs on the Tauri main thread, which freezes the whole window for
/// the connect. The service still holds the shell lock for the connect (the
/// Pair surface sends no other command in that phase); the screen's progress
/// line, spinner and disabled button are pure DOM/CSS and run on the released
/// main thread. Everything else that takes the shell lock is documented in
/// `device_pairing_service.rs` as the known follow-up.
#[tauri::command]
pub async fn pair_device(
    state: State<'_, AppState>,
    device_id: String,
) -> Result<DevicesDto, ErrorDto> {
    let shell = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || shell.pair_device(&device_id))
        .await
        .unwrap_or_else(|_| {
            Err(ErrorDto {
                message: "the device pairing task did not finish".to_owned(),
                retryable: true,
            })
        })
}

/// Forget a paired device (BE-49, DEV-11): disconnects it first when it is
/// connected, removes it from the registry, from every metric's source
/// priority and from the remembered store, and answers the rebuilt
/// [`DevicesDto`]. The JS payload is `{ deviceId }` (Tauri maps it to
/// `device_id`); an unknown id is a non-retryable `ErrorDto`.
#[tauri::command]
pub fn forget_device(
    state: State<'_, AppState>,
    device_id: String,
) -> Result<DevicesDto, ErrorDto> {
    state.0.forget_device(&device_id)
}

/// The devices read (BE-50, DEV-04, A-BLE-5): one rebuilt [`DevicesDto`] of
/// the whole device surface — probe answer, registry rows, the four fixed
/// priority rows and the four resolved-source rows. Takes no arguments
/// (`devices_state {}`); the screen keeps no device state of its own.
#[tauri::command]
pub fn devices_state(state: State<'_, AppState>) -> DevicesDto {
    state.0.devices_state()
}

/// The device surface's live readings (Issue #238, E1–E6): one rebuilt
/// [`DeviceReadingsDto`] — per device the values it delivers, the five value
/// types with the device that resolves each and the ERG-regulates key. Takes
/// no arguments (`device_readings {}`); it drains the port's pending samples
/// into the host's readings cache, so it is a read of its own beside the pure
/// `devices_state`.
#[tauri::command]
pub fn device_readings(state: State<'_, AppState>) -> DeviceReadingsDto {
    state.0.device_readings()
}

#[tauri::command]
pub fn home_state(state: State<'_, AppState>) -> Result<HomeDto, ErrorDto> {
    state.0.home_state()
}

#[tauri::command]
pub fn workout_library(state: State<'_, AppState>) -> Result<WorkoutLibraryDto, ErrorDto> {
    state.0.workout_library()
}

#[tauri::command]
pub fn choose_workout(
    state: State<'_, AppState>,
    workout_id: String,
) -> Result<PreRideDto, ErrorDto> {
    state.0.choose_workout(&workout_id)
}

#[tauri::command]
pub fn set_repeats(state: State<'_, AppState>, count: u16) -> Result<PreRideDto, ErrorDto> {
    state.0.set_repeats(count)
}

#[tauri::command]
pub fn pre_ride_check(state: State<'_, AppState>) -> Result<PreRideDto, ErrorDto> {
    state.0.pre_ride_check()
}

#[tauri::command]
pub fn go(
    state: State<'_, AppState>,
    control_mode: Option<String>,
) -> Result<SessionStateDto, ErrorDto> {
    state.0.go(control_mode.as_deref())
}

#[tauri::command]
pub fn session_state(state: State<'_, AppState>) -> SessionStateDto {
    state.0.session_state()
}

#[tauri::command]
pub fn pause(state: State<'_, AppState>) -> Result<SessionStateDto, ErrorDto> {
    state.0.pause()
}

#[tauri::command]
pub fn resume(state: State<'_, AppState>) -> Result<SessionStateDto, ErrorDto> {
    state.0.resume()
}

#[tauri::command]
pub fn next_block(state: State<'_, AppState>) -> Result<SessionStateDto, ErrorDto> {
    state.0.next_block()
}

#[tauri::command]
pub fn step_scale(state: State<'_, AppState>, delta: i16) -> Result<SessionStateDto, ErrorDto> {
    state.0.step_scale(delta)
}

/// Reopen the standing notice's announcement as a fresh occurrence (NTC-01).
/// The JS payload is `{ noticeId }` (Tauri maps it to `notice_id`).
#[tauri::command]
pub fn reopen_notice(
    state: State<'_, AppState>,
    notice_id: String,
) -> Result<SessionStateDto, ErrorDto> {
    state.0.reopen_notice(&notice_id)
}

#[tauri::command]
pub fn set_control_mode(
    state: State<'_, AppState>,
    mode: String,
) -> Result<SessionStateDto, ErrorDto> {
    state.0.set_control_mode(&mode)
}

/// Activate one of a notice's two fixed action slots (ACT-02, NTC-04). The JS
/// payload is `{ noticeId, action }` (Tauri maps `noticeId` to `notice_id`);
/// `action` is `pause` or `sim`.
#[tauri::command]
pub fn notice_action(
    state: State<'_, AppState>,
    notice_id: String,
    action: String,
) -> Result<SessionStateDto, ErrorDto> {
    state.0.notice_action(&notice_id, &action)
}

/// Start a free ride (WKT-26, BE-22): no plan, SIM with manual resistance.
#[tauri::command]
pub fn start_free_ride(state: State<'_, AppState>) -> Result<SessionStateDto, ErrorDto> {
    state.0.start_free_ride()
}

/// Set the manual SIM resistance of a running free ride, percent 0…=100
/// (WKT-26, BE-22).
#[tauri::command]
pub fn set_resistance(
    state: State<'_, AppState>,
    percent: u8,
) -> Result<SessionStateDto, ErrorDto> {
    state.0.set_resistance(percent)
}

/// Set the manual ERG watt target of a running free ride (WKT-26, operator
/// decision 2026-12-20): the value is validated by the core against the
/// domain's `25…=1500 W` bounds and written through the existing ERG setpoint
/// path; the answer is the snapshot with `targetW` / `writtenTargetW`. The JS
/// payload is `{ targetW }` (Tauri maps it to `target_w`).
#[tauri::command]
pub fn set_free_target(
    state: State<'_, AppState>,
    target_w: u16,
) -> Result<SessionStateDto, ErrorDto> {
    state.0.set_free_target(target_w)
}

#[tauri::command]
pub fn finish_ride(state: State<'_, AppState>) -> Result<SummaryDto, ErrorDto> {
    state.0.finish_ride()
}

#[tauri::command]
pub fn ride_summary(state: State<'_, AppState>) -> Result<SummaryDto, ErrorDto> {
    state.0.ride_summary()
}

/// The ride history (DATA-03, RC-04, BE-35): the finalised rides matching the
/// query's range, template filter and sort, with the templates for the chip.
/// The JS payload is `{ query }` (`HistoryQueryDto`); the range and sort
/// words are validated by the service before anything is read.
#[tauri::command]
pub fn ride_history(
    state: State<'_, AppState>,
    query: HistoryQueryDto,
) -> Result<HistoryDto, ErrorDto> {
    state.0.ride_history(&query)
}

/// The detail of any finalised ride (DATA-04, RC-05, BE-35): the summary
/// recomputed from the stored record with the stored plan, its snapshot fields
/// and the export's sample count. The JS payload is `{ rideId }` (Tauri maps
/// it to `ride_id`); an unknown or unfinished ride answers a non-retryable
/// `ErrorDto`.
#[tauri::command]
pub fn ride_detail(state: State<'_, AppState>, ride_id: String) -> Result<SummaryDto, ErrorDto> {
    state.0.ride_detail(&ride_id)
}

/// The export choice state's preview of any finalised ride (DATA-05, RC-05,
/// Q32 = c, BE-38): the export numbers from the BE-31 export model and the
/// save dialog's suggested file name. The JS payload is `{ rideId, format }`
/// — `format` is the RC-05 `ExportFormatDto` word (`fit`/`tcx`/`csv`); an
/// unknown or unfinished ride answers a non-retryable `ErrorDto`.
#[tauri::command]
pub fn export_preview(
    state: State<'_, AppState>,
    ride_id: String,
    format: ExportFormatDto,
) -> Result<ExportPreviewDto, ErrorDto> {
    state.0.export_preview(&ride_id, format)
}

/// Render the ride's export and write it synchronously to the path the
/// athlete chose (DATA-05, RC-05, Q32 = c, BE-38). The JS payload is
/// `{ rideId, format, destinationPath }` (Tauri maps them to the snake-case
/// parameters). The write is atomic — a temp file beside the target, then a
/// rename — and answers with what was written (file name, size, sample
/// count, full path as `place`). No job, no progress and no
/// cancel-while-writing; every refusal is a non-retryable `ErrorDto`.
#[tauri::command]
pub fn export_ride(
    state: State<'_, AppState>,
    ride_id: String,
    format: ExportFormatDto,
    destination_path: String,
) -> Result<ExportResultDto, ErrorDto> {
    state.0.export_ride(&ride_id, format, &destination_path)
}

/// The connection-log export preview (RC-09, A-BLE-6, BE-51): the newest
/// finalised ride that carries a connection log — its ride id, entry count and
/// the save dialog's suggested file name for `format` (`json` or `text`). The
/// JS payload is `{ format }`; the no-ride answer carries `rideId: null`,
/// `entryCount: 0` and `suggestedFileName: null` — the frozen `No ride logged
/// yet` state, not an error. An unknown format word answers a non-retryable
/// `ErrorDto`.
#[tauri::command]
pub fn connection_log_preview(
    state: State<'_, AppState>,
    format: String,
) -> Result<ConnectionLogPreviewDto, ErrorDto> {
    state.0.connection_log_preview(&format)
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
pub fn export_connection_log(
    state: State<'_, AppState>,
    ride_id: String,
    format: String,
    destination_path: String,
) -> Result<ConnectionLogExportDto, ErrorDto> {
    state
        .0
        .export_connection_log_to(&ride_id, &format, &destination_path)
}

/// Open the native OS save dialog with `suggested_file_name` as its default
/// (DATA-05, Q32 = c, BE-38): returns the path the athlete chose, or `None`
/// when the dialog was cancelled — a cancelled dialog writes nothing and is
/// not an error. The command body exists only in the `shell` build
/// (`tauri-plugin-dialog`, registered in `main.rs`); the `sim` build has no
/// dialog command and the service takes the path directly.
#[cfg(feature = "shell")]
#[tauri::command]
pub async fn pick_export_destination(
    app: tauri::AppHandle,
    suggested_file_name: String,
) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog()
        .file()
        .set_file_name(suggested_file_name)
        .blocking_save_file()
        .map(|path| path.to_string())
}

/// Continue the ride a crash or kill left unfinished (DATA-01, BE-27): the
/// home banner's `Resume`. The JS payload is `{ rideId }` (Tauri maps it to
/// `ride_id`); the answer is the running snapshot of the same ride id.
#[tauri::command]
pub fn resume_unfinished_ride(
    state: State<'_, AppState>,
    ride_id: String,
) -> Result<SessionStateDto, ErrorDto> {
    state.0.resume_unfinished_ride(&ride_id)
}

/// Finalise the ride a crash or kill left unfinished and let the next ride
/// start new (DATA-01, BE-27): the home banner's `Start fresh`. Answers with
/// the summary recomputed from the stored record.
#[tauri::command]
pub fn start_fresh(state: State<'_, AppState>) -> Result<SummaryDto, ErrorDto> {
    state.0.start_fresh()
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, AppState>,
    patch: SaveSettingsDto,
) -> Result<PreRideDto, ErrorDto> {
    state.0.save_settings(&patch)
}

/// The athlete settings read behind the minimal settings route (BE-40, RC-06,
/// UI-30, ANA-12): the stored FTP/start scale/mode/audio values, the athlete's
/// max HR with its source word and the five heart-rate bands derived from it
/// (empty when max HR is unset). The JS payload is empty `{}`.
#[tauri::command]
pub fn athlete_settings(state: State<'_, AppState>) -> Result<AthleteSettingsDto, ErrorDto> {
    state.0.athlete_settings()
}

/// Store the measured max HR typed or stepped on the settings screen (BE-40,
/// RC-06, UI-30): answers the rebuilt [`AthleteSettingsDto`]. The JS payload
/// is `{ request: { bpm } }` (the `SaveMaxHrDto` shape).
#[tauri::command]
pub fn save_max_hr(
    state: State<'_, AppState>,
    request: SaveMaxHrDto,
) -> Result<AthleteSettingsDto, ErrorDto> {
    state.0.save_max_hr(&request)
}

/// Estimate max HR from the athlete's age (`220 − age`, stored as
/// `estimated`, BE-40, RC-06, UI-30) and answer the rebuilt
/// [`AthleteSettingsDto`]. The JS payload is `{ request: { age } }` (the
/// `EstimateMaxHrDto` shape).
#[tauri::command]
pub fn estimate_max_hr(
    state: State<'_, AppState>,
    request: EstimateMaxHrDto,
) -> Result<AthleteSettingsDto, ErrorDto> {
    state.0.estimate_max_hr(&request)
}

/// Store the athlete's own display name typed on the settings screen
/// (operator request 2026-12-20) and answer the rebuilt
/// [`AthleteSettingsDto`]. The JS payload is `{ request: { name } }` (the
/// `SaveAthleteNameDto` shape); the empty name clears it.
#[tauri::command]
pub fn save_athlete_name(
    state: State<'_, AppState>,
    request: SaveAthleteNameDto,
) -> Result<AthleteSettingsDto, ErrorDto> {
    state.0.save_athlete_name(&request)
}

/// The stored retention settings (DATA-09, RC-07, Q29 = a, BE-42; UI-31):
/// the durable policy word and its consequence preview in one read. The JS
/// payload is empty `{}`; reading writes nothing and deletes nothing (NFR-15).
#[tauri::command]
pub fn retention_state(state: State<'_, AppState>) -> Result<RetentionStateDto, ErrorDto> {
    state.0.retention_state()
}

/// The consequence count for one retention policy (DATA-09, RC-07, Q29 = a,
/// BE-42; UI-31): a count only, never bytes, and it deletes nothing (NFR-15).
/// The JS payload is `{ policy }` (the RC-07 `RetentionPolicyDto` word).
#[tauri::command]
pub fn retention_preview(
    state: State<'_, AppState>,
    policy: RetentionPolicyDto,
) -> Result<RetentionPreviewDto, ErrorDto> {
    state.0.retention_preview(policy)
}

/// Persist the chosen retention policy (DATA-09, RC-07, Q29 = a, BE-42;
/// UI-31 `Apply retention`) and answer the stored state. A setting, not an
/// action: writing a policy deletes nothing (NFR-15). The JS payload is
/// `{ policy }`.
#[tauri::command]
pub fn save_retention_policy(
    state: State<'_, AppState>,
    policy: RetentionPolicyDto,
) -> Result<RetentionStateDto, ErrorDto> {
    state.0.save_retention_policy(policy)
}

/// Delete one ride after the explicit confirmation (DATA-09, RC-07, Q29 = a,
/// Q30 = a, BE-42; UI-25, UI-27): the store writes the `athlete` tombstone
/// and removes the ride's rows in one transaction. The JS payload is
/// `{ rideId, confirmed }`; without `confirmed: true` the command refuses and
/// nothing changes. The answer never carries an export file.
#[tauri::command]
pub fn delete_ride(
    state: State<'_, AppState>,
    ride_id: String,
    confirmed: bool,
) -> Result<DeleteRideResultDto, ErrorDto> {
    state.0.delete_ride(&ride_id, confirmed)
}

/// Delete every ride the store's own retention eligibility query names for
/// `policy` (DATA-09, Q29 = a, Q30 = a, BE-42; UI-31 `Delete old rides…`),
/// through the explicit confirmed path with `DeletionReason::Retention`. The
/// JS payload is `{ policy, confirmed }`; without `confirmed: true` the
/// command refuses and nothing changes. Answers one tombstone per deleted
/// ride, oldest first, and never carries an export file.
#[tauri::command]
pub fn delete_expired_rides(
    state: State<'_, AppState>,
    policy: RetentionPolicyDto,
    confirmed: bool,
) -> Result<Vec<DeleteRideResultDto>, ErrorDto> {
    state.0.delete_expired_rides(policy, confirmed)
}

/// The detected duplicate candidate pairs (DATA-07, RC-07, Q36 = b, BE-41).
/// No v0.2 screen calls this — the duplicate dialog is deferred to v0.4 —
/// and nothing is written. The JS payload is empty `{}`.
#[tauri::command]
pub fn duplicate_candidates(
    state: State<'_, AppState>,
) -> Result<Vec<DuplicateCandidateDto>, ErrorDto> {
    state.0.duplicate_candidates()
}

/// Merge one duplicate ride into its primary (DATA-07, RC-07, Q36 = b,
/// BE-41): one insert-only `ride_merges` row, neither raw log touched. The JS
/// payload is `{ request }` (the `MergeRidesDto` shape: `primaryRideId`,
/// `duplicateRideId`).
#[tauri::command]
pub fn merge_rides(
    state: State<'_, AppState>,
    request: MergeRidesDto,
) -> Result<MergeResultDto, ErrorDto> {
    state.0.merge_rides(&request)
}

/// Confirm a new base FTP at any point of a session (WKT-16, NFR-33, BE-26):
/// persisted at once, applied to every `% FTP` target from the next segment
/// boundary while a ride runs. The JS payload is `{ ftpW }` (Tauri maps it to
/// `ftp_w`); the answer is the session snapshot of the state the shell is in.
#[tauri::command]
pub fn set_ftp(state: State<'_, AppState>, ftp_w: u16) -> Result<SessionStateDto, ErrorDto> {
    state.0.set_ftp(ftp_w)
}

/// Store and apply one metric's ordered source priority (DEV-04, BE-16).
#[tauri::command]
pub fn set_source_priority(
    state: State<'_, AppState>,
    metric: String,
    order: Vec<String>,
) -> Result<SessionStateDto, ErrorDto> {
    state.0.set_source_priority(&metric, &order)
}

/// Assign a role to a registered device (DEV-04, BE-16).
#[tauri::command]
pub fn set_device_role(
    state: State<'_, AppState>,
    device_id: String,
    role: String,
) -> Result<Vec<sb_ipc::DeviceLineDto>, ErrorDto> {
    state.0.set_device_role(&device_id, &role)
}

/// Build the state the app is started with; used by `main` and by the test.
pub fn state(data_dir: std::path::PathBuf) -> Result<AppState, String> {
    let shell = Shell::open(data_dir).map_err(|error| error.message)?;
    Ok(AppState(shell))
}
