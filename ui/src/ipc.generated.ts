// Generated file - do not edit by hand.
// Source: crates/sb-ipc/src/lib.rs (the DTOs derive ts_rs::TS).
// Regenerate: cargo run -p sb-ipc --example export_ts > ui/src/ipc.generated.ts
// Freshness:  cargo test -p sb-ipc --test ts_export (CI fails on diff)
// Do not add command wrappers here; hand-written wrappers live in ipc.ts.

export type SampleDto = { seq: number, tMs: number, powerW: number | null, cadenceRpm: number | null, heartRateBpm: number | null, };

export type RideStateDto = { rideId: string, elapsedMs: number, targetW: number | null, 
/**
 * §9.2 state name, lower-case, as the UI's status strip shows it.
 */
setpoint: string, paused: boolean, enforcing: boolean, samples: number, };

export type ErrorDto = { message: string, retryable: boolean, };

export type CapabilitiesDto = { ble: boolean, ant: boolean, platform: string, };

export type PairedDto = { deviceId: string, control: boolean, power: boolean, cadence: boolean, elapsedMs: number, };

export type RepeatControlDto = { count: number, min: number, max: number, };

export type ProfileRepeatDto = { firstIndex: number, blockCount: number, times: number, };

export type ProfileBlockDto = { index: number, label: string, kind: string, durationS: number, 
/**
 * The block's target as per-mille of FTP (90 % FTP → 900).
 */
heightPermille: number, cadenceRpm: number | null, };

export type WorkoutProfileDto = { blocks: Array<ProfileBlockDto>, repeat: ProfileRepeatDto | null, };

export type WorkoutSummaryDto = { id: string, name: string, description: string, starter: boolean, slotMinutes: number | null, durationS: number, blockCount: number, repeat: RepeatControlDto | null, profile: WorkoutProfileDto, };

export type LibrarySlotDto = { slotMinutes: number, workouts: Array<WorkoutSummaryDto>, };

export type WorkoutLibraryDto = { yourWorkouts: Array<WorkoutSummaryDto>, slots: Array<LibrarySlotDto>, preselectedId: string | null, };

export type PlannedEntryDto = { workoutId: string, name: string, 
/**
 * The local calendar date of the planned session, `YYYY-MM-DD`.
 */
date: string, durationS: number, blockCount: number, profile: WorkoutProfileDto, };

export type DeviceLineDto = { id: string, name: string, role: string, state: string, control: boolean, power: boolean, cadence: boolean, heartRate: boolean, ready: boolean, };

export type HomeDto = { 
/**
 * The workout the chooser highlights as the default choice: today's
 * first planned entry, else the last workout ridden, else the first
 * template in the library (§8.6).
 */
preselectedId: string | null, 
/**
 * Planned workouts dated today (WKT-20), ordered by date; the first is
 * the planned entry the home screen offers.
 */
plannedToday: Array<PlannedEntryDto>, 
/**
 * The remembered devices (DEV-11), one line each; they are `ready`
 * before the first tap when the three-tap path holds.
 */
devices: Array<DeviceLineDto>, 
/**
 * The ride a crash or power cut left unfinished (DATA-01); `Some` shows
 * `Resume` / `Start fresh`.
 */
unfinishedRideId: string | null, 
/**
 * Whether the `Free ride` entry is offered (WKT-26).
 */
canFreeRide: boolean, 
/**
 * Whether the FTP in force is the 200 W default rather than a value the
 * athlete entered (WKT-16).
 */
ftpIsDefault: boolean, };

export type TargetValueDto = { "kind": "watts", watts: number, } | { "kind": "percentFtp", percent: number, };

export type TargetDto = { "kind": "power", value: TargetValueDto, } | { "kind": "ramp", from: TargetValueDto, to: TargetValueDto, };

export type BlockDto = { index: number, label: string, kind: string, durationS: number, target: TargetDto, cadenceRpm: number | null, };

export type PlanDto = { workoutId: string, name: string, repeatCount: number | null, blocks: Array<BlockDto>, totalDurationS: number, totalWorkKj: number, };

export type PreRideDto = { workoutId: string, name: string, description: string, plan: PlanDto, repeat: RepeatControlDto | null, ftpW: number, startScalePercent: number, effectiveFtpW: number, scaleMinPercent: number, scaleMaxPercent: number, };

export type SessionStateDto = { state: string, workoutId: string | null, name: string | null, description: string | null, plan: PlanDto | null, repeat: RepeatControlDto | null, rideId: string | null, elapsedMs: number, paused: boolean, inLeadIn: boolean, blockIndex: number | null, blockCount: number, 
/**
 * The current block's full target; while paused, the value resume writes.
 */
targetW: number | null, 
/**
 * The value last written to the trainer (20 % of the target while paused).
 */
writtenTargetW: number | null, setpoint: string, enforcing: boolean, samples: number, ftpW: number, startScalePercent: number, scalePercent: number, effectiveFtpW: number, canScaleUp: boolean, canScaleDown: boolean, };
