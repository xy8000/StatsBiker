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
  CapabilitiesDto,
  ErrorDto,
  HomeDto,
  PairedDto,
  PreRideDto,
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
 * Write the athlete values the laptop check edits (UI-19, PLT-15: the laptop
 * check is the one edit surface, one stored value behind both clients) and
 * get the rebuilt pre-ride DTO back. A partial patch of the FTP in watts and
 * the stored start scale in percent (at least one value set), typed as the
 * generated `SaveSettingsDto` of BE-06 (`{ ftpW?: number; startScalePercent?:
 * number }`). The core recomputes `effectiveFtpW` and `ftpIsDefault` from the
 * stored values, so the screen re-renders from this answer and computes
 * nothing itself (ADR-0006).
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
