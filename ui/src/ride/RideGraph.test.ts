// <sb-ride-graph> DOM and geometry tests (UI-20; LIVE-02, LIVE-03, LIVE-10,
// NTC-02, NFR-27).
//
// The plot configuration is captured through the ride wrapper's test seam
// (`setPlotDriver`): happy-dom has no 2D canvas, so a recording driver stands
// in for uPlot and the assertions read the options and aligned data the graph
// hands it.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import sessionFixture from "../../tests/fixtures/session-state.json";
import type { LiveSampleDto, SessionStateDto } from "../ipc";
import {
  DETAIL_GRAPH_HEIGHT,
  HR_AXIS_INCRS,
  MAX_TIME_TICKS,
  RIDE_GRAPH_ACTION,
  RIDE_GRAPH_FALLBACK_WIDTH,
  RIDE_GRAPH_HEIGHT,
  RIDE_GRAPH_PADDING,
  ROLLING_WINDOW_S,
  TEN_MIN_LOOKBACK_S,
  RideGraph,
  ZONE_FILL_TOKENS,
  detailGraphScene,
  freeRideRange,
  liveGraphRange,
  liveGraphScene,
  liveGraphWindowOptions,
  liveTimeAxisSplits,
  markerPercent,
  playheadPercent,
  planRuns,
  planSegments,
  rollingWindowS,
  samePlotData,
  summaryGraphRange,
  timeAxisSplits,
  zoneFillColour,
  type LiveGraphInput
} from "./RideGraph";
import { setPlotDriver, type PlotData, type PlotOptions } from "./uplot";

const flush = async (turns = 12): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function fixtureDto(): SessionStateDto {
  return structuredClone(sessionFixture) as unknown as SessionStateDto;
}

/** The fixture's plan blocks as segments (7 blocks, 50:00, watts from the DTO). */
function fixturePlan() {
  const dto = fixtureDto();
  return planSegments(dto.live?.overview ?? []);
}

function samples(times: number[]): LiveSampleDto[] {
  return times.map((second) => ({
    tMs: second * 1000,
    planTMs: second * 1000,
    powerW: 200 + (second % 5),
    heartRateBpm: 140 + (second % 3)
  }));
}

function input(overrides: Partial<LiveGraphInput> = {}): LiveGraphInput {
  return {
    mode: "whole",
    samples: samples([2200, 2240, 2245, 2250]),
    plan: fixturePlan(),
    elapsedMs: 2_250_000,
    totalMs: 3_000_000,
    ...overrides
  };
}

interface RecordedPlot {
  readonly target: HTMLElement;
  readonly options: PlotOptions;
  readonly data: PlotData;
  readonly setData: ReturnType<typeof vi.fn>;
  readonly setSize: ReturnType<typeof vi.fn>;
  readonly destroy: ReturnType<typeof vi.fn>;
}

let plots: RecordedPlot[] = [];

function startRecording(): void {
  plots = [];
  setPlotDriver({
    create(target, options, data) {
      const setData = vi.fn();
      const setSize = vi.fn();
      const destroy = vi.fn();
      // uPlot's plot box: the playhead mounts inside `.u-over`.
      const over = document.createElement("div");
      over.className = "u-over";
      target.append(over);
      plots.push({ target, options, data, setData, setSize, destroy });
      return { setData, setSize, destroy };
    }
  });
}

beforeEach(() => {
  startRecording();
});

afterEach(() => {
  document.body.replaceChildren();
  setPlotDriver(null);
});

describe("plan segments and runs", () => {
  it("turns the overview into cumulative segments with the target in watts", () => {
    const plan = fixturePlan();
    expect(plan).toHaveLength(7);
    expect(plan[0]).toMatchObject({ tStartMs: 0, tEndMs: 600_000, targetW: 149, zone: "z2" });
    expect(plan[1]).toMatchObject({ tStartMs: 600_000, tEndMs: 1_200_000, targetW: 203, zone: "z3" });
    expect(plan[6]).toMatchObject({ tStartMs: 2_640_000, tEndMs: 3_000_000, targetW: 113, zone: "z1" });
  });

  it("takes the target watts from the DTO instead of projecting from heightPermille (ADR-0006)", () => {
    // The DTO's targetW disagrees with heightPermille x FTP on purpose: the
    // graph must plot the core's figure (203 would be the old projection).
    const dto = fixtureDto();
    if (dto.live !== null) {
      dto.live.overview = [
        {
          label: "Work",
          kind: "work",
          durationS: 60,
          zone: "z3",
          heightPermille: 900,
          fromPermille: 900,
          toPermille: 900,
          targetW: 250,
          fromW: 250,
          toW: 250
        }
      ];
    }
    expect(planSegments(dto.live?.overview ?? [])).toEqual([
      { tStartMs: 0, tEndMs: 60_000, targetW: 250, fromW: 250, toW: 250, zone: "z3" }
    ]);
    // No FTP is involved at all: the function takes the overview only.
    expect(planSegments).toHaveLength(1);
    expect(planSegments([])).toEqual([]);
    expect(planSegments(null)).toEqual([]);
  });

  it("drops blocks without a usable duration and keeps the rest in plan order", () => {
    const plan = planSegments([
      { zone: "z1", durationS: 0, targetW: 100 },
      { zone: "Z3", durationS: 30, targetW: 203 },
      { zone: "z2", durationS: 15, targetW: 0 }
    ]);
    expect(plan).toEqual([
      { tStartMs: 0, tEndMs: 30_000, targetW: 203, fromW: 203, toW: 203, zone: "z3" },
      { tStartMs: 30_000, tEndMs: 45_000, targetW: 0, fromW: 0, toW: 0, zone: "z2" }
    ]);
  });

  it("merges consecutive blocks of one zone into one fill run and splits at a zone boundary", () => {
    const plan = fixturePlan();
    // z2, z3, z2, z3, z2, z3, z1 alternate: seven runs.
    expect(planRuns(plan)).toHaveLength(7);

    const merged = planRuns([
      { tStartMs: 0, tEndMs: 60_000, targetW: 150, zone: "z2" },
      { tStartMs: 60_000, tEndMs: 180_000, targetW: 170, zone: "z2" },
      { tStartMs: 180_000, tEndMs: 240_000, targetW: 203, zone: "z3" }
    ]);
    expect(merged).toHaveLength(2);
    expect(merged[0]).toMatchObject({ zone: "z2", tStartMs: 0, tEndMs: 180_000 });
    expect(merged[0]?.segments).toHaveLength(2);
    expect(merged[1]).toMatchObject({ zone: "z3", tStartMs: 180_000, tEndMs: 240_000 });
  });

  it("maps every ANA-11 zone to its own fill token", () => {
    expect(ZONE_FILL_TOKENS).toEqual({
      z1: "--zone-z1-fill",
      z2: "--zone-z2-fill",
      z3: "--zone-z3-fill",
      z4: "--zone-z4-fill",
      z5: "--zone-z5-fill",
      z6: "--zone-z6-fill",
      z7: "--zone-z7-fill"
    });
    expect(new Set(Object.values(ZONE_FILL_TOKENS)).size).toBe(7);
  });
});

describe("the graph window (LIVE-02, v0.1.6 forward window with 30 s look-back)", () => {
  it("shows 30 s of the past and the next 9:30: now sits 5 % from the left edge", () => {
    expect(ROLLING_WINDOW_S).toBe(600);
    expect(TEN_MIN_LOOKBACK_S).toBe(30);
    // Operator report 2026-12-20: the coming-10-minute window keeps 30 s of
    // the past for orientation. At 37:30 it reads 37:00 – 47:00 (now at 5 %).
    expect(liveGraphRange({ mode: "10min", elapsedMs: 2_250_000, totalMs: 3_000_000 })).toEqual({
      minS: 2220,
      maxS: 2820
    });
    // From the first metre the window is the full 10:00 ahead.
    expect(liveGraphRange({ mode: "10min", elapsedMs: 0, totalMs: 3_000_000 })).toEqual({
      minS: 0,
      maxS: 600
    });
    expect(liveGraphRange({ mode: "10min", elapsedMs: 120_000, totalMs: 3_000_000 })).toEqual({
      minS: 90,
      maxS: 690
    });
    // Past the plan end the window keeps sliding (the last seconds of a ride
    // do not rescale the axis on every poll).
    expect(liveGraphRange({ mode: "10min", elapsedMs: 3_100_000, totalMs: 3_000_000 })).toEqual({
      minS: 3070,
      maxS: 3670
    });
  });

  it("clamps the 10-minute window at the workout start to 0:00 without a jump", () => {
    // Before 30 s the left edge stays at 0:00 and the span stays 10:00.
    expect(liveGraphRange({ mode: "10min", elapsedMs: 10_000, totalMs: 3_000_000 })).toEqual({
      minS: 0,
      maxS: 600
    });
    expect(liveGraphRange({ mode: "10min", elapsedMs: 30_000, totalMs: 3_000_000 })).toEqual({
      minS: 0,
      maxS: 600
    });
    // One second later the window starts sliding: 1 s – 10:01, never a jump.
    expect(liveGraphRange({ mode: "10min", elapsedMs: 31_000, totalMs: 3_000_000 })).toEqual({
      minS: 1,
      maxS: 601
    });
  });

  it("is the whole ride from 0:00 to the plan end", () => {
    expect(liveGraphRange({ mode: "whole", elapsedMs: 2_250_000, totalMs: 3_000_000 })).toEqual({
      minS: 0,
      maxS: 3000
    });
    // A ride that ran past the plan keeps its newest sample on screen.
    expect(liveGraphRange({ mode: "whole", elapsedMs: 3_100_000, totalMs: 3_000_000 })).toEqual({
      minS: 0,
      maxS: 3100
    });
  });
});

describe("liveGraphScene — the two axes (LIVE-02, LIVE-03, LIVE-10)", () => {
  it("configures exactly two y scales and two y axes: Power (W) left at 0, Heart rate (bpm) right without grid", () => {
    const scene = liveGraphScene(input(), RIDE_GRAPH_FALLBACK_WIDTH);
    const scales = scene.options.scales ?? {};
    expect(Object.keys(scales).sort()).toEqual(["hr", "power", "x"]);
    // ISSUE-275: the power axis is explicit now — [0, max(1.25 × peak, 400)]
    // rounded to 50 — so the playhead marker can place itself on it. ISSUE-466:
    // the right axis is style-guide §21's fixed 60–200 bpm, never the observed
    // span of the visible samples (in the 10-minute window that is 2–3 bpm).
    expect(scales.power?.range).toEqual([0, 400]);
    expect(scales.hr?.range).toEqual([60, 200]);
    expect(scene.axisRanges).toEqual({ power: [0, 400], hr: [60, 200] });

    const axes = scene.options.axes ?? [];
    expect(axes.map((axis) => axis.scale)).toEqual(["x", "power", "hr"]);
    const yAxes = axes.filter((axis) => axis.scale !== "x");
    expect(yAxes).toHaveLength(2);
    expect(yAxes.map((axis) => axis.label)).toEqual(["Power (W)", "Heart rate (bpm)"]);
    expect(yAxes[0]?.side).toBe(3);
    expect(yAxes[1]?.side).toBe(1);
    expect(yAxes[0]?.grid?.show).toBe(true);
    expect(yAxes[1]?.grid?.show).toBe(false);
    expect(scene.options.height).toBe(RIDE_GRAPH_HEIGHT);
  });

  it("fills the plan once per zone run, with the zone fill colour, and draws no dashed target line", () => {
    const scene = liveGraphScene(input(), RIDE_GRAPH_FALLBACK_WIDTH);
    const series = scene.options.series ?? [];
    const runs = planRuns(fixturePlan());
    // x + one fill column per run + power + heart rate + stale power + stale hr
    expect(series).toHaveLength(1 + runs.length + 4);
    expect(scene.data).toHaveLength(1 + runs.length + 4);

    const fills = series.slice(1, 1 + runs.length);
    expect(fills.map((entry) => entry.label)).toEqual(["Z2", "Z3", "Z2", "Z3", "Z2", "Z3", "Z1"]);
    for (const fill of fills) {
      expect(typeof fill.fill).toBe("string");
      expect(fill.fill).toBeDefined();
      expect(fill.width).toBe(0);
    }

    // The white dashed target line with dots is gone (operator report 2026-12-19).
    expect(series.map((entry) => entry.label)).not.toContain("Target power");

    const power = series[1 + runs.length];
    const heartRate = series[2 + runs.length];
    expect(power?.scale).toBe("power");
    expect(power?.fill).toBeUndefined();
    expect(power?.dash).toBeUndefined();
    expect(heartRate?.scale).toBe("hr");
    expect(heartRate?.dash).toBeUndefined();

    // ISSUE-274: the stale continuation series are the last two: same colour
    // and width as their trace, dashed 4-4, and never a spanGaps bridge.
    const powerStale = series[3 + runs.length];
    const hrStale = series[4 + runs.length];
    expect(powerStale?.scale).toBe("power");
    expect(powerStale?.width).toBe(2);
    expect(powerStale?.dash).toEqual([4, 4]);
    expect(powerStale?.stroke).toBe(power?.stroke);
    expect(hrStale?.scale).toBe("hr");
    expect(hrStale?.width).toBe(1.5);
    expect(hrStale?.dash).toEqual([4, 4]);
    expect(hrStale?.stroke).toBe(heartRate?.stroke);
    expect(series.some((entry) => entry.spanGaps !== undefined)).toBe(false);
    expect((scene.options as unknown as Record<string, unknown>).spanGaps).toBeUndefined();
  });

  it("breaks the plan fill exactly at a zone boundary and nowhere else", () => {
    const scene = liveGraphScene(input(), RIDE_GRAPH_FALLBACK_WIDTH);
    const runs = planRuns(fixturePlan());
    const xs = scene.data[0] as number[];
    const columns = scene.data.slice(1) as Array<Array<number | null>>;

    // Run 0 is z2 from 0:00 to 10:00 at 149 W; run 1 is z3 from 10:00 to 20:00 at 203 W.
    const run0 = columns[0] ?? [];
    const run1 = columns[1] ?? [];
    const index0 = xs.indexOf(0);
    const indexStart = xs.indexOf(0.001);
    const index600 = xs.indexOf(600);
    const index601 = xs.indexOf(600.001);
    expect(run0[index0]).toBe(149);
    expect(run0[indexStart]).toBe(149);
    expect(run0[index600]).toBe(149);
    expect(run0[index601]).toBeNull();
    expect(run0[xs.indexOf(900)] ?? null).toBeNull();
    expect(run1[index600]).toBe(203);
    expect(run1[index601]).toBe(203);
    expect(run1[index0]).toBeNull();

    // Actual power: 2:20:00 alone (the 40 s gap before 2:24:00 exceeds the
    // 10 s hold), then the fresh run 2:24:00–2:25:00; no sample, no value.
    const actual = columns[runs.length] ?? [];
    const index2250 = xs.indexOf(2250);
    expect(actual[index2250]).toBe(200);
    expect(actual[xs.indexOf(2200)]).toBe(200);
    expect(actual[xs.indexOf(2240)]).toBe(200);
    expect(actual.filter((value) => value !== null)).toHaveLength(4);
    expect(actual.length).toBeGreaterThan(4);
    expect(columns).toHaveLength(runs.length + 4);
    // The 2:20:00 sample's stale hold runs dashed to 2:30:00 (the 10 s cap);
    // the 2:24:00–2:25:00 run's 5 s gaps are dashed connectors at 200 W.
    const stale = columns[runs.length + 2] ?? [];
    expect(stale[xs.indexOf(2100)] ?? null).toBeNull();
    expect(stale[xs.indexOf(2200)]).toBe(200);
    expect(stale[xs.indexOf(2210)]).toBe(200);
    expect(stale[xs.indexOf(2240)]).toBe(200);
    expect(stale.filter((value) => value !== null)).toHaveLength(5);
  });

  it("switches the visible x-range with the coming 10-minute window (30 s back) and the whole-ride mode", () => {
    const whole = liveGraphScene(input({ mode: "whole" }), RIDE_GRAPH_FALLBACK_WIDTH);
    const ten = liveGraphScene(input({ mode: "10min" }), RIDE_GRAPH_FALLBACK_WIDTH);
    expect(whole.options.scales?.x?.range).toEqual([0, 3000]);
    expect(ten.options.scales?.x?.range).toEqual([2220, 2820]);
    expect(whole.range).toEqual({ minS: 0, maxS: 3000 });
    expect(ten.range).toEqual({ minS: 2220, maxS: 2820 });

    // The window keeps 30 s behind now (37:00 on the 37:30 ride): the next
    // 9:30 of the plan fills the rest and the newest sample sits 5 % in.
    const tenXs = ten.data[0] as number[];
    expect(tenXs.every((value) => value >= 2220 && value <= 2820)).toBe(true);
    expect(tenXs).toContain(2220);
    expect(tenXs).toContain(2820);
    const wholeXs = whole.data[0] as number[];
    expect(wholeXs).toContain(2200);
    expect(tenXs).not.toContain(2200);
  });

  it("draws no plan fill at a time past the last plan block", () => {
    // A 10-minute plan inside a 50-minute ride span: every sample after the
    // last block has no run to belong to, so the fill column stays null there
    // (and the plan line is not extrapolated).
    const plan = planSegments([{ durationS: 600, targetW: 200, zone: "z2" }]);
    const scene = liveGraphScene(
      input({ plan, samples: samples([60, 2400]), totalMs: 3_000_000 }),
      RIDE_GRAPH_FALLBACK_WIDTH
    );
    const xs = scene.data[0] as number[];
    const fill = scene.data[1] as Array<number | null>;
    const inside = xs.findIndex((x) => x < 600);
    const outside = xs.findIndex((x) => x > 600);
    expect(inside).toBeGreaterThanOrEqual(0);
    expect(outside).toBeGreaterThan(inside);
    expect(fill[inside]).toBe(200);
    expect(fill[outside]).toBeNull();
  });

  it("labels the x axis with the master's six splits: 0:00 … 50:00 and 37:30 … 47:30 in the window", () => {
    const scene = liveGraphScene(input(), RIDE_GRAPH_FALLBACK_WIDTH);
    const xAxis = scene.options.axes?.[0];
    expect(typeof xAxis?.splits).toBe("function");
    const splitsFn = xAxis?.splits as (
      self: never,
      axisIdx: number,
      scaleMin: number,
      scaleMax: number,
      foundIncr: number,
      foundSpace: number
    ) => number[];
    expect(splitsFn(null as never, 0, 0, 3000, 0, 0)).toEqual([0, 600, 1200, 1800, 2400, 3000]);
    expect(splitsFn(null as never, 0, 1650, 2250, 0, 0)).toEqual([
      1650, 1770, 1890, 2010, 2130, 2250
    ]);
    expect(timeAxisSplits(100, 100)).toEqual([100]);
  });

  it("draws the whole-ride x axis as a round-minute scale derived from the workout, capped at MAX_TIME_TICKS", () => {
    // 30 minutes: 5-minute steps, seven labels (0:00 5:00 … 30:00).
    expect(liveTimeAxisSplits(0, 1800)).toEqual([0, 300, 600, 900, 1200, 1500, 1800]);
    // 50 minutes: 10-minute steps, six labels — the master's rhythm.
    expect(liveTimeAxisSplits(0, 3000)).toEqual([0, 600, 1200, 1800, 2400, 3000]);
    // 45 minutes: 10-minute steps, five labels; the right edge is not a tick.
    expect(liveTimeAxisSplits(0, 2700)).toEqual([0, 600, 1200, 1800, 2400]);
    // ISSUE-332: a ride that ran past the plan end keeps its round minutes and
    // grows without relabelling (51:40 draws the same ticks as 50:00).
    expect(liveTimeAxisSplits(0, 3100)).toEqual([0, 600, 1200, 1800, 2400, 3000]);
    // 60 minutes fills the ladder's seven ticks; one second more keeps them.
    expect(liveTimeAxisSplits(0, 3600)).toEqual([0, 600, 1200, 1800, 2400, 3000, 3600]);
    expect(liveTimeAxisSplits(0, 3601)).toEqual([0, 600, 1200, 1800, 2400, 3000, 3600]);
    // 12 h still fits the 2 h step's seven ticks; beyond that the six even
    // splits return, because no round step fits the label budget.
    expect(liveTimeAxisSplits(0, 43200)).toEqual([0, 7200, 14400, 21600, 28800, 36000, 43200]);
    expect(liveTimeAxisSplits(0, 60000)).toEqual(timeAxisSplits(0, 60000));
    // 7 minutes: 2-minute steps, four labels — the step need not divide the span.
    expect(liveTimeAxisSplits(0, 420)).toEqual([0, 120, 240, 360]);
    // The rolling window anchored at now keeps the six even splits.
    expect(liveTimeAxisSplits(1650, 2250)).toEqual(timeAxisSplits(1650, 2250));
    // A fractional span labels its whole minutes inside it.
    expect(liveTimeAxisSplits(0, 1800.5)).toEqual([0, 300, 600, 900, 1200, 1500, 1800]);
    expect(liveTimeAxisSplits(0, 0)).toEqual([0]);
    // Never more than MAX_TIME_TICKS labels; every tick is a round multiple of
    // the step and stays within the scale.
    expect(MAX_TIME_TICKS).toBe(7);
    for (const span of [3001, 3125, 4200, 4800, 5400, 7200, 10000, 20000, 36001, 50399]) {
      const splits = liveTimeAxisSplits(0, span);
      expect(splits.length).toBeLessThanOrEqual(MAX_TIME_TICKS);
      expect(splits[0]).toBe(0);
      const step = (splits[1] ?? 0) - (splits[0] ?? 0);
      expect(step % 60).toBe(0);
      for (const value of splits) {
        expect(value).toBeLessThanOrEqual(span);
        expect(value % step).toBe(0);
      }
    }
    // The live scene wires the minute scale onto its x axis.
    const scene = liveGraphScene(input({ elapsedMs: 900_000, totalMs: 1_800_000 }), 800);
    const splitsFn = scene.options.axes?.[0]?.splits as (
      self: never,
      axisIdx: number,
      scaleMin: number,
      scaleMax: number,
      foundIncr: number,
      foundSpace: number
    ) => number[];
    expect(splitsFn(null as never, 0, 0, 1800, 0, 0)).toEqual([0, 300, 600, 900, 1200, 1500, 1800]);
  });

  it("derives the selector's two options from the current workout: 10 min | Full workout", () => {
    expect(liveGraphWindowOptions(3_000_000)).toEqual({
      rollingLabel: "10 min",
      wholeLabel: "Full workout",
      canWindow: true
    });
    // A 90-minute workout names the view, never its duration ("90 min" was
    // the old label and read like a second window length — operator report
    // 2026-12-20).
    expect(liveGraphWindowOptions(5_400_000)).toEqual({
      rollingLabel: "10 min",
      wholeLabel: "Full workout",
      canWindow: true
    });
    // A workout inside the rolling window has one window only: no switch.
    expect(liveGraphWindowOptions(480_000)).toEqual({
      rollingLabel: "10 min",
      wholeLabel: "Full workout",
      canWindow: false
    });
    expect(liveGraphWindowOptions(null).canWindow).toBe(false);
    // The window span is min(10 min, workout) — a 5-minute plan windows its own 5:00.
    expect(rollingWindowS(300_000)).toBe(300);
    expect(rollingWindowS(3_000_000)).toBe(600);
    // The forward window keeps 30 s behind now and spans the whole window length.
    expect(liveGraphRange({ mode: "10min", elapsedMs: 200_000, totalMs: 300_000 })).toEqual({
      minS: 170,
      maxS: 470
    });
    expect(liveGraphRange({ mode: "10min", elapsedMs: 280_000, totalMs: 300_000 })).toEqual({
      minS: 250,
      maxS: 550
    });
  });

  it("places the playhead at the current elapsed time and hides it outside the range", () => {
    expect(playheadPercent(2_250_000, { minS: 0, maxS: 3000 })).toBe(75);
    expect(playheadPercent(600_000, { minS: 0, maxS: 3000 })).toBe(20);
    // In the 10-minute window with 30 s look-back now sits 5 % from the left
    // edge (30 s into the 600 s span).
    expect(playheadPercent(2_250_000, { minS: 2220, maxS: 2820 })).toBe(5);
    // Outside the visible range, or without a usable figure: no marker.
    expect(playheadPercent(600_000, { minS: 2220, maxS: 2820 })).toBeNull();
    expect(playheadPercent(null, { minS: 0, maxS: 3000 })).toBeNull();
    expect(playheadPercent(1_000, { minS: 5, maxS: 5 })).toBeNull();
  });

  it("takes the measured plot height for the live scene, defaulting to RIDE_GRAPH_HEIGHT", () => {
    expect(liveGraphScene(input(), 800).options.height).toBe(RIDE_GRAPH_HEIGHT);
    expect(liveGraphScene(input(), 800, 612).options.height).toBe(612);
  });

  it("keeps a 16 px canvas top inset so the heart-rate trace at the axis ceiling clears the rail (ISSUE-327)", () => {
    const scene = liveGraphScene(input(), RIDE_GRAPH_FALLBACK_WIDTH);
    // One shared constant: the detail scene below asserts the same value, so
    // the two faces cannot drift apart.
    expect(RIDE_GRAPH_PADDING).toEqual([16, 12, 0, 0]);
    expect(scene.options.padding).toEqual(RIDE_GRAPH_PADDING);
  });

  it("keeps the right axis ticks whole bpm — never a fractional label", () => {
    const scene = liveGraphScene(input(), RIDE_GRAPH_FALLBACK_WIDTH);
    const hrAxis = scene.options.axes?.find((axis) => axis.scale === "hr");
    expect(hrAxis?.incrs).toEqual([1, 2, 5, 10, 20, 40, 60]);
    for (const incr of HR_AXIS_INCRS) expect(Number.isInteger(incr)).toBe(true);
    // The left axis keeps uPlot's numeric ladder.
    const powerAxis = scene.options.axes?.find((axis) => axis.scale === "power");
    expect(powerAxis?.incrs).toBeUndefined();
  });

  it("keeps a staggered live pair continuous per channel (locks the live rendering)", () => {
    const staggered: LiveSampleDto[] = [
      { tMs: 0, planTMs: 0, powerW: 180, heartRateBpm: null },
      { tMs: 1_000, planTMs: 1_000, powerW: null, heartRateBpm: 141 },
      { tMs: 2_000, planTMs: 2_000, powerW: 182, heartRateBpm: null },
      { tMs: 3_000, planTMs: 3_000, powerW: null, heartRateBpm: 143 },
      { tMs: 4_000, planTMs: 4_000, powerW: 184, heartRateBpm: null },
      { tMs: 5_000, planTMs: 5_000, powerW: null, heartRateBpm: 145 }
    ];
    const scene = liveGraphScene(
      { mode: "whole", samples: staggered, plan: [], elapsedMs: 5_000, totalMs: 5_000 },
      RIDE_GRAPH_FALLBACK_WIDTH
    );
    const xs = scene.data[0] as number[];
    const power = scene.data[1] as Array<number | null>;
    const heartRate = scene.data[2] as Array<number | null>;
    for (const second of [1, 2, 3, 4]) {
      const index = xs.indexOf(second);
      expect(power[index]).not.toBeNull();
      expect(heartRate[index]).not.toBeNull();
    }
  });

  it("keeps the right axis on style-guide §21's fixed 60–200 bpm span (ISSUE-466)", () => {
    const scene = liveGraphScene(input(), RIDE_GRAPH_FALLBACK_WIDTH);
    // 140–142 bpm of visible samples: the axis stays the fixed span.
    expect(scene.options.scales?.hr?.range).toEqual([60, 200]);
    expect(scene.axisRanges.hr).toEqual([60, 200]);
    // Without any heart-rate sample the span is the same 60–200.
    const noHr = input({
      samples: samples([2250]).map((sample) => ({ ...sample, heartRateBpm: null }))
    });
    expect(liveGraphScene(noHr, RIDE_GRAPH_FALLBACK_WIDTH).axisRanges.hr).toEqual([60, 200]);
  });
});

describe("detailGraphScene — the finished ride's graph (UI-27, UI-21)", () => {
  const ride: LiveSampleDto[] = [
    { tMs: 0, planTMs: null, powerW: 142, heartRateBpm: 121 },
    { tMs: 600_000, planTMs: null, powerW: 204, heartRateBpm: 146 },
    { tMs: 1_500_000, planTMs: null, powerW: 207, heartRateBpm: 151 },
    { tMs: 3_000_000, planTMs: null, powerW: 108, heartRateBpm: 133 }
  ];

  it("spans the whole ride from 0:00 to the recorded duration, never shorter than a second", () => {
    expect(summaryGraphRange(ride, 3_000_000)).toEqual({ minS: 0, maxS: 3000 });
    // A point past the duration widens the span; absent values stay safe.
    expect(summaryGraphRange([{ tMs: 4_200_000, planTMs: null, powerW: 1, heartRateBpm: null }], 3_000_000)).toEqual({
      minS: 0,
      maxS: 4200
    });
    expect(summaryGraphRange([], 0)).toEqual({ minS: 0, maxS: 1 });
  });

  it("carries the same 16 px canvas top inset as the live graph (ISSUE-327)", () => {
    const scene = detailGraphScene({ samples: ride, totalMs: 3_000_000 }, RIDE_GRAPH_FALLBACK_WIDTH);
    expect(scene.options.padding).toEqual(RIDE_GRAPH_PADDING);
  });

  it("configures exactly two y axes — Power (W) from 0, Heart rate (bpm) on the fixed 60–200 span — and no plan", () => {
    const scene = detailGraphScene({ samples: ride, totalMs: 3_000_000 }, RIDE_GRAPH_FALLBACK_WIDTH);
    const scales = scene.options.scales ?? {};
    expect(Object.keys(scales).sort()).toEqual(["hr", "power", "x"]);
    expect(scales.x?.range).toEqual([0, 3000]);
    expect(scales.power?.range).toEqual([0, null]);
    // ISSUE-466: the detail graph uses the same fixed right axis as the live one.
    expect(scales.hr?.range).toEqual([60, 200]);
    expect(scene.axisRanges.hr).toEqual([60, 200]);

    const axes = scene.options.axes ?? [];
    expect(axes.map((axis) => axis.scale)).toEqual(["x", "power", "hr"]);
    const yAxes = axes.filter((axis) => axis.scale !== "x");
    expect(yAxes).toHaveLength(2);
    expect(yAxes.map((axis) => axis.label)).toEqual(["Power (W)", "Heart rate (bpm)"]);
    expect(yAxes[0]?.side).toBe(3);
    expect(yAxes[1]?.side).toBe(1);
    expect(yAxes[0]?.grid?.show).toBe(true);
    expect(yAxes[1]?.grid?.show).toBe(false);
    expect(yAxes[1]?.incrs).toEqual([1, 2, 5, 10, 20, 40, 60]);
    expect(scene.options.height).toBe(DETAIL_GRAPH_HEIGHT);
    expect(scene.options.cursor?.show).toBe(true);

    // The finish graph carries no plan: power solid + heart rate, no fill, no target line.
    const series = scene.options.series ?? [];
    expect(series).toHaveLength(3);
    expect(series.map((entry) => entry.label)).toEqual([
      undefined,
      "Power (W)",
      "Heart rate (bpm)"
    ]);
    for (const entry of series.slice(1)) {
      expect(entry.fill).toBeUndefined();
      expect(entry.dash).toBeUndefined();
      expect(entry.width).toBeGreaterThan(0);
    }
    expect(scene.data).toHaveLength(3);
    expect(scene.data[0]).toEqual([0, 600, 1500, 3000]);
    expect(scene.data[1]).toEqual([142, 204, 207, 108]);
    expect(scene.data[2]).toEqual([121, 146, 151, 133]);
    expect(scene.runCount).toBe(0);
  });

  it("draws a staggered power and heart-rate pair as two continuous traces (issue 323)", () => {
    const staggered: LiveSampleDto[] = [
      { tMs: 0, planTMs: null, powerW: 100, heartRateBpm: null },
      { tMs: 1_000, planTMs: null, powerW: null, heartRateBpm: 140 },
      { tMs: 2_000, planTMs: null, powerW: 200, heartRateBpm: null },
      { tMs: 3_000, planTMs: null, powerW: null, heartRateBpm: 150 },
      { tMs: 4_000, planTMs: null, powerW: 300, heartRateBpm: null },
      { tMs: 5_000, planTMs: null, powerW: null, heartRateBpm: 160 },
      { tMs: 6_000, planTMs: null, powerW: 400, heartRateBpm: null },
      { tMs: 7_000, planTMs: null, powerW: null, heartRateBpm: 170 }
    ];
    const scene = detailGraphScene(
      { samples: staggered, totalMs: 7_000 },
      RIDE_GRAPH_FALLBACK_WIDTH
    );
    // Both axes and both traces stay; the shared x list is the union of the
    // two sources' timestamps, and each channel is filled between its own
    // samples — no null holes that would clip uPlot's line.
    expect((scene.options.axes ?? []).map((axis) => axis.scale)).toEqual(["x", "power", "hr"]);
    expect(scene.options.cursor?.show).toBe(true);
    expect(scene.data).toHaveLength(3);
    expect(scene.data[0]).toEqual([0, 1, 2, 3, 4, 5, 6, 7]);
    expect(scene.data[1]).toEqual([100, 150, 200, 250, 300, 350, 400, null]);
    expect(scene.data[2]).toEqual([null, 140, 145, 150, 155, 160, 165, 170]);
  });

  it("labels the whole-ride x axis with the six master splits (0:00 … 50:00)", () => {
    const scene = detailGraphScene({ samples: ride, totalMs: 3_000_000 }, RIDE_GRAPH_FALLBACK_WIDTH);
    const xAxis = scene.options.axes?.[0];
    const splitsFn = xAxis?.splits as (
      self: never,
      axisIdx: number,
      scaleMin: number,
      scaleMax: number,
      foundIncr: number,
      foundSpace: number
    ) => number[];
    expect(splitsFn(null as never, 0, 0, 3000, 0, 0)).toEqual(timeAxisSplits(0, 3000));
    const valuesFn = xAxis?.values as unknown as (
      self: never,
      splits: number[],
      axisIdx: number
    ) => string[];
    expect(valuesFn(null as never, [0, 600, 1200, 1800, 2400, 3000], 0)).toEqual([
      "00:00",
      "10:00",
      "20:00",
      "30:00",
      "40:00",
      "50:00"
    ]);
  });

  it("draws the power trace alone when the ride has no heart-rate series", () => {
    const noHr: LiveSampleDto[] = ride.map((sample) => ({ ...sample, heartRateBpm: null }));
    const scene = detailGraphScene({ samples: noHr, totalMs: 3_000_000 }, RIDE_GRAPH_FALLBACK_WIDTH);
    const axes = scene.options.axes ?? [];
    expect(axes.map((axis) => axis.scale)).toEqual(["x", "power"]);
    const series = scene.options.series ?? [];
    expect(series).toHaveLength(2);
    expect(series[1]?.label).toBe("Power (W)");
    expect(scene.options.scales?.hr).toBeUndefined();
    expect(scene.data).toHaveLength(2);
  });

  it("keeps its own summary samples and drops cadence — only time, power and heart rate enter", () => {
    const scene = detailGraphScene({ samples: ride, totalMs: 3_000_000 }, RIDE_GRAPH_FALLBACK_WIDTH);
    expect(scene.data[0]).toHaveLength(4);
    expect(scene.data).toHaveLength(3);
    // Points with a non-finite or negative time are dropped; only time, power
    // and heart rate enter the graph's columns.
    const dirty: LiveSampleDto[] = [
      { tMs: Number.NaN, planTMs: null, powerW: 1, heartRateBpm: null },
      { tMs: -5, planTMs: null, powerW: 1, heartRateBpm: null },
      { tMs: 1_000, planTMs: null, powerW: 150, heartRateBpm: 130 }
    ];
    const clean = detailGraphScene({ samples: dirty, totalMs: 60_000 }, RIDE_GRAPH_FALLBACK_WIDTH);
    expect(clean.data[0]).toEqual([1]);
    expect(clean.data[1]).toEqual([150]);
    expect(clean.data[2]).toEqual([130]);
  });
});

describe("<sb-ride-graph> element", () => {
  function createGraph(props: Record<string, unknown> = {}): RideGraph {
    const graph = document.createElement("sb-ride-graph") as RideGraph;
    graph.applyProps({
      mode: "whole",
      samples: input().samples,
      plan: fixturePlan(),
      elapsedMs: 2_250_000,
      totalMs: 3_000_000,
      ...props
    });
    document.body.appendChild(graph);
    return graph;
  }

  it("mounts the plot through the ride wrapper with the reserved rail band and the window switch", async () => {
    const graph = createGraph();
    await flush();

    expect(plots).toHaveLength(1);
    expect(plots[0]?.target.classList.contains("sb-ride-graph__plot")).toBe(true);
    // The window switch: `10 min` | `Full workout` (never a duration — the
    // whole-workout option names the view, operator report 2026-12-20).
    const buttons = [...graph.querySelectorAll<HTMLButtonElement>(".sb-ride-graph__window-button")];
    expect(buttons.map((button) => button.textContent)).toEqual(["10 min", "Full workout"]);
    expect(buttons.map((button) => button.getAttribute("aria-pressed"))).toEqual(["false", "true"]);
    expect(graph.getAttribute("data-window")).toBe("on");
    // The reserved rail exists in the empty state and is never reclaimed.
    expect(graph.querySelector(".sb-ride-graph__band")).not.toBeNull();
    expect(graph.querySelector(".sb-ride-graph__rail")).not.toBeNull();
    expect(graph.getAttribute("data-rail")).toBe("empty");
    expect(graph.getAttribute("data-mode")).toBe("whole");
    // The two slots the resize observer and the tests read back.
    expect(graph.plotSlot).toBe(graph.querySelector(".sb-ride-graph__plot"));
    expect(graph.railSlot).toBe(graph.querySelector(".sb-ride-graph__rail"));
  });

  it("emits one window action and re-renders the same plot with the new range", async () => {
    const graph = createGraph();
    await flush();
    const actions: Array<Record<string, unknown>> = [];
    graph.addEventListener("sb-action", (event) => {
      actions.push({ ...(event as CustomEvent<Record<string, unknown>>).detail });
    });

    const tenButton = graph.querySelector<HTMLButtonElement>('[data-mode="10min"]');
    tenButton?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    await flush();
    expect(actions).toEqual([{ name: RIDE_GRAPH_ACTION, mode: "10min" }]);

    // The screen owns the mode: setting it re-renders data on the same plot.
    graph.mode = "10min";
    await flush();
    expect(plots).toHaveLength(1);
    expect(plots[0]?.setData).toHaveBeenCalled();
    const range = plots[0]?.options.scales?.x?.range as (() => [number, number]) | [number, number];
    const resolved = typeof range === "function" ? range() : range;
    // The 10-minute window with its 30 s look-back: 37:00 – 47:00 on the
    // 37:30 / 50:00 ride.
    expect(resolved).toEqual([2220, 2820]);
    expect(graph.getAttribute("data-mode")).toBe("10min");

    // Every press asks the screen for its window — the element keeps no veto,
    // so a switch between the two views can never be swallowed (operator
    // report 2026-12-20: "Wechsel ... funktioniert nicht mehr").
    const wholeButton = graph.querySelector<HTMLButtonElement>('[data-mode="whole"]');
    wholeButton?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    tenButton?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    await flush();
    expect(actions).toEqual([
      { name: RIDE_GRAPH_ACTION, mode: "10min" },
      { name: RIDE_GRAPH_ACTION, mode: "whole" },
      { name: RIDE_GRAPH_ACTION, mode: "10min" }
    ]);
  });

  it("appends new samples through setData without rebuilding the plot", async () => {
    const graph = createGraph();
    await flush();
    graph.samples = samples([2200, 2240, 2245, 2250, 2251]);
    await flush();
    expect(plots).toHaveLength(1);
    expect(plots[0]?.setData).toHaveBeenCalledTimes(1);
    const data = plots[0]?.setData.mock.calls[0]?.[0] as number[][];
    expect(data[0]).toContain(2251);
  });

  it("marks the current position with a playhead inside the plot box, in both windows", async () => {
    const graph = createGraph();
    await flush();
    const head = (): HTMLElement | null =>
      graph.querySelector<HTMLElement>(".u-over .sb-ride-graph__playhead");
    // 37:30 on a 50:00 plan = 75 % of the whole-ride range.
    expect(head()).not.toBeNull();
    expect(head()?.getAttribute("aria-hidden")).toBe("true");
    expect(head()?.style.getPropertyValue("left")).toBe("75%");
    expect(graph.getAttribute("data-playhead")).toBe("75");

    // The playhead follows elapsedMs on the same plot.
    graph.elapsedMs = 2_400_000;
    await flush();
    expect(head()?.style.getPropertyValue("left")).toBe("80%");
    expect(graph.getAttribute("data-playhead")).toBe("80");

    // In the coming-10-minute window it sits 30 s in from the left (37:00 –
    // 47:00 on the 37:30 ride: 37:30 is 5 % of the 600 s span).
    graph.mode = "10min";
    await flush();
    expect(head()?.style.getPropertyValue("left")).toBe("5%");
    expect(graph.getAttribute("data-playhead")).toBe("5");
  });

  it("hides the window switch when the workout fits in the rolling window", async () => {
    const graph = createGraph({ totalMs: 1_800_000, elapsedMs: 900_000 });
    await flush();
    expect(
      [...graph.querySelectorAll<HTMLButtonElement>(".sb-ride-graph__window-button")].map(
        (button) => button.textContent
      )
    ).toEqual(["10 min", "Full workout"]);

    const short = createGraph({ totalMs: 480_000, elapsedMs: 120_000, mode: "10min" });
    await flush();
    expect(short.getAttribute("data-window")).toBe("off");
    expect(short.getAttribute("data-mode")).toBe("whole");
    expect(short.querySelector<HTMLElement>(".sb-ride-graph__window")?.hidden).toBe(true);
    const range = plots[plots.length - 1]?.options.scales?.x?.range as
      | (() => [number, number])
      | [number, number];
    const resolved = typeof range === "function" ? range() : range;
    expect(resolved).toEqual([0, 480]);
  });

  it("stands the playhead 30 s into the 10-minute window, and never draws one on the detail graph", async () => {
    const graph = createGraph({ mode: "10min", elapsedMs: 600_000 });
    await flush();
    // At 10:00 the window is 9:30 … 19:30 (30 s look-back) and the playhead
    // stands 5 % from the left edge; the plan ahead of it fills the plot.
    expect(graph.getAttribute("data-playhead")).toBe("5");
    const range = plots[plots.length - 1]?.options.scales?.x?.range as
      | (() => [number, number])
      | [number, number];
    const resolved = typeof range === "function" ? range() : range;
    expect(resolved).toEqual([570, 1170]);

    // The detail face has no playhead marker at all.
    const detail = document.createElement("sb-ride-graph") as RideGraph;
    detail.applyProps({
      variant: "detail",
      samples: samples([0, 60]),
      totalMs: 60_000,
      elapsedMs: 30_000
    });
    document.body.appendChild(detail);
    await flush();
    expect(detail.querySelector(".sb-ride-graph__playhead")).toBeNull();
    expect(detail.hasAttribute("data-playhead")).toBe(false);
  });

  it("re-renders with the measured plot width and height when the plot box resizes", async () => {
    const callbacks: Array<() => void> = [];
    const original = (globalThis as unknown as { ResizeObserver?: unknown }).ResizeObserver;
    class FakeResizeObserver {
      constructor(callback: () => void) {
        callbacks.push(callback);
      }
      observe(): void {
        /* registered via the callback list */
      }
      disconnect(): void {
        /* nothing to release */
      }
    }
    (globalThis as unknown as { ResizeObserver?: unknown }).ResizeObserver = FakeResizeObserver;
    try {
      const graph = createGraph();
      await flush();
      expect(callbacks).toHaveLength(1);
      const plot = graph.querySelector<HTMLElement>(".sb-ride-graph__plot");
      if (plot === null) throw new Error("missing plot box");
      Object.defineProperty(plot, "clientWidth", { configurable: true, value: 800 });
      Object.defineProperty(plot, "clientHeight", { configurable: true, value: 540 });

      callbacks[0]?.();
      await flush();
      // The live canvas follows the box height (measured, 340 floor).
      expect(plots[0]?.setSize).toHaveBeenCalledWith(800, 540);

      // The same box again does not re-render; a zero-width box is ignored.
      const calls = plots[0]?.setSize.mock.calls.length ?? 0;
      callbacks[0]?.();
      await flush();
      expect(plots[0]?.setSize.mock.calls.length).toBe(calls);
      Object.defineProperty(plot, "clientWidth", { configurable: true, value: 0 });
      callbacks[0]?.();
      await flush();
      expect(plots[0]?.setSize.mock.calls.length).toBe(calls);
    } finally {
      if (original === undefined) {
        delete (globalThis as unknown as { ResizeObserver?: unknown }).ResizeObserver;
      } else {
        (globalThis as unknown as { ResizeObserver?: unknown }).ResizeObserver = original;
      }
    }
  });

  it("draws no playhead node when the plot driver mounts no plot box (inert happy-dom plot)", async () => {
    setPlotDriver(null);
    const graph = createGraph();
    await flush();
    // The injected payload reaches the attribute, but without uPlot's `.u-over`
    // there is no DOM target for the marker.
    expect(graph.getAttribute("data-playhead")).toBe("75");
    expect(graph.querySelector(".sb-ride-graph__playhead")).toBeNull();
  });

  it("keeps the rail band in every rail state, and destroys the plot on disconnect", async () => {
    const graph = createGraph();
    await flush();
    for (const state of ["empty", "recoverable", "actionable", "queued", "resolved"]) {
      graph.railState = state;
      await flush();
      expect(graph.getAttribute("data-rail")).toBe(state);
      expect(graph.querySelectorAll(".sb-ride-graph__band")).toHaveLength(1);
    }
    graph.railSlot.append(document.createElement("sb-notice"));
    await flush();
    // render() never clears the screen's rail content.
    expect(graph.querySelectorAll(".sb-ride-graph__rail > sb-notice")).toHaveLength(1);

    const destroy = plots[0]?.destroy;
    graph.remove();
    expect(destroy).toHaveBeenCalledTimes(1);
  });
});

describe("<sb-ride-graph> on a free ride (WKT-26, operator decision 2026-12-20)", () => {
  function createGraph(props: Record<string, unknown> = {}): RideGraph {
    const graph = document.createElement("sb-ride-graph") as RideGraph;
    graph.applyProps({
      mode: "whole",
      free: true,
      samples: samples([600, 700, 755, 761]),
      plan: [],
      elapsedMs: 761_000,
      totalMs: 0,
      ...props
    });
    document.body.appendChild(graph);
    return graph;
  }

  it("rolls a 10-minute window that ends at the ride time (freeRideRange)", () => {
    expect(freeRideRange(null)).toEqual({ minS: 0, maxS: ROLLING_WINDOW_S });
    expect(freeRideRange(0)).toEqual({ minS: 0, maxS: ROLLING_WINDOW_S });
    expect(freeRideRange(120_000)).toEqual({ minS: 0, maxS: ROLLING_WINDOW_S });
    expect(freeRideRange(600_000)).toEqual({ minS: 0, maxS: ROLLING_WINDOW_S });
    expect(freeRideRange(761_000)).toEqual({ minS: 161, maxS: 761 });
  });

  it("draws the ridden watts with no plan band, zones or window switch, and the playhead at the ride time", async () => {
    const graph = createGraph();
    await flush();

    expect(graph.free).toBe(true);
    expect(graph.hasAttribute("free")).toBe(true);
    expect(graph.getAttribute("data-mode")).toBe("free");
    expect(graph.getAttribute("data-window")).toBe("off");
    expect(graph.querySelector<HTMLElement>(".sb-ride-graph__window")?.hidden).toBe(true);
    // The reserved rail band stays (NTC-02, NFR-27).
    expect(graph.querySelector(".sb-ride-graph__band")).not.toBeNull();
    expect(graph.querySelector(".sb-ride-graph__rail")).not.toBeNull();

    // The scene: the rolling window [161, 761], power + heart rate only —
    // plus their two dashed stale series (ISSUE-274).
    expect(plots).toHaveLength(1);
    const scene = plots[0];
    expect(scene?.options.series?.length).toBe(5);
    expect(scene?.options.series?.[1]?.label).toBe("Power (W)");
    expect(scene?.options.series?.[2]?.label).toBe("Heart rate (bpm)");
    expect(scene?.options.series?.[3]?.dash).toEqual([4, 4]);
    expect(scene?.options.series?.[4]?.dash).toEqual([4, 4]);
    const range = scene?.options.scales?.x?.range as (() => [number, number]) | [number, number];
    const resolved = typeof range === "function" ? range() : range;
    expect(resolved).toEqual([161, 761]);

    // The playhead marks the ride time (12:41 at the right edge of its
    // rolling window) — it is drawn on the free face too (operator report
    // 2026-12-20: "der sollte eigentlich bei Null direkt loslaufen").
    const head = (): HTMLElement | null =>
      graph.querySelector<HTMLElement>(".u-over .sb-ride-graph__playhead");
    expect(head()).not.toBeNull();
    expect(head()?.style.getPropertyValue("left")).toBe("100%");
    expect(graph.getAttribute("data-playhead")).toBe("100");
  });

  it("starts the free ride's playhead at 0 % at 0:00, reaches 50 % at 300 s and stays visible after 10 min", async () => {
    // 0:00: the rolling window is 0:00 … 10:00 and the playhead sits at the
    // left edge.
    const start = createGraph({ elapsedMs: 0, samples: samples([0]) });
    await flush();
    expect(start.querySelector(".u-over .sb-ride-graph__playhead")).not.toBeNull();
    expect(start.getAttribute("data-playhead")).toBe("0");
    expect(
      start.querySelector<HTMLElement>(".u-over .sb-ride-graph__playhead")?.style.getPropertyValue("left")
    ).toBe("0%");

    // 5:00: the window still starts at 0:00, the playhead is half way across.
    start.elapsedMs = 300_000;
    await flush();
    expect(start.getAttribute("data-playhead")).toBe("50");
    expect(
      start.querySelector<HTMLElement>(".u-over .sb-ride-graph__playhead")?.style.getPropertyValue("left")
    ).toBe("50%");

    // Past ten minutes the window slides with the ride; the playhead stays on
    // the right edge and never leaves the DOM.
    start.elapsedMs = 660_000;
    await flush();
    expect(start.querySelector(".u-over .sb-ride-graph__playhead")).not.toBeNull();
    expect(start.getAttribute("data-playhead")).toBe("100");
  });

  it("skips non-finite plan boundaries when building the x grid", () => {
    const scene = liveGraphScene(
      input({
        plan: [{ zone: "z2", tStartMs: 0, tEndMs: Number.POSITIVE_INFINITY, targetW: 150 }]
      }),
      600,
      340
    );
    const xs = scene.data[0] as number[];
    expect(xs[0]).toBe(0);
    expect(xs.every((value) => Number.isFinite(value))).toBe(true);
  });

  it("ignores a plan handed in on top of free and appends samples without a rebuild", async () => {
    const graph = createGraph({ plan: fixturePlan() });
    await flush();
    // A free ride never draws a plan fill, even if a plan is passed.
    expect(plots[0]?.options.series?.length).toBe(5);
    const first = plots[0];

    graph.samples = samples([600, 700, 755, 760, 761]);
    await flush();
    expect(plots).toHaveLength(1);
    expect(first?.setData).toHaveBeenCalledTimes(1);
  });

  it("switches back to the planned face when free is cleared, and reacts to the attribute", async () => {
    const graph = createGraph();
    await flush();
    expect(graph.getAttribute("data-mode")).toBe("free");

    // The planned ride carries a plan length (50:00): the window switch
    // returns and the plot is rebuilt for the new series structure.
    graph.applyProps({ free: false, totalMs: 3_000_000 });
    await flush();
    expect(graph.free).toBe(false);
    expect(graph.hasAttribute("free")).toBe(false);
    expect(graph.getAttribute("data-mode")).toBe("whole");
    expect(graph.getAttribute("data-window")).toBe("on");
    expect(plots).toHaveLength(2);

    // The attribute form sets the same state (presence-means-true boolean);
    // the series structure changes again, so a fresh plot is built.
    graph.setAttribute("free", "");
    await flush();
    expect(graph.free).toBe(true);
    expect(graph.getAttribute("data-mode")).toBe("free");
    expect(plots).toHaveLength(3);

    // Setting the same value again is a no-op (no extra render/plot).
    graph.free = true;
    await flush();
    expect(plots).toHaveLength(3);
  });
});

describe("<sb-ride-graph> detail variant (UI-27, UI-21)", () => {
  function createDetailGraph(props: Record<string, unknown> = {}): RideGraph {
    const graph = document.createElement("sb-ride-graph") as RideGraph;
    graph.applyProps({
      variant: "detail",
      samples: [
        { tMs: 0, planTMs: null, powerW: 142, heartRateBpm: 121 },
        { tMs: 1_500_000, planTMs: null, powerW: 207, heartRateBpm: 151 },
        { tMs: 3_000_000, planTMs: null, powerW: 108, heartRateBpm: 133 }
      ],
      totalMs: 3_000_000,
      ...props
    });
    document.body.appendChild(graph);
    return graph;
  }

  it("mounts the plot alone — no reserved notice rail and no window switch", async () => {
    const graph = createDetailGraph();
    await flush();

    expect(graph.variant).toBe("detail");
    expect(graph.getAttribute("data-variant")).toBe("detail");
    expect(graph.hasAttribute("data-rail")).toBe(false);
    expect(graph.hasAttribute("data-mode")).toBe(false);
    expect(graph.querySelector(".sb-ride-graph__band")).toBeNull();
    expect(graph.querySelectorAll(".sb-ride-graph__window-button")).toHaveLength(0);
    expect(graph.querySelectorAll(".sb-ride-graph__plot")).toHaveLength(1);
    expect(graph.querySelector(".sb-ride-graph__plot")?.getAttribute("aria-label")).toBe(
      "Ride graph"
    );

    expect(plots).toHaveLength(1);
    expect(plots[0]?.options.axes).toHaveLength(3);
    expect(plots[0]?.options.series).toHaveLength(3);
    const range = plots[0]?.options.scales?.x?.range as (() => [number, number]) | [number, number];
    const resolved = typeof range === "function" ? range() : range;
    expect(resolved).toEqual([0, 3000]);
  });

  it("rebuilds the plot when the heart-rate series disappears, and setData keeps one plot otherwise", async () => {
    const graph = createDetailGraph();
    await flush();
    expect(plots).toHaveLength(1);

    // Same series structure (power + heart rate): setData on the same plot.
    graph.samples = [
      { tMs: 0, planTMs: null, powerW: 100, heartRateBpm: 120 },
      { tMs: 3_000_000, planTMs: null, powerW: 200, heartRateBpm: 150 }
    ];
    await flush();
    expect(plots).toHaveLength(1);
    expect(plots[0]?.setData).toHaveBeenCalledTimes(1);
    const data = plots[0]?.setData.mock.calls[0]?.[0] as number[][];
    expect(data[1]).toEqual([100, 200]);

    // The HR series drops out: the options change, so the plot is rebuilt with
    // the power trace alone (two series columns).
    graph.samples = [
      { tMs: 0, planTMs: null, powerW: 100, heartRateBpm: null },
      { tMs: 3_000_000, planTMs: null, powerW: 200, heartRateBpm: null }
    ];
    await flush();
    expect(plots).toHaveLength(2);
    expect(plots[1]?.options.series).toHaveLength(2);
    expect(plots[1]?.options.axes).toHaveLength(2);
  });

  it("switches between the live and detail faces and rebuilds the plot", async () => {
    const graph = createDetailGraph({ variant: "live", plan: fixturePlan(), elapsedMs: 2_250_000 });
    await flush();
    expect(graph.getAttribute("data-variant")).toBe("live");
    expect(graph.querySelector(".sb-ride-graph__band")).not.toBeNull();
    expect(graph.querySelectorAll(".sb-ride-graph__window-button")).toHaveLength(2);
    expect(plots).toHaveLength(1);

    graph.variant = "detail";
    await flush();
    expect(graph.querySelector(".sb-ride-graph__band")).toBeNull();
    expect(graph.querySelectorAll(".sb-ride-graph__window-button")).toHaveLength(0);
    expect(plots).toHaveLength(2);
    expect(plots[1]?.options.series).toHaveLength(3);

    graph.variant = "live";
    await flush();
    expect(graph.querySelector(".sb-ride-graph__band")).not.toBeNull();
    expect(plots).toHaveLength(3);
  });
});

describe("helper guards and element props", () => {
  function createGraph(props: Record<string, unknown> = {}): RideGraph {
    const graph = document.createElement("sb-ride-graph") as RideGraph;
    graph.applyProps({
      mode: "whole",
      samples: input().samples,
      plan: fixturePlan(),
      elapsedMs: 2_250_000,
      totalMs: 3_000_000,
      ...props
    });
    document.body.appendChild(graph);
    return graph;
  }

  it("falls back to the six even splits below two minutes", () => {
    expect(liveTimeAxisSplits(0, 60)).toEqual(timeAxisSplits(0, 60));
    expect(liveTimeAxisSplits(0, 30)).toEqual(timeAxisSplits(0, 30));
  });

  it("prints the x-axis splits as m:ss and normalises a block without a duration or zone", () => {
    const scene = liveGraphScene(input(), RIDE_GRAPH_FALLBACK_WIDTH);
    const xAxis = scene.options.axes?.[0];
    expect(typeof xAxis?.values).toBe("function");
    const values = xAxis?.values as unknown as (self: never, splits: number[]) => string[];
    expect(values(null as never, [0, 600, 2850])).toEqual(["00:00", "10:00", "47:30"]);

    const segments = planSegments([
      { zone: undefined as unknown as string, durationS: 60, targetW: 150 },
      { zone: "z2", durationS: 0, targetW: 150 },
      { zone: "Z3", durationS: 90, targetW: 200 }
    ]);
    expect(segments).toEqual([
      { tStartMs: 0, tEndMs: 60_000, targetW: 150, fromW: 150, toW: 150, zone: "" },
      { tStartMs: 60_000, tEndMs: 150_000, targetW: 200, fromW: 200, toW: 200, zone: "z3" }
    ]);
    // A zero-length segment never becomes a run of its own.
    expect(planRuns([{ tStartMs: 0, tEndMs: 0, targetW: 150, zone: "z1" }])).toEqual([]);
  });

  it("paints an unknown or missing zone transparent and tolerates missing window figures", () => {
    expect(zoneFillColour("")).toBe("transparent");
    expect(zoneFillColour(null as unknown as string)).toBe("transparent");
    expect(rollingWindowS(null)).toBe(1);
    expect(rollingWindowS(undefined)).toBe(1);
    expect(
      liveGraphRange({ mode: "10min", elapsedMs: Number.NaN, totalMs: 3_000_000 })
    ).toEqual({ minS: 0, maxS: 600 });
    expect(liveGraphRange({ mode: "whole", elapsedMs: 0, totalMs: Number.NaN })).toEqual({
      minS: 0,
      maxS: 1
    });
    // The summary range falls back to the samples when the DTO carries no total.
    expect(summaryGraphRange(samples([30]), null)).toEqual({ minS: 0, maxS: 30 });
    // A plan segment with a non-finite start time contributes no grid column.
    const odd = liveGraphScene(
      input({ plan: [{ tStartMs: Number.NaN, tEndMs: 60_000, targetW: 150, zone: "z1" }] }),
      RIDE_GRAPH_FALLBACK_WIDTH
    );
    expect((odd.data[0] as number[]).every((value) => Number.isFinite(value))).toBe(true);
  });

  it("ignores a sample with an unusable time", () => {
    const dirty: LiveSampleDto[] = [
      { tMs: Number.NaN, planTMs: null, powerW: 200, heartRateBpm: 140 },
      ...samples([2240, 2250])
    ];
    const scene = liveGraphScene(input({ samples: dirty }), RIDE_GRAPH_FALLBACK_WIDTH);
    const xs = scene.data[0] as number[];
    expect(xs.every((value) => Number.isFinite(value))).toBe(true);
    expect(xs).toContain(2240);
    expect(xs).toContain(2250);
  });

  it("normalises unknown prop words, accepts string numbers and tolerates missing arrays", async () => {
    const graph = createGraph({ mode: "10min" });
    await flush();
    expect(graph.mode).toBe("10min");

    graph.mode = "bogus";
    graph.railState = "bogus";
    graph.variant = "bogus";
    graph.elapsedMs = "600000";
    graph.totalMs = "3000000";
    await flush();
    expect(graph.mode).toBe("whole");
    expect(graph.railState).toBe("empty");
    expect(graph.variant).toBe("live");
    expect(graph.elapsedMs).toBe(600_000);
    expect(graph.totalMs).toBe(3_000_000);

    // An unusable number keeps the last value; a repeated total is ignored.
    graph.elapsedMs = "abc";
    graph.totalMs = 3_000_000;
    expect(graph.elapsedMs).toBe(600_000);

    // The poll may omit the arrays: both become empty lists.
    graph.samples = null as unknown as LiveSampleDto[];
    graph.plan = null as unknown as ReturnType<typeof fixturePlan>;
    const plan = fixturePlan();
    graph.plan = plan;
    graph.plan = plan;
    await flush();
    expect(graph.samples).toEqual([]);
    expect(graph.plan).toEqual(plan);
  });

  it("covers the guard arms: marker axis, omitted word props, plan gap, non-numeric markers and a press off the buttons", async () => {
    // markerPercent without a usable axis reads as no position.
    expect(markerPercent(50, null)).toBeNull();
    expect(markerPercent(50, undefined)).toBeNull();
    expect(markerPercent(50, [null, null])).toBeNull();

    // A plan whose first block starts after 0:00 leaves the times before it
    // unfilled (the fill only exists inside [tStartMs, tEndMs]).
    const shifted = planSegments([{ zone: "z3", durationS: 60, targetW: 200 }])[0]!;
    const gapScene = liveGraphScene(
      input({
        plan: [{ ...shifted, tStartMs: 600_000, tEndMs: 660_000 }],
        samples: samples([0, 300, 600, 660, 700]),
        elapsedMs: 700_000,
        totalMs: 700_000
      }),
      RIDE_GRAPH_FALLBACK_WIDTH
    );
    const gapXs = gapScene.data[0] as number[];
    const gapRun = gapScene.data[1] as Array<number | null>;
    expect(gapRun[gapXs.indexOf(0)]).toBeNull();
    expect(gapRun[gapXs.indexOf(600)]).toBe(200);
    expect(gapRun[gapXs.indexOf(700)]).toBeNull();

    // Omitted word props fall back to their defaults; an unusable marker value
    // becomes null instead of NaN.
    const graph = createGraph();
    graph.railState = undefined as unknown as string;
    graph.mode = undefined as unknown as string;
    graph.variant = undefined as unknown as string;
    graph.powerW = "abc";
    graph.heartRateBpm = "";
    await flush();
    expect(graph.railState).toBe("empty");
    expect(graph.mode).toBe("whole");
    expect(graph.variant).toBe("live");
    expect(graph.powerW).toBeNull();
    expect(graph.heartRateBpm).toBeNull();

    // A plan without resolved endpoints (older callers) still signs and draws.
    graph.plan = [{ tStartMs: 0, tEndMs: 60_000, targetW: 150, zone: "z2" }];
    await flush();
    expect(graph.plan).toEqual([
      { tStartMs: 0, tEndMs: 60_000, targetW: 150, zone: "z2" }
    ]);

    // A press on the band (not on a window button) asks for no window.
    const own: unknown[] = [];
    graph.addEventListener("sb-action", (event) => own.push((event as CustomEvent).detail));
    graph
      .querySelector<HTMLElement>(".sb-ride-graph__band")
      ?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    await flush();
    expect(own).toEqual([]);

    // A click before the first render finds no parts and is ignored.
    const fresh = document.createElement("sb-ride-graph") as RideGraph;
    fresh.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect(fresh.mode).toBe("whole");
  });

  it("ignores a click before the first render has built the chart parts", () => {
    const graph = document.createElement("sb-ride-graph") as RideGraph;
    const seen: Event[] = [];
    graph.addEventListener("sb-action", (event) => seen.push(event));
    // No props and no connection yet: the element has no parts, so a press
    // finds no window button and stays silent.
    graph.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect(seen).toHaveLength(0);
  });

  it("writes the playhead attribute even when the plot box carries no overlay to mount it in", async () => {
    setPlotDriver({
      create() {
        return { setData: vi.fn(), setSize: vi.fn(), destroy: vi.fn() };
      }
    });
    try {
      const graph = createGraph();
      await flush();
      expect(graph.getAttribute("data-playhead")).toBe("75");
      expect(graph.querySelector(".sb-ride-graph__playhead")).toBeNull();
    } finally {
      startRecording();
    }
  });

  it("draws without a ResizeObserver where the runtime has none", async () => {
    const scope = globalThis as unknown as { ResizeObserver?: unknown };
    const original = scope.ResizeObserver;
    scope.ResizeObserver = undefined;
    try {
      const graph = createGraph();
      await flush();
      expect(plots).toHaveLength(1);
      expect(graph.querySelector(".sb-ride-graph__plot")).not.toBeNull();
    } finally {
      scope.ResizeObserver = original;
    }
  });

  it("leaves the window switch's DOM untouched when an unchanged poll re-renders", async () => {
    const graph = createGraph();
    await flush();
    const ten = graph.querySelector<HTMLButtonElement>('[data-mode="10min"]');
    const whole = graph.querySelector<HTMLButtonElement>('[data-mode="whole"]');
    const tenText = ten?.firstChild;
    const wholeText = whole?.firstChild;
    const mutations: MutationRecord[] = [];
    const observer = new MutationObserver((records) => mutations.push(...records));
    observer.observe(graph, {
      subtree: true,
      childList: true,
      attributes: true,
      characterData: true
    });

    // The poll delivers fresh array/prop instances of the same ride: the
    // element re-renders, but nothing changed, so nothing is written (the 10 Hz
    // DOM churn that swallowed clicks on the real desktop webview is gone).
    graph.applyProps({
      mode: "whole",
      samples: input().samples,
      plan: fixturePlan(),
      elapsedMs: 2_250_000,
      totalMs: 3_000_000
    });
    await flush();
    observer.disconnect();

    expect(mutations).toHaveLength(0);
    expect(ten?.firstChild).toBe(tenText);
    expect(whole?.firstChild).toBe(wholeText);
    expect(plots[0]?.setData).not.toHaveBeenCalled();
    expect(plots[0]?.setSize).not.toHaveBeenCalled();
  });

  it("reuses the playhead node across polls and drops it when the graph changes face", async () => {
    const graph = createGraph();
    await flush();
    const first = graph.querySelector<HTMLElement>(".u-over .sb-ride-graph__playhead");
    expect(first).not.toBeNull();

    // The next poll moves the marker instead of replacing the node.
    graph.elapsedMs = 2_400_000;
    await flush();
    const moved = graph.querySelector<HTMLElement>(".u-over .sb-ride-graph__playhead");
    expect(moved).toBe(first);
    expect(moved?.style.getPropertyValue("left")).toBe("80%");

    // A render with no position (the detail face) removes the marker and the
    // data-playhead attribute: nowhere does a stale node survive.
    graph.variant = "detail";
    await flush();
    expect(graph.querySelector(".sb-ride-graph__playhead")).toBeNull();
    expect(graph.hasAttribute("data-playhead")).toBe(false);
  });

  it("compares aligned plot data column for column", () => {
    const columns: Array<Array<number | null>> = [
      [0, 1, 2],
      [10, 20, null],
      [140, 141, 142]
    ];
    expect(samePlotData(columns, columns as unknown as PlotData)).toBe(true);
    expect(samePlotData(null, columns as unknown as PlotData)).toBe(false);
    expect(
      samePlotData(columns, [[0, 1, 2], [10, 20, null]] as unknown as PlotData)
    ).toBe(false);
    expect(
      samePlotData(columns, [[0, 1], [10, 20], [140, 141]] as unknown as PlotData)
    ).toBe(false);
    expect(
      samePlotData(columns, [[0, 1, 2], [10, 20], [140, 141, 142]] as unknown as PlotData)
    ).toBe(false);
    expect(
      samePlotData(columns, [[0, 1, 3], [10, 20, null], [140, 141, 142]] as unknown as PlotData)
    ).toBe(false);
  });
});

describe("markerPercent — the playhead value markers (ISSUE-275)", () => {
  it("places a value on its axis in percent, clamps outside and rejects unusable inputs", () => {
    expect(markerPercent(200, [0, 400])).toBe(50);
    expect(markerPercent(0, [0, 400])).toBe(100);
    expect(markerPercent(400, [0, 400])).toBe(0);
    expect(markerPercent(500, [0, 400])).toBe(0);
    expect(markerPercent(-10, [0, 400])).toBe(100);
    expect(markerPercent(null, [0, 400])).toBeNull();
    expect(markerPercent(Number.NaN, [0, 400])).toBeNull();
    expect(markerPercent(200, [0, null])).toBeNull();
    expect(markerPercent(120, [140, 140])).toBeNull();
    expect(markerPercent(120, null)).toBeNull();
  });
});

describe("<sb-ride-graph> playhead markers (ISSUE-275)", () => {
  function createGraph(props: Record<string, unknown> = {}): RideGraph {
    const graph = document.createElement("sb-ride-graph") as RideGraph;
    graph.applyProps({
      mode: "whole",
      samples: input().samples,
      plan: fixturePlan(),
      elapsedMs: 2_250_000,
      totalMs: 3_000_000,
      ...props
    });
    document.body.appendChild(graph);
    return graph;
  }

  it("places two round markers on the playhead line from the scene's axes and moves them with the poll", async () => {
    const graph = createGraph({ powerW: 200, heartRateBpm: 141 });
    await flush();
    const marker = (kind: string): HTMLElement | null =>
      graph.querySelector<HTMLElement>(`.u-over .sb-ride-graph__marker[data-marker="${kind}"]`);

    const all = [...graph.querySelectorAll<HTMLElement>(".u-over .sb-ride-graph__marker")];
    expect(all.map((node) => node.getAttribute("data-marker"))).toEqual(["power", "hr"]);
    expect(marker("power")?.getAttribute("aria-hidden")).toBe("true");
    // Same x as the line (75 % on the 50:00 whole ride), y from the axis:
    // 200 W on [0, 400] → 50 %, 141 bpm on the fixed [60, 200] → 42.14 %.
    expect(marker("power")?.style.getPropertyValue("left")).toBe("75%");
    expect(marker("power")?.style.getPropertyValue("top")).toBe("50%");
    expect(marker("power")?.getAttribute("data-stale")).toBe("false");
    expect(marker("hr")?.style.getPropertyValue("left")).toBe("75%");
    expect(marker("hr")?.style.getPropertyValue("top")).toBe("42.14%");

    // A new value moves the dot on its axis; elapsedMs moves both along the line.
    graph.powerW = 400;
    graph.heartRateBpm = 142;
    graph.elapsedMs = 2_400_000;
    await flush();
    expect(marker("power")).toBe(all[0]);
    expect(marker("power")?.style.getPropertyValue("top")).toBe("0%");
    expect(marker("power")?.style.getPropertyValue("left")).toBe("80%");
    expect(marker("hr")?.style.getPropertyValue("top")).toBe("41.43%");
    expect(marker("hr")?.style.getPropertyValue("left")).toBe("80%");

    // A stale source draws a hollow dot; its value stays where it is.
    graph.powerStale = true;
    await flush();
    expect(marker("power")?.getAttribute("data-stale")).toBe("true");
    expect(marker("hr")?.getAttribute("data-stale")).toBe("false");
    expect(graph.powerStale).toBe(true);
    expect(graph.heartRateStale).toBe(false);

    // A missing value hides its marker only.
    graph.powerW = null;
    await flush();
    expect(marker("power")).toBeNull();
    expect(marker("hr")).not.toBeNull();
    expect(marker("hr")?.style.getPropertyValue("left")).toBe("80%");

    // String numbers are accepted; an unusable one clears the value.
    graph.powerW = "300";
    await flush();
    expect(marker("power")?.style.getPropertyValue("top")).toBe("25%");
    graph.powerW = "abc";
    await flush();
    expect(graph.powerW).toBeNull();
    expect(marker("power")).toBeNull();
    // Setting the same value again is a no-op; empty string clears.
    graph.heartRateBpm = 142;
    graph.heartRateBpm = "";
    await flush();
    expect(graph.heartRateBpm).toBeNull();
    expect(marker("hr")).toBeNull();

    // Out of the visible range: no line, no markers, no data-playhead.
    const outside = createGraph({ elapsedMs: -5_000, powerW: 200, heartRateBpm: 141 });
    await flush();
    expect(outside.querySelector(".sb-ride-graph__playhead")).toBeNull();
    expect(outside.querySelectorAll(".sb-ride-graph__marker")).toHaveLength(0);
    expect(outside.hasAttribute("data-playhead")).toBe(false);
  });

  it("draws no marker on the detail face and tolerates a stale flag without a value", async () => {
    const detail = document.createElement("sb-ride-graph") as RideGraph;
    detail.applyProps({
      variant: "detail",
      samples: samples([0, 60]),
      totalMs: 60_000,
      elapsedMs: 30_000,
      powerW: 200,
      heartRateBpm: 141
    });
    document.body.appendChild(detail);
    await flush();
    expect(detail.querySelectorAll(".sb-ride-graph__marker")).toHaveLength(0);

    // Stale true with no value: still no marker, and the flag is remembered.
    const graph = createGraph({ powerStale: true, heartRateStale: true });
    await flush();
    expect(graph.querySelectorAll(".sb-ride-graph__marker")).toHaveLength(0);
    expect(graph.powerW).toBeNull();
    expect(graph.powerStale).toBe(true);
    expect(graph.heartRateStale).toBe(true);
  });

  it("keeps the markers' DOM untouched across an unchanged poll", async () => {
    const props = { powerW: 200, heartRateBpm: 141, powerStale: false, heartRateStale: false };
    const graph = createGraph(props);
    await flush();
    const power = graph.querySelector<HTMLElement>('.sb-ride-graph__marker[data-marker="power"]');
    expect(power).not.toBeNull();
    const mutations: MutationRecord[] = [];
    const observer = new MutationObserver((records) => mutations.push(...records));
    observer.observe(graph, {
      subtree: true,
      childList: true,
      attributes: true,
      characterData: true
    });
    graph.applyProps({
      mode: "whole",
      samples: input().samples,
      plan: fixturePlan(),
      elapsedMs: 2_250_000,
      totalMs: 3_000_000,
      ...props
    });
    await flush();
    observer.disconnect();
    expect(mutations).toHaveLength(0);
    expect(
      graph.querySelector<HTMLElement>('.sb-ride-graph__marker[data-marker="power"]')
    ).toBe(power);
  });
});

describe("plan fill on a ramp (ISSUE-324)", () => {
  // The Over-Under warm-up at FTP 225 W: a 55 → 70 % ramp over 600 s
  // (124 → 158 W, mean 141 W) followed by a steady 105 % block (236 W).
  const rampPlan = planSegments([
    { zone: "z2", durationS: 600, targetW: 141, fromW: 124, toW: 158 },
    { zone: "z3", durationS: 60, targetW: 236, fromW: 236, toW: 236 }
  ]);

  it("keeps the ramp's DTO endpoints in its plan segment", () => {
    expect(rampPlan).toEqual([
      { tStartMs: 0, tEndMs: 600_000, targetW: 141, fromW: 124, toW: 158, zone: "z2" },
      { tStartMs: 600_000, tEndMs: 660_000, targetW: 236, fromW: 236, toW: 236, zone: "z3" }
    ]);
  });

  it("draws the plan fill's top edge rising from fromW to toW inside the ramp", () => {
    const scene = liveGraphScene(
      input({
        plan: rampPlan,
        samples: samples([0, 60, 120, 180, 240, 300, 360, 420, 480, 540, 600, 660]),
        elapsedMs: 660_000,
        totalMs: 660_000
      }),
      RIDE_GRAPH_FALLBACK_WIDTH
    );
    const xs = scene.data[0] as number[];
    const run0 = scene.data[1] as Array<number | null>;
    const run1 = scene.data[2] as Array<number | null>;

    // The ramp's edge: 124 W at the block start, 141 W at the midpoint
    // (124 + (158 − 124) × 0.5) and 158 W at the block end — a slope, not a
    // flat step at the mean.
    expect(run0[xs.indexOf(0)]).toBe(124);
    expect(run0[xs.indexOf(300)]).toBe(141);
    expect(run0[xs.indexOf(600)]).toBe(158);
    // A fifth in: 124 + 34 × 0.2 = 130.8 W.
    expect(run0[xs.indexOf(120)]).toBeCloseTo(130.8, 6);
    // The next, steady block takes over 1 ms after the boundary at a step.
    expect(run0[xs.indexOf(600.001)]).toBeNull();
    expect(run1[xs.indexOf(600)]).toBe(236);
    expect(run1[xs.indexOf(600.001)]).toBe(236);
    expect(run1[xs.indexOf(660)]).toBe(236);
    expect(run0[xs.indexOf(900)] ?? null).toBeNull();
  });

  it("spreads the ramp between the block boundaries even without a 1 Hz sample", () => {
    // No samples inside the ramp at all: the block boundaries must still
    // carry the endpoint values the runtime writes.
    const scene = liveGraphScene(
      input({
        plan: rampPlan,
        samples: samples([0, 660]),
        elapsedMs: 660_000,
        totalMs: 660_000
      }),
      RIDE_GRAPH_FALLBACK_WIDTH
    );
    const xs = scene.data[0] as number[];
    const run0 = scene.data[1] as Array<number | null>;
    const run1 = scene.data[2] as Array<number | null>;
    expect(run0[xs.indexOf(0)]).toBe(124);
    expect(run0[xs.indexOf(600)]).toBe(158);
    expect(run0[xs.indexOf(600.001)]).toBeNull();
    expect(run1[xs.indexOf(600)]).toBe(236);
    expect(run1[xs.indexOf(600.001)]).toBe(236);
  });

  it("moves the fill edge when only a ramp's endpoint wattage changes", () => {
    const wider = planSegments([
      { zone: "z2", durationS: 600, targetW: 141, fromW: 120, toW: 160 },
      { zone: "z3", durationS: 60, targetW: 236, fromW: 236, toW: 236 }
    ]);
    const a = liveGraphScene(
      input({ plan: rampPlan, samples: samples([0, 300]), elapsedMs: 600_000, totalMs: 660_000 }),
      RIDE_GRAPH_FALLBACK_WIDTH
    );
    const b = liveGraphScene(
      input({ plan: wider, samples: samples([0, 300]), elapsedMs: 600_000, totalMs: 660_000 }),
      RIDE_GRAPH_FALLBACK_WIDTH
    );
    const indexA = (a.data[0] as number[]).indexOf(300);
    const indexB = (b.data[0] as number[]).indexOf(300);
    expect((a.data[1] as Array<number | null>)[indexA]).toBe(141);
    expect((b.data[1] as Array<number | null>)[indexB]).toBe(140);
  });
});

describe("a ride that continues past the plan end (ISSUE-332)", () => {
  // The 50:00 plan (3 000 000 ms) ridden 1:40 past its end: the core's samples
  // carry the uncapped plan clock, the screen's clock reads 3 100 000 ms.
  const pastPlan = samples([2985, 3000, 3040, 3100]);
  const overtime = input({
    mode: "whole",
    samples: pastPlan,
    plan: fixturePlan(),
    elapsedMs: 3_100_000,
    totalMs: 3_000_000
  });

  it("keeps the extended range and the samples beyond the plan end in the scene", () => {
    const scene = liveGraphScene(overtime, RIDE_GRAPH_FALLBACK_WIDTH);
    expect(scene.range).toEqual({ minS: 0, maxS: 3100 });
    expect(scene.options.scales?.x?.range).toEqual([0, 3100]);
    const xs = scene.data[0] as number[];
    expect(xs).toContain(3040);
    expect(xs).toContain(3100);
    // The actual power is drawn past the plan end...
    const power = scene.data[1 + scene.runCount] as Array<number | null>;
    expect(power[xs.indexOf(3040)]).not.toBeNull();
    expect(power[xs.indexOf(3100)]).not.toBeNull();
    // ...while the plan fill still ends at the plan end (50:00).
    const lastRun = scene.data[scene.runCount] as Array<number | null>;
    expect(lastRun[xs.indexOf(3000)]).toBe(113);
    expect(lastRun[xs.indexOf(3040)]).toBeNull();
    expect(lastRun[xs.indexOf(3100)]).toBeNull();
    // The x axis keeps its round minutes up to 50:00, within the tick budget.
    const splitsFn = scene.options.axes?.[0]?.splits as (
      self: never,
      axisIdx: number,
      scaleMin: number,
      scaleMax: number,
      foundIncr: number,
      foundSpace: number
    ) => number[];
    expect(splitsFn(null as never, 0, 0, 3100, 0, 0)).toEqual([0, 600, 1200, 1800, 2400, 3000]);
  });

  it("hands uPlot the grown x range and the post-plan samples through the element", async () => {
    const graph = document.createElement("sb-ride-graph") as RideGraph;
    graph.applyProps({
      mode: "whole",
      samples: pastPlan,
      plan: fixturePlan(),
      elapsedMs: 3_100_000,
      totalMs: 3_000_000
    });
    document.body.appendChild(graph);
    await flush();
    const plot = plots[plots.length - 1];
    expect(plot).toBeDefined();
    const xRange = plot?.options.scales?.x?.range;
    expect(typeof xRange).toBe("function");
    expect((xRange as unknown as () => [number, number])()).toEqual([0, 3100]);
    expect(plot?.data[0] as number[]).toContain(3100);
    // Whole ride: now sits at the right edge of the grown range.
    expect(graph.getAttribute("data-playhead")).toBe("100");
  });
});

describe("the live y scales follow the scene (ISSUE-466)", () => {
  it("hands uPlot range functions for both y scales that read the element's current axis ranges", async () => {
    const graph = document.createElement("sb-ride-graph") as RideGraph;
    const first: LiveSampleDto[] = [
      { tMs: 2_248_000, planTMs: 2_248_000, powerW: 180, heartRateBpm: 120 },
      { tMs: 2_249_000, planTMs: 2_249_000, powerW: 190, heartRateBpm: 130 },
      { tMs: 2_250_000, planTMs: 2_250_000, powerW: 200, heartRateBpm: 140 }
    ];
    graph.applyProps({
      mode: "whole",
      samples: first,
      plan: fixturePlan(),
      elapsedMs: 2_250_000,
      totalMs: 3_000_000,
      powerW: 200,
      heartRateBpm: 140
    });
    document.body.appendChild(graph);
    await flush();
    expect(plots).toHaveLength(1);
    const plot = plots[0];
    const powerRange = plot?.options.scales?.power?.range as unknown as () => [number, number];
    const hrRange = plot?.options.scales?.hr?.range as unknown as () => [number, number];
    // A frozen array is never asked again — the plot must get functions.
    expect(typeof powerRange).toBe("function");
    expect(typeof hrRange).toBe("function");
    expect(powerRange()).toEqual([0, 400]);
    expect(hrRange()).toEqual([60, 200]);

    // A harder effort on the same plot: the power ceiling follows the visible
    // peak, the heart-rate span stays the fixed 60–200, and the dot rides the
    // same scale the trace is drawn against.
    const harder: LiveSampleDto[] = [
      ...first,
      { tMs: 2_251_000, planTMs: 2_251_000, powerW: 520, heartRateBpm: 168 }
    ];
    graph.applyProps({ samples: harder, elapsedMs: 2_251_000, heartRateBpm: 168, powerW: 520 });
    await flush();
    expect(plots).toHaveLength(1);
    expect(plot?.setData).toHaveBeenCalled();
    expect(powerRange()).toEqual([0, 650]);
    expect(hrRange()).toEqual([60, 200]);
    // 168 bpm on the fixed axis: (1 - (168 - 60) / 140) * 100 = 22.86 %.
    const hrMarker = graph.querySelector<HTMLElement>(
      '.sb-ride-graph__marker[data-marker="hr"]'
    );
    expect(hrMarker?.style.getPropertyValue("top")).toBe("22.86%");
  });

  it("leaves an auto power maximum on the detail graph to uPlot and still binds the HR axis", async () => {
    const detail = document.createElement("sb-ride-graph") as RideGraph;
    detail.applyProps({
      variant: "detail",
      samples: [
        { tMs: 0, planTMs: null, powerW: 180, heartRateBpm: null },
        { tMs: 60_000, planTMs: null, powerW: 210, heartRateBpm: 150 }
      ],
      totalMs: 60_000
    });
    document.body.appendChild(detail);
    await flush();
    const plot = plots[plots.length - 1];
    // The detail power axis is [0, null] (auto maximum): kept as uPlot's array.
    expect(plot?.options.scales?.power?.range).toEqual([0, null]);
    const hrRange = plot?.options.scales?.hr?.range as unknown as () => [number, number];
    expect(typeof hrRange).toBe("function");
    expect(hrRange()).toEqual([60, 200]);

    // A power-only detail ride has no hr scale at all: nothing to bind.
    const powerOnly = document.createElement("sb-ride-graph") as RideGraph;
    powerOnly.applyProps({
      variant: "detail",
      samples: [{ tMs: 0, planTMs: null, powerW: 180, heartRateBpm: null }],
      totalMs: 60_000
    });
    document.body.appendChild(powerOnly);
    await flush();
    const second = plots[plots.length - 1];
    expect(second?.options.scales?.hr).toBeUndefined();
    expect(second?.options.scales?.power?.range).toEqual([0, null]);
  });
});
