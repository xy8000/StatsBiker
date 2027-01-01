// The power-curve chart builders (issues 551 and 788, DATA-15): the presence
// gate (>= 2 points), the DTO points plotted as returned (Ride and the
// all-workouts Max column), the escalating 50/100/200/500 W y step, the
// data-derived x domain with its family ticks plus end label, the covered
// span over both curves and the uPlot options shape — logarithmic x axis to
// the data-derived xMax, the `Ride` line (`series.power`, 2 px, 3 px markers)
// and the `Max` line (`series.aux`, 1.5 px, 8-3 dash, no markers), no fill,
// no hover cursor.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import type { PowerCurvePointDto } from "../ipc";
import { plotTheme, type PlotAxis, type PlotOptions } from "./uplot";
import {
  POWER_CURVE_MAX_DURATION_S,
  POWER_CURVE_STEP_W,
  POWER_CURVE_WIDE_FALLBACK_WIDTH,
  POWER_CURVE_WIDE_HEIGHT,
  powerCurveCeiling,
  powerCurveData,
  powerCurveDurationText,
  powerCurveHasCurve,
  powerCurveOptions,
  powerCurvePeakW,
  powerCurveSpanText,
  powerCurveTickLabel,
  powerCurveXMax,
  powerCurveXTicks,
  powerCurveYSplits,
  powerCurveYStep
} from "./PowerCurve";

/** The ride fixture curve: 16 ladder durations 1 s 207 W … 3000 s 170 W. */
const FIXTURE: PowerCurvePointDto[] = [
  { durationS: 1, bestPowerW: 207 },
  { durationS: 2, bestPowerW: 206 },
  { durationS: 3, bestPowerW: 205 },
  { durationS: 5, bestPowerW: 203 },
  { durationS: 10, bestPowerW: 198 },
  { durationS: 20, bestPowerW: 193 },
  { durationS: 30, bestPowerW: 191 },
  { durationS: 50, bestPowerW: 189 },
  { durationS: 60, bestPowerW: 185 },
  { durationS: 120, bestPowerW: 182 },
  { durationS: 180, bestPowerW: 180 },
  { durationS: 300, bestPowerW: 178 },
  { durationS: 600, bestPowerW: 175 },
  { durationS: 1200, bestPowerW: 173 },
  { durationS: 1800, bestPowerW: 172 },
  { durationS: 3000, bestPowerW: 170 }
];

/** The all-workouts Max fixture curve: the 23 ladder durations 1 s 320 W … 6 h 148 W. */
const MAX_FIXTURE: PowerCurvePointDto[] = [
  { durationS: 1, bestPowerW: 320 },
  { durationS: 2, bestPowerW: 318 },
  { durationS: 3, bestPowerW: 315 },
  { durationS: 5, bestPowerW: 312 },
  { durationS: 10, bestPowerW: 308 },
  { durationS: 20, bestPowerW: 303 },
  { durationS: 30, bestPowerW: 299 },
  { durationS: 50, bestPowerW: 295 },
  { durationS: 60, bestPowerW: 291 },
  { durationS: 120, bestPowerW: 286 },
  { durationS: 180, bestPowerW: 281 },
  { durationS: 300, bestPowerW: 276 },
  { durationS: 600, bestPowerW: 270 },
  { durationS: 1200, bestPowerW: 263 },
  { durationS: 1800, bestPowerW: 256 },
  { durationS: 3000, bestPowerW: 248 },
  { durationS: 3600, bestPowerW: 240 },
  { durationS: 5400, bestPowerW: 230 },
  { durationS: 7200, bestPowerW: 220 },
  { durationS: 10800, bestPowerW: 205 },
  { durationS: 14400, bestPowerW: 190 },
  { durationS: 18000, bestPowerW: 170 },
  { durationS: 21600, bestPowerW: 148 }
];

const LADDER_S = [1, 2, 3, 5, 10, 20, 30, 50, 60, 120, 180, 300, 600, 1200, 1800, 3000];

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
  it("plots the ride's points as two columns when no Max curve is drawn", () => {
    const data = powerCurveData(FIXTURE);
    expect(data).toHaveLength(2);
    expect(data[0]).toEqual(LADDER_S);
    expect(data[1]).toEqual(FIXTURE.map((point) => point.bestPowerW));
    // The curve stops at its last point: 3600 s is never padded in.
    expect(data[0]).not.toContain(3600);
  });

  it("adds the Max column over the union of both curves, null where a curve has no point", () => {
    const data = powerCurveData(FIXTURE, MAX_FIXTURE);
    expect(data).toHaveLength(3);
    expect(data[0]).toEqual(MAX_FIXTURE.map((point) => point.durationS));
    expect(data[1]).toEqual([...FIXTURE.map((point) => point.bestPowerW), ...Array(7).fill(null)]);
    expect(data[2]).toEqual(MAX_FIXTURE.map((point) => point.bestPowerW));

    const short = points([
      [5, 400],
      [60, 380],
      [120, 360]
    ]);
    const max = points([
      [1, 500],
      [60, 420],
      [3600, 300]
    ]);
    expect(powerCurveData(short, max)).toEqual([
      [1, 5, 60, 120, 3600],
      [null, 400, 380, 360, null],
      [500, null, 420, null, 300]
    ]);
  });

  it("keeps a single-point Max curve out of the Max column", () => {
    const data = powerCurveData(FIXTURE, [{ durationS: 1, bestPowerW: 320 }]);
    expect(data).toHaveLength(2);
    expect(data[1]).toEqual(FIXTURE.map((point) => point.bestPowerW));
  });
});

describe("power curve y ceiling and step ladder (issue 788)", () => {
  it("picks the first 50/100/200/500 W step with at most six intervals", () => {
    expect(POWER_CURVE_STEP_W).toBe(50);
    expect(powerCurveYStep(207)).toBe(50);
    expect(powerCurveYStep(320)).toBe(100);
    expect(powerCurveYStep(900)).toBe(200);
    expect(powerCurveYStep(0)).toBe(50);
    // No step of the ladder covers a 4000 W peak in six intervals: 500 W stays.
    expect(powerCurveYStep(4000)).toBe(500);
  });

  it("rounds the peak over both curves up to the next step", () => {
    expect(powerCurvePeakW(FIXTURE)).toBe(207);
    expect(powerCurvePeakW(FIXTURE, MAX_FIXTURE)).toBe(320);
    expect(powerCurvePeakW([], [])).toBe(0);
    expect(powerCurveCeiling(FIXTURE)).toBe(250);
    expect(powerCurveCeiling(FIXTURE, MAX_FIXTURE)).toBe(400);
    expect(powerCurveCeiling([{ durationS: 1, bestPowerW: 250 }])).toBe(250);
    expect(powerCurveCeiling([{ durationS: 1, bestPowerW: 251 }])).toBe(300);
  });

  it("keeps a positive span for an empty or all-zero curve", () => {
    expect(powerCurveCeiling([])).toBe(50);
    expect(powerCurveCeiling([{ durationS: 1, bestPowerW: 0 }])).toBe(50);
  });

  it("draws a labelled gridline at every step from 0 W to the ceiling", () => {
    expect(powerCurveYSplits(FIXTURE)).toEqual([0, 50, 100, 150, 200, 250]);
    expect(powerCurveYSplits(FIXTURE, MAX_FIXTURE)).toEqual([0, 100, 200, 300, 400]);
    expect(powerCurveYSplits([{ durationS: 1, bestPowerW: 900 }])).toEqual([
      0, 200, 400, 600, 800, 1000
    ]);
  });
});

describe("power curve x domain, ticks and covered span (issue 788)", () => {
  it("derives xMax from the longest duration of either curve, clamped to 1 s … 6 h", () => {
    expect(powerCurveXMax(FIXTURE)).toBe(3000);
    expect(powerCurveXMax(FIXTURE, MAX_FIXTURE)).toBe(21600);
    expect(powerCurveXMax([], [])).toBe(1);
    expect(powerCurveXMax(points([[0, 100]]))).toBe(1);
    expect(powerCurveXMax(points([[30000, 100]]))).toBe(POWER_CURVE_MAX_DURATION_S);
  });

  it("draws the six family ticks up to xMax plus the end label when it is off-family", () => {
    expect(POWER_CURVE_MAX_DURATION_S).toBe(21600);
    expect(powerCurveXTicks(FIXTURE, MAX_FIXTURE)).toEqual([1, 10, 60, 600, 3600, 21600]);
    expect(powerCurveXTicks(FIXTURE)).toEqual([1, 10, 60, 600, 3000]);
    expect(powerCurveXTicks(points([[1, 200], [5400, 150]]))).toEqual([
      1, 10, 60, 600, 3600, 5400
    ]);
    expect(powerCurveXTicks(points([[1, 200], [7200, 150]]))).toEqual([
      1, 10, 60, 600, 3600, 7200
    ]);
  });

  it("labels the six family durations and writes any other tick as a duration", () => {
    expect(powerCurveTickLabel(1)).toBe("1 s");
    expect(powerCurveTickLabel(10)).toBe("10 s");
    expect(powerCurveTickLabel(60)).toBe("1 min");
    expect(powerCurveTickLabel(600)).toBe("10 min");
    expect(powerCurveTickLabel(3600)).toBe("1 h");
    expect(powerCurveTickLabel(21600)).toBe("6 h");
    expect(powerCurveTickLabel(5400)).toBe("1:30:00");
    expect(powerCurveTickLabel(7200)).toBe("2 h");
    expect(powerCurveTickLabel(3000)).toBe("50:00");
  });

  it("builds a duration as `N s` under a minute, whole hours `N h`, else formatDuration", () => {
    expect(powerCurveDurationText(1)).toBe("1 s");
    expect(powerCurveDurationText(30)).toBe("30 s");
    expect(powerCurveDurationText(60)).toBe("01:00");
    expect(powerCurveDurationText(2700)).toBe("45:00");
    expect(powerCurveDurationText(3600)).toBe("1 h");
    expect(powerCurveDurationText(5400)).toBe("1:30:00");
    expect(powerCurveDurationText(7200)).toBe("2 h");
    expect(powerCurveDurationText(21600)).toBe("6 h");
  });

  it("prints the covered span over the union of both curves", () => {
    expect(powerCurveSpanText(FIXTURE, MAX_FIXTURE)).toBe("1 s – 6 h");
    expect(powerCurveSpanText(FIXTURE)).toBe("1 s – 50:00");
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
        ]),
        points([[3600, 300]])
      )
    ).toBe("5 s – 1 h");
    expect(
      powerCurveSpanText(
        points([
          [10, 200],
          [60, 180]
        ]),
        points([
          [2, 300],
          [3600, 250]
        ])
      )
    ).toBe("2 s – 1 h");
    expect(powerCurveSpanText([])).toBe("");
  });
});

describe("power curve uPlot options (one chart wrapper, issue 788)", () => {
  function options(
    pts: PowerCurvePointDto[] = FIXTURE,
    max: PowerCurvePointDto[] = [],
    width = 342,
    height = 164
  ): PlotOptions {
    return powerCurveOptions(pts, max, width, height);
  }

  function axis(opts: PlotOptions, scale: string): PlotAxis {
    const found = (opts.axes ?? []).find((entry) => entry.scale === scale);
    if (found === undefined) throw new Error(`no ${scale} axis`);
    return found;
  }

  it("scales the x axis logarithmically to the data-derived xMax and y to the step ceiling", () => {
    const withMax = options(FIXTURE, MAX_FIXTURE).scales ?? {};
    expect(withMax.x).toEqual({ time: false, distr: 3, log: 10, range: [1, 21600] });
    expect(withMax.power?.range).toEqual([0, 400]);

    const rideOnly = options().scales ?? {};
    expect(rideOnly.x).toEqual({ time: false, distr: 3, log: 10, range: [1, 3000] });
    expect(rideOnly.power?.range).toEqual([0, 250]);
  });

  it("draws two axes: Duration (no grid) and Power (W) with the step grid", () => {
    const opts = options(FIXTURE, MAX_FIXTURE);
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
    expect(xAxis.splits).toEqual([1, 10, 60, 600, 3600, 21600]);

    const yAxis = axis(opts, "power");
    expect(yAxis.side).toBe(3);
    expect(yAxis.label).toBe(t("screens.summary.graph.powerAxis"));
    expect(yAxis.labelSize).toBe(16);
    expect(yAxis.grid?.show).toBe(true);
    expect(yAxis.grid?.stroke).toBe(theme.grid);
    expect(yAxis.grid?.width).toBe(1);
    expect(yAxis.splits).toEqual([0, 100, 200, 300, 400]);
  });

  it("keeps every x tick split and maps the labels through values", () => {
    const xAxis = axis(options(FIXTURE, MAX_FIXTURE), "x");
    const splits = [1, 10, 60, 600, 3600, 21600];
    const filter = xAxis.filter as (self: unknown, input: number[]) => Array<number | null>;
    expect(filter(null, splits)).toEqual(splits);
    const values = xAxis.values as (self: unknown, input: number[]) => Array<string | number>;
    expect(values(null, splits)).toEqual(["1 s", "10 s", "1 min", "10 min", "1 h", "6 h"]);
    expect(values(null, [1, 10, 60, 600, 3600, 5400])).toEqual([
      "1 s",
      "10 s",
      "1 min",
      "10 min",
      "1 h",
      "1:30:00"
    ]);
  });

  it("draws the Ride line plus the dashed Max line, no fill, no cursor, no uPlot legend", () => {
    const opts = options(FIXTURE, MAX_FIXTURE);
    const theme = plotTheme();
    expect(opts.legend?.show).toBe(false);
    expect(opts.cursor?.show).toBe(false);
    expect(opts.series).toHaveLength(3);

    const ride = opts.series?.[1];
    if (ride === undefined) throw new Error("no ride series");
    expect(ride.label).toBe(t("screens.summary.graph.powerAxis"));
    expect(ride.scale).toBe("power");
    expect(ride.stroke).toBe(theme.power);
    expect(ride.width).toBe(2);
    expect(ride.points).toMatchObject({ show: true, size: 3, width: 0, fill: theme.power });
    expect(ride.fill).toBeUndefined();
    expect((ride as { paths?: unknown }).paths).toBeUndefined();

    const max = opts.series?.[2];
    if (max === undefined) throw new Error("no max series");
    expect(max.label).toBe(t("screens.summary.powerCurve.seriesMax"));
    expect(max.label).toBe("Max");
    expect(max.scale).toBe("power");
    expect(max.stroke).toBe(theme.aux);
    expect(max.width).toBe(1.5);
    expect(max.dash).toEqual([8, 3]);
    expect(max.points).toMatchObject({ show: false });
    expect(opts.bands).toBeUndefined();
  });

  it("draws the Ride series alone when the Max curve is absent or has one point", () => {
    expect(options().series).toHaveLength(2);
    expect(options(FIXTURE, [{ durationS: 1, bestPowerW: 320 }]).series).toHaveLength(2);
  });

  it("honours the measured width and the plot height, never a zero width", () => {
    expect(options(FIXTURE, [], 342, 164).width).toBe(342);
    expect(options(FIXTURE, [], 342, 164).height).toBe(164);
    expect(options(FIXTURE, [], 726.7, POWER_CURVE_WIDE_HEIGHT).width).toBe(726);
    expect(options(FIXTURE, [], 0, 164).width).toBe(1);
    expect(POWER_CURVE_WIDE_HEIGHT).toBe(260);
    expect(POWER_CURVE_WIDE_FALLBACK_WIDTH).toBe(726);
  });
});
