// The mirrored workout adapter (issue 695, CLU-08/09/10/13): maps one
// `session.ride` block of the replicated session document (`ClusterRideDto`)
// onto the `SessionStateDto` the one ScreenWorkout renders on both widths.
// The mirror carries only what the document holds: device-local fields
// (`devices`, `setpoint`, `writtenTargetW`, `notices`, `signals`) stay empty
// or false, the graph is the document's 1 Hz series (sparse in the first
// seconds of a mirrored ride) and the elapsed clock interpolates between the
// 1 Hz position reads while the host is running.
import type {
  BlockDto,
  ClusterRideDto,
  ClusterSessionDto,
  IntervalAvgDto,
  LiveGraphDto,
  LiveReadoutDto,
  OverviewBlockDto,
  PlanDto,
  SessionStateDto,
  TargetValueDto
} from "../../ipc";

/** A metric sample older than this reads stale on a mirrored ride (LIVE-06). */
export const MIRROR_STALE_MS = 5000;

/**
 * The running clock interpolates at most this far past the 1 Hz position read:
 * the `now_ms` stamp comes from the host's clock, so a skewed device clock
 * must not run the ride clock away between two reads (two read periods of
 * slack).
 */
export const MIRROR_MAX_STRETCH_MS = 2000;

/**
 * The six continuous lower bounds of Z2 … Z7 per-mille of FTP (ANA-11, the
 * `ZONE_LOWER_BOUNDS_PERMILLE` of `sb-domain`): the ride block carries no zone
 * word, so the mirror derives the display zone of a plan target from its
 * height in the same boundaries the core uses.
 */
const ZONE_LOWER_BOUNDS_PERMILLE: readonly number[] = [560, 760, 910, 1060, 1210, 1510];

/** The ANA-11 zone word (`z1` … `z7`) of a target height in per-mille of FTP. */
export function mirrorZoneOf(heightPermille: number): string {
  let above = 0;
  for (const bound of ZONE_LOWER_BOUNDS_PERMILLE) {
    if (heightPermille >= bound) above += 1;
  }
  return `z${above + 1}`;
}

/** A plan target value as per-mille of the effective FTP. */
function targetPermille(value: TargetValueDto, ftpW: number): number {
  if (value.kind === "watts") {
    return ftpW > 0 ? Math.round((value.watts / ftpW) * 1000) : 0;
  }
  return Math.round(value.percent * 10);
}

/** Whole watts of a per-mille target at the effective FTP. */
function permilleWatts(permille: number, ftpW: number): number {
  return Math.round((permille / 1000) * ftpW);
}

/** One plan block as the live read's overview cell (the overview strip). */
function overviewBlock(block: BlockDto, ftpW: number): OverviewBlockDto {
  const target = block.target;
  const fromPermille =
    target.kind === "ramp" ? targetPermille(target.from, ftpW) : targetPermille(target.value, ftpW);
  const toPermille = target.kind === "ramp" ? targetPermille(target.to, ftpW) : fromPermille;
  const heightPermille = Math.round((fromPermille + toPermille) / 2);
  return {
    label: block.label,
    kind: block.kind,
    durationS: block.durationS,
    zone: mirrorZoneOf(heightPermille),
    heightPermille,
    fromPermille,
    toPermille,
    targetW: permilleWatts(heightPermille, ftpW),
    fromW: permilleWatts(fromPermille, ftpW),
    toW: permilleWatts(toPermille, ftpW)
  };
}

/** The live overview of a plan (empty on a free ride). */
function overviewOf(plan: PlanDto | null, ftpW: number): OverviewBlockDto[] {
  if (plan === null) return [];
  return plan.blocks.map((block) => overviewBlock(block, ftpW));
}

/**
 * The ride clock at `atMs`: the host's 1 Hz position plus the time passed
 * since the read while the host is running (D7's interpolation on the
 * `now_ms` the read was built at). Paused and finished reads stand still.
 */
function elapsedAt(ride: ClusterRideDto, atMs: number): number {
  if (ride.phase !== "running" || ride.nowMs === null) return Math.max(0, ride.elapsedMs);
  const stretch = Math.min(Math.max(0, atMs - ride.nowMs), MIRROR_MAX_STRETCH_MS);
  return Math.max(0, ride.elapsedMs + stretch);
}

/** Missed milliseconds since the position read (the running interpolation). */
function stretchMs(ride: ClusterRideDto, elapsedMs: number): number {
  return Math.max(0, elapsedMs - Math.max(0, ride.elapsedMs));
}

/** The running block's remaining time from the overview and the block index. */
function blockRemainingMs(
  overview: ReadonlyArray<OverviewBlockDto>,
  blockIndex: number | null,
  elapsedMs: number
): number {
  const index = blockIndex ?? 0;
  const block = overview[index];
  if (block === undefined) return 0;
  let before = 0;
  for (const entry of overview.slice(0, index)) before += entry.durationS * 1000;
  const blockMs = block.durationS * 1000;
  const within = Math.min(Math.max(elapsedMs - before, 0), blockMs);
  return blockMs - within;
}

function staleOf(ageMs: number | null): boolean {
  return ageMs !== null && ageMs > MIRROR_STALE_MS;
}

/** The live readout of a mirrored ride from the document's 1 Hz facts. */
function liveOf(
  ride: ClusterRideDto,
  elapsedMs: number,
  overview: OverviewBlockDto[]
): LiveReadoutDto {
  const metrics = ride.metrics;
  const blockIndex = ride.blockIndex;
  const current = overview[blockIndex ?? 0];
  const totalMs = overview.reduce((sum, block) => sum + block.durationS * 1000, 0);
  const remainingMs = Math.max(0, ride.remainingMs - stretchMs(ride, elapsedMs));
  const intervalAvg: IntervalAvgDto = { powerW: null, heartRateBpm: null, cadenceRpm: null };
  const graph: LiveGraphDto = {
    samples: ride.graph.map((sample) => ({
      tMs: Math.max(0, elapsedMs + sample.tMs),
      planTMs: null,
      powerW: sample.powerW,
      heartRateBpm: sample.heartRateBpm
    }))
  };
  return {
    powerW: metrics.powerW,
    powerSource: metrics.powerVia,
    powerAgeMs: metrics.powerAgeMs,
    powerStale: staleOf(metrics.powerAgeMs),
    cadenceRpm: metrics.cadenceRpm,
    cadenceSource: null,
    cadenceAgeMs: metrics.cadenceAgeMs,
    cadenceStale: staleOf(metrics.cadenceAgeMs),
    heartRateBpm: metrics.heartRateBpm,
    heartRateSource: metrics.heartRateVia,
    heartRateAgeMs: metrics.heartRateAgeMs,
    heartRateStale: staleOf(metrics.heartRateAgeMs),
    intervalAvg,
    blockRemainingMs: blockRemainingMs(overview, blockIndex, elapsedMs),
    workoutRemainingMs: remainingMs,
    planElapsedMs: ride.freeRide ? null : elapsedMs,
    targetZone: current === undefined ? null : current.zone,
    // The tolerance band is the core's domain figure (ERG-02) and the ride
    // block does not carry it: the mirror gauge shows no band.
    toleranceW: null,
    overview,
    graph,
    progressPermille:
      totalMs > 0 ? Math.min(1000, Math.round((Math.min(elapsedMs, totalMs) / totalMs) * 1000)) : 0,
    freeRide: ride.freeRide,
    gearLevel: ride.gearLevel,
    leadInRemainingMs: 0,
    ergRegulatesOn: null,
    notices: [],
    signals: []
  };
}

/**
 * The mirrored workout read as the SessionStateDto the workout screen renders
 * (CLU-09/CLU-10/CLU-13). `session` stays in the signature for the contract;
 * the ride block is self-contained. `atMs` defaults to now and is only the
 * running-clock interpolation base.
 */
export function mirrorSessionDto(
  ride: ClusterRideDto,
  _session: ClusterSessionDto,
  atMs: number = Date.now()
): SessionStateDto {
  const ftpW = ride.effectiveFtpW > 0 ? ride.effectiveFtpW : ride.ftpW;
  const elapsedMs = elapsedAt(ride, atMs);
  const overview = overviewOf(ride.plan, ftpW);
  return {
    // A paused ride is still a running session to the screen (the `paused`
    // flag carries the overlay), only a finished one leaves `running`.
    state: ride.phase === "finished" ? "finished" : "running",
    workoutId: ride.workoutId,
    name: ride.name,
    description: ride.description,
    plan: ride.plan,
    repeat: ride.repeat,
    rideId: ride.rideId,
    elapsedMs,
    paused: ride.phase === "paused",
    inLeadIn: false,
    blockIndex: ride.blockIndex,
    blockCount: ride.blockCount,
    targetW: ride.targetW,
    writtenTargetW: null,
    setpoint: "",
    enforcing: ride.controlMode === "erg",
    controlMode: ride.controlMode,
    samples: 0,
    ftpW: ride.ftpW,
    startScalePercent: ride.startScalePercent,
    scalePercent: ride.scalePercent,
    effectiveFtpW: ride.effectiveFtpW,
    canScaleUp: ride.canScaleUp,
    canScaleDown: ride.canScaleDown,
    freeTargetMinW: ride.freeTargetMinW,
    freeTargetMaxW: ride.freeTargetMaxW,
    freeTargetStepW: ride.freeTargetStepW,
    live: liveOf(ride, elapsedMs, overview),
    devices: []
  };
}
