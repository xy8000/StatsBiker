// The power-curve chart of the finished-ride page (issue 551, design comment
// 2026-12-29; DATA-15): the pure builders behind the one uPlot chart the 05
// Summary screen mounts through `ui/src/ride/uplot.ts`. No DOM element and no
// DTO arithmetic — the points come from `SummaryDto.powerCurve` as the domain
// computed them (best effort, 1 s … 60 min) and are plotted as returned: no
// recompute, no gap filling, no extrapolation past the last point and no zero
// padding up to 60 min.
//
// Chart anatomy (design comment, binding):
//   - x axis logarithmic in a fixed 1 s … 60 min domain (`distr: 3, log: 10`,
//     `range: [1, 3600]`) so two rides' curves compare and a shorter curve
//     ends at its last point on the fixed axis; tick marks at the 13 standard
//     durations, labels only at 1 s, 10 s, 1 min, 10 min and 60 min (the nulls
//     of `values` suppress the other eight labels, the marks stay);
//   - y axis linear from 0 W to the next 50 W-rounded ceiling, one labelled
//     `color.data.grid` gridline every 50 W, axis title `Power (W)`;
//   - one series only (`series.power`, the ride graph's power blue), 2 px
//     solid straight segments, a 3 px marker on each standard-duration point,
//     no fill, no smoothing, no hover cursor and no readout.
//
// The y ceiling keeps a positive span for a degenerate curve without positive
// watts (`Math.max(50, …)`): the axis never collapses to [0, 0].

import { t, type StringKey } from "../copy/strings";
import type { PowerCurvePointDto } from "../ipc";
import { formatDuration } from "../lib/format";
import { plotTheme, type PlotAxis, type PlotData, type PlotOptions, type PlotScales } from "./uplot";

/** The standard durations the x axis draws a tick mark at (seconds, DATA-15). */
export const POWER_CURVE_SPLITS: readonly number[] = [
  1, 5, 10, 20, 30, 60, 120, 300, 600, 1200, 1800, 2700, 3600
];

/** The fixed x domain: 1 s … 60 min (a ride's curve never auto-scales it). */
export const POWER_CURVE_X_RANGE: readonly [number, number] = [1, 3600];

/** The y gridline step in watts (every 50 W gridline carries its label). */
export const POWER_CURVE_STEP_W = 50;

/** The laptop plot height (half the wide ride graph's 520 px; design comment). */
export const POWER_CURVE_WIDE_HEIGHT = 260;

/** Fallback laptop plot width without layout: 760 - 2 x 16 padding - 2 x 1 border. */
export const POWER_CURVE_WIDE_FALLBACK_WIDTH = 726;

/** type.caption 11/400 on the canvas — the summary graph's PLOT_AXIS_FONT. */
const POWER_CURVE_AXIS_FONT = "11px sans-serif";

/** The durations that carry a label, and the unit each is written with. */
const POWER_CURVE_TICK_LABELS: Readonly<Record<number, { value: number; unit: StringKey }>> = {
  1: { value: 1, unit: "screens.summary.powerCurve.seconds" },
  10: { value: 10, unit: "screens.summary.powerCurve.seconds" },
  60: { value: 1, unit: "screens.summary.powerCurve.minutes" },
  600: { value: 10, unit: "screens.summary.powerCurve.minutes" },
  3600: { value: 60, unit: "screens.summary.powerCurve.minutes" }
};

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

/**
 * The plotted columns, aligned with uPlot's positional series: `[durationS…,
 * bestPowerW…]` — the DTO points as returned.
 */
export function powerCurveData(points: readonly PowerCurvePointDto[]): PlotData {
  return [points.map((point) => point.durationS), points.map((point) => point.bestPowerW)];
}

/**
 * The y ceiling of the curve: the peak best effort rounded up to the next
 * 50 W step (`207 W` ⇒ `250 W`). Never below one step, so a degenerate curve
 * without positive watts still keeps a positive axis span.
 */
export function powerCurveCeiling(points: readonly PowerCurvePointDto[]): number {
  let max = 0;
  for (const point of points) {
    if (point.bestPowerW > max) max = point.bestPowerW;
  }
  return Math.max(POWER_CURVE_STEP_W, Math.ceil(max / POWER_CURVE_STEP_W) * POWER_CURVE_STEP_W);
}

/** The y tick ladder: every 50 W from 0 W to the ceiling, each one labelled. */
export function powerCurveYSplits(points: readonly PowerCurvePointDto[]): number[] {
  const ceiling = powerCurveCeiling(points);
  const splits: number[] = [];
  for (let watts = 0; watts <= ceiling; watts += POWER_CURVE_STEP_W) splits.push(watts);
  return splits;
}

/**
 * One x tick label: `1 s`, `10 s`, `1 min`, `10 min` and `60 min` at their
 * durations, null for the other tick marks (the mark stays, the label is
 * suppressed). The unit suffixes are catalogue copy, never literals.
 */
export function powerCurveTickLabel(seconds: number): string | null {
  const label = POWER_CURVE_TICK_LABELS[seconds];
  return label === undefined ? null : `${label.value}${t(label.unit)}`;
}

/** A curve duration as the design writes it: `N s` under a minute, `m:ss` from 60 s. */
export function powerCurveDurationText(seconds: number): string {
  return seconds < 60
    ? `${seconds}${t("screens.summary.powerCurve.seconds")}`
    : formatDuration(seconds * 1000);
}

/**
 * The laptop panel's meta line: the covered span of the curve, first – last
 * duration (`1 s – 45:00` on the fixture) joined by the graph's span dash.
 * An empty curve has no span.
 */
export function powerCurveSpanText(points: readonly PowerCurvePointDto[]): string {
  const first = points[0];
  const last = points[points.length - 1];
  if (first === undefined || last === undefined) return "";
  return `${powerCurveDurationText(first.durationS)}${t("screens.summary.graph.spanDash")}${powerCurveDurationText(last.durationS)}`;
}

/**
 * The power curve's uPlot options (design comment): logarithmic x axis fixed
 * to 1 s … 60 min with the standard-duration marks and five labels, linear
 * y axis 0 W … 50 W-rounded ceiling with a labelled gridline every 50 W, one
 * `series.power` line with 3 px point markers, no fill, no smoothing and no
 * hover cursor.
 */
export function powerCurveOptions(
  points: readonly PowerCurvePointDto[],
  width: number,
  height: number
): PlotOptions {
  const theme = plotTheme();
  const powerAxisTitle = t("screens.summary.graph.powerAxis");

  const scales: PlotScales = {
    x: {
      time: false,
      distr: 3,
      log: 10,
      range: [POWER_CURVE_X_RANGE[0], POWER_CURVE_X_RANGE[1]]
    },
    power: { range: [0, powerCurveCeiling(points)] }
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
      splits: [...POWER_CURVE_SPLITS],
      // uPlot's default for a base-10 log scale is `log10AxisValsFilt`, which
      // would drop some of the 13 custom standard-duration splits; keep every
      // mark and let the `values` nulls suppress the eight labels.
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
      splits: powerCurveYSplits(points)
    }
  ];

  return {
    width: Math.max(1, Math.floor(width)),
    height,
    legend: { show: false },
    cursor: { show: false },
    scales,
    axes,
    series: [
      {},
      {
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
      }
    ]
  };
}
