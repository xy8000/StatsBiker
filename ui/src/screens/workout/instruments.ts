// Gauge/instruments wiring of the 04 Workout screen: the ride header, the
// gauge inputs, the zone progress bar and the four-row / ten-number body
// (LIVE-01, LIVE-04, LIVE-06, LIVE-11; UI-11, UI-12).
import { t } from "../../copy/strings";
import type { LiveReadoutDto, SessionStateDto } from "../../ipc";
import { formatDuration, formatMetricValue } from "../../lib/format";
import { WORKOUT_ACTIONS } from "./actions";
import { workoutClock } from "./clock";
import type {
  FigureParts,
  MetricRowParts,
  TimeRowParts,
  WorkoutParts,
  WorkoutRenderState
} from "./parts";
import {
  freeRideElapsedText,
  freeRideSubtitle,
  headerBlockIndex,
  isFiniteNumber,
  liveToleranceW,
  metricLabel,
  workoutHeaderName
} from "./readouts";

/** The top row: the ride header plus the ERG↔SIM switch (WKT-29). */
export function renderHeader(
  parts: WorkoutParts,
  dto: SessionStateDto | null,
  state: WorkoutRenderState
): void {
  parts.header.applyProps({
    blockName: workoutHeaderName(dto, state.freeRide),
    blockIndex: headerBlockIndex(dto),
    blockCount: dto?.blockCount ?? null,
    subtitle: state.freeRide ? freeRideSubtitle(state.mode) : ""
  });
  parts.mode.applyProps({ mode: state.mode, action: WORKOUT_ACTIONS.mode });
}

/** The gauge (UI-11): greyed without a watt target, live with one. */
export function renderGauge(
  parts: WorkoutParts,
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null,
  state: WorkoutRenderState
): void {
  parts.gauge.applyProps({
    powerW: live?.powerW ?? null,
    targetW: state.targetW,
    toleranceW: liveToleranceW(live),
    effectiveFtpW: state.freeRide ? null : dto?.effectiveFtpW ?? null,
    greyed: !state.hasTarget
  });
}

/** The zone progress bar directly under the gauge (LIVE-11) — plan rides only. */
export function renderProgressBar(
  parts: WorkoutParts,
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null,
  freeRide: boolean
): void {
  // The clock is sampled once per render pass, so every consumer sees the
  // same position.
  const clock = workoutClock(dto);
  if (freeRide) return;
  parts.bar.applyProps({
    segments: (live?.overview ?? []).map((block) => ({
      zone: block.zone,
      durationS: block.durationS
    })),
    progressPermille: clock.progressPermille
  });
}

/** The four-row / ten-number body (LIVE-01) with the LIVE-06 stale markers. */
export function renderMetricRows(
  parts: WorkoutParts,
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null,
  freeRide: boolean
): void {
  const intervalAvg = live?.intervalAvg;
  renderMetric(
    parts.power,
    t("screens.workout.metric.power"),
    live?.powerW ?? null,
    intervalAvg?.powerW ?? null,
    t("screens.workout.unit.power"),
    live?.powerStale === true,
    live?.powerAgeMs ?? null
  );
  renderMetric(
    parts.heartRate,
    t("screens.workout.metric.heartRate"),
    live?.heartRateBpm ?? null,
    intervalAvg?.heartRateBpm ?? null,
    t("screens.workout.unit.heartRate"),
    live?.heartRateStale === true,
    live?.heartRateAgeMs ?? null
  );
  renderMetric(
    parts.cadence,
    t("screens.workout.metric.cadence"),
    live?.cadenceRpm ?? null,
    intervalAvg?.cadenceRpm ?? null,
    t("screens.workout.unit.cadence"),
    live?.cadenceStale === true,
    live?.cadenceAgeMs ?? null
  );
  if (freeRide) renderFreeRideRows(parts, dto, live);
  else renderPlannedRows(parts, live);
}

export function renderFreeRideRows(
  parts: WorkoutParts,
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null
): void {
  // WKT-26 / the 07 frame: `ELAPSED` and `RESISTANCE` replace the two
  // remaining-time rows.
  renderSingle(
    parts.intervalLeft,
    t("screens.workout.elapsed"),
    freeRideElapsedText(dto),
    dto !== null ? t("screens.workout.unit.time") : ""
  );
  const resistanceValue = live?.gearLevel ?? null;
  const hasResistanceRow = isFiniteNumber(resistanceValue);
  renderSingle(
    parts.workoutLeft,
    t("screens.workout.metric.resistance"),
    formatMetricValue(resistanceValue),
    hasResistanceRow ? t("screens.workout.unit.resistance") : ""
  );
}

export function renderPlannedRows(parts: WorkoutParts, live: LiveReadoutDto | null): void {
  renderSingle(
    parts.intervalLeft,
    t("screens.workout.metric.intervalLeft"),
    timeText(live, live?.blockRemainingMs ?? null),
    timeUnit(live, live?.blockRemainingMs ?? null)
  );
  renderSingle(
    parts.workoutLeft,
    t("screens.workout.metric.workoutLeft"),
    timeText(live, live?.workoutRemainingMs ?? null),
    timeUnit(live, live?.workoutRemainingMs ?? null)
  );
}

export function renderMetric(
  row: MetricRowParts,
  label: string,
  current: number | null,
  average: number | null,
  unit: string,
  stale: boolean,
  ageMs: number | null
): void {
  row.row.setAttribute("data-stale", stale ? "true" : "false");
  row.label.textContent = metricLabel(label, stale, ageMs);
  renderFigure(row.current, current, unit);
  renderFigure(row.average, average, unit);
}

export function renderFigure(figure: FigureParts, reading: number | null, unit: string): void {
  const value = formatMetricValue(reading);
  figure.value.textContent = value;
  // A missing source reads N.A. and carries no unit (LIVE-01: `N.A.`, no
  // unit, never 0); the cell keeps its box so the row never collapses.
  const unitHidden = reading === null || reading === undefined || !Number.isFinite(reading);
  figure.unit.hidden = unitHidden;
  figure.unit.textContent = unitHidden ? "" : unit;
}

export function timeText(live: LiveReadoutDto | null, ms: number | null): string {
  return live !== null && typeof ms === "number" && Number.isFinite(ms)
    ? formatDuration(ms)
    : t("common.notAvailable");
}

export function timeUnit(live: LiveReadoutDto | null, ms: number | null): string {
  return live !== null && typeof ms === "number" && Number.isFinite(ms)
    ? t("screens.workout.unit.time")
    : "";
}

export function renderSingle(row: TimeRowParts, label: string, value: string, unit: string): void {
  row.label.textContent = label;
  row.cell.value.textContent = value;
  row.cell.unit.hidden = unit === "";
  row.cell.unit.textContent = unit;
}
