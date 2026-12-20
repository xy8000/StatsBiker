// The only file allowed to touch the Tauri IPC surface. Every command the UI
// may call is listed here; the DTO types come from the generated module so the
// Rust DTOs in `sb-ipc` stay the single source (Q5 = b).
//
// The seam: every wrapper goes through one `invoke()` which calls the active
// transport — the Tauri bridge by default, or whatever setTransport() installed
// (tests, the dev fixture backend). The default transport is the one and only
// place in the UI that reads the Tauri global, and every failure leaves as an
// ErrorDto (`message`, `retryable`) for the screens.

import type {
  AthleteSettingsDto,
  CapabilitiesDto,
  DeleteRideResultDto,
  DuplicateCandidateDto,
  ErrorDto,
  ExportFormatDto,
  ExportPreviewDto,
  ExportResultDto,
  HistoryDto,
  HistoryQueryDto,
  HomeDto,
  MergeResultDto,
  MergeRidesDto,
  PairedDto,
  PreRideDto,
  RetentionPolicyDto,
  RetentionPreviewDto,
  RetentionStateDto,
  SaveSettingsDto,
  SessionStateDto,
  SummaryDto,
  WorkoutLibraryDto
} from "./ipc.generated";

export type {
  ExportFormatDto,
  ExportPreviewDto,
  ExportResultDto,
  HrZoneTimeDto,
} from "./ipc.generated";

export type {
  AthleteSettingsDto,
  EstimateMaxHrDto,
  HeartRateZoneDto,
  PowerBandDto,
  PowerZoneDto,
  SaveMaxHrDto,
} from "./ipc.generated";

export type {
  BlockDto,
  CapabilitiesDto,
  DeleteRideResultDto,
  DeviceLineDto,
  DuplicateCandidateDto,
  ErrorDto,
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
  NoticeDto,
  OverviewBlockDto,
  PairedDto,
  PlanDto,
  PlannedEntryDto,
  PreRideDto,
  ProfileBlockDto,
  ProfileRepeatDto,
  RepeatControlDto,
  RetentionPolicyDto,
  RetentionPreviewDto,
  RetentionStateDto,
  RideGraphDto,
  SaveSettingsDto,
  SessionStateDto,
  SignalDto,
  SummaryDto,
  SummaryIntervalDto,
  SweetSpotDto,
  SyncStateDto,
  TargetDto,
  TargetValueDto,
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
    };
  }
}

/** The default transport — the one and only read of the Tauri global. */
const defaultTransport: Transport = (command, args) => {
  const bridge = window.__TAURI__;
  if (!bridge) {
    return Promise.reject({
      message: "not running inside the shell",
      retryable: false
    } satisfies ErrorDto);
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
    const candidate = error as { message?: unknown; retryable?: unknown };
    if (typeof candidate.message === "string") {
      return { message: candidate.message, retryable: candidate.retryable === true };
    }
  }
  if (error instanceof Error) return { message: error.message, retryable: false };
  return { message: String(error), retryable: false };
}

/** The single path every command wrapper takes. */
function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const call = transport ?? defaultTransport;
  return call(command, args)
    .then((value) => value as T)
    .catch((error: unknown) => Promise.reject(toErrorDto(error)));
}

export const capabilities = () => invoke<CapabilitiesDto>("capabilities");

/**
 * The home read (UI-07): preselected workout, planned entries dated today,
 * remembered device lines, the unfinished-ride marker and the free-ride
 * switch. The screen fetches it once on mount and on re-entry (plan §2.4);
 * the command arrives with the shell surface of BE-06.
 */
export const homeState = () => invoke<HomeDto>("home_state");

export const pairTrainer = (timeoutMs: number) =>
  invoke<PairedDto>("pair_trainer", { timeoutMs });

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
 * running in SIM with manual resistance and no target. The shell opens the
 * ride record, publishes the running snapshot (its live readout carries
 * `freeRide: true` and the `resistanceLevel` stat) and starts the 1 Hz tick
 * thread; the answer is that snapshot, seeded into the 04 Workout screen
 * exactly like `go`.
 */
export const startFreeRide = () => invoke<SessionStateDto>("start_free_ride");

/**
 * Set the free ride's manual SIM resistance in percent (WKT-26, BE-22): the
 * value is bounded 0…=100 and written through the trainer port's resistance
 * command; the answer is the snapshot with the new `resistanceLevel`. No
 * setpoint is written and a planned ride refuses it.
 */
export const setResistance = (percent: number) =>
  invoke<SessionStateDto>("set_resistance", { percent });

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
 * Write the athlete FTP the laptop check edits (UI-19, PLT-15: the laptop
 * check is the one edit surface, one stored value behind both clients) and
 * get the rebuilt pre-ride DTO back. A partial patch of the FTP in watts,
 * typed as the generated `SaveSettingsDto` of BE-06 (`{ ftpW?: number }`);
 * there is no start-scale field (operator rule 2026-12-20: every new ride
 * starts at 100 % of the base FTP). The core recomputes `effectiveFtpW` and
 * `ftpIsDefault` from the stored values, so the screen re-renders from this
 * answer and computes nothing itself (ADR-0006).
 *
 * The Tauri command's parameter is named `patch` (BE-06's `save_settings`
 * takes `patch: SaveSettingsDto`), so the invoke payload is `{ patch }`, not
 * the fields spread at the top level.
 */
export const saveSettings = (patch: SaveSettingsDto) =>
  invoke<PreRideDto>("save_settings", { patch });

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
 * changes. The answer never carries an export file. Payload `{ rideId,
 * confirmed }`.
 */
export const deleteRide = (rideId: string, confirmed: boolean) =>
  invoke<DeleteRideResultDto>("delete_ride", { rideId, confirmed });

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
