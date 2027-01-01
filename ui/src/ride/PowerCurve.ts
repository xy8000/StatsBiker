// The power-curve chart of the finished-ride page (issues 551 and 788;
// DATA-15): the pure builders behind the one uPlot chart the 05 Summary screen
// mounts through `ui/src/ride/uplot.ts`. No DOM element and no DTO arithmetic —
// the points come from `SummaryDto.powerCurve` (the ride's own best effort) and
// `SummaryDto.powerCurveMax` (the all-workouts best) as the domain computed
// them (the 23-duration 1-2-3-5 ladder 1 s … 6 h plus the ride's own length)
// and are plotted as returned: no recompute, no gap filling, no extrapolation
// past the last point.
//
// Chart anatomy (issue 788, DATA-15):
//   - x axis logarithmic (`distr: 3, log: 10`) over the data-derived domain
//     `[1, xMax]` where `xMax` is the longest duration of either curve (clamped
//     to 6 h); labelled tick marks at the six family durations (`1 s`, `10 s`,
//     `1 min`, `10 min`, `1 h`, `6 h`) plus the end label when `xMax` is not
//     one of them;
//   - y axis linear from 0 W to an escalating 50/100/200/500 W step ceiling
//     (at most six intervals), one `color.data.grid` gridline at every step,
//     axis title `Power (W)`;
//   - two lines when the all-workouts Max curve has at least two points: the
//     ride's `Ride` line (`series.power`, 2 px solid, 3 px point markers) and
//     the `Max` line (`series.aux`, 1.5 px, 8-3 dash, no markers); the legend
//     is screen-owned DOM above the plot, no fill, no smoothing, no uPlot
//     cursor and no readout.
//
// The y ceiling keeps a positive span for a degenerate curve without positive
// watts (`Math.max(step, …)`): the axis never collapses to [0, 0].

import { t, type StringKey } from "../copy/strings";
import type { PowerCurvePointDto } from "../ipc";
import { formatDuration } from "../lib/format";
import { plotTheme, type PlotAxis, type PlotData, type PlotOptions, type PlotScales } from "./uplot";

/** The 6 h cap of the duration ladder (DATA-15). */
export const POWER_CURVE_MAX_DURATION_S = 21_600;

/** The y gridline step ladder in watts: first step giving at most six intervals. */
export const POWER_CURVE_STEPS_W: readonly number[] = [50, 100, 200, 500];

/** The maximum number of y intervals above zero. */
export const POWER_CURVE_MAX_INTERVALS = 6;

/** The default y gridline step in watts (the narrowest step of the ladder). */
export const POWER_CURVE_STEP_W = 50;

/** The laptop plot height (half the wide ride graph's 520 px; design comment). */
export const POWER_CURVE_WIDE_HEIGHT = 260;

/** Fallback laptop plot width without layout: 760 - 2 x 16 padding - 2 x 1 border. */
export const POWER_CURVE_WIDE_FALLBACK_WIDTH = 726;

/** type.caption 11/400 on the canvas — the summary graph's PLOT_AXIS_FONT. */
const POWER_CURVE_AXIS_FONT = "11px sans-serif";

/** The family durations that carry a label, and the unit each is written with. */
const POWER_CURVE_TICK_LABELS: Readonly<Record<number, { value: number; unit: StringKey }>> = {
  1: { value: 1, unit: "screens.summary.powerCurve.seconds" },
  10: { value: 10, unit: "screens.summary.powerCurve.seconds" },
  60: { value: 1, unit: "screens.summary.powerCurve.minutes" },
  600: { value: 10, unit: "screens.summary.powerCurve.minutes" },
  3600: { value: 1, unit: "screens.summary.powerCurve.hours" },
  21600: { value: 6, unit: "screens.summary.powerCurve.hours" }
};

/** The six labelled duration families, ascending. */
const POWER_CURVE_FAMILY_TICKS: readonly number[] = [1, 10, 60, 600, 3600, 21600];

/**
 * The presence gate of the card (design comment): a line needs two points.
 * An empty array (a ride without a power source) or a single point attaches
 * no overline, no card and no axes — never an empty plot.
 */
export function powerCurveHasCurve(
  points: readonly PowerCurvePointDto[] | null | undefined
): boolean {
  return Array.isArray(points) && points.length >= 2;
}

/** The y axis peak over both curves; 0 when neither holds a point. */
export function powerCurvePeakW(
  points: readonly PowerCurvePointDto[],
  max: readonly PowerCurvePointDto[] = []
): number {
  let peak = 0;
  for (const point of points) {
    if (point.bestPowerW > peak) peak = point.bestPowerW;
  }
  for (const point of max) {
    if (point.bestPowerW > peak) peak = point.bestPowerW;
  }
  return peak;
}

/** The first 50/100/200/500 W step giving at most six intervals; 500 W otherwise. */
export function powerCurveYStep(peakW: number): number {
  for (const step of POWER_CURVE_STEPS_W) {
    if (Math.ceil(peakW / step) <= POWER_CURVE_MAX_INTERVALS) return step;
  }
  return 500;
}

/**
 * The y ceiling of the curve: the peak over both curves rounded up to the
 * next step of the 50/100/200/500 W ladder. Never below one step, so a
 * degenerate curve without positive watts still keeps a positive axis span.
 */
export function powerCurveCeiling(
  points: readonly PowerCurvePointDto[],
  max: readonly PowerCurvePointDto[] = []
): number {
  const peak = powerCurvePeakW(points, max);
  const step = powerCurveYStep(peak);
  return Math.max(step, Math.ceil(peak / step) * step);
}

/** The y tick ladder: every step from 0 W to the ceiling, each one labelled. */
export function powerCurveYSplits(
  points: readonly PowerCurvePointDto[],
  max: readonly PowerCurvePointDto[] = []
): number[] {
  const ceiling = powerCurveCeiling(points, max);
  const step = powerCurveYStep(powerCurvePeakW(points, max));
  const splits: number[] = [];
  for (let watts = 0; watts <= ceiling; watts += step) splits.push(watts);
  return splits;
}

/**
 * The plotted columns, aligned with uPlot's positional series:
 * `[durationS…, rideBestPowerW…]` plus the Max column when the Max curve is
 * drawn (uPlot needs `series.length === data.length`). Missing points are
 * `null`; nothing is interpolated or padded.
 */
export function powerCurveData(
  points: readonly PowerCurvePointDto[],
  max: readonly PowerCurvePointDto[] = []
): PlotData {
  const rideByDuration = new Map<number, number>();
  for (const point of points) rideByDuration.set(point.durationS, point.bestPowerW);
  const maxByDuration = new Map<number, number>();
  for (const point of max) maxByDuration.set(point.durationS, point.bestPowerW);
  const durations = [...new Set([...rideByDuration.keys(), ...maxByDuration.keys()])].sort(
    (a, b) => a - b
  );
  const rideColumn = durations.map((duration) => rideByDuration.get(duration) ?? null);
  if (!powerCurveHasCurve(max)) return [durations, rideColumn];
  const maxColumn = durations.map((duration) => maxByDuration.get(duration) ?? null);
  return [durations, rideColumn, maxColumn];
}

/** The longest duration over both curves, clamped to `[1, 6 h]`. */
export function powerCurveXMax(
  points: readonly PowerCurvePointDto[],
  max: readonly PowerCurvePointDto[] = []
): number {
  let longest = 0;
  for (const point of points) {
    if (point.durationS > longest) longest = point.durationS;
  }
  for (const point of max) {
    if (point.durationS > longest) longest = point.durationS;
  }
  return Math.min(POWER_CURVE_MAX_DURATION_S, Math.max(1, longest));
}

/**
 * The x tick marks: the labelled family durations up to the domain end, plus
 * the domain end itself when it is not one of them.
 */
export function powerCurveXTicks(
  points: readonly PowerCurvePointDto[],
  max: readonly PowerCurvePointDto[] = []
): number[] {
  const xMax = powerCurveXMax(points, max);
  const ticks = POWER_CURVE_FAMILY_TICKS.filter((duration) => duration <= xMax);
  if (!ticks.includes(xMax)) ticks.push(xMax);
  return ticks;
}

/**
 * A curve duration as the design writes it: `N s` under a minute, whole hours
 * as `N h`, everything else `formatDuration` (`01:00`, `45:00`, `1:30:00`).
 */
export function powerCurveDurationText(seconds: number): string {
  if (seconds < 60) return `${seconds}${t("screens.summary.powerCurve.seconds")}`;
  if (seconds % 3600 === 0) return `${seconds / 3600}${t("screens.summary.powerCurve.hours")}`;
  return formatDuration(seconds * 1000);
}

/**
 * One x tick label: the six family labels (`1 s`, `10 s`, `1 min`, `10 min`,
 * `1 h`, `6 h`) at their durations, any other tick (the data-derived end
 * label) as the duration text. The unit suffixes are catalogue copy.
 */
export function powerCurveTickLabel(seconds: number): string {
  const label = POWER_CURVE_TICK_LABELS[seconds];
  return label === undefined
    ? powerCurveDurationText(seconds)
    : `${label.value}${t(label.unit)}`;
}

/**
 * The laptop panel's meta line: the covered span of both curves, first – last
 * duration over the union (`1 s – 6 h` on the fixture) joined by the graph's
 * span dash. An empty ride curve has no span.
 */
export function powerCurveSpanText(
  points: readonly PowerCurvePointDto[],
  max: readonly PowerCurvePointDto[] = []
): string {
  const first = points[0];
  const last = points.at(-1);
  if (first === undefined || last === undefined) return "";
  let low = first.durationS;
  let high = last.durationS;
  for (const point of max) {
    if (point.durationS < low) low = point.durationS;
    if (point.durationS > high) high = point.durationS;
  }
  return `${powerCurveDurationText(low)}${t("screens.summary.graph.spanDash")}${powerCurveDurationText(high)}`;
}

/**
 * The power curve's uPlot options (issues 551 and 788): logarithmic x axis
 * over the data-derived `[1, xMax]` domain with the family tick labels plus
 * the end label, linear y axis 0 W … step ceiling, the `Ride` line
 * (`series.power`, 2 px, 3 px markers) and — when the Max curve has at least
 * two points — the `Max` line (`series.aux`, 1.5 px, 8-3 dash, no markers),
 * no fill, no smoothing and no hover cursor.
 */
export function powerCurveOptions(
  points: readonly PowerCurvePointDto[],
  max: readonly PowerCurvePointDto[] = [],
  width: number,
  height: number
): PlotOptions {
  const theme = plotTheme();
  const powerAxisTitle = t("screens.summary.graph.powerAxis");
  const xMax = powerCurveXMax(points, max);

  const scales: PlotScales = {
    x: {
      time: false,
      distr: 3,
      log: 10,
      range: [1, xMax]
    },
    power: { range: [0, powerCurveCeiling(points, max)] }
  };

  const axes: PlotAxis[] = [
    {
      scale: "x",
      side: 2,
      stroke: theme.text,
      font: POWER_CURVE_AXIS_FONT,
      labelFont: POWER_CURVE_AXIS_FONT,
      label: t("screens.summary.powerCurve.durationAxis"),
      labelSize: 16,
      grid: { show: false },
      ticks: { show: true, stroke: theme.axis, width: 1 },
      border: { show: true, stroke: theme.axis },
      splits: powerCurveXTicks(points, max),
      // uPlot's default for a base-10 log scale is `log10AxisValsFilt`, which
      // would drop some of the custom splits; keep every mark.
      filter: (_self, splits) => splits,
      values: (_self, splits) => splits.map((value) => powerCurveTickLabel(value))
    },
    {
      scale: "power",
      side: 3,
      stroke: theme.text,
      font: POWER_CURVE_AXIS_FONT,
      labelFont: POWER_CURVE_AXIS_FONT,
      label: powerAxisTitle,
      labelSize: 16,
      grid: { show: true, stroke: theme.grid, width: 1 },
      ticks: { show: true, stroke: theme.axis, width: 1 },
      border: { show: true, stroke: theme.axis },
      splits: powerCurveYSplits(points, max)
    }
  ];

  const rideSeries = {
    label: powerAxisTitle,
    scale: "power",
    stroke: theme.power,
    width: 2,
    points: {
      show: true,
      size: 3,
      width: 0,
      fill: theme.power,
      stroke: theme.power
    }
  };
  const maxSeries = {
    label: t("screens.summary.powerCurve.seriesMax"),
    scale: "power",
    stroke: theme.aux,
    width: 1.5,
    dash: [8, 3],
    points: { show: false }
  };

  return {
    width: Math.max(1, Math.floor(width)),
    height,
    legend: { show: false },
    cursor: { show: false },
    scales,
    axes,
    series: [{}, rideSeries, ...(powerCurveHasCurve(max) ? [maxSeries] : [])]
  };
}
