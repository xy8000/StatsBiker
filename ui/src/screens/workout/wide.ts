// The wide L03 Ride composition of the workout screen: the stats column
// (StatPower, StatTarget, StatTrio, CurrentBlock), the chart column
// (ChartPanel + RideGraph + OverviewStrip) and the plan-less free-ride graph
// (UI-20; LIVE-02, LIVE-03, LIVE-10, issue 348).
import type { ControlMode } from "../../components/SegmentedControl";
import { t } from "../../copy/strings";
import type { LiveReadoutDto, SessionStateDto } from "../../ipc";
import { formatDuration, formatMetricValue, formatWatts } from "../../lib/format";
import type { GraphWindowMode, PlanSegment } from "../../ride/RideGraph";
import { planSegments } from "../../ride/RideGraph";
import { WORKOUT_ACTIONS } from "./actions";
import type { WorkoutClock } from "./clock";
import { blockProgressPermille, workoutClock } from "./clock";
import { timeText } from "./instruments";
import type { WideParts } from "./parts";
import type { WideMetricCell } from "./readouts";
import {
  freeRideElapsedCell,
  freeRideSubtitle,
  headerBlockName,
  isFiniteNumber,
  metricLabel,
  wideBlockSub,
  wideMetricCell,
  widePowerDelta,
  wideTargetLabel,
  wideTopbarName
} from "./readouts";

/** The plan segments of the wide graph: none on a free ride. */
export function widePlan(live: LiveReadoutDto | null, freeRide: boolean): PlanSegment[] {
  if (freeRide) return [];
  return planSegments(live?.overview ?? []);
}

/**
 * One clock for both components (operator report 2026-12-19): the graph
 * playhead and the overview strip cursor read the same plan position — the
 * ride-clock `elapsedMs` no longer drives the playhead, so a skip moves
 * both markers to the next block together. The clock is the core's
 * uncapped plan clock (ISSUE-332), so a ride past the plan end keeps the
 * graph's x axis growing while `progressPermille` stays at 1000.
 */
export function wideGraphElapsedMs(freeRide: boolean, elapsedMs: number, clock: WorkoutClock): number {
  if (!freeRide) return clock.elapsedMs;
  return isFiniteNumber(elapsedMs) ? elapsedMs : 0;
}

export function wideGraphTotalMs(freeRide: boolean, clock: WorkoutClock): number {
  return freeRide ? 0 : clock.totalMs;
}

export function renderWideTopbar(
  wide: WideParts,
  freeRide: boolean,
  mode: ControlMode,
  baseName: string
): void {
  wide.topbar.applyProps({
    name: wideTopbarName(baseName, freeRide, mode),
    exitLabel: t("components.rideTopbar.exit"),
    exitName: WORKOUT_ACTIONS.exit,
    // The scale control lives in the footer since v0.1.6 (operator report
    // 2026-12-20): the topbar keeps its contract slot, the screen hides it.
    scaleHidden: true
  });
}

/** StatPower (64/700 + the LIVE-03 delta line). */
export function renderWidePower(
  wide: WideParts,
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null,
  freeRide: boolean,
  hasTarget: boolean,
  targetW: number | null
): void {
  // The delta is measured against the plan's target (`dto.targetW`) in every
  // state, never the 20 % hold the target cell shows while paused (DSN-14):
  // the frozen L03 behind the paused scrim keeps its delta line, and
  // dropping the line would move the power cell and the stats column by
  // 24 px (NFR-27).
  const powerW = live?.powerW ?? null;
  wide.power.applyProps({
    label: metricLabel(
      t("screens.workout.wide.powerLabel"),
      live?.powerStale === true,
      live?.powerAgeMs ?? null
    ),
    value: formatMetricValue(powerW),
    unit: isFiniteNumber(powerW) ? t("screens.workout.unit.power") : "",
    delta: widePowerDelta(dto, powerW, targetW, hasTarget, freeRide),
    stale: live?.powerStale === true
  });
}

/**
 * StatTarget: label with the zone word, value 32/600, zone chip. On a free
 * ride it stands in the target position whenever a watt target exists
 * (WKT-26, issue 348): the enforced manual target in ERG, and the reference the
 * core keeps in SIM after the first ERG visit; a SIM free ride before that
 * has no target and no card.
 */
export function renderWideTarget(
  wide: WideParts,
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null,
  freeRide: boolean,
  hasTarget: boolean,
  readoutW: number | null
): void {
  if (freeRide && !hasTarget) return;
  wide.target.applyProps({
    label: wideTargetLabel(dto, live),
    value: readoutW === null ? "" : formatWatts(readoutW),
    zone: live?.targetZone ?? ""
  });
}

/** StatTrio: HEART RATE · CADENCE · INTERVAL LEFT (planned) / ELAPSED (free). */
export function renderWideTrio(
  wide: WideParts,
  live: LiveReadoutDto | null,
  freeRide: boolean,
  elapsedMs: number,
  durationMs: number | null
): void {
  // The free ride's third cell is the elapsed ride time in both modes
  // (WKT-26, operator report 2026-12-20: the ride time was nowhere on the
  // wide screen in SIM; the resistance stays on the footer stepper).
  const heartRateCell = wideMetricCell(
    t("screens.workout.metric.heartRate"),
    live?.heartRateBpm ?? null,
    live?.heartRateStale === true,
    live?.heartRateAgeMs ?? null,
    t("screens.workout.unit.heartRate")
  );
  const cadenceCell = wideMetricCell(
    t("screens.workout.metric.cadence"),
    live?.cadenceRpm ?? null,
    live?.cadenceStale === true,
    live?.cadenceAgeMs ?? null,
    t("screens.workout.unit.cadence")
  );
  const thirdCell = freeRide
    ? freeRideElapsedCell(elapsedMs)
    : plannedThirdCell(live, durationMs);
  wide.trio.applyProps({
    cell0Label: heartRateCell.label,
    cell0Value: heartRateCell.value,
    cell0Sub: heartRateCell.sub,
    cell1Label: cadenceCell.label,
    cell1Value: cadenceCell.value,
    cell1Sub: cadenceCell.sub,
    cell2Label: thirdCell.label,
    cell2Value: thirdCell.value,
    cell2Sub: thirdCell.sub
  });
}

/** The interval's remaining time on a planned ride, with its block length. */
export function plannedThirdCell(live: LiveReadoutDto | null, durationMs: number | null): WideMetricCell {
  return {
    label: t("screens.workout.metric.intervalLeft"),
    value: timeText(live, live?.blockRemainingMs ?? null),
    sub:
      durationMs === null
        ? ""
        : `${t("screens.workout.wide.blockOf")} ${formatDuration(durationMs)}`
  };
}

export function renderWideCurrent(
  wide: WideParts,
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null,
  freeRide: boolean,
  mode: ControlMode,
  baseName: string,
  durationMs: number | null
): void {
  if (freeRide) {
    // CurrentBlock: the same card as a planned ride (Q5, issue 348) — the ride
    // name and its mode line, with no plan block to draw: empty duration
    // and zone, no progress fill (the track box stays, NFR-59).
    wide.current.applyProps({
      name: baseName,
      sub: freeRideSubtitle(mode),
      duration: "",
      zone: "",
      progressPermille: null
    });
    return;
  }
  // CurrentBlock: the running block's card (LIVE-04, LIVE-11).
  wide.current.applyProps({
    name: headerBlockName(dto),
    sub: wideBlockSub(dto, live),
    duration: durationMs === null ? "" : formatDuration(durationMs),
    zone: live?.targetZone ?? "",
    progressPermille: blockProgressPermille(dto, live)
  });
}

/**
 * The chart column: ChartPanel(Wide) + RideGraph (+ the OverviewStrip on a
 * planned ride — a free ride has no plan strip). A free ride draws the
 * watts actually ridden in the same live graph: no plan band, no zones,
 * no window switch, but the playhead follows the ride time from 0:00
 * (WKT-26, LIVE-02; operator decisions 2026-12-20).
 */
export function renderWideChart(wide: WideParts, dto: SessionStateDto | null, live: LiveReadoutDto | null, freeRide: boolean, elapsedMs: number, graphWindow: GraphWindowMode): void {
  const clock = workoutClock(dto);
  wide.graph.applyProps({
    mode: graphWindow,
    free: freeRide,
    samples: live?.graph?.samples ?? [],
    plan: widePlan(live, freeRide),
    elapsedMs: wideGraphElapsedMs(freeRide, elapsedMs, clock),
    totalMs: wideGraphTotalMs(freeRide, clock),
    // The playhead's value markers (ISSUE-275): the same readings as the
    // metric slots, with their stale flags; a missing value hides its dot.
    powerW: live?.powerW ?? null,
    heartRateBpm: live?.heartRateBpm ?? null,
    powerStale: live?.powerStale === true,
    heartRateStale: live?.heartRateStale === true
  });
  wide.panel.applyProps({
    bp: "wide",
    // The `LIVE RIDE GRAPH` overline and the duration line in the top right
    // (`10 MIN · 27:30 – 37:30` / `WHOLE RIDE · 00:00 – 50:00`) are gone
    // (operator report 2026-12-20): "" hides both in the contract panel;
    // the `Power (W)` caption above the plot is gone since 2026-12-19 and
    // the vertical axis titles of the plot stay.
    label: "",
    meta: "",
    axisUnit: ""
  });
  if (!freeRide) renderWideOverview(wide, live, clock);
}

export function renderWideOverview(
  wide: WideParts,
  live: LiveReadoutDto | null,
  clock: WorkoutClock
): void {
  wide.overview.blocks = (live?.overview ?? []).map((block) => ({
    label: block.label,
    zone: block.zone,
    durationS: block.durationS
  }));
  wide.overview.progressPermille = clock.progressPermille;
}
