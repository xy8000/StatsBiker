// Generated file - do not edit by hand.
// Source: crates/sb-ipc/src/lib.rs (the DTOs derive ts_rs::TS).
// Regenerate: cargo run -p sb-ipc --example export_ts > ui/src/ipc.generated.ts
// Freshness:  cargo test -p sb-ipc --test ts_export (CI fails on diff)
// Do not add command wrappers here; hand-written wrappers live in ipc.ts.

export type SampleDto = { seq: number, tMs: number, powerW: number | null, cadenceRpm: number | null, heartRateBpm: number | null, };

export type HrZoneTimeDto = { 
/**
 * The band index `1` … `5` (50–60 % is 1, 90–100 % is 5); the block's
 * band word and its HR palette key derive from it.
 */
index: number, 
/**
 * The band's lower edge in percent of max HR (50, 60, 70, 80, 90).
 */
lowPercent: number, 
/**
 * The band's upper edge in percent of max HR (60, 70, 80, 90, 100).
 */
highPercent: number, 
/**
 * The band's lower edge in bpm, derived from the ride's own max HR
 * (UI-27's `lowBpm`–`highBpm` range).
 */
lowBpm: number, 
/**
 * The band's upper edge in bpm; the top band ends at the stored max HR.
 */
highBpm: number, 
/**
 * Time the ride's resolved heart-rate series spent in this band,
 * milliseconds (UI-27 formats it `mm:ss`); the block's bar segment and
 * its share track read it.
 */
durationMs: number, 
/**
 * This band's share of the ride's total HR-zone time in per-mille
 * (`0` … `1000`): the five bands of one distribution add up to exactly
 * `1 000`, and all five are `0` when the ride spent no time in any
 * band. The screen prints the share text and fills the share track
 * from it and computes no share itself (ADR-0006, issue 548).
 */
sharePermille: number, };

export type ExportFormatDto = "fit" | "tcx" | "csv";

export type ExportPreviewDto = { 
/**
 * The format the preview was requested for (UI-29's `FORMAT` segment).
 */
format: ExportFormatDto, 
/**
 * The ride's duration, milliseconds; UI-29's contents line (`50:00`).
 */
durationMs: number, 
/**
 * The resolved export series length — not the raw multi-source row
 * count (BE-31); UI-29's contents line (`2,997 samples`).
 */
sampleCount: number, 
/**
 * The number of planned laps the export carries (0 on a free ride and
 * on a plan-less ride, Q31 = a); UI-29's contents line (`6 laps`).
 */
intervalCount: number, 
/**
 * The ride's own effective FTP in watts (DATA-13) — the value the FIT
 * writer stamps as `threshold_power`; UI-29's contents line (`FTP 225 W`).
 */
ftpW: number, 
/**
 * The ride's own max HR in bpm; `null` when the ride carried none —
 * UI-29 omits the `HR max` part of the contents line.
 */
maxHrBpm: number | null, 
/**
 * The default file name for the OS save dialog (Q32 = c), computed by
 * the core: `YYYY-MM-DD_HHMM_<workout-slug>.<fit|tcx|csv>`, `free-ride`
 * for a free ride and `ride-<id>` for a plan-less legacy ride. Differs
 * per format; UI-29 passes it to `pick_export_destination` and the
 * athlete may rename it in the dialog.
 */
suggestedFileName: string, };

export type ExportResultDto = { 
/**
 * The format that was written (UI-29's written state).
 */
format: ExportFormatDto, 
/**
 * The file's name — the last component of `place` (UI-29's written state).
 */
fileName: string, 
/**
 * The file's size in bytes (UI-29's written state prints the size).
 */
byteCount: number, 
/**
 * The resolved export series length, equal to the preview's
 * `sampleCount`; UI-29's written state (`2,997 samples`).
 */
sampleCount: number, 
/**
 * The full path actually written — the path the athlete chose in the OS
 * save dialog; UI-29's written state names it.
 */
place: string, };

export type RideStateDto = { rideId: string, elapsedMs: number, targetW: number | null, 
/**
 * §9.2 state name, lower-case, as the UI's status strip shows it.
 */
setpoint: string, paused: boolean, enforcing: boolean, samples: number, };

export type ErrorDto = { message: string, retryable: boolean, reason?: string | null, copyKey?: string | null, };

export type CapabilitiesDto = { ble: boolean, ant: boolean, platform: string, };

export type PairedDto = { deviceId: string, control: boolean, power: boolean, cadence: boolean, elapsedMs: number, };

export type RepeatControlDto = { count: number, min: number, max: number, };

export type ProfileRepeatDto = { firstIndex: number, blockCount: number, times: number, };

export type ProfileBlockDto = { index: number, label: string, kind: string, durationS: number, 
/**
 * The block's target as per-mille of FTP (90 % FTP → 900); a ramp's mean.
 */
heightPermille: number, 
/**
 * The target's start height as per-mille of FTP (steady: the height).
 */
fromPermille: number, 
/**
 * The target's end height as per-mille of FTP (steady: the height).
 */
toPermille: number, 
/**
 * The block's ANA-11 zone word (`z1` … `z7`, style guide §13), computed
 * from `height_permille` by the domain zone model. The renderer colours
 * the block from this word and never re-derives a zone from the height.
 */
zone: string, cadenceRpm: number | null, };

export type WorkoutProfileDto = { blocks: Array<ProfileBlockDto>, repeat: ProfileRepeatDto | null, 
/**
 * The athlete's base FTP in watts that `height_permille` was computed
 * against (ADR-0008): the full profile labels its watts axis from it.
 * Never `effectiveFtpW` (§8.9, WKT-19); the use case resolves the
 * WKT-16 200 W default before `profile_dto`.
 */
ftpW: number, };

export type WorkoutSummaryDto = { id: string, name: string, description: string, starter: boolean, slotMinutes: number | null, durationS: number, blockCount: number, repeat: RepeatControlDto | null, profile: WorkoutProfileDto, 
/**
 * The import source word (`intervals`) of an imported template; `null`
 * for a starter or the athlete's own template (SYNC-17, UI-50).
 */
importSource: string | null, 
/**
 * The imported template's workout was deleted at its source: the row
 * stays in the library marked `source removed` (SYNC-17, UI-50).
 */
sourceRemoved: boolean, };

export type LibrarySlotDto = { slotMinutes: number, workouts: Array<WorkoutSummaryDto>, };

export type WorkoutLibraryDto = { yourWorkouts: Array<WorkoutSummaryDto>, slots: Array<LibrarySlotDto>, preselectedId: string | null, 
/**
 * Template files parsed into templates on the last load (WKT-13, BE-23).
 */
loadedCount: number, 
/**
 * Template files that failed to load on the last load (WKT-13, BE-23) —
 * the count of `Could not load N files` over `N of M templates`
 * (`M = failedCount + loadedCount`). A failed file is never described:
 * the count is everything the loader reports (no per-file reason).
 * `loadedCount + failedCount` is the number of template files the
 * library attempted to read.
 */
failedCount: number, 
/**
 * The `template/library download` switch is on: the import control
 * exists on the library only then (SYNC-17, UI-50).
 */
importEnabled: boolean, };

export type WorkoutImportRunDto = { 
/**
 * How many structured workouts the source delivered.
 */
total: number, 
/**
 * Templates added to the library (first import of that source id).
 */
added: number, 
/**
 * Unedited imported templates updated in place (revision bumped by one).
 */
updated: number, 
/**
 * Templates edited locally and kept byte-identical (the incoming
 * structure stayed a proposal, PLT-17).
 */
keptEdited: number, 
/**
 * Imported templates the source still holds unchanged.
 */
unchanged: number, 
/**
 * Templates the source no longer holds, now marked `source removed`.
 */
removed: number, 
/**
 * Templates whose source workout came back, the mark cleared.
 */
restored: number, 
/**
 * How many workouts of the batch were refused whole (count only).
 */
refused: number, 
/**
 * The `WorkoutImportStop` word of an early stop; `null` when the run
 * completed.
 */
stop: string | null, };

export type StarterRestoreDto = { 
/**
 * The starter template ids re-added from the shipped seeds.
 */
added: Array<string>, 
/**
 * The starter template ids already present and left untouched.
 */
kept: Array<string>, };

export type PlannedEntryDto = { workoutId: string, name: string, 
/**
 * The local calendar date of the planned session, `YYYY-MM-DD`.
 */
date: string, 
/**
 * Whether the entry's template is in the library; `false` keeps the
 * entry listed as unavailable, not dropped.
 */
available: boolean, durationS: number, blockCount: number, profile: WorkoutProfileDto, };

export type DeviceLineDto = { id: string, name: string, role: string, state: string, control: boolean, simulation: boolean, resistance: boolean, power: boolean, cadence: boolean, heartRate: boolean, speed: boolean, 
/**
 * The FTMS characteristics/features the device lacks (DEV-01), as the
 * words the pre-ride check names (`controlPoint`, `feature`, …).
 */
missingCharacteristics: Array<string>, 
/**
 * The labelled reason the trainer is read-only (DEV-01), when it is.
 */
readOnlyReason: string | null, 
/**
 * A Bluetooth contention note for this device (issue 286): `busy` (the
 * adapter reported an OS busy/permission/authentication refusal) or
 * `noAnswer` (a device that worked before failed repeatedly) — the UI
 * says another program **may** be using it, never that one is.
 */
contention: string | null, 
/**
 * The adapter's connection limit, as the sentence the device line prints
 * (DEV-14, device report F4): present after a connect the adapter refused
 * because it cannot hold another link, with the links observed at that
 * moment (and the maximum when the stack reported one). Absent on every
 * other line; it never blames another program.
 */
connectionLimit: string | null, ready: boolean, };

export type HomeDto = { 
/**
 * The workout the chooser highlights as the default choice: today's
 * first planned entry, else the last workout ridden, else the first
 * template in the library (§8.6).
 */
preselectedId: string | null, 
/**
 * Planned workouts dated today (WKT-20), taken from the today-forward
 * planned list and ordered by date with a stable order inside the day;
 * the first is the planned entry the home screen offers. An entry whose
 * template is missing stays listed with `available: false`.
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

export type PlanDto = { workoutId: string, name: string, repeatCount: number | null, blocks: Array<BlockDto>, totalDurationS: number, totalWorkKj: number, checksum: string, };

export type PreRideDto = { workoutId: string, name: string, description: string, plan: PlanDto, profile: WorkoutProfileDto, repeat: RepeatControlDto | null, ftpW: number, ftpMinW: number, ftpMaxW: number, startScalePercent: number, effectiveFtpW: number, scaleMinPercent: number, scaleMaxPercent: number, 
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

export type SaveSettingsDto = { 
/**
 * The base FTP in whole watts; omitted leaves the stored value untouched.
 */
ftpW?: number, };

export type SaveSettingsAnswerDto = { 
/**
 * The `athlete_settings` read model rebuilt from the stored values.
 */
settings: AthleteSettingsDto, 
/**
 * The rebuilt pre-ride check while a workout is selected; `null` otherwise.
 */
preRide: PreRideDto | null, };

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
 * The block's target as per-mille of FTP (90 % FTP → 900); a ramp's mean.
 */
heightPermille: number, 
/**
 * The target's start height as per-mille of the base FTP.
 */
fromPermille: number, 
/**
 * The target's end height as per-mille of the base FTP.
 */
toPermille: number, 
/**
 * The block's target in watts against the ride's effective FTP; a ramp's
 * target is the mean of its resolved endpoint watts.
 */
targetW: number, 
/**
 * The target's start in watts against the ride's effective FTP.
 */
fromW: number, 
/**
 * The target's end in watts against the ride's effective FTP.
 */
toW: number, };

export type LiveSampleDto = { 
/**
 * Ride-clock time of the sample (the basis for freshness and gaps).
 */
tMs: number, 
/**
 * Plan-clock time of the same sample (ISSUE-274): the core's plan clock
 * at the moment the sample was recorded, `None` on a free ride. Every
 * graph element plots this clock on a planned ride, so a skipped block
 * (`Next`) moves trace, playhead, zone band and overview together.
 */
planTMs: number | null, powerW: number | null, heartRateBpm: number | null, };

export type LiveGraphDto = { samples: Array<LiveSampleDto>, };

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
 * `recoverable` (no actions) or `actionable` (NTC-04, NFR-30).
 */
actionability: string, 
/**
 * The action slots the notice offers, in their fixed order, while it is
 * actionable — `["pause", "sim"]` in ERG, `["pause"]` in SIM (NTC-04: a
 * notice offers only actions that do something in the control mode; Sim
 * in SIM would be the no-op) — else `null`.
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
 * Stable and unique within the ride: `<kind>-<counter>`.
 */
id: string, 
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
noticeId: string | null, 
/**
 * Milliseconds from a countdown signal to the boundary; `null` otherwise.
 */
countdownMs: number | null, 
/**
 * Spacing of the four short beeps of a `countdownStart`; `null` otherwise.
 */
beepIntervalMs: number | null, };

export type LiveReadoutDto = { powerW: number | null, 
/**
 * The resolved power source as `<device>:<metric>` (DEV-04, BE-16):
 * the `SourceId::key()` of the device the priority resolved power from.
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
 * The resolved cadence source as `<device>:cadence` (DEV-04, BE-16).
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
 * The resolved heart-rate source as `<device>:hr` (DEV-04, BE-16).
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
 * The plan clock the ride has reached, uncapped by the plan length
 * (ISSUE-332): it passes the plan's total when the ride continues past
 * the plan end, so the live graph's x axis extends with the ridden time;
 * `null` on a free ride.
 */
planElapsedMs: number | null, 
/**
 * The current target's ANA-11 zone word, `z1` … `z7`; `null` on a free ride.
 */
targetZone: string | null, 
/**
 * The ERG tolerance band half-width in watts of the current target at
 * the ride clock — for a ramp the momentary target, the same watts
 * `SessionStateDto.targetW` carries: `max(10 W, 5 % of target)`, whole
 * watts, rounded half-up (ERG-02, §9.3; LIVE-01). The D1 fault rule and
 * the gauge's middle third read this one figure, so the gauge never
 * computes the tolerance itself; `null` on a free ride or with no target.
 */
toleranceW: number | null, overview: Array<OverviewBlockDto>, 
/**
 * The graph's bounded series (LIVE-02, LIVE-10): actual power and heart
 * rate; a free ride draws the watts actually ridden with no plan band.
 */
graph: LiveGraphDto, 
/**
 * Progress through the plan, 0 … 1000 per-mille (0 on a free ride).
 */
progressPermille: number, 
/**
 * A session with no plan (WKT-26).
 */
freeRide: boolean, 
/**
 * The ride's SIM gear `0..=9` while SIM is in force (WKT-26, operator
 * decision 2026-12-23; a planned ride too since issue 346): gear 0 = no
 * resistance, gear 9 the highest step; `null` in ERG (the ERG target
 * takes that place) and with no ride.
 */
gearLevel: number | null, 
/**
 * The 5 s resume lead-in still running, 0 when none is (LIVE-12).
 */
leadInRemainingMs: number, 
/**
 * Which power the ERG loop regulates on, as `<device>:power` (DEV-04,
 * BE-16): the control device's own power measurement. With no Power
 * Match the displayed `powerSource` may differ; the screen states this
 * one so the rider knows the trainer regulates on its own power. `null`
 * when no control device with a power measurement is ready.
 */
ergRegulatesOn: string | null, notices: Array<NoticeDto>, signals: Array<SignalDto>, };

export type SessionStateDto = { state: string, workoutId: string | null, name: string | null, description: string | null, plan: PlanDto | null, repeat: RepeatControlDto | null, rideId: string | null, elapsedMs: number, paused: boolean, inLeadIn: boolean, blockIndex: number | null, blockCount: number, 
/**
 * The current block's full target; while paused, the value resume writes.
 * A ramp's target is the momentary value at the ride clock — the start
 * endpoint before its first tick (and on a selected but unstarted plan),
 * the end endpoint at the block end. On a free ride (WKT-26, operator
 * decision 2026-12-20) this is the manual ERG watt target while ERG is
 * in force — and stays as the SIM reference after a switch back — `null`
 * in the initial SIM ride.
 */
targetW: number | null, 
/**
 * The value last written to the trainer (20 % of the target while paused).
 */
writtenTargetW: number | null, setpoint: string, enforcing: boolean, 
/**
 * The control mode in force on the ride: `erg` or `sim` (WKT-18, §8.8); in
 * SIM the target is a reference and no setpoint is written. A free ride
 * switches between SIM (manual resistance) and ERG (manual watt target).
 */
controlMode: string, samples: number, ftpW: number, startScalePercent: number, scalePercent: number, effectiveFtpW: number, canScaleUp: boolean, canScaleDown: boolean, 
/**
 * The free-ride target stepper's bounds and step in watts (WKT-26,
 * operator decision 2026-12-20): the core's [`sb_domain::FreeTarget`]
 * bounds, sent so the UI does no bound arithmetic of its own. Present for
 * planned rides too — the values are the domain's fixed limits.
 */
freeTargetMinW: number, freeTargetMaxW: number, freeTargetStepW: number, 
/**
 * The live readout while a session runs (LIVE-01, LIVE-06); `null`
 * before GO. BE-04's live read model fills it.
 */
live: LiveReadoutDto | null, 
/**
 * The devices the registry holds and their DEV-05 state, one line each
 * (BE-15): empty while no device is connected — a ride may start that
 * way and still records.
 */
devices: Array<DeviceLineDto>, };

export type EndWorkoutDto = { "outcome": "finished", summary: SummaryDto, } | { "outcome": "decisionRequired" };

export type EndDecisionDto = "discard" | "save";

export type EndDecisionAnswerDto = { "outcome": "saved", summary: SummaryDto, } | { "outcome": "discarded", session: SessionStateDto, };

export type ZoneShareDto = { 
/**
 * The zone word `z1` … `z7` (ANA-11).
 */
zone: string, 
/**
 * The zone name of style guide §13 (`Active recovery` … `Neuromuscular`).
 */
name: string, 
/**
 * The whole ride's time in this zone, seconds (warm-up and cool-down included).
 */
seconds: number, 
/**
 * Share of the ride's zoned time, per-mille 0 … 1000.
 */
sharePermille: number, 
/**
 * The zone's mean power in watts; `null` with no power source or an unentered zone (`N.A.`).
 */
avgPowerW: number | null, 
/**
 * The zone's mean heart rate in bpm; `null` with no heart-rate source or an unentered zone (`N.A.`).
 */
avgHeartRateBpm: number | null, };

export type SweetSpotDto = { 
/**
 * The ride's time in the 88–94 % FTP band, seconds.
 */
seconds: number, 
/**
 * Share of the ride's zoned time, per-mille 0 … 1000.
 */
sharePermille: number, };

export type SummaryIntervalDto = { index: number, label: string, durationS: number, 
/**
 * The block's target as ridden, watts; a ramp's target is the mean of its endpoints.
 */
targetW: number, 
/**
 * The interval's average power; `null` with no power source (`N.A.`).
 */
avgPowerW: number | null, 
/**
 * The interval's average cadence; `null` with no cadence source (`N.A.`).
 */
avgCadenceRpm: number | null, 
/**
 * The interval's average heart rate; `null` with no heart-rate source (`N.A.`).
 */
avgHeartRateBpm: number | null, };

export type GraphPointDto = { tMs: number, powerW: number | null, heartRateBpm: number | null, };

export type RideGraphDto = { points: Array<GraphPointDto>, 
/**
 * The lowest power the ride observed; `null` with no power source.
 */
minPowerW: number | null, 
/**
 * The highest power the ride observed; `null` with no power source.
 */
maxPowerW: number | null, 
/**
 * The lowest heart rate the ride observed; `null` with no heart-rate source.
 */
minHeartRateBpm: number | null, 
/**
 * The highest heart rate the ride observed; `null` with no heart-rate source.
 */
maxHeartRateBpm: number | null, };

export type PowerCurvePointDto = { 
/**
 * The effort's duration, seconds.
 */
durationS: number, 
/**
 * The best average power over that duration, watts.
 */
bestPowerW: number, };

export type SyncStateDto = { 
/**
 * The sync destination the row names (SYNC-07).
 */
destination: string, 
/**
 * The destination's state word for the ride (SYNC-07, D-V4-9): the
 * destination-level `notConfigured` only while the destination is
 * unconfigured, else the ride's own word `localOnly`, `pending`,
 * `synced`, `conflict` or `failed` — never a ride word while the
 * destination has no key saved.
 */
state: string, 
/**
 * The core's computed instant of the next attempt, epoch milliseconds
 * (D-V4-10, ADR-0006); `null` when nothing waits or no attempt is
 * scheduled. The screen prints it and does no arithmetic (D-V4-16).
 */
nextAttemptAtEpochMs: number | null, };

export type SummaryDto = { rideId: string, 
/**
 * Wall-clock start of the ride, epoch milliseconds.
 */
startedAtEpochMs: number, 
/**
 * Wall-clock end of the ride, epoch milliseconds.
 */
endedAtEpochMs: number, 
/**
 * The ride's duration as the summary prints it (end − start, BE-05).
 */
durationMs: number, 
/**
 * The ride is finalised (DATA-02): `Done` and `Quit` render only then (PLT-16).
 */
finalised: boolean, 
/**
 * The ride was a free ride (WKT-26, BE-22): no plan, SIM with manual
 * resistance. Its summary carries empty `zones` and `intervals`, a
 * `null` `sweetSpot` and the stats/graph/devices of the recording.
 */
freeRide: boolean, 
/**
 * Average power over the whole ride; `null` with no power source (`N.A.`).
 */
avgPowerW: number | null, 
/**
 * Maximum power of the ride; `null` with no power source (`N.A.`).
 */
maxPowerW: number | null, 
/**
 * Work over the whole ride, kJ; `null` with no power source (`N.A.`).
 */
workKj: number | null, 
/**
 * Average cadence over the whole ride; `null` with no cadence source (`N.A.`).
 */
avgCadenceRpm: number | null, 
/**
 * Average heart rate over the whole ride; `null` with no heart-rate source (`N.A.`).
 */
avgHeartRateBpm: number | null, 
/**
 * The seven zones `z1` … `z7` in order (ANA-11); a zone with no time is still listed.
 * Empty on a free ride (WKT-26).
 */
zones: Array<ZoneShareDto>, 
/**
 * The Sweet Spot band (88–94 % FTP); `null` when the ride has no power data to zone or is a free ride.
 */
sweetSpot: SweetSpotDto | null, 
/**
 * The interval table in plan order (WKT-23); empty on a free ride.
 */
intervals: Array<SummaryIntervalDto>, 
/**
 * The ride's power and heart-rate graph (WKT-23, Q25 = a).
 */
graph: RideGraphDto, 
/**
 * The devices the ride used (WKT-23), one line each.
 */
devices: Array<DeviceLineDto>, 
/**
 * The sync state per destination (WKT-23, SYNC-07): the destination's
 * word for this ride — `notConfigured` only while the destination is
 * unconfigured, never an error, else the ride's own word `localOnly`,
 * `pending`, `synced`, `conflict` or `failed` once the ride's stored
 * facts fill the row (`apply_ride_sync`, Operator finding V17-5,
 * 2026-12-25). RC-11 adds the core's computed `nextAttemptAtEpochMs` on
 * [`SyncStateDto`].
 */
sync: Array<SyncStateDto>, 
/**
 * The ride's upload facts per destination (SYNC-01, RC-10): empty until
 * the ride has been uploaded, then one row per destination. Carries no
 * state word (that is RC-11) and no credential.
 */
uploads: Array<RideUploadDto>, 
/**
 * The executed plan's workout name (WKT-10); `null` for a free ride and
 * for a plan-less (pre-v0.2, Q31 = a) ride, which UI-27 prints `—`.
 */
workoutName: string | null, 
/**
 * The ride's own base FTP in watts from its header snapshot (DATA-13,
 * ANA-10) — never today's settings. UI-27's snapshot line.
 */
baseFtpW: number, 
/**
 * The ride's own stored start scale `n0` in 1 % steps (100 % + n0 is
 * the percent, e.g. `n = 0` is 100 %). UI-27's snapshot line.
 */
startScaleN: number, 
/**
 * The steps `d` this ride took at its header snapshot; UI-27's snapshot
 * line prints it as `scale … (n = …)`.
 */
stepCount: number, 
/**
 * The ride's own effective FTP in watts (`baseFtpW` at `n0 + d`,
 * WKT-19, DATA-13). UI-27's snapshot line.
 */
effectiveFtpW: number, 
/**
 * The max HR in force for this ride's HR zones; `null` when unset —
 * UI-27 prints `HR max not set`. Never today's settings (ANA-10).
 */
maxHrBpm: number | null, 
/**
 * The source word of `maxHrBpm`: `measured` or `estimated`; `null`
 * together with `maxHrBpm` (ANA-12). UI-27 shows it beside the max HR.
 */
maxHrSource: string | null, 
/**
 * The power zone model the ride was scored with (ANA-11, DATA-13);
 * UI-27's snapshot line (`zones FTP Z1–Z7`).
 */
zoneModel: string, 
/**
 * The executed plan's checksum (WKT-10, BE-25) in its wire form
 * `fnv1a64:<16 hex>`; `null` on a free ride and on a plan-less record.
 * UI-27 shows the snapshot as recorded, not recomputed.
 */
planChecksum: string | null, 
/**
 * The length of the ride's resolved export series — the sample count
 * the export contents line (UI-29) and UI-27's export entry show
 * (`2,997 samples`), never the raw multi-source row count.
 */
sampleCount: number, 
/**
 * The five HR-zone bands with their stored time and per-mille share
 * (Q35 = b), so the UI does no zone arithmetic: five rows when the
 * ride's header carried a max HR, empty otherwise and always empty on
 * the live `summary`. Each band's `sharePermille` is its share of the
 * ride's total HR-zone time (five shares add up to exactly 1 000, all
 * zero when the total is zero), so the HR-zone block draws the same
 * bar + legend + table anatomy as the power-zone block (issue 548).
 * UI-27's five-band HR-zone time block; UI-28 never renders it.
 */
hrZoneTimes: Array<HrZoneTimeDto>, 
/**
 * The ride's single-ride best-effort (mean-max) power curve (DATA-15,
 * issue 551): one point per standard duration the ride's stored power
 * series covers without a gap, in ascending duration order —
 * `durationS` in seconds, `bestPowerW` in watts. A duration longer than
 * the ride, or with no gap-free window, has no point (the curve never
 * bridges a sample gap). Empty when the ride recorded no power source:
 * no zeros, no curve card. Carried by `ride_detail` and by the post-ride
 * `summary` alike.
 */
powerCurve: Array<PowerCurvePointDto>, 
/**
 * The all-workouts best effort per duration: the pointwise maximum of
 * every finished ride's curve, this ride included, over the same duration
 * ladder; empty when no finished ride holds power; free rides and rides
 * without power contribute nothing.
 */
powerCurveMax: Array<PowerCurvePointDto>, };

export type HistoryQueryDto = { 
/**
 * `30d` (the 30-day window) or `all` (Q33 = a).
 */
range: string, 
/**
 * The template filter: a `workoutId`, or `null` for every template.
 */
workoutId: string | null, 
/**
 * `newest` or `oldest` (Q33 = a).
 */
sort: string, };

export type HistoryRideDto = { 
/**
 * The ride id: UI-25 opens this ride's 05 Summary from it, UI-26 opens L11.
 */
rideId: string, 
/**
 * Wall-clock start of the ride, epoch milliseconds: UI-25's month header
 * and date line, UI-26's DATE column.
 */
startedAtEpochMs: number, 
/**
 * The executed plan's workout id; `null` on a plan-less ride (Q31 = a).
 */
workoutId: string | null, 
/**
 * The executed plan's workout name; `null` on a plan-less ride, printed
 * `—` (UI-25 row line, UI-26 WORKOUT column).
 */
workoutName: string | null, 
/**
 * The ride's duration, milliseconds (UI-25 row line, UI-26 DURATION column).
 */
durationMs: number, 
/**
 * Work over the ride, kJ; `null` with no power source (`N.A.`), never 0
 * (UI-25 row line, UI-26 WORK column).
 */
workKj: number | null, 
/**
 * Average power over the ride, watts; `null` with no power source
 * (`N.A.`), never 0 (UI-26 AVG W column).
 */
avgPowerW: number | null, 
/**
 * The ride's own sync state (PLT-05, D-V4-9): one of the five ride-level
 * words `localOnly`, `pending`, `synced`, `conflict` or `failed` — never
 * the summary's destination [`SyncStateDto`] (UI-25's `local only` row
 * word, UI-26's SYNC column).
 */
syncState: string, 
/**
 * The ride was a free ride (WKT-26): no plan and no template.
 */
freeRide: boolean, 
/**
 * Whether the ride carries an executed plan (Q31 = a: `false` for a
 * pre-v0.2 plan-less ride and for a free ride); UI-25 and UI-26 read it
 * beside `freeRide` to show the template or `—`.
 */
hasPlan: boolean, 
/**
 * The duplicate ride ids merged into this row (DATA-07); empty unless
 * merged (BE-41 fills it) — UI-26's merged row names both sources.
 */
mergedFrom: Array<string>, 
/**
 * The outbound destinations that hold a remote copy of this ride
 * (DATA-09, SYNC-13, issue 419): the destination words (`intervals`,
 * `strava`) whose stored state is `synced` with a non-blank remote id, in
 * the contract order. The batch delete dialog offers `Also delete in
 * Intervals.icu (N of M synced)` from it; empty when the ride has no
 * remote copy. Filled by the shell's `ride_history` read from the
 * `sb_app::remote_targets` use case — the history port keeps the rows.
 */
remoteTargets: Array<string>, };

export type HistoryWorkoutDto = { 
/**
 * The template's workout id — the value a `HistoryQueryDto.workoutId`
 * filter sends (UI-25 and UI-26 template chip).
 */
workoutId: string, 
/**
 * The template's workout name as the chip prints it (UI-25, UI-26).
 */
workoutName: string, };

export type HistoryDto = { 
/**
 * The matched rows in the query's sort order (UI-25 list, UI-26 table);
 * empty when nothing matches.
 */
rides: Array<HistoryRideDto>, 
/**
 * The templates the filter chip offers (UI-25 and UI-26 template chip):
 * distinct over the finalised rides.
 */
workouts: Array<HistoryWorkoutDto>, 
/**
 * How many rides the query matched: UI-25 and UI-26 turn their
 * `No rides match` empty state and list on it. The list is unpaginated
 * in v0.2, so this is `rides.len()`.
 */
matchedCount: number, };

export type HeartRateZoneDto = { 
/**
 * The band index `1` … `5` (50–60 % is 1, 90–100 % is 5); UI-30 prints
 * the neutral chip from it.
 */
index: number, 
/**
 * The band's lower edge in percent of max HR (50, 60, 70, 80, 90).
 */
lowPercent: number, 
/**
 * The band's upper edge in percent of max HR (60, 70, 80, 90, 100).
 */
highPercent: number, 
/**
 * The band's lower edge in bpm, derived from the stored max HR; UI-30's
 * `lowBpm`–`highBpm` range.
 */
lowBpm: number, 
/**
 * The band's upper edge in bpm; the top band ends at the stored max HR.
 */
highBpm: number, };

export type PowerZoneDto = { 
/**
 * The ANA-11 zone word `z1` … `z7` (the same word the ride screens use);
 * UI-30 colours the row's chip from it.
 */
zone: string, 
/**
 * The zone display name of style guide §13 (`Active recovery` …).
 */
name: string, 
/**
 * The `% FTP` row: `< 56 %`, `56–75 %`, … `> 150 %`.
 */
percentRange: string, 
/**
 * The watt range at the stored FTP: `< 126 W`, `126–169 W`, …
 */
wattRange: string, };

export type PowerBandDto = { 
/**
 * The band's name (`Sweet Spot`).
 */
name: string, 
/**
 * The `% FTP` range: `88–94 %`.
 */
percentRange: string, 
/**
 * The watt range at the stored FTP: `198–212 W` at 225 W.
 */
wattRange: string, };

export type AthleteSettingsDto = { 
/**
 * The base FTP in whole watts (WKT-16); UI-30's `FTP` row value.
 */
ftpW: number, 
/**
 * `true` until an FTP is confirmed for the first time (WKT-16); UI-30
 * shows its default label while true and clears it after a write.
 */
ftpIsDefault: boolean, 
/**
 * The stored start scale as an integer percentage (100 = base FTP,
 * 50–200, WKT-19); UI-30 shows it beside the FTP.
 */
startScalePercent: number, 
/**
 * The base FTP at the stored start scale, whole watts (WKT-19); UI-30's
 * FTP block shows it beside the base FTP as the L02 check does.
 */
effectiveFtpW: number, 
/**
 * The remembered control mode: `erg` or `sim` (WKT-17); the mode word of
 * the athlete block UI-30 renders.
 */
controlMode: string, 
/**
 * The athlete's max HR in bpm (`1…=255`); `null` on a fresh store and
 * until the athlete types or steps it or estimates it from age — never a
 * default (ANA-12). UI-30's `MAX HEART RATE` row prints `not set` while
 * null.
 */
maxHrBpm: number | null, 
/**
 * The source word of `maxHrBpm`: `measured` when typed or stepped,
 * `estimated` after `Estimate from age`; `null` together with
 * `maxHrBpm` (ANA-12). UI-30 labels `estimated` as an estimate with the
 * ±10–12 bpm typical-deviation note.
 */
maxHrSource: string | null, 
/**
 * The five heart-rate bands in index order (ANA-12, Q35 = b): **empty**
 * when `maxHrBpm` is `null` and **five** bands otherwise, each with its
 * percent and bpm range so UI-30 prints the rows and does no zone
 * arithmetic (ADR-0006). The same band definition as UI-27's HR-zone
 * time block.
 */
hrZones: Array<HeartRateZoneDto>, 
/**
 * The seven fixed ANA-11 power zones in Z1 → Z7 order (operator request
 * 2026-12-20): each with its zone word, display name, the `% FTP` range
 * of style guide §13 and the watt range at the stored FTP, so UI-30
 * prints the rows and does no zone or watt arithmetic (ADR-0006).
 */
powerZones: Array<PowerZoneDto>, 
/**
 * The Sweet Spot band of ANA-11 as a named band (88–94 % FTP with its
 * watt range at the stored FTP) — never an eighth zone; UI-30 prints the
 * hint under the seven power zones (operator request 2026-12-20).
 */
sweetSpot: PowerBandDto, 
/**
 * The athlete's own display name (operator request 2026-12-20): trimmed,
 * at most `ATHLETE_NAME_MAX_CHARS` characters; the empty string means
 * "no name" — there is no default and the navigation rail shows no
 * athlete line for it. UI-30's `ATHLETE NAME` card and the rail foot read
 * it.
 */
athleteName: string, };

export type SaveMaxHrDto = { 
/**
 * The measured max HR in beats per minute.
 */
bpm: number, };

export type EstimateMaxHrDto = { 
/**
 * The athlete's age in whole years.
 */
age: number, };

export type SaveAthleteNameDto = { 
/**
 * The typed athlete name; `""` clears it.
 */
name: string, };

export type DuplicateCandidateDto = { 
/**
 * The ride kept visible in history — the primary of the pair.
 */
primaryRideId: string, 
/**
 * The duplicate ride hidden from default history by the merge; it stays
 * addressable and exportable by id (BE-41).
 */
duplicateRideId: string, 
/**
 * Why the pair is a candidate: `sameStartAndDevices` (equal start and
 * equal device-id set) or `sameContentHash` (equal content hash over the
 * stored record) — camelCase string literals like `setpoint`, never an
 * enum object. Q36 = b: no v0.2 screen reads the word; the v0.4 dialog
 * prints the evidence line.
 */
reason: string, 
/**
 * Wall-clock start of the primary ride, epoch milliseconds — the shared
 * start of the `sameStartAndDevices` evidence (equal on both rides for
 * that reason; the primary's start for `sameContentHash`).
 */
startedAtEpochMs: number, 
/**
 * The primary ride's recorded device ids, sorted ascending — the device
 * set both rides share in `sameStartAndDevices`, the primary's set for
 * `sameContentHash`.
 */
deviceIds: Array<string>, 
/**
 * The primary ride's raw sample row count — the `both sample counts`
 * evidence of DATA-07, never the resolved export series count.
 */
primarySampleCount: number, 
/**
 * The duplicate ride's raw sample row count.
 */
duplicateSampleCount: number, 
/**
 * The primary ride's content hash over the stored record (BE-41): the
 * evidence for `sameContentHash` and what the delete tombstone records.
 */
contentHash: string, };

export type MergeRidesDto = { 
/**
 * The ride that stays listed in history and names the duplicate in
 * `HistoryRideDto.mergedFrom`.
 */
primaryRideId: string, 
/**
 * The ride hidden from default history but still addressable/exportable
 * by id.
 */
duplicateRideId: string, };

export type MergeResultDto = { 
/**
 * The primary ride the merge kept visible.
 */
primaryRideId: string, 
/**
 * The duplicate ride the merge hid from default history.
 */
duplicateRideId: string, 
/**
 * When the merge row was written, epoch milliseconds (the stored
 * `merged_at_ms`).
 */
mergedAtEpochMs: number, };

export type RetentionPolicyDto = "keepForever" | "months12" | "months6";

export type RetentionPreviewDto = { 
/**
 * The policy this count was computed for (UI-31's selected policy row).
 */
policy: RetentionPolicyDto, 
/**
 * How many finalised rides are older than the policy's window: 0 for
 * `keepForever`, the rides older than 12 or 6 months for `months12` /
 * `months6`. UI-31 prints the count in its consequence line and in the
 * `Delete old rides…` confirmation dialog.
 */
rideCount: number, };

export type RetentionStateDto = { 
/**
 * The durable policy the settings table stores (UI-31's three policy
 * rows, `Keep raw forever` selected on a fresh store).
 */
policy: RetentionPolicyDto, 
/**
 * The consequence preview for `policy` (UI-31's consequence line).
 */
preview: RetentionPreviewDto, };

export type RemoteDeleteDto = { 
/**
 * The destination word the delete was sent to (`intervals`).
 */
destination: string, 
/**
 * The destination's answer word: `deleted` (2xx), `alreadyGone` (404),
 * `authRejected`, `rateLimited` or `failed`.
 */
outcome: string, 
/**
 * The HTTP status of the answer, `null` when no HTTP answer arrived.
 */
httpStatus: number | null, };

export type DeleteRideResultDto = { 
/**
 * The ride that was tombstoned and deleted (UI-25 removes this row,
 * UI-27 closes this ride's detail).
 */
rideId: string, 
/**
 * When the tombstone row was written, epoch milliseconds (the stored
 * `deleted_at_ms`) — UI-25/UI-27 use it as the confirmation of the
 * deletion and drop the row from their list.
 */
deletedAtEpochMs: number, 
/**
 * The remote deletes the confirmed delete performed, in request order
 * (SYNC-13, Q48 = c): empty for the default local delete, one entry per
 * destination the caller asked for (`intervals`) on a succeeded remote
 * delete.
 */
remote: Array<RemoteDeleteDto>, };

export type BatchItemFailureDto = { 
/**
 * The ride the caller asked to delete.
 */
rideId: string, 
/**
 * The named core error of that ride — for a refused remote delete the
 * destination and reason, for a failed one `remote delete failed for …`.
 */
message: string, };

export type BatchDeleteResultDto = { 
/**
 * Every ride that was deleted (its remote copy first when the caller
 * asked in `remote`, then the local tombstone), in request order. UI-26
 * drops these rows from the list.
 */
deleted: Array<DeleteRideResultDto>, 
/**
 * Every ride whose delete was refused or failed, in request order. The UI
 * keeps these rows selected and prints the reason.
 */
failed: Array<BatchItemFailureDto>, };

export type SyncItemSkipDto = { 
/**
 * The ride the caller named in `rideIds`.
 */
rideId: string, 
/**
 * `alreadySynced` (the destination holds the ride), `conflict` (the
 * remote copy differs or is gone), `merged` (a duplicate merged into a
 * primary) or `notFound` (no finalised ride with this id — unknown,
 * unfinished or tombstoned).
 */
reason: string, };

export type SyncRidesResultDto = { 
/**
 * How many requested rides are queued after the command — newly queued,
 * repaired or already pending — counted once per ride.
 */
queued: number, 
/**
 * One entry per ride that is queued at no active destination.
 */
skipped: Array<SyncItemSkipDto>, 
/**
 * Why the batch stopped instead of queueing: `switchOff` (no outbound
 * destination has `ride upload` on) or `authRejected` (no usable
 * credential); `null` when the batch ran. A stopped batch has
 * `queued: 0` and an empty `skipped`.
 */
stop: string | null, };

export type DiscoveredDeviceDto = { 
/**
 * The device id the operator's `pair_device { deviceId }` and
 * `forget_device { deviceId }` take (UI-33's nearby list row).
 */
id: string, 
/**
 * The advertised name the nearby list shows (UI-33).
 */
name: string, 
/**
 * The discovery kind word: `trainer`, `heartRate`, `cyclingPower` or
 * `speedCadence`. UI-33 labels the row with it.
 */
kind: string, 
/**
 * Whether the device advertises control (FTMS); a sensor is never
 * controllable (UI-33's `Pair as control` / sensor distinction).
 */
controllable: boolean, 
/**
 * Whether the device is already paired (registry or remembered); UI-33
 * renders it as paired and offers no second pair (DEV-02, DEV-11).
 */
paired: boolean, 
/**
 * Whether the paired device is connected right now (HR-Tracker,
 * B2): the registry entry is in `ready` or `degraded`. A remembered strap
 * that is asleep reads `paired: true, ready: false`, and the Pair surface
 * offers `Connect` instead of an inert `Paired`.
 */
ready: boolean, };

export type ScanResultDto = { 
/**
 * The discovered devices, one [`DiscoveredDeviceDto`] each (UI-33's
 * nearby list; empty is its `nothing found` state).
 */
devices: Array<DiscoveredDeviceDto>, };

export type DeviceRowDto = { 
/**
 * The device's line: id, name, role, state and the capability flags the
 * row's role and state cells read (UI-34).
 */
line: DeviceLineDto, 
/**
 * The discovery kind word: `trainer`, `heartRate`, `cyclingPower` or
 * `speedCadence` (UI-34's device-kind label).
 */
kind: string, 
/**
 * The link signal word from the device's RSSI: `good`, `fair`, `poor` or
 * `unknown` without a reading (UI-34's SIGNAL column, three bars at most,
 * never a dBm number).
 */
signal: string, 
/**
 * The sensor facts at connect for a sensor kind (`Some` with possible
 * `null` fields), `null` for a trainer (HR-Tracker).
 */
sensor: SensorFactsDto | null, };

export type SensorFactsDto = { 
/**
 * Battery level in percent (`0…=100`), or `null` when the sensor does not
 * report it (HR-Tracker).
 */
batteryPercent: number | null, 
/**
 * Where the sensor is worn: `other`, `chest`, `wrist`, `finger`, `hand`,
 * `earLobe`, `foot`, or `null` when not reported or unknown.
 */
bodyLocation: string | null, };

export type MetricPriorityDto = { 
/**
 * The metric word: `power`, `cadence`, `heartRate` or `speed`.
 */
metric: string, 
/**
 * The ordered device ids for this metric, highest priority first
 * (UI-34 renders one priority row per id; empty means no preference).
 */
deviceIds: Array<string>, };

export type ResolvedSourceDto = { 
/**
 * The metric word: `power`, `cadence`, `heartRate` or `speed`.
 */
metric: string, 
/**
 * The id of the device the resolver picked for this metric, or `null`
 * when nothing ready supplies it (UI-34's resolved line and UI-33's
 * 3 + 1 hint).
 */
deviceId: string | null, 
/**
 * The picked device's name as the registry knows it, or `null` together
 * with `deviceId` (UI-34 prints the name, never an adapter handle).
 */
deviceName: string | null, };

export type DevicesDto = { 
/**
 * What this client can do, read from the runtime probe per call (PLT-12)
 * — UI-34's capability row and UI-33's capability statement.
 */
capabilities: CapabilitiesDto, 
/**
 * One [`DeviceRowDto`] per device in the registry (UI-34's table; empty
 * on a fresh shell).
 */
devices: Array<DeviceRowDto>, 
/**
 * The four metric priority rows in the fixed order `power`, `cadence`,
 * `heartRate`, `speed` (UI-34's priority sheet and resolved line).
 */
priorities: Array<MetricPriorityDto>, 
/**
 * The four resolved source rows in the fixed order `power`, `cadence`,
 * `heartRate`, `speed`, `deviceId: null` / `deviceName: null` where
 * nothing ready supplies the metric (UI-34's resolved row, UI-33's
 * 3 + 1 hint).
 */
resolved: Array<ResolvedSourceDto>, };

export type DeviceMetricReadingDto = { 
/**
 * The metric word: `power`, `cadence`, `heartRate` or `speed`.
 */
metric: string, 
/**
 * The newest value observed for this device and metric, or `null` when
 * none arrived yet.
 */
value: number | null, 
/**
 * Age of that observation in milliseconds against the monotonic clock,
 * `null` without a value.
 */
ageMs: number | null, 
/**
 * The age reached the staleness threshold (2 000 ms, LIVE-06): the screen
 * shows `—` and `STALE <age>` instead of the frozen number.
 */
stale: boolean, };

export type DeviceReadingRowDto = { 
/**
 * The device the row belongs to (the registry's `DeviceId`).
 */
deviceId: string, 
/**
 * The DEV-05 state word (`idle`, `scanning`, `connecting`, `ready`,
 * `degraded`, `reconnecting`, `lost`, `closed`): the same vocabulary as
 * `DeviceLineDto.state`, so a mismatch with the rendered table is
 * detectable.
 */
state: string, 
/**
 * One reading per metric the device supplies, in the fixed order power,
 * cadence, heart rate, speed.
 */
readings: Array<DeviceMetricReadingDto>, };

export type ValueReadingDto = { 
/**
 * The value-type word: `power`, `cadence`, `heartRate`, `speed` or
 * `target` (always these five, in this order, target last).
 */
valueType: string, 
/**
 * The value: watts, rpm, bpm and km/h for the measured types, watts
 * (ERG) or the SIM gear `0..=9` (SIM) for the target; `null` when absent.
 */
value: number | null, 
/**
 * The device the value type resolves to: the resolved source of the
 * metric, the control device for the target; `null` when nothing
 * supplies the type.
 */
deviceId: string | null, 
/**
 * The resolving device's name as the registry knows it, or `null`
 * together with `deviceId`.
 */
deviceName: string | null, 
/**
 * Age of the last observation in milliseconds (measured types only);
 * `null` for the target and for a type without a value.
 */
ageMs: number | null, 
/**
 * The age reached the staleness threshold (LIVE-06); `false` for the
 * target and for a type without a value.
 */
stale: boolean, 
/**
 * `erg` (the written ERG target in watts) or `sim` (the SIM gear `0..=9`)
 * for the target; `null` for the four measured types and without a ride.
 */
mode: string | null, };

export type DeviceReadingsDto = { 
/**
 * One row per device in the registry, in registration order; empty when
 * no device is registered.
 */
devices: Array<DeviceReadingRowDto>, 
/**
 * The five value types in the fixed order power, cadence, heart rate,
 * speed, target.
 */
values: Array<ValueReadingDto>, 
/**
 * The device whose own power the ERG loop regulates on, as
 * `<device>:power` (DEV-04): the control device while it is ready and
 * measures power; `null` otherwise. With no Power Match the resolved
 * power source may differ — the screen states this one beside it.
 */
ergRegulatesOn: string | null, };

export type ConnectionLogPreviewDto = { 
/**
 * The format the preview was requested for: `json` or `text` (UI-35's
 * `Export JSON` / `Export text` actions).
 */
format: string, 
/**
 * The newest finalised ride carrying a connection log, or `null` when
 * none carries one — UI-35's `No ride logged yet` state and the ride id
 * `export_connection_log { rideId, format, destinationPath }` takes.
 */
rideId: string | null, 
/**
 * How many entries the ride's connection log carries, `0` in the
 * no-ride shape (UI-35's `<N> entries` value).
 */
entryCount: number, 
/**
 * The default file name the core computes for the OS save dialog
 * (`YYYY-MM-DD_HHMM_connection-log.<json|txt>`), or `null` in the
 * no-ride shape; UI-35 passes it to `pick_export_destination
 * { suggestedFileName }` and never builds a name itself.
 */
suggestedFileName: string | null, };

export type ConnectionLogExportDto = { 
/**
 * The format that was written: `json` or `text` (UI-35's written state).
 */
format: string, 
/**
 * The file's name — the last component of `place` (UI-35's written
 * state).
 */
fileName: string, 
/**
 * The file's size in bytes (UI-35's written state prints the size).
 */
byteCount: number, 
/**
 * How many entries the exported log carries, equal to the preview's
 * `entryCount` (UI-35's written state).
 */
entryCount: number, 
/**
 * The full path actually written — the path the athlete chose in the
 * OS save dialog; UI-35's written state names it.
 */
place: string, };

export type SyncSwitchDto = { 
/**
 * The switch word: `metadata`, `plannedWorkouts`, `templateLibrary` or
 * `rideUpload` (SYNC-16).
 */
kind: string, 
/**
 * Whether this switch is on; `false` at first run (SYNC-16).
 */
enabled: boolean, };

export type SyncSwitchesDto = { 
/**
 * The destination word: `intervals` (the only destination of this slice,
 * D-V4-2).
 */
destination: string, 
/**
 * Always the four switch rows in the fixed order `metadata`,
 * `plannedWorkouts`, `templateLibrary`, `rideUpload` (SYNC-16).
 */
switches: Array<SyncSwitchDto>, };

export type RideUploadDto = { 
/**
 * The destination word: `intervals`.
 */
destination: string, 
/**
 * The stable external id the upload sends and the server de-duplicates
 * on: `statsbiker:<ride id>` (D-V4-7).
 */
externalId: string, 
/**
 * The destination's own activity id once uploaded; `null` before any
 * upload has recorded one.
 */
remoteId: string | null, 
/**
 * Wall-clock upload instant, epoch milliseconds; `null` before any
 * upload has recorded one.
 */
uploadedAtEpochMs: number | null, };

export type SyncLinkDto = { 
/**
 * The owner device id the link record names; `null` while unowned.
 */
ownerDeviceId: string | null, 
/**
 * The owner device name the link record names; `null` while unowned.
 */
ownerDeviceName: string | null, 
/**
 * The record names a paired peer of this device that is not this device.
 */
connectedThroughCluster: boolean, 
/**
 * The record names this device: it holds the key and runs the requests.
 */
ownedHere: boolean, 
/**
 * This device may take the link over (`Connect on this device`).
 */
canConnectHere: boolean, };

export type SyncDestinationRowDto = { 
/**
 * The destination word: `intervals` or `strava`.
 */
destination: string, 
/**
 * The destination-level state word (D-V4-9): `notConfigured`, `queued`,
 * `uploading`, `synced`, `conflict` or `failed`.
 */
state: string, 
/**
 * The newest successful upload instant of this destination, epoch
 * milliseconds; `null` before its first upload.
 */
lastSyncedAtEpochMs: number | null, 
/**
 * How many rides wait in this destination's queue.
 */
queuedCount: number, 
/**
 * The newest uploaded ride's remote id at the destination (Strava: the
 * upload id, BE-80); `null` before its first upload.
 */
remoteId: string | null, 
/**
 * The ride that remote id belongs to; `null` before its first upload.
 */
rideId: string | null, 
/**
 * This destination's own credential record — state, `saved` and
 * `lastFour` only, never the key.
 */
credential: SyncCredentialDto, 
/**
 * The cluster link state of the destination — who holds its key.
 */
link: SyncLinkDto, };

export type FieldMappingFieldDto = { 
/**
 * The field word: `name`, `description`, `privacy` or `sportType`.
 */
field: string, 
/**
 * The source value written to the destination field when it is on.
 */
source: string, 
/**
 * Whether the field is sent; `false` = opted out.
 */
enabled: boolean, };

export type FieldMappingDto = { 
/**
 * The destination word: `strava` (the mapped outbound destination of the
 * DSN-07 field-mapping sheet) or `intervals`.
 */
destination: string, 
/**
 * The four fields in the fixed order `name`, `description`, `privacy`,
 * `sportType`.
 */
fields: Array<FieldMappingFieldDto>, 
/**
 * How many of the four fields are on — the `3` of `3 of 4`, counted by
 * the core (D-V4-16).
 */
enabledCount: number, 
/**
 * How many fields the mapping carries — the `4` of `3 of 4`.
 */
fieldCount: number, };

export type AthleteValueRecordDto = { 
/**
 * The destination the record belongs to.
 */
destination: string, 
/**
 * The FTP the record holds, in whole watts.
 */
ftpW: number, 
/**
 * Where the value came from: `local` or `intervals`.
 */
source: string, 
/**
 * When the value was recorded, epoch milliseconds (the confirmed write's
 * instant, or the proposal's fetch instant on an accepted proposal).
 */
atEpochMs: number, };

export type AthleteValueProposalDto = { 
/**
 * The destination the proposal was read from: `intervals`.
 */
destination: string, 
/**
 * The remote FTP in whole watts — the proposed value.
 */
valueW: number, 
/**
 * Where the value came from: `intervals`.
 */
source: string, 
/**
 * When the value was fetched, epoch milliseconds (the run's instant).
 */
fetchedAtEpochMs: number, 
/**
 * The local FTP the remote value was compared against, in whole watts.
 */
currentLocalW: number, 
/**
 * The destination's own `updated` instant of its value, epoch
 * milliseconds; `null` when the destination exposes none.
 */
remoteUpdatedAtEpochMs: number | null, };

export type AthleteValueConflictDto = { 
/**
 * The stored local FTP, in whole watts.
 */
localFtpW: number, 
/**
 * Where the stored local value came from: `default`, `local` or
 * `intervals`.
 */
localSource: string, 
/**
 * When the stored local value was recorded, epoch milliseconds; `null`
 * while the store still holds the 200 W default.
 */
localAtEpochMs: number | null, 
/**
 * The remote FTP, in whole watts.
 */
remoteFtpW: number, 
/**
 * The remote value's own timestamp, epoch milliseconds; `null` when the
 * destination exposes none.
 */
remoteAtEpochMs: number | null, 
/**
 * Which timestamp is the later one: `local`, `remote`, `same` or
 * `unknown`.
 */
newer: string, 
/**
 * Which value would win: `local` (the stored value) — `remote` only after
 * the athlete accepted the proposal.
 */
winner: string, };

export type AthleteValuesDto = { 
/**
 * The destination the state belongs to: `intervals`.
 */
destination: string, 
/**
 * The stored direction word: `off`, `download` or `twoWay`.
 */
direction: string, 
/**
 * Whether the destination's `metadata` switch is on — the gate of the
 * athlete-value path (D-V4-8, SYNC-16).
 */
switchOn: boolean, 
/**
 * The FTP the athlete settings hold, in whole watts.
 */
localFtpW: number, 
/**
 * The athlete record — the source and time of the value the app holds;
 * `null` while the store still holds the 200 W default.
 */
record: AthleteValueRecordDto | null, 
/**
 * The proposal the athlete may accept; `null` when none is on the table
 * (a declined proposal is never offered again).
 */
proposal: AthleteValueProposalDto | null, 
/**
 * Both values with their timestamps and which one would win; `null` when
 * the remote value equals the stored one (or nothing is proposed).
 */
conflict: AthleteValueConflictDto | null, };

export type AthleteValueRunDto = { 
/**
 * What the run did (the `ValueSyncOutcome` word).
 */
outcome: string, 
/**
 * The redacted reason line of a refusal or failure, if any; never a key.
 */
errorText: string | null, 
/**
 * The athlete-value state read right after the run.
 */
values: AthleteValuesDto, };

export type GarminImportDto = { 
/**
 * The destination word: `garmin`.
 */
destination: string, 
/**
 * The destination-level state word (D-V4-9): `notConfigured`, `synced` or
 * `failed`.
 */
state: string, 
/**
 * The instant of the newest import audit row — the last run — epoch
 * milliseconds; `null` before the first run.
 */
lastRunAtEpochMs: number | null, 
/**
 * How many activities the last run imported as rides.
 */
importedCount: number, 
/**
 * How many the last run found already held locally.
 */
duplicateCount: number, 
/**
 * How many activities the last run could not read.
 */
unparsableCount: number, 
/**
 * How many activity fetches the last run failed.
 */
failedCount: number, 
/**
 * The Garmin destination's own credential record — state, `saved` and
 * `lastFour` only, never the key.
 */
credential: SyncCredentialDto, };

export type SyncQueueRowDto = { 
/**
 * The queued ride's id (UI-37, UI-38 open the ride or its repair sheet
 * from it).
 */
rideId: string, 
/**
 * The ride's own start, epoch milliseconds (UI-37's row date).
 */
startedAtEpochMs: number, 
/**
 * The executed plan's workout name; `null` on a plan-less or free ride
 * (UI-37 prints `—`).
 */
workoutName: string | null, 
/**
 * The destination word: `intervals` (D-V4-2).
 */
destination: string, 
/**
 * The destination-level state word (D-V4-9): `queued`, `uploading`,
 * `synced`, `conflict` or `failed`.
 */
state: string, 
/**
 * How many attempts this row has had so far (UI-38 `attempts 4 of 5`).
 */
attempts: number, 
/**
 * The core's computed instant of the next attempt, epoch milliseconds
 * (D-V4-10, ADR-0006); `null` when no automatic attempt is scheduled
 * (a permanent failure or an auth stop) — UI-37's `next attempt HH:MM`.
 */
nextAttemptAtEpochMs: number | null, 
/**
 * The HTTP status of the last attempt, when one reached the server
 * (UI-38 `HTTP 429`); `null` before any request or when unreachable.
 */
httpStatus: number | null, 
/**
 * The redacted last error line, if any (UI-38); never the key.
 */
errorText: string | null, };

export type SyncStatusDto = { 
/**
 * The destination word: `intervals`.
 */
destination: string, 
/**
 * The destination-level state word (D-V4-9): `notConfigured`, `queued`,
 * `uploading`, `synced`, `conflict` or `failed`.
 */
state: string, 
/**
 * Wall-clock instant of the last successful upload, epoch milliseconds;
 * `null` before the first one — UI-37's `synced <time>` line.
 */
lastSyncedAtEpochMs: number | null, 
/**
 * How many rides wait in the queue (UI-37, UI-41's unsynced count).
 */
queuedCount: number, 
/**
 * How many rides are in conflict (UI-37's state line).
 */
conflictCount: number, 
/**
 * The earliest next attempt across the queue, epoch milliseconds,
 * computed by the core (ADR-0006); `null` when nothing is scheduled.
 */
nextAttemptAtEpochMs: number | null, 
/**
 * The credential record — `saved`/`lastFour`/`state` only, never the key.
 */
credential: SyncCredentialDto, 
/**
 * The destination's four switches in the fixed order of RC-10.
 */
switches: SyncSwitchesDto, 
/**
 * The queue rows, one per waiting (ride, destination).
 */
queue: Array<SyncQueueRowDto>, 
/**
 * The destination list of the sync screen (UI-48, SYNC-11, SYNC-12):
 * every outbound destination in the contract's order — Intervals.icu
 * first, then Strava — each with its own state word, upload instant,
 * queue count and newest uploaded ride.
 */
destinations: Array<SyncDestinationRowDto>, 
/**
 * The Strava destination's field mapping (UI-48, SYNC-12; BE-81) — the
 * four fields and the `3 of 4` count of the screen's `Field mapping ·
 * Strava · 3 of 4` entry row and its sheet. `null` when the read carries
 * no mapping (the diagnostics summary of a destination is the RC-11
 * status only).
 */
fieldMapping: FieldMappingDto | null, 
/**
 * The ATHLETE VALUES read of the intervals destination (UI-49, SYNC-15;
 * BE-84): the direction (`off` / `download` / `twoWay`), the athlete
 * record, the proposal on the table and the conflict statement. `null`
 * when the read carries no athlete-value record (the diagnostics summary
 * carries the RC-11 status only).
 */
athleteValues: AthleteValuesDto | null, 
/**
 * The Garmin Connect destination's record (UI-49, SYNC-10; BE-83): its
 * state word, the last import run and that run's counts — the pull-only
 * destination tile and its queue row. `null` when the read carries no
 * Garmin record (the diagnostics summary).
 */
garminImport: GarminImportDto | null, };

export type SyncProbeDto = { 
/**
 * The sync status read right after the probe.
 */
status: SyncStatusDto, 
/**
 * The probe outcome word: `accepted`, `rejected` or `failed`.
 */
outcome: string, 
/**
 * The HTTP status of the answer; `null` when no HTTP answer arrived.
 */
httpStatus: number | null, 
/**
 * The redacted reason line of a refusal or failure, if any.
 */
errorText: string | null, };

export type SyncCredentialDto = { 
/**
 * Whether a credential record is stored for the destination
 * (`state != none`).
 */
saved: boolean, 
/**
 * The last four characters of the stored key, or `null` when none is
 * saved; never the key.
 */
lastFour: string | null, 
/**
 * The credential state word: `none`, `saved` or `rejected` (SYNC-09).
 */
state: string, };

export type SyncAuditEntryDto = { 
/**
 * When the attempt was recorded, epoch milliseconds (UI-40 audit row).
 */
atEpochMs: number, 
/**
 * The destination word: `intervals`.
 */
destination: string, 
/**
 * The category word the row belongs to (e.g. `rideUpload`).
 */
category: string, 
/**
 * The event word (e.g. `upload`, `repair`, `resolve`).
 */
event: string, 
/**
 * What happened (e.g. `uploaded`, `alreadySynced`, `authRejected`,
 * `rateLimited`, `repaired`, `resolved`).
 */
outcome: string, 
/**
 * The HTTP status of the attempt when one reached the server, else
 * `null`.
 */
httpStatus: number | null, 
/**
 * The redacted error line, if any; never the key.
 */
errorText: string | null, 
/**
 * The actor word: `automatic` or `manual` (SYNC-07's distinct manual
 * repair).
 */
actor: string, };

export type SyncAuditDto = { 
/**
 * The rows in the log's order; empty when nothing has been recorded.
 */
entries: Array<SyncAuditEntryDto>, 
/**
 * How many rows the log holds in total (across every ride) — the
 * audit screen's count.
 */
totalCount: number, };

export type SyncAuditPreviewDto = { 
/**
 * The ride the list is filtered to, or `null` for the whole log (the
 * sync screen's entry).
 */
rideId: string | null, 
/**
 * How many audit rows the view carries; `0` when the log (or the ride's
 * rows) is empty.
 */
entryCount: number, 
/**
 * The default file name the core computes for the OS save dialog
 * (`YYYY-MM-DD_HHMM_sync-audit-log.txt`), or `null` when there are no
 * rows; the UI passes it to `pick_export_destination { suggestedFileName }`.
 */
suggestedFileName: string | null, };

export type SyncAuditExportDto = { 
/**
 * The file's name — the last component of `place`.
 */
fileName: string, 
/**
 * The file's size in bytes.
 */
byteCount: number, 
/**
 * How many audit rows the exported file carries.
 */
entryCount: number, 
/**
 * The full path actually written — the path the athlete chose in the
 * OS save dialog.
 */
place: string, };

export type ConflictFieldDto = { 
/**
 * The differing field's name (e.g. `name`, `startTime`).
 */
field: string, 
/**
 * The local value as the sheet prints it.
 */
localValue: string, 
/**
 * The remote value as the sheet prints it.
 */
remoteValue: string, };

export type SyncConflictDto = { 
/**
 * The conflicted ride's id.
 */
rideId: string, 
/**
 * The destination word: `intervals`.
 */
destination: string, 
/**
 * The conflict reason word: `remoteEdited` or `remoteMissing`.
 */
reason: string, 
/**
 * The differing fields (`remoteEdited`); empty for `remoteMissing`.
 */
fields: Array<ConflictFieldDto>, 
/**
 * When the conflict was detected, epoch milliseconds.
 */
detectedAtEpochMs: number, };

export type SetCredentialDto = { 
/**
 * The destination word the key belongs to: `intervals`, `strava` or
 * `garmin`. Required — no hidden default.
 */
destination: string, 
/**
 * The API key the athlete typed; input only, never echoed back in an
 * answer, a log or an audit row.
 */
apiKey: string, };

export type ResolveConflictDto = { 
/**
 * The conflicted ride's id.
 */
rideId: string, 
/**
 * The choice word: `keepLocal`, `keepRemoteMetadata` or `detach`.
 */
choice: string, };

export type BackupPreviewDto = { 
/**
 * The suggested file name the OS save dialog opens with.
 */
suggestedFileName: string, };

export type BackupResultDto = { 
/**
 * The file's name — the last component of `place`.
 */
fileName: string, 
/**
 * The file's size in bytes.
 */
byteCount: number, 
/**
 * How many rides the written document lists.
 */
rideCount: number, 
/**
 * The full path actually written — the path the operator chose in the
 * OS save dialog.
 */
place: string, };

export type RestorePreviewDto = { 
/**
 * The `format_version` the document itself carries (`1` or `2`).
 */
formatVersion: number, 
/**
 * How many rides the document's top-level `rides` section lists.
 */
rides: number, };

export type RestoreResultDto = { 
/**
 * The `format_version` the document itself carried (1 or 2).
 */
formatVersion: number, 
/**
 * How many rides were restored.
 */
rides: number, 
/**
 * How many template files were restored.
 */
templates: number, 
/**
 * Whether the store's settings row was restored.
 */
settings: boolean, 
/**
 * How many operational records the document carried that the restore
 * skipped (the exclusion rule of the documented format).
 */
skippedOperational: number, };

export type SchemaMigrationDto = { 
/**
 * `user_version` as the run found it — `0` on a fresh store.
 */
fromVersion: number, 
/**
 * The version the run ended at.
 */
toVersion: number, 
/**
 * The epoch-millisecond instant the run committed.
 */
migratedAtEpochMs: number, };

export type SchemaBackupDto = { 
/**
 * The schema version the backup holds — the version a rollback restores.
 */
version: number, 
/**
 * How many rides the backup contains (tombstoned rides excluded).
 */
rides: number, };

export type SchemaStatusDto = { 
/**
 * The schema version the open store runs at.
 */
version: number, 
/**
 * The newest recorded migration run, `null` when the store's journal
 * carries no row.
 */
lastMigration: SchemaMigrationDto | null, 
/**
 * The newest pre-migration backup, `null` when the store holds none.
 */
backup: SchemaBackupDto | null, 
/**
 * Whether a rollback is offered (exactly when a backup exists).
 */
rollbackAvailable: boolean, 
/**
 * Why the rollback is not offered; `null` while it is offered.
 */
rollbackUnavailableReason: string | null, };

export type SchemaRollbackDto = { 
/**
 * The schema version the store reads after the rollback.
 */
version: number, };

export type StorageDto = { 
/**
 * The database file's size in bytes — DSN-09's `412 MB` storage row.
 */
databaseBytes: number, 
/**
 * Free space on the volume holding the store, in bytes — DSN-09's
 * `1.6 GB free` value.
 */
freeBytes: number, 
/**
 * How many rides the store holds — UI-45's storage row.
 */
rideCount: number, 
/**
 * How many workout templates the library holds — UI-45's storage row.
 */
templateCount: number, };

export type CapabilityRowDto = { 
/**
 * The capability row word: `ble`, `ant`, `backgroundRecording`,
 * `notifications` or `localNetwork` (the five rows of PLT-12, Q52 = a).
 */
row: string, 
/**
 * The capability state word: `available`, `notOnThisDevice`,
 * `allowed`, `denied` or `notAsked`.
 */
state: string, };

export type ClusterLogEntryDto = { 
/**
 * The event instant, epoch milliseconds.
 */
atMs: number, 
/**
 * `linkRestored` | `linkLost` | `paired` | `pairingRefused` | `unpaired`
 * | `syncState` | `dialFailed` | `sessionFormed` | `sessionAdopted` |
 * `leaderChanged` | `joinRefused` | `sessionFault` | `pairingStarted` |
 * `pairingCodeRejected` | `sessionQuorum` | `sessionMember` |
 * `sessionPermit`.
 */
kind: string, 
/**
 * The display name of the device the event is about.
 */
deviceName: string, 
/**
 * The state word where the event carries one: the CLU-23 word of a
 * `syncState` event (`synced` | `syncing` | `degraded` | `error`), the
 * quorum word of a `sessionQuorum` event (`held` | `lost`), the
 * membership word of a `sessionMember` event (`joined` | `left`) or the
 * permit word of a `sessionPermit` event (`granted` | `renewed` |
 * `refused` | `failed` | `released`); `null` otherwise.
 */
state: string | null, 
/**
 * The cause word of the event where it applies (issue 670): the
 * link-lost cause, the link-restored origin, the dial failure, the
 * leader-change basis, the refusal word of a `pairingRefused` or
 * `joinRefused` event, and (issue 764) the failing step of a blocked
 * replication lane with the short store word after `: ` (`blocked: seed:
 * store`); may carry a detail tail after `, ` (the attempt count, the
 * last-seen age, the sync pending count and convergence age, the quorum
 * census, the member role or the permit peripheral and detail). `null`
 * where the kind names no cause.
 */
reason: string | null, };

export type ClusterLogDto = { 
/**
 * The newest entries, newest first (at most 50).
 */
entries: Array<ClusterLogEntryDto>, 
/**
 * How many events the core ring holds (at most 256).
 */
total: number, };

export type DiagnosticsDto = { 
/**
 * The build version string (`env!("CARGO_PKG_VERSION")` at the shell
 * edge) — UI-45's build row.
 */
version: string, 
/**
 * The schema version the open store runs at (`user_version`, BE-69) —
 * UI-45's schema row.
 */
schemaVersion: number, 
/**
 * Storage health: database and free bytes, ride and template counts —
 * UI-45's storage section.
 */
storage: StorageDto, 
/**
 * The capability matrix: the five rows of PLT-12 in fixed order —
 * UI-45's capability section and UI-46's surfaces.
 */
capabilities: Array<CapabilityRowDto>, 
/**
 * The connection-log entry: the existing BE-51 preview (format, ride
 * id, entry count, suggested file name) — no raw payload.
 */
connectionLog: ConnectionLogPreviewDto, 
/**
 * The sync summary: the RC-11 [`SyncStatusDto`] while a destination is
 * configured, `null` otherwise — UI-45's sync section.
 */
syncSummary: SyncStatusDto | null, 
/**
 * The cluster log (issue 639, PLT-20, CLU-01): the newest 50 named
 * events of the in-memory ring, newest first, and the ring total —
 * the Diagnostics LOGS cluster-log row and its read-only view. Local
 * only, nothing uploaded.
 */
clusterLog: ClusterLogDto, };

export type DiagnosticsReportDto = { 
/**
 * The format that was written: `json` or `text` (UI-45's `Export
 * report` choice).
 */
format: string, 
/**
 * The file's name — the last component of `place`.
 */
fileName: string, 
/**
 * The file's size in bytes (UI-45's written state prints the size).
 */
byteCount: number, 
/**
 * The full path actually written — the path the operator chose in the
 * OS save dialog; UI-45's written state names it.
 */
place: string, };

export type ErrorReportDto = { 
/**
 * The report file's name inside the error-report directory
 * (`rust-panic-<epoch>.txt`, `launch.log`, …). An identity only — never a
 * path; the export command takes it to write one report.
 */
fileName: string, 
/**
 * The kind word: `launch`, `android-crash`, `kotlin-init`,
 * `rust-panic`, `start-error` or `report`.
 */
kind: string, 
/**
 * The epoch milliseconds the report's file name (or the `launch.log`
 * breadcrumb) carries; `null` when none could be read.
 */
timestampMs: number | null, 
/**
 * The report's text (capped at 256 KB in total across the answer).
 */
text: string, };

export type ErrorReportsDto = { 
/**
 * The error reports, newest first (capped at ten / 256 KB).
 */
reports: Array<ErrorReportDto>, };

export type BootPhaseDto = { 
/**
 * The phase name.
 */
name: string, 
/**
 * Monotonic milliseconds of the UI clock.
 */
atMs: number, };

export type BootFailureDto = { 
/**
 * The error message the shell showed.
 */
message: string, 
/**
 * The action that failed — the pending start read (`capabilities`, …).
 */
action: string, 
/**
 * The route in force when the start failed.
 */
route: string, 
/**
 * The app version the build was cut from.
 */
version: string, 
/**
 * The failure time, ISO 8601 UTC (`2026-12-29T10:58:06.370Z`).
 */
time: string, 
/**
 * The boot phase trail, in the order the phases happened.
 */
phases: Array<BootPhaseDto>, 
/**
 * Whether the error the UI received was retryable; absent when the
 * failure carried no error answer (a boot deadline).
 */
retryable?: boolean | null, 
/**
 * The error reason word the UI received (`storeStillOpening`, …).
 */
reason?: string | null, 
/**
 * The copy key of the error the UI received (`app.error.stillOpening`, …).
 */
copyKey?: string | null, 
/**
 * How many `capabilities` invokes the boot issued before it gave up.
 */
bootAttempts?: number | null, 
/**
 * Milliseconds from the boot's `js-boot-entry` mark to the failure.
 */
bootElapsedMs?: number | null, };

export type SetupPermissionRowDto = { 
/**
 * The permission row word: `bluetoothScan`, `location`, `notifications`,
 * `backgroundActivity` or `batteryExemption` (PLT-21) — UI-47's row
 * label and the `row` the `ask_permission { row }` command names.
 */
row: string, 
/**
 * The setup state word: `notAsked`, `granted` or `denied` — UI-47's row
 * tick, exclamation mark and status word.
 */
state: string, 
/**
 * The short purpose line §8.11 states for the row — UI-47's purpose
 * line under the row label; a denied row prints what stops working.
 */
purpose: string, };

export type SetupAthleteDto = { 
/**
 * The base FTP in whole watts (WKT-16); `200` while `ftpIsDefault` is
 * true — UI-47's `FTP` stepper value.
 */
ftpW: number, 
/**
 * `true` until an FTP is confirmed for the first time (WKT-16); UI-47
 * shows its default label while true.
 */
ftpIsDefault: boolean, 
/**
 * The athlete's max HR in bpm (`1…=255`); `null` on a fresh store and
 * until the athlete types or steps it or estimates it from age — never a
 * default (ANA-12). UI-47's `MAX HEART RATE` row prints `not set` while
 * null.
 */
maxHrBpm: number | null, 
/**
 * The source word of `maxHrBpm`: `measured` when typed or stepped,
 * `estimated` after `Estimate from age`; `null` together with
 * `maxHrBpm` (ANA-12). UI-47 labels an estimate as an estimate with the
 * ±10–12 bpm typical-deviation note.
 */
maxHrSource: string | null, };

export type SetupDto = { 
/**
 * `true` until `complete_setup` has run once — the flag that makes the
 * `setup` route the first-run step; `false` on every later start.
 */
firstRun: boolean, 
/**
 * The permission rows the platform actually raises, in PLT-21's order —
 * the empty list on a platform with no OS permission dialogs (Q47 = a,
 * the Linux laptop); UI-47's permission rows.
 */
permissionRows: Array<SetupPermissionRowDto>, 
/**
 * The athlete block: FTP with its default flagged and max HR with its
 * source — UI-47's `YOUR NUMBERS` block.
 */
athlete: SetupAthleteDto, };

export type ClusterThisDeviceDto = { id: string, shortId: string, name: string, platform: string, transport: string, };

export type ClusterPeerDto = { deviceId: string, shortId: string, name: string, platform: string, transport: string, paired: boolean, connected: boolean, 
/**
 * The device row's three-bar link level, 0–3 (CLU-19 amendment, issue
 * 633): `0` without a live paired link, `1..=3` on the CLU-04 scale of
 * the cluster link's own measurements.
 */
linkLevel: number, refusedReason: string | null, };

export type ClusterPairedPeerDto = { deviceId: string, name: string, platform: string, pairedAtMs: number, 
/**
 * The trust-list invariant: the row carries a certificate pin.
 */
keyPinned: boolean, 
/**
 * Debounced presence (CLU-01, issue 633): lost only after 5 s without an
 * answered keepalive.
 */
connected: boolean, 
/**
 * Milliseconds since the last keepalive frame; `null` when never seen.
 */
lastSeenAgeMs: number | null, 
/**
 * The device row's three-bar link level, 0–3 (CLU-19 amendment, issue
 * 633; 0 already through the lost rule).
 */
linkLevel: number, 
/**
 * `synced` | `syncing` | `degraded` | `error` (CLU-23, issue 635).
 */
clusterState: string, 
/**
 * The replication status of this peer — always present.
 */
replication: ClusterReplicationDto, };

export type ClusterHlcDto = { physMs: number, logical: number, deviceShortId: string, };

export type ClusterReplicationDto = { 
/**
 * `current` | `pending` | `stale` | `blocked`.
 */
state: string, 
/**
 * Changes this peer has not confirmed yet (a count, never an error).
 */
pendingCount: number, lastConvergedAtMs: number | null, lastHlc: ClusterHlcDto | null, };

export type ClusterRefusedPeerDto = { deviceId: string, name: string, platform: string, askedAtMs: number, reason: string, };

export type ClusterPairingDto = { code: string, validForMs: number, rollsInMs: number, };

export type ClusterPairingOutcomeDto = { state: string, attemptsLeft: number | null, reason: string | null, };

export type ClusterSessionQuorumDto = { members: number, quorum: number, held: boolean, 
/**
 * The N = 2 pair rule: one voter (the Main), the Mirror a learner.
 */
pair: boolean, };

export type ClusterSessionMemberDto = { deviceId: string, name: string, platform: string, 
/**
 * `main` | `mirrored` | `joining` | `lost` | `displayOnly`.
 */
role: string, 
/**
 * `current` | `silent` | `lost`.
 */
presence: string, 
/**
 * `wired` | `wifi` | `unknown`.
 */
transport: string, 
/**
 * The peripheral kinds this member currently owns.
 */
owns: Array<string>, 
/**
 * CLU-13: a display-only member (no radio, owns nothing, counts toward
 * quorum).
 */
displayOnly: boolean, };

export type ClusterSessionPermitDto = { holderDeviceId: string, fence: number, expiresInMs: number, };

export type ClusterSessionLeaseDto = { peripheralId: string, name: string, kind: string, ownerDeviceId: string, ownerDeviceName: string, 
/**
 * `control` | `read`.
 */
capability: string, 
/**
 * The link score 1–3 (three bars).
 */
score: number, rssiDbm: number | null, rttP95Ms: number | null, lossPermille: number | null, 
/**
 * `null` while nothing is written (on-demand permit, CLU-07).
 */
activePermit: ClusterSessionPermitDto | null, 
/**
 * `permit` | `lost` | `halted` | `stale`.
 */
state: string, viaDeviceId: string | null, viaDeviceName: string | null, receivedAgeMs: number | null, };

export type ClusterSessionKnownDto = { deviceId: string, name: string, 
/**
 * `control` | `power` | `cadence` | `heart_rate` | `speed`.
 */
role: string, 
/**
 * The 1-based rank in the source-priority list of the role's metric;
 * `null` for `control` and for a device the priority does not list.
 */
priority: number | null, rememberedByDeviceId: string, rememberedByDeviceName: string, };

export type ClusterSessionNoticeDto = { 
/**
 * `role_change` | `link_step` | `quorum_loss` | `quorum_restored` |
 * `controller_change` | `peripheral_lost` | `claim_conflict` |
 * `no_eligible_main` | `pairing_request` | `record_only` | `not_applied`.
 */
kind: string, 
/**
 * `info` | `warning`.
 */
severity: string, atMs: number, };

export type ClusterRideDesiredDto = { watts: number | null, mode: string | null, scale: string | null, gear: number | null, };

export type ClusterRideMetricsDto = { powerW: number | null, powerAgeMs: number | null, heartRateBpm: number | null, heartRateAgeMs: number | null, cadenceRpm: number | null, cadenceAgeMs: number | null, powerVia: string | null, heartRateVia: string | null, };

export type ClusterRideSampleDto = { tMs: number, powerW: number | null, heartRateBpm: number | null, };

export type ClusterRideDto = { rideId: string, 
/**
 * `running` | `paused` | `finished` | `discarded`.
 */
phase: string, hostDeviceId: string, hostDeviceName: string | null, workoutId: string | null, name: string | null, description: string | null, plan: PlanDto | null, repeat: RepeatControlDto | null, blockIndex: number | null, blockCount: number, repeatIndex: number | null, elapsedMs: number, remainingMs: number, 
/**
 * The executing block's remaining time (issue 699): the mirror
 * notification's interval clock, beside the workout clock `remaining_ms`.
 */
blockRemainingMs: number, freeRide: boolean, targetW: number | null, 
/**
 * `erg` | `sim`.
 */
controlMode: string, scalePercent: number, ftpW: number, startScalePercent: number, effectiveFtpW: number, canScaleUp: boolean, canScaleDown: boolean, freeTargetMinW: number, freeTargetMaxW: number, freeTargetStepW: number, gearLevel: number | null, desired: ClusterRideDesiredDto, metrics: ClusterRideMetricsDto, graph: Array<ClusterRideSampleDto>, seq: number, tick: number, nowMs: number | null, };

export type ClusterSessionDto = { 
/**
 * 32 hex; equals `rideId` only once the ride started.
 */
sessionId: string, 
/**
 * `null` before Start.
 */
rideId: string | null, 
/**
 * `main` | `mirrored` | `joining` | `lost` | `displayOnly`.
 */
role: string, fence: number, quorum: ClusterSessionQuorumDto, members: Array<ClusterSessionMemberDto>, leases: Array<ClusterSessionLeaseDto>, 
/**
 * The drop rule (Q19/Q20): `true` while the overview states
 * `reconnecting cluster`.
 */
reconnecting: boolean, 
/**
 * CLU-15: `true` while the ride runs with no controllable trainer in the
 * inventory (record-only: clock and recording run, no setpoint written).
 */
recordOnly: boolean, 
/**
 * The read-only `KNOWN` section (Q66 = b): every member's remembered
 * device list — names, roles and priority only, no control and no score.
 */
known: Array<ClusterSessionKnownDto>, 
/**
 * The newest notice, or `null`.
 */
notice: ClusterSessionNoticeDto | null, 
/**
 * The mirrored workout read (issue 695): `null` while no ride exists or
 * the document is not joined.
 */
ride: ClusterRideDto | null, };

export type ClusterStateDto = { thisDevice: ClusterThisDeviceDto, nearby: Array<ClusterPeerDto>, paired: Array<ClusterPairedPeerDto>, refused: Array<ClusterRefusedPeerDto>, pairing: ClusterPairingDto | null, 
/**
 * How the last pairing attempt ended (issue 515, issue 542); `null`
 * before the first attempt and after a new session starts. `reason`
 * carries the refusal reason word for `refused` and the failure reason
 * word for `failed`: `host not found`, `invalid code`, `unreachable`,
 * `no answer`, `bad reply`, `refused`, `link dropped`, `unknown` (see
 * `ClusterPairingOutcomeDto`).
 */
pairingOutcome: ClusterPairingOutcomeDto | null, protocolVersion: number, dataVersion: number, discovery: string, 
/**
 * `synced` | `syncing` | `degraded` | `error` | `null` — the cluster word
 * (CLU-23, issue 635): the worst of the paired rows, `null` when nothing
 * is paired. It stays for the Diagnostics cluster log; the Cluster screen
 * prints `clusterStatus` only.
 */
clusterState: string | null, 
/**
 * The big cluster status head of the Cluster screen (issue 668, design
 * comment §3.1/§3.3): never null, one of `no session`, `joining`,
 * `reconnecting`, `no quorum`, `synced`, `syncing`, `degraded`, `error`.
 * Built by the core's precedence table and held by the core's settle latch
 * on the 2 s recompute (discrete words at once, a worse sample word after
 * 2 recomputes, a better one after 5 recomputes and 10 s of dwell), so the
 * head never flickers on a single sample (NFR-53). The UI reads this word
 * only — no timer on the client.
 */
clusterStatus: string, 
/**
 * The session block (Cluster-Session plan §4.6): `null` when no session
 * runs. It carries no weight and no reach (NFR-55 by construction).
 */
session: ClusterSessionDto | null, };
