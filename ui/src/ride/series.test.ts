// The live graph's series geometry (ISSUE-274): solid traces without holes,
// dashed stale continuations and connectors, the 10 s cap, the hard cut at a
// Next skip and the two axis ranges (ISSUE-275). Pure functions, no DOM.

import { describe, expect, it } from "vitest";
import type { LiveSampleDto } from "../ipc";
import {
  POWER_AXIS_FLOOR_W,
  SERIES_HOLD_MAX_MS,
  SERIES_STALE_AFTER_MS,
  buildLiveSeries,
  powerAxisRange,
  type LiveSeries
} from "./series";

function sample(
  tMs: number,
  planTMs: number | null,
  powerW: number | null,
  heartRateBpm: number | null
): LiveSampleDto {
  return { tMs, planTMs, powerW, heartRateBpm };
}

/** Value of a column at x (seconds); undefined when x is not in the grid. */
function at(series: LiveSeries, column: ReadonlyArray<number | null>, xS: number): number | null | undefined {
  const index = series.xs.indexOf(xS);
  expect(index, `x ${xS} in the grid`).toBeGreaterThanOrEqual(0);
  return column[index];
}

const WHOLE = { minS: 0, maxS: 60 };

describe("buildLiveSeries — solid traces without null holes", () => {
  it("fills the foreign x of the other channel by linear interpolation, so no line breaks", () => {
    // 1 Hz power at whole seconds and 1 Hz heart rate offset by 300 ms.
    const samples = [
      sample(0, 0, 200, null),
      sample(300, 300, null, 140),
      sample(1_000, 1_000, 220, null),
      sample(1_300, 1_300, null, 144),
      sample(2_000, 2_000, 240, null),
      sample(2_300, 2_300, null, 148)
    ];
    const series = buildLiveSeries({ samples, range: { minS: 0, maxS: 3 }, nowMs: 2_300 });
    // Between its first and its last own sample a channel has no null: the
    // foreign x of the other channel is interpolated on the straight line.
    for (const x of [0, 0.3, 1, 1.3, 2]) expect(at(series, series.power, x)).not.toBeNull();
    for (const x of [0.3, 1, 1.3, 2, 2.3]) expect(at(series, series.heartRate, x)).not.toBeNull();
    expect(at(series, series.power, 0.3)).toBeCloseTo(206, 5);
    expect(at(series, series.power, 1.3)).toBeCloseTo(226, 5);
    expect(at(series, series.heartRate, 1)).toBeCloseTo(142.8, 5);
    // Fresh data draws no dashed segment and no gap in the grid.
    expect(series.powerStale.every((value) => value === null)).toBe(true);
    expect(series.heartRateStale.every((value) => value === null)).toBe(true);
    expect(series.xs).toEqual([0, 0.3, 1, 1.3, 2, 2.3, 3]);
  });

  it("keeps one value per channel when two samples share the same millisecond", () => {
    const samples = [sample(1_000, 1_000, 180, null), sample(1_000, 1_000, null, 132)];
    const series = buildLiveSeries({ samples, range: { minS: 0, maxS: 2 }, nowMs: 1_000 });
    expect(at(series, series.power, 1)).toBe(180);
    expect(at(series, series.heartRate, 1)).toBe(132);
  });

  it("keeps the later sample of one channel on a shared plot instant and sorts unordered input", () => {
    const samples = [
      sample(2_000, 2_000, 220, 150),
      sample(1_000, 1_000, 200, 140),
      sample(1_000, 1_000, 210, null)
    ];
    const series = buildLiveSeries({ samples, range: { minS: 0, maxS: 3 }, nowMs: 2_000 });
    expect(at(series, series.power, 1)).toBe(210);
    expect(at(series, series.heartRate, 1)).toBe(140);
    expect(at(series, series.power, 2)).toBe(220);
    // Two samples of one channel on the same plot instant with different ride
    // times order by ride time and keep the later one on that x.
    const sameX = buildLiveSeries({
      samples: [sample(2_000, 0, 110, null), sample(1_000, 0, 100, null)],
      range: { minS: 0, maxS: 2 },
      nowMs: 2_000
    });
    expect(at(sameX, sameX.power, 0)).toBe(110);
    // A non-finite time or value is not a sample.
    const dirty = buildLiveSeries({
      samples: [
        sample(Number.NaN, 0, 100, 100),
        sample(0, 0, Number.NaN, 120),
        sample(1_000, 1_000, 150, 130)
      ],
      range: { minS: 0, maxS: 2 },
      nowMs: 1_000
    });
    expect(dirty.xs).toEqual([0, 1, 2]);
    expect(dirty.power).toEqual([null, 150, null]);
  });

  it("leaves the column of a channel without samples empty and its axis at the default", () => {
    const samples = [sample(0, 0, 200, null), sample(1_000, 1_000, 210, null)];
    const series = buildLiveSeries({ samples, range: { minS: 0, maxS: 2 }, nowMs: 1_000 });
    expect(series.heartRate.every((value) => value === null)).toBe(true);
    expect(series.heartRateStale.every((value) => value === null)).toBe(true);
    expect(series.hrAxis).toEqual([60, 200]);
    // No samples at all: still a usable grid and the default axes.
    const empty = buildLiveSeries({ samples: [], range: WHOLE, nowMs: 5_000 });
    expect(empty.xs).toEqual([0, 5, 60]);
    expect(empty.powerAxis).toEqual([0, POWER_AXIS_FLOOR_W]);
    expect(empty.hrAxis).toEqual([60, 200]);
  });
});

describe("buildLiveSeries — stale: dashed connector, hold and the 10 s cap", () => {
  it("draws a 3 s gap as a straight dashed connector once the new value arrives", () => {
    const samples = [
      sample(0, 0, 200, null),
      sample(1_000, 1_000, 200, null),
      sample(4_000, 4_000, 260, null)
    ];
    const series = buildLiveSeries({
      samples,
      range: { minS: 0, maxS: 5 },
      nowMs: 4_000,
      extraGridMs: [2_500]
    });
    // The solid trace ends at the last fresh sample and restarts at 4 s.
    expect(at(series, series.power, 1)).toBe(200);
    expect(at(series, series.power, 2.5)).toBeNull();
    expect(at(series, series.power, 4)).toBe(260);
    // The connector is the straight line from (1 s, 200 W) to (4 s, 260 W).
    expect(at(series, series.powerStale, 1)).toBe(200);
    expect(at(series, series.powerStale, 2.5)).toBeCloseTo(230, 5);
    expect(at(series, series.powerStale, 4)).toBe(260);
    // A stale length just under the 2 s threshold stays solid.
    const fresh = buildLiveSeries({
      samples: [sample(0, 0, 200, null), sample(2_000, 2_000, 220, null)],
      range: { minS: 0, maxS: 3 },
      nowMs: 2_000,
      extraGridMs: [1_000]
    });
    expect(at(fresh, fresh.power, 1)).toBe(210);
    expect(fresh.powerStale.every((value) => value === null)).toBe(true);
    expect(SERIES_STALE_AFTER_MS).toBe(2_000);
    expect(SERIES_HOLD_MAX_MS).toBe(10_000);
  });

  it("holds a gap longer than 10 s dashed for 10 s, then ends and starts a new solid run", () => {
    const samples = [
      sample(0, 0, 180, null),
      sample(1_000, 1_000, 190, null),
      sample(12_000, 12_000, 240, null)
    ];
    const series = buildLiveSeries({
      samples,
      range: { minS: 0, maxS: 13 },
      nowMs: 12_000,
      extraGridMs: [6_000]
    });
    // The horizontal hold runs from 1 s to 11 s at 190 W and stops.
    expect(at(series, series.powerStale, 1)).toBe(190);
    expect(at(series, series.powerStale, 6)).toBe(190);
    expect(at(series, series.powerStale, 11)).toBe(190);
    expect(at(series, series.powerStale, 12)).toBeNull();
    // Nothing of the solid trace crosses the long gap.
    expect(at(series, series.power, 6)).toBeNull();
    expect(at(series, series.power, 12)).toBe(240);
  });

  it("continues an open tail dashed up to 10 s, draws nothing while fresh, and ends past 10 s", () => {
    const sampleAtOne = [sample(1_000, 1_000, 205, 141)];
    // Fresh tail (now is 1 s after the sample): nothing dashed.
    const fresh = buildLiveSeries({ samples: sampleAtOne, range: WHOLE, nowMs: 2_500 });
    expect(fresh.powerStale.every((value) => value === null)).toBe(true);
    expect(fresh.heartRateStale.every((value) => value === null)).toBe(true);

    // 5 s old: a horizontal dashed continuation up to now.
    const holding = buildLiveSeries({ samples: sampleAtOne, range: WHOLE, nowMs: 6_000 });
    expect(at(holding, holding.powerStale, 1)).toBe(205);
    expect(at(holding, holding.powerStale, 6)).toBe(205);
    expect(at(holding, holding.heartRateStale, 6)).toBe(141);

    // 10 s old is still inside the cap.
    const edge = buildLiveSeries({ samples: sampleAtOne, range: WHOLE, nowMs: 11_000 });
    expect(at(edge, edge.powerStale, 11)).toBe(205);

    // 12 s old: the line has ended — nothing beyond the sample.
    const ended = buildLiveSeries({ samples: sampleAtOne, range: WHOLE, nowMs: 13_000 });
    expect(ended.powerStale.every((value) => value === null)).toBe(true);
  });

  it("honours the stale and hold thresholds as inputs", () => {
    const samples = [sample(0, 0, 200, null), sample(1_500, 1_500, 210, null)];
    const series = buildLiveSeries({
      samples,
      range: { minS: 0, maxS: 2 },
      nowMs: 1_500,
      staleAfterMs: 1_000,
      holdMaxMs: 0
    });
    // 1.5 s is stale under a 1 s threshold: a zero-length hold (degenerate span
    // drawn as the last value) and no solid stretch in between.
    expect(series.powerStale[0]).toBe(200);
    expect(at(series, series.power, 1.5)).toBe(210);
  });
});

describe("buildLiveSeries — one clock: the Next skip is a hard cut", () => {
  it("cuts the trace at a plan-clock jump and bridges nothing", () => {
    // Next at ride 2 s: the next sample sits on plan 2:00 instead of 2 s.
    const samples = [
      sample(0, 0, 200, null),
      sample(1_000, 1_000, 210, null),
      sample(2_000, 120_000, 190, null),
      sample(3_000, 121_000, 195, null)
    ];
    const series = buildLiveSeries({
      samples,
      range: { minS: 0, maxS: 180 },
      nowMs: 121_000,
      extraGridMs: [500, 60_000, 120_500]
    });
    // Before the skip: interpolated solid at 0.5 s.
    expect(at(series, series.power, 0.5)).toBe(205);
    // The skipped span is a gap: no solid value and no dashed connector.
    expect(at(series, series.power, 60)).toBeNull();
    expect(series.powerStale.every((value) => value === null)).toBe(true);
    // After the skip the new solid run starts at plan 120 s.
    expect(at(series, series.power, 120)).toBe(190);
    expect(at(series, series.power, 120.5)).toBe(192.5);
  });

  it("measures the open tail on the plot clock, so a skip ends the old tail", () => {
    // The last sample is at plan 1 s; now is plan 120 s after the jump.
    const samples = [sample(0, 0, 200, null), sample(1_000, 1_000, 210, null)];
    const series = buildLiveSeries({
      samples,
      range: { minS: 0, maxS: 180 },
      nowMs: 120_000
    });
    expect(series.powerStale.every((value) => value === null)).toBe(true);
  });

  it("plots planTMs when present and falls back to the ride clock without it", () => {
    const samples = [
      sample(0, 500, 200, 140),
      sample(1_000, null, 210, 150)
    ];
    const series = buildLiveSeries({
      samples,
      range: { minS: 0, maxS: 3 },
      nowMs: 1_000,
      extraGridMs: [750]
    });
    expect(series.xs).toEqual([0, 0.5, 0.75, 1, 3]);
    expect(at(series, series.power, 0.5)).toBe(200);
    expect(at(series, series.power, 1)).toBe(210);
    // 0.5 s of ride time between them: fresh, so the line is interpolated.
    expect(at(series, series.power, 0.75)).toBe(205);
  });
});

describe("axis ranges (ISSUE-275)", () => {
  it("rounds the power axis to [0, max(1.25 × peak, 400)] in 50 W steps", () => {
    const points = (...values: number[]) => values.map((value, index) => ({ xMs: index * 1_000, value }));
    expect(powerAxisRange(points(250), { minS: 0, maxS: 10 })).toEqual([0, 400]);
    expect(powerAxisRange(points(500), { minS: 0, maxS: 10 })).toEqual([0, 650]);
    expect(powerAxisRange(points(900), { minS: 0, maxS: 10 })).toEqual([0, 1150]);
    expect(powerAxisRange([], { minS: 0, maxS: 10 })).toEqual([0, 400]);
    // Only the visible window's samples raise the axis.
    const outside = [{ xMs: 500_000, value: 900 }];
    expect(powerAxisRange(outside, { minS: 0, maxS: 10 })).toEqual([0, 400]);
  });

  it("keeps the heart-rate axis on style-guide §21's fixed 60–200 bpm span (ISSUE-466)", () => {
    const samples = [
      sample(0, 0, 200, 140),
      sample(1_000, 1_000, 200, 152),
      sample(2_000, 2_000, 200, 140)
    ];
    const series = buildLiveSeries({ samples, range: { minS: 0, maxS: 3 }, nowMs: 2_000 });
    // A 12 bpm observed swing neither shrinks nor shifts the right axis.
    expect(series.hrAxis).toEqual([60, 200]);
    expect(series.powerAxis).toEqual([0, 400]);
    // One flat sample keeps the same fixed span instead of a 2 bpm one.
    const flat = buildLiveSeries({
      samples: [sample(0, 0, 200, 150)],
      range: { minS: 0, maxS: 1 },
      nowMs: 0
    });
    expect(flat.hrAxis).toEqual([60, 200]);
    // A reading above the span never widens the axis either.
    const sprint = buildLiveSeries({
      samples: [sample(0, 0, 500, 210)],
      range: { minS: 0, maxS: 1 },
      nowMs: 0
    });
    expect(sprint.hrAxis).toEqual([60, 200]);
  });

  it("ignores non-finite extra grid points and non-finite now, and clamps to the range", () => {
    const series = buildLiveSeries({
      samples: [sample(0, 0, 200, 140), sample(90_000, 90_000, 210, 145)],
      range: { minS: 0, maxS: 60 },
      nowMs: Number.NaN,
      extraGridMs: [Number.NaN, 30_000, 120_000]
    });
    expect(series.xs).toContain(30);
    expect(series.xs.every((value) => value >= 0 && value <= 60)).toBe(true);
  });
});
