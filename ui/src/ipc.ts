// The only file allowed to touch the Tauri IPC surface. Every command the UI
// may call is listed here; the DTO types come from the generated module so the
// Rust DTOs in `sb-ipc` stay the single source (Q5 = b).
//
// The seam: every wrapper goes through one `invoke()` which calls the active
// transport — the Tauri bridge by default, or whatever setTransport() installed
// (tests, the dev fixture backend). The default transport and the default
// system-back bridge (`onSystemBack`, the Android back key) are the only places
// in the UI that read the Tauri global, and every failure leaves as an
// ErrorDto (`message`, `retryable`) for the screens.

import type {
  AthleteSettingsDto,
  AthleteValueRunDto,
  AthleteValuesDto,
  BackupPreviewDto,
  BackupResultDto,
  BatchDeleteResultDto,
  BootFailureDto,
  CapabilitiesDto,
  ClusterStateDto,
  ConnectionLogExportDto,
  ConnectionLogPreviewDto,
  DeleteRideResultDto,
  DeviceLineDto,
  DeviceReadingsDto,
  DevicesDto,
  DiagnosticsDto,
  DiagnosticsReportDto,
  ErrorReportsDto,
  DuplicateCandidateDto,
  EndDecisionAnswerDto,
  EndDecisionDto,
  EndWorkoutDto,
  ErrorDto,
  ExportFormatDto,
  ExportPreviewDto,
  ExportResultDto,
  FieldMappingDto,
  HistoryDto,
  HistoryQueryDto,
  HomeDto,
  MergeResultDto,
  MergeRidesDto,
  PreRideDto,
  RestorePreviewDto,
  RestoreResultDto,
  RetentionPolicyDto,
  RetentionPreviewDto,
  RetentionStateDto,
  SaveSettingsAnswerDto,
  SaveSettingsDto,
  ScanResultDto,
  SessionStateDto,
  SetupDto,
  StarterRestoreDto,
  SummaryDto,
  SyncAuditDto,
  SyncAuditExportDto,
  SyncAuditPreviewDto,
  SyncConflictDto,
  SyncProbeDto,
  SyncRidesResultDto,
  SyncStatusDto,
  SyncSwitchesDto,
  WorkoutImportRunDto,
  WorkoutLibraryDto
} from "./ipc.generated";

export type {
  EndDecisionAnswerDto,
  EndDecisionDto,
  EndWorkoutDto,
  ExportFormatDto,
  ExportPreviewDto,
  ExportResultDto,
  HrZoneTimeDto,
} from "./ipc.generated";

export type {
  AthleteSettingsDto,
  AthleteValueConflictDto,
  AthleteValueProposalDto,
  AthleteValueRecordDto,
  AthleteValueRunDto,
  AthleteValuesDto,
  EstimateMaxHrDto,
  GarminImportDto,
  HeartRateZoneDto,
  PowerBandDto,
  PowerCurvePointDto,
  PowerZoneDto,
  SaveMaxHrDto,
} from "./ipc.generated";

export type {
  BackupPreviewDto,
  BackupResultDto,
  BatchDeleteResultDto,
  RestorePreviewDto,
  RestoreResultDto
} from "./ipc.generated";

export type {
  BlockDto,
  BootFailureDto,
  BootPhaseDto,
  CapabilitiesDto,
  CapabilityRowDto,
  // Cluster-Sync-MVP (RC-14 / plan §5.5): the seven-command cluster read.
  ClusterHlcDto,
  ClusterPairedPeerDto,
  ClusterReplicationDto,
  ClusterPairingDto,
  ClusterPairingOutcomeDto,
  ClusterPeerDto,
  ClusterRefusedPeerDto,
  // Cluster-Session (CS-03 / CS-12): the session block of the cluster state.
  // Issue 695: the mirrored workout read (`session.ride`).
  ClusterRideDesiredDto,
  ClusterRideDto,
  ClusterRideMetricsDto,
  ClusterRideSampleDto,
  ClusterSessionDto,
  ClusterSessionKnownDto,
  ClusterSessionLeaseDto,
  ClusterSessionMemberDto,
  ClusterSessionNoticeDto,
  ClusterSessionPermitDto,
  ClusterSessionQuorumDto,
  ClusterStateDto,
  ClusterThisDeviceDto,
  // Issue 639 (PLT-20, CLU-01): the Diagnostics read-only cluster log.
  ClusterLogDto,
  ClusterLogEntryDto,
  ConflictFieldDto,
  ConnectionLogExportDto,
  ConnectionLogPreviewDto,
  DeleteRideResultDto,
  DeviceLineDto,
  DeviceMetricReadingDto,
  DeviceReadingRowDto,
  DeviceReadingsDto,
  DeviceRowDto,
  DevicesDto,
  DiagnosticsDto,
  DiagnosticsReportDto,
  ErrorReportDto,
  ErrorReportsDto,
  DiscoveredDeviceDto,
  DuplicateCandidateDto,
  ErrorDto,
  FieldMappingDto,
  FieldMappingFieldDto,
  GraphPointDto,
  HistoryDto,
  HistoryQueryDto,
  HistoryRideDto,
  HistoryWorkoutDto,
  HomeDto,
  IntervalAvgDto,
  LibrarySlotDto,
  LiveGraphDto,
  LiveReadoutDto,
  LiveSampleDto,
  MergeResultDto,
  MergeRidesDto,
  MetricPriorityDto,
  NoticeDto,
  OverviewBlockDto,
  PairedDto,
  PlanDto,
  PlannedEntryDto,
  PreRideDto,
  ProfileBlockDto,
  ProfileRepeatDto,
  RepeatControlDto,
  ResolveConflictDto,
  ResolvedSourceDto,
  RetentionPolicyDto,
  RetentionPreviewDto,
  RetentionStateDto,
  RideGraphDto,
  RideUploadDto,
  SaveSettingsAnswerDto,
  SaveSettingsDto,
  ScanResultDto,
  SensorFactsDto,
  SessionStateDto,
  SetCredentialDto,
  SetupAthleteDto,
  SetupDto,
  SetupPermissionRowDto,
  SignalDto,
  StarterRestoreDto,
  SummaryDto,
  SummaryIntervalDto,
  SweetSpotDto,
  SyncAuditDto,
  SyncAuditEntryDto,
  SyncAuditExportDto,
  SyncAuditPreviewDto,
  SyncConflictDto,
  SyncCredentialDto,
  SyncDestinationRowDto,
  SyncLinkDto,
  SyncProbeDto,
  SyncQueueRowDto,
  SyncRidesResultDto,
  SyncStateDto,
  SyncStatusDto,
  SyncSwitchDto,
  SyncSwitchesDto,
  TargetDto,
  TargetValueDto,
  ValueReadingDto,
  WorkoutImportRunDto,
  WorkoutLibraryDto,
  WorkoutProfileDto,
  WorkoutSummaryDto,
  ZoneShareDto
} from "./ipc.generated";

/**
 * One command call as the UI makes it: `command` is the Tauri command name and
 * `args` its JSON arguments. `setTransport()` replaces it for tests and the
 * dev fixture backend; `setTransport(null)` restores the Tauri bridge.
 */
export type Transport = (
  command: string,
  args?: Record<string, unknown>
) => Promise<unknown>;

declare global {
  interface Window {
    __TAURI__?: {
      core: { invoke: <T>(command: string, args?: Record<string, unknown>) => Promise<T> };
      app?: {
        onBackButtonPress?: (handler: () => void) => Promise<BackButtonSubscription | void>;
      };
    };
    /** The live notification tap bridge (issue 699): `RideOpen.kt` hands it to
     * the WebView; `pending()` answers true once when the app was opened from
     * the notification. */
    __sbRideOpen?: {
      pending?: () => boolean;
    };
  }
}

/** The default transport — the one and only read of the Tauri global. */
const defaultTransport: Transport = (command, args) => {
  const bridge = window.__TAURI__;
  if (!bridge) {
    return Promise.reject(new Error("not running inside the shell"));
  }
  return bridge.core.invoke(command, args);
};

let transport: Transport | null = null;

/** Install a transport (tests, dev fixture backend); null restores the default. */
export function setTransport(next: Transport | null): void {
  transport = next;
}

/** Normalise any rejection into the ErrorDto the screens and fixtures read. */
export function toErrorDto(error: unknown): ErrorDto {
  if (typeof error === "object" && error !== null) {
    const candidate = error as {
      message?: unknown;
      retryable?: unknown;
      reason?: unknown;
      copyKey?: unknown;
    };
    if (typeof candidate.message === "string") {
      // F3: a connect/scan/pair failure carries the named reason word and the
      // copy key of its reason line; every other error has neither.
      const reason = typeof candidate.reason === "string" ? { reason: candidate.reason } : {};
      const copyKey = typeof candidate.copyKey === "string" ? { copyKey: candidate.copyKey } : {};
      return {
        message: candidate.message,
        retryable: candidate.retryable === true,
        ...reason,
        ...copyKey
      };
    }
  }
  if (error instanceof Error) return { message: error.message, retryable: false };
  return { message: String(error), retryable: false };
}

/**
 * A wire `ErrorDto` as a rejection reason: a real `Error` that carries the
 * DTO's `retryable`, `reason` and `copyKey` fields, so every catch path that
 * reads the DTO keeps reading the same shape.
 */
export function errorFromDto(dto: ErrorDto): Error {
  return Object.assign(new Error(dto.message), dto);
}

/** The single path every command wrapper takes. */
function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const call = transport ?? defaultTransport;
  return call(command, args)
    .then((value) => value as T)
    .catch((error: unknown) => {
      throw errorFromDto(toErrorDto(error));
    });
}

export const capabilities = () => invoke<CapabilitiesDto>("capabilities");

/**
 * The home read (UI-07): preselected workout, planned entries dated today,
 * remembered device lines, the unfinished-ride marker and the free-ride
 * switch. The screen fetches it once on mount and on re-entry (plan §2.4);
 * the command arrives with the shell surface of BE-06.
 */
export const homeState = () => invoke<HomeDto>("home_state");

/**
 * The running session's full state. The app shell polls this every 100 ms
 * while the `workout` route is mounted and the session runs (NFR-09, UI-06).
 */
export const sessionState = () => invoke<SessionStateDto>("session_state");

/**
 * The chooser's library read (UI-09; tap 1 of PLT-15, WKT-03, WKT-27): the
 * athlete's own templates, the four 30/60/90/120 slot groups and the
 * pre-selected row. The command name is the one BE-06 fixes for the shell.
 */
export const workoutLibrary = () => invoke<WorkoutLibraryDto>("workout_library");

/**
 * Restore the missing starter workouts of the library (WKT-25, BE-74,
 * D-V4-14; UI-42): the core re-adds each missing starter by starter identity,
 * keeps every existing file (an edited copy included) untouched and deletes
 * nothing. The answer names the re-added and kept starter template ids; the
 * Settings card shows their lengths as the `added` / `kept` counts. No
 * arguments: the payload is `{}`.
 */
export const restoreStarterWorkouts = () =>
  invoke<StarterRestoreDto>("restore_starter_workouts");

/**
 * Import the Intervals.icu structured workouts into the library (SYNC-17,
 * UI-50; BE-86's run): one `import_workouts_now {}` call with no arguments.
 *
 * The core reads the `template/library download` switch first (off means zero
 * requests and no imported template) and answers the run's counts and the
 * word of an early stop. `refused` is a count only (WKT-13): there is no
 * per-workout reason in the answer. The library read right after the call
 * lists the imported rows with their source.
 */
export const importWorkoutsNow = () =>
  invoke<WorkoutImportRunDto>("import_workouts_now");

/**
 * Choose a library row and build its session plan (tap 2, WKT-06).
 *
 * Resolves to the PreRideDto the detail block renders: repeat control
 * (`min`/`max` of the stepper), the derived plan (`totalDurationS`,
 * `totalWorkKj`, `blocks`) and the FTP the `% FTP` targets are relative to.
 */
export const chooseWorkout = (workoutId: string) =>
  invoke<PreRideDto>("choose_workout", { workoutId });

/**
 * Set the repeat count of the chosen plan (WKT-06, WKT-08) and get the
 * rebuilt pre-ride DTO back. Whole blocks only; the core bounds it to 1..99.
 */
export const setRepeats = (count: number) =>
  invoke<PreRideDto>("set_repeats", { count });

/**
 * The pre-ride check read (UI-10; PLT-15 tap 3): the plan summary (name,
 * duration, blocks, work kJ, repeat), the FTP and the stored start scale with
 * the effective FTP, the carried control mode (WKT-17), one line per device and
 * the §8.6 `missingMetrics` words. The command name is the one BE-06 fixes
 * for the shell (`pre_ride_check`); the screen fetches it once on mount.
 */
export const preRideCheck = () => invoke<PreRideDto>("pre_ride_check");

/** The two control modes the pre-ride check can carry or override (WKT-17). */
export type GoControlMode = "erg" | "sim";

/** The two fixed action slots of an actionable notice (ACT-02, NTC-04). */
export type NoticeActionWord = "pause" | "sim";

/**
 * Start the selected ride (tap 3, PLT-15, WKT-17): the shell writes the first
 * target, opens the ride record, publishes the running snapshot and starts
 * its 1 Hz tick thread. Resolves to that running snapshot so the 04 Workout
 * screen renders it before the first 100 ms `session_state` poll lands.
 *
 * The pre-ride control-mode override (`controlMode` on the GO action, WKT-17)
 * travels as `{ controlMode }`: omitting it starts in the carried mode, a mode
 * equal to the carried one is recorded as source `carried`, a different one as
 * `override` (BE-06 follow-up, PR #81).
 */
export const go = (controlMode?: GoControlMode) =>
  invoke<SessionStateDto>("go", controlMode === undefined ? {} : { controlMode });

/**
 * Start a free ride (WKT-26, BE-22): the Home entry's session with no plan,
 * running in SIM with gear 0 and no target. The shell opens the ride record,
 * publishes the running snapshot (its live readout carries `freeRide: true`
 * and the `gearLevel` stat) and starts the 1 Hz tick thread; the answer is
 * that snapshot, seeded into the 04 Workout screen exactly like `go`.
 */
export const startFreeRide = () => invoke<SessionStateDto>("start_free_ride");

/**
 * Set the free ride's SIM gear, 0…=9 (WKT-26, operator decision 2026-12-23):
 * the value is bounded 0…=9 and written through the trainer port's gear
 * command; the answer is the snapshot with the new `gearLevel`. No setpoint
 * is written and a planned ride refuses it.
 */
export const setGear = (gear: number) => invoke<SessionStateDto>("set_gear", { gear });

/**
 * Set the free ride's manual ERG watt target in whole watts (WKT-26, operator
 * decision 2026-12-20): the core validates the value against the domain bounds
 * (`freeTargetMinW`…`freeTargetMaxW`) and writes it through the existing ERG
 * setpoint path; the answer is the snapshot with the new `targetW` and
 * `writtenTargetW`. A free ride in SIM, a planned ride and the paused hold
 * refuse it.
 */
export const setFreeTarget = (targetW: number) =>
  invoke<SessionStateDto>("set_free_target", { targetW });

/**
 * Pause the running ride (LIVE-12): the core steps the target to a hard
 * 20 % and freezes the clock; the answer is the paused snapshot.
 */
export const pause = () => invoke<SessionStateDto>("pause");

/**
 * Resume the paused ride (LIVE-12): the full target is restored at once and
 * the core runs the 5 s lead-in outside the workout clock; the answer is the
 * resuming snapshot (`inLeadIn`).
 */
export const resume = () => invoke<SessionStateDto>("resume");

/**
 * Advance to the next block (WKT-12): forward only, refused by the core on
 * the last block with a non-retryable ErrorDto.
 */
export const nextBlock = () => invoke<SessionStateDto>("next_block");

/**
 * One press of the in-ride scale stepper (WKT-29, NFR-59): `delta` is +1 or
 * -1 percent step; the core bounds the scale to 50–200 % and answers with the
 * snapshot carrying the recomputed target and effective FTP.
 */
export const stepScale = (delta: number) =>
  invoke<SessionStateDto>("step_scale", { delta });

/**
/**
 * Switch the running ride's control mode (WKT-18, DEV-08, §8.8; ACT-02's
 * notice `Sim` slot makes the same switch). `sim` releases the ERG setpoint
 * in one release — no further setpoint is written and the target stays on
 * screen as a reference — and `erg` re-applies the plan's target at the
 * effective FTP in force. Both record the `ModeSwitch` intervention and leave
 * the ride's remembered start mode untouched. Resolves to the snapshot of the
 * mode now in force; a trainer without simulation control refuses `sim`.
 */
export const setControlMode = (mode: GoControlMode) =>
  invoke<SessionStateDto>("set_control_mode", { mode });

/**
 * Reopen a standing notice's announcement as a fresh occurrence (NTC-01): a
 * tap on the standing row asks the core to move the record's `raisedAtMs` to
 * the ride's elapsed time and set `clearsAtMs = raisedAtMs + 8000`, so the
 * dialog opens again with its own 8 s. While the announcement is still
 * visible the deadline is fixed (the answer keeps it); an unknown or resolved
 * notice id is refused with a non-retryable `ErrorDto`.
 *
 * The Tauri command's parameter is named `notice_id`, so the invoke payload
 * is `{ noticeId }`, matching the `reopen` action detail of the 04 Workout
 * screen.
 */
export const reopenNotice = (noticeId: string) =>
  invoke<SessionStateDto>("reopen_notice", { noticeId });

/**
 * Activate one of a notice's two fixed action slots (ACT-02, NTC-04, §9.7):
 * `pause` applies the pause rule (clock frozen, 20 % hold, one `Pause`
 * intervention) and `sim` switches the ride to SIM (one release, the target
 * stays as a reference, one `ModeSwitch { to: sim }` intervention). Either
 * action acknowledges the notice as the athlete's without closing it. A
 * recoverable notice (no slots) and an unknown or resolved notice id are
 * refused with a non-retryable `ErrorDto`.
 *
 * The Tauri command's parameters are `notice_id` and `action`, so the invoke
 * payload is `{ noticeId, action }`.
 */
export const noticeAction = (noticeId: string, action: NoticeActionWord) =>
  invoke<SessionStateDto>("notice_action", { noticeId, action });

/**
 * End and finalise the running ride (WKT-22, DATA-02, PLT-16): the core
 * finalises the stored record once, stops its tick thread and answers with
 * the summary computed from the ride. Idempotent — a second call returns the
 * same finalisation. The summary screen's `ride_summary` read recomputes the
 * same summary from the stored record.
 */
export const finishRide = () => invoke<SummaryDto>("finish_ride");

/**
 * The paused card's explicit `End workout` (SYNC-18, issue 588). The core
 * decides from the ride's wall clock whether the short-ride dialog is due and
 * answers the tagged `EndWorkoutDto`: `{ outcome: "decisionRequired" }` for a
 * ride strictly under five minutes (nothing is finalised yet — answer with
 * `resolveEndDecision`) or `{ outcome: "finished", summary }` for a ride of
 * five minutes or more (today's finish path). The UI computes no duration and
 * holds no threshold (ADR-0006).
 */
export const endWorkout = () => invoke<EndWorkoutDto>("end_workout");

/**
 * The athlete's answer to the short-ride end dialog (SYNC-18, issue 588). The
 * Tauri command's parameter is `decision`, so the invoke payload is
 * `{ decision }` with the generated `EndDecisionDto` word (`discard` or
 * `save`). `save` answers `{ outcome: "saved", summary }`; `discard` drops the
 * ride with no trace and answers `{ outcome: "discarded", session }`.
 */
export const resolveEndDecision = (decision: EndDecisionDto) =>
  invoke<EndDecisionAnswerDto>("resolve_end_decision", { decision });

/**
 * Write the athlete FTP the laptop check, the Setup screen and the Settings
 * FTP dialog edit (UI-19, PLT-15: one stored value behind both clients) and
 * get the rebuilt reads back. A partial patch of the FTP in watts, typed as
 * the generated `SaveSettingsDto` of BE-06 (`{ ftpW?: number }`); there is no
 * start-scale field (operator rule 2026-12-20: every new ride starts at 100 %
 * of the base FTP).
 *
 * The answer is the generated `SaveSettingsAnswerDto` (issue 461): the write
 * needs no selected workout, so `settings` is `athlete_settings`' own read
 * model in every session state (`effectiveFtpW`, `ftpIsDefault` and the power
 * zones' watt ranges at the new FTP) and `preRide` is the rebuilt pre-ride
 * check while a workout is selected — `null` when none is selected (the idle
 * Setup and Settings screens). The screen re-renders from this answer and
 * computes nothing itself (ADR-0006).
 *
 * The Tauri command's parameter is named `patch` (BE-06's `save_settings`
 * takes `patch: SaveSettingsDto`), so the invoke payload is `{ patch }`, not
 * the fields spread at the top level.
 */
export const saveSettings = (patch: SaveSettingsDto) =>
  invoke<SaveSettingsAnswerDto>("save_settings", { patch });

/**
 * The ride summary read (UI-15; WKT-23, RC-03): the statistics, the seven
 * zones with the Sweet Spot band, the interval table, the ride graph, the
 * devices used and the sync state per destination. The command name is the
 * one BE-06 fixes for the shell (`ride_summary`); the screen fetches it once
 * on mount.
 */
export const rideSummary = () => invoke<SummaryDto>("ride_summary");

/**
 * Resume the ride a crash or kill left unfinished (DATA-01, BE-27): the home
 * banner's `Resume`. `rideId` is the `unfinishedRideId` the home DTO offered;
 * the shell continues the same ride id — the recovered samples, the clock at
 * the restart — answers with the running snapshot and starts its tick thread,
 * exactly like `go`. The Tauri command's parameter is `ride_id`, so the
 * invoke payload is `{ rideId }`.
 */
export const resumeUnfinishedRide = (rideId: string) =>
  invoke<SessionStateDto>("resume_unfinished_ride", { rideId });

/**
 * Start fresh after a crash (DATA-01, BE-27): the home banner's
 * `Start fresh`. The shell finalises the recovered ride — one ended-by mark at
 * the restart moment plus the finalisation marker — so the next `go` or free
 * ride mints a new ride id, and answers with the summary recomputed from the
 * stored record.
 */
export const startFresh = () => invoke<SummaryDto>("start_fresh");

// ---- v0.2 read and data-action wrappers (UI-24; RC-04 … RC-07) -------------
//
// The screens of UI-25 … UI-31 call these wrappers; every command name and
// payload key below is the one the shell surface fixes (BE-35 `ride_history`,
// `ride_detail`; BE-38 `export_preview`, `pick_export_destination`,
// `export_ride`; BE-40 `athlete_settings`, `save_max_hr`, `estimate_max_hr`,
// `save_athlete_name` (operator request 2026-12-20);
// BE-41/BE-42 `duplicate_candidates`, `merge_rides`, `retention_state`,
// `retention_preview`, `save_retention_policy`, `delete_ride`,
// `delete_expired_rides`). `delete_expired_rides` is the confirmed bulk delete
// of the store's own retention-eligible set that UI-31's `Delete old rides…`
// confirms: the UI names the policy and never resolves ride ids itself.

/**
 * The history read (DATA-03, RC-04, BE-35; UI-25 phone list, UI-26 L12
 * table): the core applies the range, the template filter and the sort, so
 * the query is sent verbatim and nothing is filtered or sorted in the UI
 * (ADR-0006). The Tauri command's parameter is `query`, so the invoke payload
 * is `{ query }`.
 */
export const rideHistory = (query: HistoryQueryDto) =>
  invoke<HistoryDto>("ride_history", { query });

/**
 * The detail of any finalised ride (DATA-04, RC-05, BE-35; UI-27 L11): the
 * summary recomputed from the stored record, with the ride's own snapshot
 * fields and the five HR-zone time rows. The Tauri command's parameter is
 * `ride_id`, so the invoke payload is `{ rideId }`.
 */
export const rideDetail = (rideId: string) =>
  invoke<SummaryDto>("ride_detail", { rideId });

/**
 * The export contents preview (DATA-05, RC-05, Q32 = c, BE-38; UI-29): the
 * format, duration, resolved sample count, lap count, the ride's own FTP and
 * max HR and the suggested file name the OS save dialog opens with. Payload
 * `{ rideId, format }`.
 */
export const exportPreview = (rideId: string, format: ExportFormatDto) =>
  invoke<ExportPreviewDto>("export_preview", { rideId, format });

/**
 * Open the native OS save dialog with the suggested file name (Q32 = c,
 * BE-38; UI-29): resolves to the chosen path or `null` when the athlete
 * cancelled (a cancel writes nothing and is not an error). No UI module
 * imports a dialog plugin or touches the Tauri global — this wrapper is the
 * one entry. Payload `{ suggestedFileName }`.
 */
export const pickExportDestination = (suggestedFileName: string) =>
  invoke<string | null>("pick_export_destination", { suggestedFileName });

/**
 * Render and write the ride's export synchronously to the chosen path
 * (DATA-05, RC-05, Q32 = c, BE-38; UI-29): atomic — a temp file beside the
 * target, then a rename — and answers with what was written. No progress
 * percentage and no cancel while writing. Payload `{ rideId, format,
 * destinationPath }`.
 */
export const exportRide = (
  rideId: string,
  format: ExportFormatDto,
  destinationPath: string
) => invoke<ExportResultDto>("export_ride", { rideId, format, destinationPath });

/**
 * The athlete settings read (ANA-12, RC-06, BE-40; UI-30): FTP, default
 * flag, start scale, effective FTP, control mode, audio flags, the stored max
 * HR with its source word and the five heart-rate bands (empty when unset).
 */
export const athleteSettings = () => invoke<AthleteSettingsDto>("athlete_settings");

/**
 * Store the measured max HR typed or stepped on Settings (ANA-12, RC-06,
 * BE-40; UI-30) and answer the rebuilt athlete settings. The Tauri command's
 * parameter is `request` (the `SaveMaxHrDto` shape), so the payload is
 * `{ request: { bpm } }`.
 */
export const saveMaxHr = (bpm: number) =>
  invoke<AthleteSettingsDto>("save_max_hr", { request: { bpm } });

/**
 * Estimate max HR from the athlete's age (`220 − age`, stored as
 * `estimated`, ANA-12, RC-06, BE-40; UI-30) and answer the rebuilt athlete
 * settings. Payload `{ request: { age } }`.
 */
export const estimateMaxHr = (age: number) =>
  invoke<AthleteSettingsDto>("estimate_max_hr", { request: { age } });

/**
 * Store the athlete's own display name (operator request 2026-12-20; UI-30's
 * `Athlete name` dialog) and answer the rebuilt athlete settings. The core
 * trims the name, refuses control characters and more than 40 characters; the
 * empty string clears it — "no name", never a default. The Tauri command's
 * parameter is `request` (the `SaveAthleteNameDto` shape), so the payload is
 * `{ request: { name } }`.
 */
export const saveAthleteName = (name: string) =>
  invoke<AthleteSettingsDto>("save_athlete_name", { request: { name } });

/**
 * The duplicate candidate evidence (DATA-07, RC-07, Q36 = b, BE-41). No v0.2
 * screen calls this — the duplicate dialog is deferred to v0.4 — and the
 * candidate DTO carries no v0.2 UI reader; the wrapper exists for the shell
 * surface of the RC-07 contract.
 */
export const duplicateCandidates = () =>
  invoke<DuplicateCandidateDto[]>("duplicate_candidates");

/**
 * Merge one duplicate into its primary without discarding either raw log
 * (DATA-07, RC-07, Q36 = b, BE-41): one insert-only `ride_merges` row.
 * Payload `{ request: MergeRidesDto }`.
 */
export const mergeRides = (request: MergeRidesDto) =>
  invoke<MergeResultDto>("merge_rides", { request });

/**
 * The stored retention settings as the minimal Settings route reads them
 * (DATA-09, RC-07, Q29 = a, BE-42; UI-31): the durable policy and its
 * consequence preview in one call.
 */
export const retentionState = () => invoke<RetentionStateDto>("retention_state");

/**
 * The consequence count for one retention policy (DATA-09, RC-07, Q29 = a;
 * UI-31): a count only, never bytes; counting never deletes anything
 * (NFR-15). Payload `{ policy }`.
 */
export const retentionPreview = (policy: RetentionPolicyDto) =>
  invoke<RetentionPreviewDto>("retention_preview", { policy });

/**
 * Persist the chosen retention policy and answer the stored state (DATA-09,
 * RC-07, Q29 = a; UI-31 `Apply retention`): writing a policy deletes nothing
 * — deletion is the explicit confirmed `delete_ride` path. Payload
 * `{ policy }`.
 */
export const saveRetentionPolicy = (policy: RetentionPolicyDto) =>
  invoke<RetentionStateDto>("save_retention_policy", { policy });

/**
 * Delete one ride after the explicit confirmation (DATA-09, RC-07, Q29 = a,
 * Q30 = a, BE-42; UI-25 phone History, UI-27 L11): the core writes the
 * tombstone and removes the ride's rows in one transaction and answers the
 * tombstone; without `confirmed: true` the call is refused and nothing
 * changes. `remote` is the list of destinations the delete also removes the
 * uploaded copy at (SYNC-13, Q48 = c — `["intervals"]` only, and only when the
 * dialog's checkbox is on); omitted or empty is the default local delete,
 * which makes zero remote calls. The answer never carries an export file.
 * Payload `{ rideId, confirmed, remote? }`.
 */
export const deleteRide = (
  rideId: string,
  confirmed: boolean,
  remote?: string[]
) =>
  invoke<DeleteRideResultDto>(
    "delete_ride",
    remote === undefined || remote.length === 0
      ? { rideId, confirmed }
      : { rideId, confirmed, remote }
  );

/**
 * Delete every ride the store's own retention eligibility query names for
 * `policy` (DATA-09, Q29 = a, Q30 = a, BE-42; UI-31 `Delete old rides…`):
 * the core counts and selects the eligible set (its `ended_at_ms` order,
 * tombstones and merge state included — no UI-side `ride_history` guess),
 * writes one `retention` tombstone per ride and removes its rows. Without
 * `confirmed: true` the call is refused and nothing changes (NFR-15).
 * Payload `{ policy, confirmed }`; the answer is one tombstone per deleted
 * ride, oldest first.
 */
export const deleteExpiredRides = (policy: RetentionPolicyDto, confirmed: boolean) =>
  invoke<DeleteRideResultDto[]>("delete_expired_rides", { policy, confirmed });

/**
 * Delete a whole selection of rides in one core command (DATA-09, SYNC-13,
 * issue 419; UI History `Delete N…`): the core runs the issue 417 per-ride path for
 * every id — the requested remote deletes first (only `intervals`, only a
 * `synced` ride with a remote id), then the local tombstone — and answers the
 * deleted rides and the failed entries in request order; one failing ride
 * never aborts the others. `remote` is omitted unless the dialog's box is
 * ticked, so the default batch delete makes zero remote calls. Payload
 * `{ rideIds, confirmed, remote? }`.
 */
export const deleteRides = (rideIds: string[], confirmed: boolean, remote?: string[]) =>
  invoke<BatchDeleteResultDto>(
    "delete_rides",
    remote === undefined || remote.length === 0
      ? { rideIds, confirmed }
      : { rideIds, confirmed, remote }
  );

/**
 * Queue or repair a selection of rides at every outbound destination whose
 * `ride upload` is on (SYNC-08 §6 / §8, issue 419; UI History `Sync N`): the
 * core queues `localOnly` rows, resets `failed` backoff, keeps `pending` rows
 * without a duplicate, skips `synced` / `conflict` / `merged` / `notFound`
 * with their reason word and uploads nothing in the call (the runner loads
 * the due rows). Payload `{ rideIds }`.
 */
export const syncRides = (rideIds: string[]) =>
  invoke<SyncRidesResultDto>("sync_rides", { rideIds });

// ---- v0.3 device surface (UI-32; RC-08, RC-09, BE-48 … BE-51) --------------
//
// The device, pairing and connection-log commands the BLE plan fixes (RC-08
// command names `scan_devices { timeoutMs }`, `pair_device { deviceId }`,
// `forget_device { deviceId }`, `devices_state {}`; RC-09
// `connection_log_preview { format }`, `export_connection_log { rideId,
// format, destinationPath }`) plus the two existing device commands whose
// wrappers the Devices surface (UI-34) needs (`set_source_priority { metric,
// order }`, `set_device_role { deviceId, role }`). The old silent
// first-trainer pick is gone from the wire surface (D-BLE-4, BE-48): nothing
// auto-picks a trainer any more — a manual scan lists, `pair_device` pairs
// the one the operator picked. They answer:
//   - `scan_devices`        → `ScanResultDto` (the list, connects nothing)
//   - `pair_device`         → `DevicesDto` (the rebuilt device state)
//   - `forget_device`       → `DevicesDto` (the rebuilt device state)
//   - `devices_state`       → `DevicesDto` (probe, device rows, priorities,
//                             resolved sources — one rebuilt read, A-BLE-5)
//   - `set_device_role`     → `DeviceLineDto[]` (the rebuilt device lines)
//   - `set_source_priority` → `SessionStateDto` (the running snapshot)
//   - `connection_log_preview` → `ConnectionLogPreviewDto` (the newest
//                             finalised ride carrying a log, null when none)
//   - `export_connection_log`  → `ConnectionLogExportDto` (what was written;
//                             the save dialog is `pick_export_destination`)

/** The two connection-log export formats RC-09 fixes (`json | text`). */
export type ConnectionLogFormat = "json" | "text";

/**
 * Scan for nearby devices without connecting any of them (BE-48, DEV-01,
 * D-BLE-4; UI-33's manual scan and `Scan again`): lists every advertised
 * peripheral with its kind and paired state; an empty list is the `nothing
 * found` state, not an error. The Tauri command's parameter is `timeout_ms`,
 * so the invoke payload is `{ timeoutMs }`.
 */
export const scanDevices = (timeoutMs: number) =>
  invoke<ScanResultDto>("scan_devices", { timeoutMs });

/**
 * Stop the scan that is running (`Stop scan`, ISSUE-235): cancels the window
 * the core's `scan_devices` call is waiting out, so the pending scan answers
 * with the devices it saw so far instead of making the surface wait the full
 * 12 s. No payload.
 */
export const stopScan = () => invoke<void>("stop_scan");

/**
 * Pair the device the operator picked (BE-48, DEV-01, DEV-02, D-BLE-4): the
 * core connects the named device, requests control only for a trainer with a
 * Control Point and answers the rebuilt [`DevicesDto`]. An unknown id is a
 * non-retryable `ErrorDto`. The Tauri command's parameter is `device_id`, so
 * the invoke payload is `{ deviceId }`.
 */
export const pairDevice = (deviceId: string) =>
  invoke<DevicesDto>("pair_device", { deviceId });

/**
 * Forget a paired device (BE-49, DEV-11; UI-34's Forget dialog confirm): the
 * core disconnects it when connected, removes it from the registry and from
 * every metric's source priority and drops the remembered row, answering the
 * rebuilt [`DevicesDto`]. Payload `{ deviceId }`.
 */
export const forgetDevice = (deviceId: string) =>
  invoke<DevicesDto>("forget_device", { deviceId });

/**
 * The devices read (BE-50, DEV-04, A-BLE-5; UI-34's L08 table and UI-35's
 * Devices card): one rebuilt [`DevicesDto`] of the whole device surface — the
 * runtime probe answer, one row per registry entry (kind, signal, role,
 * state, capabilities), the four fixed priority rows and the four resolved
 * source rows. Takes no arguments; the screen keeps no device state of its
 * own and re-reads this after `setDeviceRole` / `setSourcePriority`.
 */
export const devicesState = () => invoke<DevicesDto>("devices_state");

/**
 * The live-values read of the Devices route (ISSUE-238, BE-52): one
 * [`DeviceReadingsDto`] of the whole device surface — one row per registry
 * device with the newest value per metric it supplies (freshest-or-absent:
 * `value`, `ageMs`, `stale` against the 2 s LIVE-06 threshold) and the five
 * value types in fixed order (power, cadence, heartRate, speed, target) with
 * their resolving device, plus `ergRegulatesOn` (`<device>:power` of the
 * control device the ERG loop regulates on). Destructive drain on the core
 * side: the Devices screen polls it at 1 Hz while the route is open and
 * devices are listed, and never while a ride owns the port. Takes no
 * arguments.
 */
export const deviceReadings = () => invoke<DeviceReadingsDto>("device_readings");

/**
 * The connection-log export preview (RC-09, BE-51, A-BLE-6; UI-35's
 * Connection log card): the format asked for, the newest finalised ride that
 * carries a connection log (`rideId: null`, `entryCount: 0`,
 * `suggestedFileName: null` when none) and the suggested file name the core
 * computes — the UI builds no name. Payload `{ format }`.
 */
export const connectionLogPreview = (format: ConnectionLogFormat) =>
  invoke<ConnectionLogPreviewDto>("connection_log_preview", { format });

/**
 * Write the stored connection log of `rideId` to the path the athlete chose
 * in the save dialog (RC-09, BE-51, A-BLE-6; UI-35's Export JSON / Export
 * text): atomic — a temp file beside the target, then a rename — and answers
 * what was written (file name, size, entry count, full path as `place`). The
 * save dialog is the existing `pick_export_destination`. Payload
 * `{ rideId, format, destinationPath }`.
 */
export const exportConnectionLog = (
  rideId: string,
  format: ConnectionLogFormat,
  destinationPath: string
) =>
  invoke<ConnectionLogExportDto>("export_connection_log", {
    rideId,
    format,
    destinationPath
  });

/**
 * Set one metric's source priority order, highest first (BE-16, DEV-04;
 * UI-34's priority editing) and answer the running snapshot. The Tauri
 * command's parameters are `metric` and `order`, so the invoke payload is
 * `{ metric, order }`. The screen re-reads `devicesState()` afterwards
 * (A-BLE-5).
 */
export const setSourcePriority = (metric: string, order: readonly string[]) =>
  invoke<SessionStateDto>("set_source_priority", { metric, order });

/**
 * Assign a role to a registered device (BE-16, DEV-04; UI-34's Change role
 * sheet) and answer the rebuilt device lines. The Tauri command's parameters
 * are `device_id` and `role`, so the invoke payload is `{ deviceId, role }`.
 * The screen re-reads `devicesState()` afterwards (A-BLE-5).
 */
export const setDeviceRole = (deviceId: string, role: string) =>
  invoke<DeviceLineDto[]>("set_device_role", { deviceId, role });

// ---- v0.4 sync surface (UI-36; RC-10, RC-11, BE-62, BE-64, BE-66) ---------
//
// The nine sync commands the plan fixes (RC-10 `sync_switches`,
// `set_sync_switch`; RC-11 `sync_status`, `sync_audit`, `set_credential`,
// `sync_now`, `repair_ride`, `sync_conflict`, `resolve_conflict`) and the
// payload keys the shell's BE-62 commands take (`apps/laptop/src-tauri/src/
// commands.rs`). UI-36 puts the wrappers on the wire and the fixtures behind
// them; UI-37 … UI-41 call them. The key is input only (`set_credential
// { apiKey }`) and every answer — `SyncStatusDto` / `SyncAuditDto` — carries
// the credential record (`saved`/`lastFour`/`state`) and never the key.

/** The four sync switch words RC-10 fixes (`SyncSwitchDto.kind`). */
export type SyncSwitchKind = "metadata" | "plannedWorkouts" | "templateLibrary" | "rideUpload";

/** The three conflict choices RC-11 fixes (`ResolveConflictDto.choice`). */
export type ConflictChoice = "keepLocal" | "keepRemoteMetadata" | "detach";

/**
 * The destination's four switch rows in their fixed order (RC-10, SYNC-16;
 * UI-37's switch rows). `setSyncSwitch` answers the same rebuilt four rows.
 */
export const syncSwitches = () => invoke<SyncSwitchesDto>("sync_switches");

/**
 * Write one of the destination's four switches (RC-10, BE-62, SYNC-16) and
 * answer the four stored rows. Payload `{ kind, enabled }`; an unknown kind is
 * refused non-retryably by the core.
 */
export const setSyncSwitch = (kind: SyncSwitchKind, enabled: boolean) =>
  invoke<SyncSwitchesDto>("set_sync_switch", { kind, enabled });

/**
 * Opt one field of a destination's field mapping in or out (UI-48, SYNC-12,
 * BE-81) and answer the stored mapping after commit — the four fields with
 * their source values and opt-outs and the `3 of 4` count. Payload
 * `{ destination, field, enabled }`: `destination` is `strava` (or
 * `intervals`), `field` is `name`, `description`, `privacy` or `sportType`; an
 * unknown word is refused non-retryably and writes nothing. A changed mapping
 * applies to the next upload attempt; nothing is uploaded here.
 */
export const setFieldMapping = (destination: string, field: string, enabled: boolean) =>
  invoke<FieldMappingDto>("set_field_mapping", { destination, field, enabled });

// ---- UI-49: the ATHLETE VALUES control, the proposal dialog, Garmin ------

/** The three direction words of the ATHLETE VALUES control (UI-49, SYNC-15). */
export type AthleteValueDirectionWord = "off" | "download" | "twoWay";

/**
 * Write the athlete-value direction of the Intervals.icu destination (UI-49,
 * SYNC-15, BE-84) and answer the athlete-value state read after the write —
 * the direction, whether the `metadata` switch is on, the stored FTP, the
 * athlete record, the proposal on the table and the conflict statement.
 * Payload `{ direction }` with `off`, `download` or `twoWay`; an unknown word
 * is refused non-retryably and writes nothing. Nothing is requested here.
 */
export const setAthleteValueDirection = (direction: AthleteValueDirectionWord) =>
  invoke<AthleteValuesDto>("set_athlete_value_direction", { direction });

/**
 * Accept the athlete-value proposal on the table (UI-49, SYNC-15, NFR-45;
 * BE-84): an ordinary confirmed FTP write through WKT-16's path — the stored
 * FTP becomes the proposed value, the athlete record names `intervals` and
 * the fetch instant, the proposal is cleared and a running ride applies the
 * value from the next segment boundary. Takes no arguments; the answer is the
 * athlete-value state after the write.
 */
export const acceptAthleteValueProposal = () =>
  invoke<AthleteValuesDto>("accept_athlete_value_proposal");

/**
 * Decline the athlete-value proposal on the table (UI-49, SYNC-15; BE-84):
 * the stored FTP, the athlete record and the direction are untouched and the
 * same remote value is not offered again. Takes no arguments; the answer is
 * the athlete-value state after the decline (`proposal: null`).
 */
export const declineAthleteValueProposal = () =>
  invoke<AthleteValuesDto>("decline_athlete_value_proposal");

/**
 * One athlete-value run of the Intervals.icu destination (UI-49, SYNC-15;
 * BE-84): the documented athlete read behind the direction and the `metadata`
 * switch. A remote FTP arrives as a proposal and the stored FTP is never
 * written by this call. Takes no arguments; the answer carries the run's
 * outcome word, the redacted reason (never a key) and the athlete-value state
 * read right after the run.
 */
export const syncAthleteValues = () => invoke<AthleteValueRunDto>("sync_athlete_values");

/**
 * The destination's sync status (RC-11, BE-62, SYNC-07/SYNC-09; UI-37): the
 * aggregate state word, the last upload instant, the queue rows, the
 * credential record and the four switches. Takes no arguments.
 */
export const syncStatus = () => invoke<SyncStatusDto>("sync_status");

/**
 * Attempt every queued ride now (RC-11, BE-62, SYNC-06; UI-37 `Sync now`),
 * regardless of its wait, with actor `manual` on the audit rows; answers the
 * status after the run. Takes no arguments.
 */
export const syncNow = () => invoke<SyncStatusDto>("sync_now");

/**
 * The athlete's answer to the switch-on prompt `Upload the N earlier rides?`
 * (Q50 = c, UI-37): `upload` queues every earlier ride oldest first, with
 * actor `manual` on its audit rows and its original start time; `keepLocal`
 * queues nothing. Payload `{ answer }`; the answer is the status after.
 */
export type EarlierRidesAnswer = "upload" | "keepLocal";

/**
 * How many finalised rides carry no sync state yet — the N of the switch-on
 * prompt `Upload the N earlier rides?` (Q50 = c, UI-37, BE-60's
 * `earlier_ride_count`). Takes no arguments (`sync_earlier_count {}`);
 * read-only, no request.
 */
export const syncEarlierCount = () => invoke<number>("sync_earlier_count");

/**
 * Apply the athlete's answer to the switch-on prompt (Q50 = c, UI-37): the
 * `enqueue_earlier_rides { answer }` command with `upload` or `keepLocal`.
 * Nothing is queued while `ride upload` is off (SYNC-16); an unknown word is
 * refused non-retryably. The answer is the freshly read status.
 */
export const enqueueEarlierRides = (answer: EarlierRidesAnswer) =>
  invoke<SyncStatusDto>("enqueue_earlier_rides", { answer });

/**
 * Save or rotate one destination's key/token (RC-11, BE-61, BE-62, SYNC-09;
 * UI-38 `Save key` / `Replace key`; issue 455 per-provider): `destination` is
 * the required provider word (`intervals`, `strava` or `garmin`) and `apiKey`
 * the typed key/token. The key is input only and never echoed back, logged or
 * stored in SQLite; the answer is the freshly read status
 * (`saved`/`lastFour`/`state`). The Tauri command's parameters are
 * `destination` and `api_key`, so the invoke payload is
 * `{ destination, apiKey }`. With no keystore the core refuses non-retryably
 * and saves nothing.
 */
export const setCredential = (destination: string, apiKey: string) =>
  invoke<SyncStatusDto>("set_credential", { destination, apiKey });

/**
 * Probe one destination with its stored key (Operator finding V17-3,
 * 2026-12-25; issue 455): the lightweight authenticated read the sync screen
 * makes right after a key was saved — no ride is uploaded. Payload
 * `{ destination }` (`intervals`, `strava` or `garmin`, required); the answer
 * carries the status read after the probe, the outcome word (`accepted`,
 * `rejected`, `failed`), the HTTP status and the redacted reason — never the
 * key.
 */
export const probeCredential = (destination: string) =>
  invoke<SyncProbeDto>("probe_credential", { destination });

/**
 * The append-only sync audit log (RC-11, BE-62, SYNC-07; UI-39): `null` for
 * every row, a ride id for that ride's rows only. The Tauri command's
 * parameter is `ride_id: Option<String>`, so the invoke payload is
 * `{ rideId }` (`{ rideId: null }` asks for the whole log — the key is still
 * sent so the shape never depends on the argument).
 */
export const syncAudit = (rideId: string | null) =>
  invoke<SyncAuditDto>("sync_audit", { rideId });

/**
 * The sync audit log export preview (UI-39, SYNC-07): the rows an
 * `Export log` would write for `rideId` (`null` for the whole log), their
 * count and the core's suggested file name. Payload `{ rideId }`;
 * `entryCount: 0` with `suggestedFileName: null` is the empty-log shape — the
 * screen offers no export then.
 */
export const syncAuditPreview = (rideId: string | null) =>
  invoke<SyncAuditPreviewDto>("sync_audit_preview", { rideId });

/**
 * Write the sync audit log (the whole log or `rideId`'s rows) as plain text
 * to the path the athlete chose in the OS save dialog (UI-39, SYNC-07).
 * Payload `{ rideId, destinationPath }`; the answer is the written state
 * (file name, size, row count, full path). An empty path, an unknown ride id
 * and an unwritable directory are refused non-retryably.
 */
export const exportSyncAudit = (rideId: string | null, destinationPath: string) =>
  invoke<SyncAuditExportDto>("export_sync_audit", { rideId, destinationPath });

/**
 * Manual re-sync and repair of one ride (RC-11, BE-64, SYNC-08; UI-40
 * `Repair`): reset the backoff, queue a never-uploaded ride, audit with actor
 * `manual` and attempt the upload at once. Payload `{ rideId }`; the answer is
 * the status after the repair.
 */
export const repairRide = (rideId: string) =>
  invoke<SyncStatusDto>("repair_ride", { rideId });

/**
 * Read one ride's conflict record (RC-11, BE-66, SYNC-05; UI-40): the reason
 * word, the differing fields (`field`, `localValue`, `remoteValue`) and the
 * detection instant. Payload `{ rideId }`; a ride with no conflict record is
 * a non-retryable `ErrorDto`.
 */
export const syncConflict = (rideId: string) =>
  invoke<SyncConflictDto>("sync_conflict", { rideId });

/**
 * Close an open conflict with the athlete's choice (RC-11, BE-66, SYNC-05;
 * UI-40 `Keep local` / `Keep remote` / `Detach`). Payload `{ rideId, choice }`
 * with the literal `keepLocal`, `keepRemoteMetadata` or `detach`; the answer
 * is the freshly read status. A closed or missing conflict and an unknown
 * choice word are refused non-retryably.
 */
export const resolveConflict = (rideId: string, choice: ConflictChoice) =>
  invoke<SyncStatusDto>("resolve_conflict", { rideId, choice });

/**
 * `Disconnect` one provider (Q42 = a, SYNC-16, BE-62; UI-41; issue 455):
 * delete that destination's stored key/token from the keystore, clear its
 * credential record and return its four switches to off. Every other
 * provider, every ride, every queue row and the audit log stay; nothing is
 * deleted locally or remotely and no request is made. Payload
 * `{ destination }` (`intervals`, `strava` or `garmin`, required); the answer
 * is the freshly read status — that destination's `credential.state` none,
 * its switches off, the queue rows and counts kept.
 */
export const disconnect = (destination: string) =>
  invoke<SyncStatusDto>("disconnect", { destination });

// ---- Backup and restore wrappers (UI-44; DATA-10, DSN-08, Q32 = c) ---------
//
// The backup and restore flow (`ui/src/screens/BackupFlow.ts`) is the one
// caller: every command name and payload key below is the one BE-73 fixed for
// the shell surface (`backup_store`, `restore_backup`) plus the read and the
// open-dialog command UI-44 adds (`backup_preview`, `restore_preview`,
// `pick_backup_file`). The UI formats no date and picks no path: the core
// computes the backup name, and the OS dialogs answer the chosen path or
// `null` on cancel (a cancel writes nothing and is not an error).

/**
 * The save dialog's default file name for a backup (UI-44, DATA-10, D-V4-16):
 * the core computes `statsbiker-backup-YYYYMMDD-HHMMSS.json` from the shell
 * clock's local backup stamp. The UI passes the name to
 * `pick_export_destination { suggestedFileName }`. No arguments (`{}`).
 */
export const backupPreview = () => invoke<BackupPreviewDto>("backup_preview");

/**
 * Open the native OS open dialog for a backup document (UI-44, DATA-10; the
 * open-dialog sibling of `pick_export_destination`): resolves to the chosen
 * path or `null` when the operator cancelled — a cancel reads nothing and is
 * not an error. No UI module imports a dialog plugin or touches the Tauri
 * global — these wrappers are the one entry. No arguments (`{}`).
 */
export const pickBackupFile = () => invoke<string | null>("pick_backup_file");

/**
 * Write the full-store backup document to the path the operator chose
 * (DATA-10, BE-73, UI-44): atomic — a temp file beside the target, then a
 * rename — and answers the written state (file name, size, ride count, full
 * path as `place`). The Tauri command's parameter is `destination_path`, so
 * the invoke payload is `{ destinationPath }`.
 */
export const backupStore = (destinationPath: string) =>
  invoke<BackupResultDto>("backup_store", { destinationPath });

/**
 * The facts of a backup document before the destructive confirmation
 * (UI-44, DATA-10): its `format_version` and how many rides it lists. Reading
 * the facts writes nothing; a document whose version is newer than this app
 * reads is refused non-retryably, naming the version. Payload
 * `{ sourcePath }`.
 */
export const restorePreview = (sourcePath: string) =>
  invoke<RestorePreviewDto>("restore_preview", { sourcePath });

/**
 * Restore the backup document at `sourcePath` into this fresh instance
 * (DATA-10, BE-73, UI-44): only the flow's destructive confirmation calls it,
 * always with `confirmed: true`; without the confirmation the core refuses
 * and changes nothing, and a newer format version or a store that holds rides
 * is refused before any write. The answer is the restore report (format
 * version, rides, templates, settings flag, skipped operational count).
 * Payload `{ sourcePath, confirmed }`.
 */
export const restoreBackup = (sourcePath: string, confirmed: boolean) =>
  invoke<RestoreResultDto>("restore_backup", { sourcePath, confirmed });

// ---- Diagnostics wrappers (UI-45; RC-12, BE-78, PLT-10, PLT-12) ------------
//
// The two commands the diagnostics screen calls (BE-78's shell surface,
// `apps/laptop/src-tauri/src/commands.rs`): `diagnostics {}` — the local read
// of build, schema, storage, the capability matrix, the connection-log entry
// and the sync summary — and `export_diagnostics { format, destinationPath }`
// — the report write. The save dialog is the existing
// `pick_export_destination`, and nothing is uploaded (DSN-09 decision 8).

/** The two diagnostics report formats RC-12 fixes (`json | text`). */
export type DiagnosticsFormat = "json" | "text";

/**
 * The local diagnostics read (BE-78, RC-12, PLT-10, PLT-12, DSN-09; UI-45's
 * sections): the build version, the schema version, the storage facts, the
 * four capability rows in fixed order (Q52 = a), the existing BE-51
 * connection-log preview and the RC-11 sync summary while a destination is
 * configured (`null` otherwise). Read-only; nothing is uploaded. Takes no
 * arguments (`diagnostics {}`).
 */
export const diagnostics = () => invoke<DiagnosticsDto>("diagnostics");

/**
 * Write the diagnostics report as JSON or plain text to the path the athlete
 * chose in the OS save dialog (BE-78, RC-12, DEV-10; UI-45's `Export
 * report`): both formats render the same entries and the answer is the
 * written state (format, file name, byte count, full path as `place`).
 * Payload `{ format, destinationPath }`.
 */
export const exportDiagnostics = (format: DiagnosticsFormat, destinationPath: string) =>
  invoke<DiagnosticsReportDto>("export_diagnostics", { format, destinationPath });

// ---- Error reports wrappers (PLT-25, DSN-09 Error reports screen) ----------
//
// The three commands the Error reports screen calls. They read, clear and
// export the `<data-dir>/errors` directory through a port that does not wait
// for the store, so the screen opens while `Startup::Failed` — the state the
// operator is in when the last launch died. Nothing is uploaded.

/**
 * The error reports the device holds, newest first (at most ten and 256 KB of
 * text): the launch breadcrumb, Android crashes, Kotlin start failures, Rust
 * panics and start errors. Takes no arguments (`error_reports {}`).
 */
export const errorReports = () => invoke<ErrorReportsDto>("error_reports");

/**
 * Delete every error report on the explicit operator action
 * (`clear_error_reports {}`, confirmed on the screen) and answer the list
 * after the delete (empty).
 */
export const clearErrorReports = () => invoke<ErrorReportsDto>("clear_error_reports");

/**
 * Write one report (`reportFileName`) or all of them (`null`) as one plain
 * text file to the path the operator chose in the save dialog (PLT-25). The
 * answer is the written state (`format: "text"`), rendered like the
 * diagnostics export's written line. Payload `{ reportFileName,
 * destinationPath }`; nothing is uploaded.
 */
export const exportErrorReports = (reportFileName: string | null, destinationPath: string) =>
  invoke<DiagnosticsReportDto>("export_error_reports", { reportFileName, destinationPath });

/**
 * Record one failed app-shell start as an error report (`record_boot_failure
 * { failure }`, PLT-25, DSN-09): the shell's `boot()` calls it once when the
 * start lands in the error state (a start read that never answered or failed)
 * with the error message, the action (the pending read), the route, the
 * version, the failure time and the boot phase trail. The core writes one
 * `start-error-<epoch>.txt` into the error-report directory under the same
 * caps as every other report, so the Error reports screen and the diagnostics
 * export carry it; nothing is uploaded. A start that finished calls it not at
 * all.
 */
export const recordBootFailure = (failure: BootFailureDto) =>
  invoke<void>("record_boot_failure", { failure });

// ---- Setup wrappers (UI-47; RC-13, BE-79, PLT-21, DSN-08, Q47 = a) --------
//
// The three commands the setup screen calls, fixed by RC-13 and implemented in
// the shell by BE-79 (`apps/laptop/src-tauri/src/commands.rs`): `setup_state {}`
// — the first-run flag, the permission rows the platform actually raises
// (empty on the Linux laptop, Q47 = a) and the athlete block; `ask_permission
// { row }` — raise that one OS dialog and answer the rebuilt `SetupDto`; and
// `complete_setup { ftpW, maxHrBpm, maxHrSource }` — validate through the
// WK-16 / ANA-12 settings rules, write the values, mark the first run done and
// answer the rebuilt `SetupDto` with `firstRun: false`. The athlete edits go
// through the Settings block's own commands (`save_settings`, `save_max_hr`).

/**
 * The setup read (BE-79, RC-13, PLT-21, §8.11; UI-47): the first-run flag,
 * the permission rows the platform raises (possibly none — Q47 = a), and the
 * athlete block with its defaults visible. Takes no arguments
 * (`setup_state {}`); read-only and raises no OS dialog.
 */
export const setupState = () => invoke<SetupDto>("setup_state");

/**
 * Ask the platform for one permission row (BE-79, RC-13, PLT-21; UI-47's
 * permission rows): raises that one system dialog and answers the rebuilt
 * `SetupDto` (the row's state moves to `granted` or `denied`; on a platform
 * with no dialog the rows do not change). Payload `{ row }`.
 */
export const askPermission = (row: string) => invoke<SetupDto>("ask_permission", { row });

/**
 * Finish the first-run setup (BE-79, RC-13, PLT-21, WKT-16, ANA-12; UI-47's
 * `Continue`): the core validates FTP (150–400 W) and the optional
 * `measured` / `estimated` max-HR pair, writes both through the settings
 * paths and marks the first run done, answering the rebuilt `SetupDto` with
 * `firstRun: false`. Payload `{ ftpW, maxHrBpm, maxHrSource }`; a refused
 * value changes nothing.
 */
export const completeSetup = (
  ftpW: number,
  maxHrBpm: number | null,
  maxHrSource: string | null
) => invoke<SetupDto>("complete_setup", { ftpW, maxHrBpm, maxHrSource });

/**
 * Open this app's OS settings screen for one denied permission row (BE-94,
 * UI-51, PLT-21, §8.11): the route a denied row offers beside `Retry`. The
 * core opens the row's OS settings screen and answers the rebuilt
 * `SetupDto`; a platform with no such route (the Linux laptop, Q47 = a)
 * refuses with a non-retryable `ErrorDto`. Payload `{ row }`.
 */
export const openPermissionSettings = (row: string) =>
  invoke<SetupDto>("open_permission_settings", { row });

// ---- Screen-awake wrapper (BE-102; PLT-22, D-APK-12 (4)) -------------------

/**
 * Hold the display awake while the workout screen is visible (PLT-22,
 * BE-101, BE-102): `true` on the workout screen's mount, `false` on its
 * unmount, so the flag is set exactly while the screen is on show. On the
 * phone the shell sets `FLAG_KEEP_SCREEN_ON` on the activity window; on the
 * Linux laptop it holds the desktop session's D-Bus inhibition (issue 659).
 * No answer is read and a refusal is the caller's to swallow — the ride never
 * depends on the screen flag.
 * Payload `{ awake }`.
 */
export const setScreenAwake = (awake: boolean) =>
  invoke<void>("set_screen_awake", { awake });

// ---- Fullscreen wrapper (issue 658) ----------------------------------------

/**
 * Switch the laptop ride window to and from OS fullscreen (issue 658). The
 * shell's `set_fullscreen` command takes the calling window from Tauri and
 * answers `()`; a platform without a desktop window (the Android phone)
 * refuses with a non-retryable `ErrorDto`, which the caller swallows like
 * `set_screen_awake` — the button keeps its state. Payload `{ fullscreen }`.
 */
export const setFullscreen = (fullscreen: boolean) =>
  invoke<void>("set_fullscreen", { fullscreen });

// ---- System back (Android hardware key / gesture; issue 437) --------------

/**
 * What one `back-button` registration answers: the plugin listener of Tauri's
 * `app` plugin, whose `unregister()` removes the listener again.
 */
export type BackButtonSubscription = {
  unregister?: () => Promise<void>;
};

/**
 * The system back source: registers the press handler and answers the
 * subscription. The default reads `window.__TAURI__.app.onBackButtonPress`
 * (Tauri's `back-button` event of the `app` plugin — the very listener
 * `AppPlugin.kt` on Android checks before it hands the press to the page
 * instead of finishing the activity itself); tests install a fake through
 * [`setBackBridge`].
 */
export type BackBridge = (
  handler: () => void
) => Promise<BackButtonSubscription | void>;

/** The default bridge — the one read of the Tauri global outside the transport. */
const defaultBackBridge: BackBridge = (handler) => {
  const onBack = window.__TAURI__?.app?.onBackButtonPress;
  if (typeof onBack !== "function") {
    return Promise.reject(new Error("not running inside the shell"));
  }
  return onBack(handler);
};

let backBridge: BackBridge | null = null;

/** Install a back bridge (tests); null restores the default — the Tauri global. */
export function setBackBridge(next: BackBridge | null): void {
  backBridge = next;
}

/**
 * Subscribe to the Android system back press (issue 437): the hardware key or
 * the gesture. Registers a JS listener on the `app` plugin's `back-button`
 * event, so `AppPlugin.kt` triggers the event instead of calling
 * `activity.onBackPressed()` → `finish()`; the shell (`ui/src/app.ts`) then
 * decides what the press means. Answers the unsubscribe: the listener is
 * removed again and a press arriving meanwhile is dropped. Outside the shell
 * (the laptop, the dev browser, a test without a bridge) the registration
 * fails silently and the returned unsubscribe does nothing — the laptop has no
 * Android back key.
 */
export function onSystemBack(handler: () => void): () => void {
  const bridge = backBridge ?? defaultBackBridge;
  let active = true;
  let listener: BackButtonSubscription | null = null;
  let registered = false;
  const unregisterListener = (): void => {
    const unregister = listener?.unregister;
    if (registered && typeof unregister === "function") {
      registered = false;
      void unregister().catch(() => undefined);
    }
  };
  void bridge(() => {
    if (active) handler();
  })
    .then((answer) => {
      listener = answer ?? null;
      registered = true;
      // The shell unmounted while the registration was on its way: the
      // listener is removed again as soon as it exists.
      if (!active) unregisterListener();
    })
    .catch(() => undefined);
  return () => {
    active = false;
    unregisterListener();
  };
}

// ---- Live notification tap (Android; issue 699) ---------------------------

/** The synchronous read of the notification-tap flag: `RideOpen.Bridge.pending()`. */
export type RideOpenBridge = () => boolean;

/** The default bridge — the one read of `window.__sbRideOpen`. */
const defaultRideOpenBridge: RideOpenBridge = () => {
  const bridge = window.__sbRideOpen;
  if (typeof bridge?.pending !== "function") return false;
  return bridge.pending() === true;
};

let rideOpenBridge: RideOpenBridge | null = null;

/** Install a tap bridge (tests); null restores the default — the WebView bridge. */
export function setRideOpenBridge(next: RideOpenBridge | null): void {
  rideOpenBridge = next;
}

/**
 * Read the notification-tap flag synchronously once (issue 699): true when
 * the app was opened from the live notification's content intent. The Kotlin
 * side clears the flag on the first read, so the boot lands on the Ride
 * screen once and a later boot stays where the shell paints it. Outside the
 * Android shell (laptop, dev browser, tests without a bridge) it answers false.
 */
export function readOpenRideRequest(): boolean {
  const bridge = rideOpenBridge ?? defaultRideOpenBridge;
  try {
    return bridge() === true;
  } catch {
    return false;
  }
}

/**
 * Subscribe to a warm notification tap (issue 699): the Android activity's
 * `onNewIntent` dispatches the DOM event `sb-open-ride` on the live page.
 * Answers the unsubscribe.
 */
export function onOpenRide(handler: () => void): () => void {
  const listener = (): void => handler();
  window.addEventListener("sb-open-ride", listener);
  return () => window.removeEventListener("sb-open-ride", listener);
}

/**
 * Leave the app (issue 437): the system back press on `home` has no route edge
 * to walk, so the shell asks the platform to leave — on the phone the running
 * activity finishes (Android's own root back), on a platform with no Android
 * system back the command changes nothing. The shell calls it and nothing
 * else: a refusal leaves the press a no-op and the next press asks again.
 */
export const leaveApp = () => invoke<void>("leave_app");

// ---- Cluster-Sync-MVP (CLU-01/02/22, PLT-08/13; plan §5.6) -----------------
//
// The seven commands of the LAN cluster surface read `crates/sb-ipc/src/cluster.rs`
// (`ClusterStateDto`, plan §5.5). Every command answers the full state — no
// delta — so the screen re-renders from one snapshot. The card-4 shell wiring
// registers the commands; until then the fixture transport answers them.

/**
 * The cluster read (`cluster_state`): this device, the mDNS neighbours, the
 * trust list, the refused peers, the running pairing code (or null) and the
 * protocol/data versions. Takes no arguments.
 */
export const clusterState = () => invoke<ClusterStateDto>("cluster_state");

/**
 * Start a fresh discovery window (`cluster_scan`): re-arms the 3 s settle
 * window of the core and answers the full state. The Cluster screen's first
 * read on mount and its `Retry` call this; the 1 Hz `cluster_state` poll does
 * not re-arm the window (issue 499, CLU-01).
 */
export const clusterScan = () => invoke<ClusterStateDto>("cluster_scan");

/**
 * Open the admitting side's pairing session (`cluster_start_pairing`): the
 * answer carries `pairing { code, validForMs, rollsInMs }`. Takes no arguments.
 */
export const clusterStartPairing = () => invoke<ClusterStateDto>("cluster_start_pairing");

/**
 * Cancel the running pairing session (`cluster_cancel_pairing`): the answer
 * carries `pairing: null`. Takes no arguments.
 */
export const clusterCancelPairing = () => invoke<ClusterStateDto>("cluster_cancel_pairing");

/**
 * Redeem the six-digit code shown on the other device (`cluster_pair_with_code`,
 * payload `{ deviceId, code }` — the code is the raw six digits, the UI groups
 * it as `418 907` only for display).
 */
export const clusterPairWithCode = (deviceId: string, code: string) =>
  invoke<ClusterStateDto>("cluster_pair_with_code", { deviceId, code });

/** Open the trusted link to a paired device (`cluster_connect`, `{ deviceId }`). */
export const clusterConnect = (deviceId: string) =>
  invoke<ClusterStateDto>("cluster_connect", { deviceId });

/** Close the trusted link, keeping the trust row (`cluster_disconnect`, `{ deviceId }`). */
export const clusterDisconnect = (deviceId: string) =>
  invoke<ClusterStateDto>("cluster_disconnect", { deviceId });

/** Remove the device from the trust list (`cluster_unpair`, `{ deviceId }`). */
export const clusterUnpair = (deviceId: string) =>
  invoke<ClusterStateDto>("cluster_unpair", { deviceId });
