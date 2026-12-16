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

export type WorkoutSummaryDto = { id: string, name: string, description: string, starter: boolean, slotMinutes: number | null, durationS: number, blockCount: number, repeat: RepeatControlDto | null, };

export type LibrarySlotDto = { slotMinutes: number, workouts: Array<WorkoutSummaryDto>, };

export type WorkoutLibraryDto = { yourWorkouts: Array<WorkoutSummaryDto>, slots: Array<LibrarySlotDto>, preselectedId: string | null, };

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
