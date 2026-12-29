// The power-curve chart builders (issue 551, design comment 2026-12-29;
// DATA-15): the presence gate (>= 2 points), the DTO points plotted as
// returned, the 50 W-rounded y ceiling and its labelled ladder, the five x
// tick labels and the covered span, and the uPlot options shape — logarithmic
// x axis fixed to 1 s … 60 min, one `series.power` line with 3 px markers, no
// fill, no hover cursor.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import type { PowerCurvePointDto } from "../ipc";
import { plotTheme, type PlotAxis, type PlotOptions } from "./uplot";
import {
  POWER_CURVE_SPLITS,
  POWER_CURVE_STEP_W,
  POWER_CURVE_WIDE_FALLBACK_WIDTH,
  POWER_CURVE_WIDE_HEIGHT,
  POWER_CURVE_X_RANGE,
  powerCurveCeiling,
  powerCurveData,
  powerCurveDurationText,
  powerCurveHasCurve,
  powerCurveOptions,
  powerCurveSpanText,
  powerCurveTickLabel,
  powerCurveYSplits
} from "./PowerCurve";

/** The 12-point fixture curve of the summary/ride-detail reads (1 s 207 W … 2700 s 171 W). */
const FIXTURE: PowerCurvePointDto[] = [
  { durationS: 1, bestPowerW: 207 },
  { durationS: 5, bestPowerW: 203 },
  { durationS: 10, bestPowerW: 198 },
  { durationS: 20, bestPowerW: 193 },
  { durationS: 30, bestPowerW: 189 },
  { durationS: 60, bestPowerW: 185 },
  { durationS: 120, bestPowerW: 182 },
  { durationS: 300, bestPowerW: 178 },
  { durationS: 600, bestPowerW: 175 },
  { durationS: 1200, bestPowerW: 173 },
  { durationS: 1800, bestPowerW: 172 },
  { durationS: 2700, bestPowerW: 171 }
];

function points(pairs: Array<[number, number]>): PowerCurvePointDto[] {
  return pairs.map(([durationS, bestPowerW]) => ({ durationS, bestPowerW }));
}

describe("power curve presence gate (issue 551)", () => {
  it("attaches only from two points; empty, single and missing curves attach nothing", () => {
    expect(powerCurveHasCurve([])).toBe(false);
    expect(powerCurveHasCurve([{ durationS: 1, bestPowerW: 207 }])).toBe(false);
    expect(powerCurveHasCurve(FIXTURE.slice(0, 2))).toBe(true);
    expect(powerCurveHasCurve(FIXTURE)).toBe(true);
    expect(powerCurveHasCurve(null)).toBe(false);
    expect(powerCurveHasCurve(undefined)).toBe(false);
  });
});

describe("power curve data (DATA-15 points plotted as returned)", () => {
  it("plots the fixture's 12 points with no zero padding up to 60 min", () => {
    const data = powerCurveData(FIXTURE);
    expect(data).toHaveLength(2);
    expect(data[0]).toEqual([1, 5, 10, 20, 30, 60, 120, 300, 600, 1200, 1800, 2700]);
    expect(data[1]).toEqual([207, 203, 198, 193, 189, 185, 182, 178, 175, 173, 172, 171]);
    // The curve stops at its last point: 3600 s is never padded in.
    expect(data[0]).not.toContain(3600);
  });

  it("keeps a short curve's points untouched", () => {
    const short = points([
      [5, 400],
      [60, 380],
      [120, 360]
    ]);
    expect(powerCurveData(short)).toEqual([
      [5, 60, 120],
      [400, 380, 360]
    ]);
  });
});

describe("power curve y ceiling and ladder (design comment)", () => {
  it("rounds the peak up to the next 50 W step", () => {
    expect(POWER_CURVE_STEP_W).toBe(50);
    expect(powerCurveCeiling(FIXTURE)).toBe(250);
    expect(powerCurveCeiling([{ durationS: 1, bestPowerW: 250 }])).toBe(250);
    expect(powerCurveCeiling([{ durationS: 1, bestPowerW: 251 }])).toBe(300);
  });

  it("keeps a positive span for an empty or all-zero curve", () => {
    expect(powerCurveCeiling([])).toBe(50);
    expect(powerCurveCeiling([{ durationS: 1, bestPowerW: 0 }])).toBe(50);
  });

  it("draws a labelled 50 W gridline from 0 W to the ceiling", () => {
    expect(powerCurveYSplits(FIXTURE)).toEqual([0, 50, 100, 150, 200, 250]);
    expect(powerCurveYSplits([{ durationS: 1, bestPowerW: 251 }])).toEqual([
      0, 50, 100, 150, 200, 250, 300
    ]);
  });
});

describe("power curve x ticks and covered span (design comment)", () => {
  it("draws tick marks at the 13 standard durations in a fixed 1 s … 60 min domain", () => {
    expect(POWER_CURVE_SPLITS).toEqual([1, 5, 10, 20, 30, 60, 120, 300, 600, 1200, 1800, 2700, 3600]);
    expect(POWER_CURVE_X_RANGE).toEqual([1, 3600]);
  });

  it("labels only 1 s, 10 s, 1 min, 10 min and 60 min and passes null for the other marks", () => {
    const labels = POWER_CURVE_SPLITS.map((seconds) => powerCurveTickLabel(seconds));
    expect(labels).toEqual([
      "1 s",
      null,
      "10 s",
      null,
      null,
      "1 min",
      null,
      null,
      "10 min",
      null,
      null,
      null,
      "60 min"
    ]);
    expect(labels.filter((label) => label !== null)).toHaveLength(5);
  });

  it("builds a duration as `N s` under a minute and `m:ss` from 60 s", () => {
    expect(powerCurveDurationText(1)).toBe("1 s");
    expect(powerCurveDurationText(30)).toBe("30 s");
    expect(powerCurveDurationText(60)).toBe("01:00");
    expect(powerCurveDurationText(2700)).toBe("45:00");
  });

  it("prints the covered span first – last duration of the curve", () => {
    expect(powerCurveSpanText(FIXTURE)).toBe("1 s – 45:00");
    expect(
      powerCurveSpanText(
        points([
          [1, 207],
          [30, 189]
        ])
      )
    ).toBe("1 s – 30 s");
    expect(
      powerCurveSpanText(
        points([
          [5, 203],
          [120, 182]
        ])
      )
    ).toBe("5 s – 02:00");
    expect(powerCurveSpanText([])).toBe("");
  });
});

describe("power curve uPlot options (one chart wrapper, design comment)", () => {
  function options(pts: PowerCurvePointDto[] = FIXTURE, width = 342, height = 164): PlotOptions {
    return powerCurveOptions(pts, width, height);
  }

  function axis(opts: PlotOptions, scale: string): PlotAxis {
    const found = (opts.axes ?? []).find((entry) => entry.scale === scale);
    if (found === undefined) throw new Error(`no ${scale} axis`);
    return found;
  }

  it("fixes the x scale to the logarithmic 1 s … 60 min domain", () => {
    const scales = options().scales ?? {};
    expect(scales.x).toEqual({ time: false, distr: 3, log: 10, range: [1, 3600] });
    expect(scales.power?.range).toEqual([0, 250]);
  });

  it("draws two axes: Duration (no grid) and Power (W) with a 50 W grid", () => {
    const opts = options();
    const theme = plotTheme();
    expect((opts.axes ?? []).map((entry) => entry.scale)).toEqual(["x", "power"]);

    const xAxis = axis(opts, "x");
    expect(xAxis.side).toBe(2);
    expect(xAxis.label).toBe("Duration");
    expect(xAxis.labelSize).toBe(16);
    expect(xAxis.grid?.show).toBe(false);
    expect(xAxis.ticks?.show).toBe(true);
    expect(xAxis.ticks?.stroke).toBe(theme.axis);
    expect(xAxis.border?.show).toBe(true);
    expect(xAxis.border?.stroke).toBe(theme.axis);
    expect(xAxis.splits).toEqual([...POWER_CURVE_SPLITS]);

    const yAxis = axis(opts, "power");
    expect(yAxis.side).toBe(3);
    expect(yAxis.label).toBe(t("screens.summary.graph.powerAxis"));
    expect(yAxis.labelSize).toBe(16);
    expect(yAxis.grid?.show).toBe(true);
    expect(yAxis.grid?.stroke).toBe(theme.grid);
    expect(yAxis.grid?.width).toBe(1);
    expect(yAxis.splits).toEqual([0, 50, 100, 150, 200, 250]);
  });

  it("keeps all 13 x tick marks and maps the five labels through values", () => {
    const xAxis = axis(options(), "x");
    const splits = [...POWER_CURVE_SPLITS];
    const filter = xAxis.filter as (self: unknown, input: number[]) => Array<number | null>;
    expect(filter(null, splits)).toEqual(splits);
    const values = xAxis.values as (
      self: unknown,
      input: number[]
    ) => Array<string | number | null>;
    expect(values(null, splits)).toEqual([
      "1 s",
      null,
      "10 s",
      null,
      null,
      "1 min",
      null,
      null,
      "10 min",
      null,
      null,
      null,
      "60 min"
    ]);
  });

  it("draws one series.power line: 2 px, 3 px markers, no fill, no cursor, no legend", () => {
    const opts = options();
    const theme = plotTheme();
    expect(opts.legend?.show).toBe(false);
    expect(opts.cursor?.show).toBe(false);
    expect(opts.series).toHaveLength(2);
    const series = opts.series?.[1];
    if (series === undefined) throw new Error("no power series");
    expect(series.label).toBe(t("screens.summary.graph.powerAxis"));
    expect(series.scale).toBe("power");
    expect(series.stroke).toBe(theme.power);
    expect(series.width).toBe(2);
    expect(series.points).toMatchObject({ show: true, size: 3, width: 0, fill: theme.power });
    // No area fill and no smoothing path of any kind (straight segments).
    expect(series.fill).toBeUndefined();
    expect((series as { paths?: unknown }).paths).toBeUndefined();
    expect(opts.bands).toBeUndefined();
  });

  it("honours the measured width and the plot height, never a zero width", () => {
    expect(options(FIXTURE, 342, 164).width).toBe(342);
    expect(options(FIXTURE, 342, 164).height).toBe(164);
    expect(options(FIXTURE, 726.7, POWER_CURVE_WIDE_HEIGHT).width).toBe(726);
    expect(options(FIXTURE, 0, 164).width).toBe(1);
    expect(POWER_CURVE_WIDE_HEIGHT).toBe(260);
    expect(POWER_CURVE_WIDE_FALLBACK_WIDTH).toBe(726);
  });
});
