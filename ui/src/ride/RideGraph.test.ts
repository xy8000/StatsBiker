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
  HR_AXIS_INCRS,
  RIDE_GRAPH_ACTION,
  RIDE_GRAPH_FALLBACK_WIDTH,
  RIDE_GRAPH_HEIGHT,
  ROLLING_WINDOW_S,
  RideGraph,
  ZONE_FILL_TOKENS,
  heartRateRange,
  liveGraphRange,
  liveGraphScene,
  liveGraphSpanText,
  planRuns,
  planSegments,
  timeAxisSplits,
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
        { label: "Work", kind: "work", durationS: 60, zone: "z3", heightPermille: 900, targetW: 250 }
      ];
    }
    expect(planSegments(dto.live?.overview ?? [])).toEqual([
      { tStartMs: 0, tEndMs: 60_000, targetW: 250, zone: "z3" }
    ]);
    // No FTP is involved at all: the function takes the overview only.
    expect(planSegments.length).toBe(1);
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
      { tStartMs: 0, tEndMs: 30_000, targetW: 203, zone: "z3" },
      { tStartMs: 30_000, tEndMs: 45_000, targetW: 0, zone: "z2" }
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

describe("the graph window (LIVE-02)", () => {
  it("is the rolling 10-minute window ending at the newest sample", () => {
    expect(ROLLING_WINDOW_S).toBe(600);
    // live-02-window.md: at 37:30 the window reads 27:30 – 37:30.
    expect(liveGraphRange({ mode: "10min", elapsedMs: 2_250_000, totalMs: 3_000_000 })).toEqual({
      minS: 1650,
      maxS: 2250
    });
    // Before the tenth minute the axis holds the fixed 10:00 span from 0:00.
    expect(liveGraphRange({ mode: "10min", elapsedMs: 120_000, totalMs: 3_000_000 })).toEqual({
      minS: 0,
      maxS: 600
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

  it("prints the span line of the chart panel", () => {
    expect(liveGraphSpanText({ mode: "whole", elapsedMs: 2_250_000, totalMs: 3_000_000 })).toBe(
      "WHOLE RIDE · 00:00 – 50:00"
    );
    expect(liveGraphSpanText({ mode: "10min", elapsedMs: 2_250_000, totalMs: 3_000_000 })).toBe(
      "10 MIN · 27:30 – 37:30"
    );
  });
});

describe("liveGraphScene — the two axes (LIVE-02, LIVE-03, LIVE-10)", () => {
  it("configures exactly two y scales and two y axes: Power (W) left at 0, Heart rate (bpm) right without grid", () => {
    const scene = liveGraphScene(input(), RIDE_GRAPH_FALLBACK_WIDTH);
    const scales = scene.options.scales ?? {};
    expect(Object.keys(scales).sort()).toEqual(["hr", "power", "x"]);
    expect(scales.power?.range).toEqual([0, null]);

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

  it("fills the plan once per zone run, with the zone fill colour, and keeps the target dashed", () => {
    const scene = liveGraphScene(input(), RIDE_GRAPH_FALLBACK_WIDTH);
    const series = scene.options.series ?? [];
    const runs = planRuns(fixturePlan());
    // x + one fill column per run + plan target + actual power + heart rate
    expect(series).toHaveLength(1 + runs.length + 3);
    expect(scene.data).toHaveLength(1 + runs.length + 3);

    const fills = series.slice(1, 1 + runs.length);
    expect(fills.map((entry) => entry.label)).toEqual(["Z2", "Z3", "Z2", "Z3", "Z2", "Z3", "Z1"]);
    for (const fill of fills) {
      expect(typeof fill.fill).toBe("string");
      expect(fill.fill).toBeDefined();
      expect(fill.width).toBe(0);
    }

    const target = series[1 + runs.length];
    expect(target?.dash).toEqual([6, 4]);
    expect(target?.width).toBe(2);

    const power = series[2 + runs.length];
    const heartRate = series[3 + runs.length];
    expect(power?.scale).toBe("power");
    expect(power?.fill).toBeUndefined();
    expect(heartRate?.scale).toBe("hr");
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

    // The dashed target line steps: 149 up to 10:00, then 203.
    const targetLine = columns[runs.length] ?? [];
    expect(targetLine[index600]).toBe(149);
    expect(targetLine[index601]).toBe(203);

    // Actual power is drawn only where a sample exists (no interpolation).
    const actual = columns[runs.length + 1] ?? [];
    const index2250 = xs.indexOf(2250);
    expect(actual[index2250]).toBe(200);
    expect(actual.filter((value) => value !== null)).toHaveLength(4);
    expect(actual.length).toBeGreaterThan(4);
  });

  it("switches the visible x-range with the 10-minute window and the whole-ride mode", () => {
    const whole = liveGraphScene(input({ mode: "whole" }), RIDE_GRAPH_FALLBACK_WIDTH);
    const ten = liveGraphScene(input({ mode: "10min" }), RIDE_GRAPH_FALLBACK_WIDTH);
    expect(whole.options.scales?.x?.range).toEqual([0, 3000]);
    expect(ten.options.scales?.x?.range).toEqual([1650, 2250]);
    expect(whole.range).toEqual({ minS: 0, maxS: 3000 });
    expect(ten.range).toEqual({ minS: 1650, maxS: 2250 });

    // In the 10-minute window the samples before 27:30 are dropped.
    const tenXs = ten.data[0] as number[];
    expect(tenXs.every((value) => value >= 1650 && value <= 2250)).toBe(true);
    const wholeXs = whole.data[0] as number[];
    expect(wholeXs).toContain(2200);
    expect(tenXs).toContain(2200);
  });

  it("labels the x axis with the master's six splits: 0:00 … 50:00 and 27:30 … 37:30 in the window", () => {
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

  it("keeps the right axis ticks whole bpm — never a fractional label", () => {
    const scene = liveGraphScene(input(), RIDE_GRAPH_FALLBACK_WIDTH);
    const hrAxis = scene.options.axes?.find((axis) => axis.scale === "hr");
    expect(hrAxis?.incrs).toEqual([1, 2, 5, 10, 20, 40, 60]);
    for (const incr of HR_AXIS_INCRS) expect(Number.isInteger(incr)).toBe(true);
    // The left axis keeps uPlot's numeric ladder.
    const powerAxis = scene.options.axes?.find((axis) => axis.scale === "power");
    expect(powerAxis?.incrs).toBeUndefined();
  });

  it("keeps the right axis on the observed heart-rate range, falling back to 60–200", () => {
    const scene = liveGraphScene(input(), RIDE_GRAPH_FALLBACK_WIDTH);
    expect(scene.options.scales?.hr?.range).toEqual([140, 142]);
    const noHr = samples([2250]).map((sample) => ({ ...sample, heartRateBpm: null }));
    expect(heartRateRange(noHr, { minS: 0, maxS: 3000 })).toEqual([60, 200]);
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
    // The window switch: two options, `Whole ride` active on the L03 default.
    const buttons = [...graph.querySelectorAll<HTMLButtonElement>(".sb-ride-graph__window-button")];
    expect(buttons.map((button) => button.textContent)).toEqual(["10 min", "Whole ride"]);
    expect(buttons.map((button) => button.getAttribute("aria-pressed"))).toEqual(["false", "true"]);
    // The reserved rail exists in the empty state and is never reclaimed.
    expect(graph.querySelector(".sb-ride-graph__band")).not.toBeNull();
    expect(graph.querySelector(".sb-ride-graph__rail")).not.toBeNull();
    expect(graph.getAttribute("data-rail")).toBe("empty");
    expect(graph.getAttribute("data-mode")).toBe("whole");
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
    expect(resolved).toEqual([1650, 2250]);
    expect(graph.getAttribute("data-mode")).toBe("10min");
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
