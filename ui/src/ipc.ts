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
  SessionStateDto,
  SummaryDto,
  WorkoutLibraryDto
} from "./ipc.generated";

export type {
  BlockDto,
  CapabilitiesDto,
  DeviceLineDto,
  ErrorDto,
  GraphPointDto,
  HomeDto,
  IntervalAvgDto,
  LibrarySlotDto,
  LiveGraphDto,
  LiveReadoutDto,
  LiveSampleDto,
  NoticeDto,
  OverviewBlockDto,
  PairedDto,
  PlanDto,
  PlannedEntryDto,
  PreRideDto,
  ProfileBlockDto,
  ProfileRepeatDto,
  RepeatControlDto,
  RideGraphDto,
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

/**
 * The athlete values the laptop L02 check edits (UI-19; PLT-15, WKT-16,
 * WKT-19): a partial patch of the FTP in watts and the stored start scale in
 * percent. At least one value is set.
 */
export interface SaveSettingsPatch {
  readonly ftpW?: number;
  readonly startScalePercent?: number;
}

/**
 * Write the athlete values the laptop check edits (UI-19, PLT-15: the laptop
 * check is the one edit surface, one stored value behind both clients) and
 * get the rebuilt pre-ride DTO back. The core recomputes `effectiveFtpW` and
 * `ftpIsDefault` from the stored values, so the screen re-renders from this
 * answer and computes nothing itself (ADR-0006).
 *
 * Recorded contract gap: BE-06 fixes the command name `save_settings`, but
 * sb-ipc has no settings DTO yet (BE-01 lands the settings port) — the request
 * is a partial patch and the answer is the PreRideDto the check renders; a
 * follow-up RC card adds the typed DTO and this signature switches to the
 * generated type.
 */
export const saveSettings = (patch: SaveSettingsPatch) =>
  invoke<PreRideDto>("save_settings", { ...patch });

/**
 * The ride summary read (UI-15; WKT-23, RC-03): the statistics, the seven
 * zones with the Sweet Spot band, the interval table, the ride graph, the
 * devices used and the sync state per destination. The command name is the
 * one BE-06 fixes for the shell (`ride_summary`); the screen fetches it once
 * on mount.
 */
export const rideSummary = () => invoke<SummaryDto>("ride_summary");
