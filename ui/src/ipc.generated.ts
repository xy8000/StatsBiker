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

export type PreRideDto = { workoutId: string, name: string, description: string, plan: PlanDto, repeat: RepeatControlDto | null, ftpW: number, startScalePercent: number, effectiveFtpW: number, scaleMinPercent: number, scaleMaxPercent: number, 
/**
 * The control mode carried into the ride: `erg` or `sim` (WKT-17).
 */
controlMode: string, 
/**
 * One line per device with its state (DEV-05, DEV-11, PLT-15).
 */
devices: Array<DeviceLineDto>, 
/**
 * The §8.6 "3 + 1" line: metrics no ready device supplies; GO still starts.
 */
missingMetrics: Array<string>, 
/**
 * Whether the FTP in force is the 200 W default (WKT-16).
 */
ftpIsDefault: boolean, };

export type IntervalAvgDto = { powerW: number | null, heartRateBpm: number | null, cadenceRpm: number | null, };

export type OverviewBlockDto = { label: string, 
/**
 * The segment kind word (`warmup`, `work`, `recovery`, `steady`, `cooldown`).
 */
kind: string, durationS: number, 
/**
 * The block's zone word, `z1` … `z7` (ANA-11).
 */
zone: string, 
/**
 * The block's target as per-mille of FTP (90 % FTP → 900).
 */
heightPermille: number, };

export type NoticeDto = { id: string, 
/**
 * `info`, `success`, `warning` or `danger`.
 */
severity: string, 
/**
 * True only for a warm-up notice with audio enabled (NTC-03).
 */
tone: boolean, 
/**
 * `warmup` or `work`, frozen when the notice is raised.
 */
phase: string, title: string, body: string, 
/**
 * `recoverable` (no actions) or `actionable` (NTC-04).
 */
actionability: string, 
/**
 * The two fixed slots `pause` then `sim` while actionable, else `null`.
 */
actions: Array<string> | null, 
/**
 * Ride-relative milliseconds when the notice was raised.
 */
raisedAtMs: number, 
/**
 * Ride-relative milliseconds when the 8 s announcement ends.
 */
clearsAtMs: number, 
/**
 * The condition still holds: the standing row stays (NTC-01).
 */
standing: boolean, 
/**
 * `raised`, `escalated`, `acknowledged` or `resolved` (§9.5).
 */
state: string, };

export type SignalDto = { 
/**
 * `countdownStart`, `shortCountdownStart`, `intervalBoundary`, `workoutEnd` or `noticeTone`.
 */
kind: string, 
/**
 * The block the signal belongs to; `null` for `workoutEnd`.
 */
blockIndex: number | null, 
/**
 * The notice of a `noticeTone`; `null` for every other kind.
 */
noticeId: string | null, };

export type LiveReadoutDto = { powerW: number | null, 
/**
 * The device power is resolved from (DEV-04).
 */
powerSource: string | null, 
/**
 * Age of power's last sample at snapshot time.
 */
powerAgeMs: number | null, 
/**
 * Power's source passed the staleness threshold (LIVE-06).
 */
powerStale: boolean, cadenceRpm: number | null, 
/**
 * The device cadence is resolved from (DEV-04).
 */
cadenceSource: string | null, 
/**
 * Age of cadence's last sample at snapshot time.
 */
cadenceAgeMs: number | null, 
/**
 * Cadence's source passed the staleness threshold (LIVE-06).
 */
cadenceStale: boolean, heartRateBpm: number | null, 
/**
 * The device heart rate is resolved from (DEV-04).
 */
heartRateSource: string | null, 
/**
 * Age of heart rate's last sample at snapshot time.
 */
heartRateAgeMs: number | null, 
/**
 * Heart rate's source passed the staleness threshold (LIVE-06).
 */
heartRateStale: boolean, intervalAvg: IntervalAvgDto, blockRemainingMs: number, workoutRemainingMs: number, 
/**
 * The current target's ANA-11 zone word, `z1` … `z7`; `null` on a free ride.
 */
targetZone: string | null, overview: Array<OverviewBlockDto>, 
/**
 * Progress through the plan, 0 … 1000 per-mille (0 on a free ride).
 */
progressPermille: number, 
/**
 * A session with no plan (WKT-26).
 */
freeRide: boolean, 
/**
 * The manual SIM resistance in percent while one is in force.
 */
resistanceLevel: number | null, 
/**
 * The 5 s resume lead-in still running, 0 when none is (LIVE-12).
 */
leadInRemainingMs: number, notices: Array<NoticeDto>, signals: Array<SignalDto>, };

export type SessionStateDto = { state: string, workoutId: string | null, name: string | null, description: string | null, plan: PlanDto | null, repeat: RepeatControlDto | null, rideId: string | null, elapsedMs: number, paused: boolean, inLeadIn: boolean, blockIndex: number | null, blockCount: number, 
/**
 * The current block's full target; while paused, the value resume writes.
 */
targetW: number | null, 
/**
 * The value last written to the trainer (20 % of the target while paused).
 */
writtenTargetW: number | null, setpoint: string, enforcing: boolean, samples: number, ftpW: number, startScalePercent: number, scalePercent: number, effectiveFtpW: number, canScaleUp: boolean, canScaleDown: boolean, 
/**
 * The live readout while a session runs (LIVE-01, LIVE-06); `null`
 * before GO. The read model arrives with BE-04.
 */
live: LiveReadoutDto | null, };
