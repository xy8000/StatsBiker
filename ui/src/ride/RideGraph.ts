// <sb-ride-graph> — the wide graph composite (plan §3 order 24/25, UI-20 and
// UI-21; LIVE-02, LIVE-03, LIVE-10, NTC-02, NFR-27, WKT-23; Q16 = a, Q17 = a,
// Q23 = a).
//
// The one chart of the product, on the wide (laptop) screens — the
// compact/medium `04` carries no chart element at all (Q16 = a) and the
// compact `05` draws its own small plot inside Summary.ts. It is a ride
// composite under ui/src/ride/ (Q17 = a) and reaches the chart library solely
// through `ui/src/ride/uplot.ts`, the one module that imports `uplot`.
//
// Two variants (`variant` prop, `data-variant`):
//   - `live` (default) — the L03 live ride graph below (UI-20);
//   - `detail` — the whole-ride face of the finished ride (UI-27, UI-21,
//     DATA-04): the L11 / L04 summary graph at 1152 x 520 with the **hover
//     cursor enabled** (uPlot draws the vertical hairline the athlete reads
//     the ride with), still exactly two axes on one time axis, power from 0 W
//     and heart rate on style-guide §21's fixed 60–200 bpm right axis, no plan
//     fill / target line (the
//     summary DTO carries no plan), no reserved notice rail, no window switch
//     and no cadence trace. Built by `detailGraphScene`; the one ride screen
//     (05 Summary = Ride details since the v0.1.3 operator report) feeds
//     `SummaryDto.graph` in as `samples`. The former `summary` variant
//     (UI-21's 340 px L04 graph without the cursor) is gone: the ride
//     details merged into the summary screen, which draws this face.
//
// What the plot is (LIVE-02, LIVE-03, style-guide §13, operator report
// 2026-12-19 on v0.1.3):
//   - exactly two y-axes on one time axis: left `Power (W)` starting at 0 W
//     with horizontal gridlines only, right `Heart rate (bpm)` with ticks and
//     labels but NO gridlines; no third axis and no cadence trace (LIVE-10:
//     cadence is a number in the stats column, never a plot);
//   - actual power is a solid trace (`series.power`); the plan is the filled
//     area alone — tinted in the zone colour of the plan at that moment (token
//     `--zone-zN-fill`, the zone colour at 20 % over the surface — style-guide
//     §13 rules 6–7), broken exactly at a zone boundary and nowhere else: one
//     fill series per contiguous same-zone run. The white dashed target line
//     with its dots is gone at the operator's request (2026-12-19: "Die weisse
//     gestrichelte Linie mit Punkten auf dem Graph (Ziel-Linie) ist nicht
//     erwuenscht") — a recorded departure from LIVE-03's dashed plan trace;
//     the plan's shape still reads through the zone fill, and the target
//     numbers live in the stats column;
//   - the current state is a playhead: a bare 2 px vertical line at the
//     current workout time inside uPlot's plot box (`.u-over`), drawn from the
//     same clock the panel span line reads — the screen feeds the one
//     `workoutClock(dto)` position, so the playhead and the overview cursor
//     jump to the next block together at a skip (operator report 2026-12-19).
//     The knob at its top is gone (operator report 2026-12-20: "oben ein
//     Bubble oder ein weißer Kreis … bitte restlos entfernen");
//   - the x-range is the COMING 10 minutes with 30 s of the past for
//     orientation ("now" sits 30 s inside the left edge — operator report
//     2026-12-20, see `liveGraphRange`) or the whole ride, switched by the
//     two-state window control in the chart's band (live-02-window.md: 216 px,
//     top right): the options read `10 min` | `Full workout` (never a
//     duration — "90 min" was the whole-ride option until v0.1.6 and read
//     like a second window length). A workout no longer than the rolling
//     window carries one window only (no switch). The screen owns the mode;
//     the element is stateless and emits one bubbling `sb-action { name:
//     "window", mode }` (the SegmentedControl convention);
//   - the x axis of the whole ride is a round-minute scale derived from the
//     current workout (`0:00 5:00 10:00 …` on a 30-minute plan), never more
//     than MAX_TIME_TICKS ticks ("do not add too many", 2026-12-19), and it
//     grows with the ridden time when the ride continues past the plan end
//     (ISSUE-332: the right edge is the newest time, not a tick); the rolling
//     window keeps the six even splits of live-02-window.md;
//   - the newest sample is drawn as soon as the poll delivers it — the series
//     is the read DTO's `live.graph.samples` (`LiveSampleDto`, every recorded
//     sample stamped with the plan clock; the core neither decimates nor cuts
//     it at the plan span, NFR-09's ≤ 200 ms is the shell's poll). The screen
//     keeps no trace buffer of its own, so a missed poll or a reload leaves no
//     hole the DTO does not already carry.
//   - the plot height follows its container in the live variant (the wide L03
//     screen fills the window height, 2026-12-19); RIDE_GRAPH_HEIGHT is the
//     floor and the happy-dom fallback.
//
// The reserved notice rail (§9.6, NTC-02): the chart's top band IS the
// laptop's reserved 56 px rail (`railSlot`). It exists at every moment — empty
// space is the price of a stable graph — and the screen fills it with the
// notice row, the queue count and the two fixed action slots. The band is
// never created on demand and never changes height: NFR-27's laptop rule is
// "0 px movement in the metrics and chart regions across the five rail
// states". The window control sits at the band's right end, painted above the
// rail (live-02-window.md: "last child of graph").
//
// Recorded conflicts (PR body):
//   - style-guide §21 still says "the whole workout is on screen, always …
//     never a moving window" (2026-12-06). LIVE-02 (2026-12-12) and
//     live-02-window.md supersede it with the 10-minute rolling window plus
//     the whole-ride toggle; the card UI-20 follows LIVE-02.
//   - the master's window switch is 216 x 32 and the rail action slots are
//     96 x 32; the PW-01 / NFR-63 gate measures every control against the
//     44 px floor, so both are drawn at min 44 px high (the UI-19 precedent).
//   - live-02-window.md puts the window span line (`WHOLE RIDE · 0:00 –
//     50:00`) inside the rail band; the contract ChartPanel carried the same
//     line as its panel meta. Operator report 2026-12-20 on v0.1.5 removed the
//     duration line entirely, and with it the chart panel's `LIVE RIDE GRAPH`
//     overline: the screen passes an empty label and meta to ChartPanel, so
//     the band is the notice rail alone (`chartLabel` stays as the plot's
//     accessible name).
//   - the plan's watts are the DTO's `overview[].targetW` (a block's mean) and
//     its resolved endpoints `fromW`/`toW`: the fill's top edge runs linearly
//     from `fromW` to `toW` inside a ramp block and stays a step at a steady
//     block (ISSUE-324); `heightPermille` stays in the overview only for the
//     `% FTP` label and the strip's height.
//
// Layout only: the plot geometry constants (340 px height, 904 px fallback
// width, 10:00 window, 0.001 s step epsilon) are chart geometry. Every colour
// reaches the canvas as a resolved token value through `cssToken`; the CSS
// file carries no literal.

import "./RideGraph.css";
import { t } from "../copy/strings";
import type { LiveSampleDto } from "../ipc";
import { formatDuration } from "../lib/format";
import {
  SbElement,
  removeAttributeIfPresent,
  setAttributeIfChanged,
  setClassIfChanged,
  setHiddenIfChanged,
  setTextIfChanged
} from "../lib/element";
import {
  createPlot,
  cssToken,
  plotTheme,
  type PlotAxis,
  type PlotData,
  type PlotHandle,
  type PlotOptions,
  type PlotRange,
  type PlotScale,
  type PlotScales,
  type PlotSeries
} from "./uplot";
import { buildLiveSeries, hrAxisRange } from "./series";
import { fillRideGaps } from "./traceAlign";

/** The two windows of LIVE-02 (live-02-window.md): rolling 10 min | whole ride. */
export type GraphWindowMode = "10min" | "whole";

/** LIVE-02's rolling window length: 10:00 = 600 s. */
export const ROLLING_WINDOW_S = 600;

/**
 * The 10-minute window's look-back: 30 s of the past sit left of now for
 * orientation (operator report 2026-12-20: bitte rendere noch 30 Sekunden der
 * Vergangenheit, einfach nur der convenience halber). Now is drawn at the
 * 30 s mark of the 600 s span (5 % from the left) and the next 9:30 of the
 * plan fills the rest; at the workout start the window clamps to 0:00.
 */
export const TEN_MIN_LOOKBACK_S = 30;

/** The plot height of the L03 graph inside the 428 px chart card. */
export const RIDE_GRAPH_HEIGHT = 340;

/** The L11 Ride details graph height (laptop-screens.md L11: chart 1152 x 520). */
export const DETAIL_GRAPH_HEIGHT = 520;

/**
 * The canvas padding both ride-graph faces share, in uPlot's CSS order
 * `[top, right, bottom, left]` (ISSUE-327 design review). The heart-rate axis'
 * 200 bpm ceiling (and any auto power maximum) sits on the plot box's own top
 * edge: the 16 px top inset keeps the trace clear of the notice rail (live) and
 * of the panel caption (detail). Right 12 keeps the rotated `Heart rate (bpm)`
 * title inside the canvas, bottom stays 0 because the x-axis label band already
 * carries that edge, left 0 because the y-axis ticks own the left gutter.
 * One constant so live and detail cannot drift apart.
 */
export const RIDE_GRAPH_PADDING: [number, number, number, number] = [16, 12, 0, 0];

/** Fallback plot width for a container without layout (happy-dom). */
export const RIDE_GRAPH_FALLBACK_WIDTH = 904;

/** The sb-action name the window switch emits; detail carries `{ mode }`. */
export const RIDE_GRAPH_ACTION = "window";

/** The five rail states of §9.6 plus the empty band: NFR-27 measures across them. */
export type RailState = "empty" | "recoverable" | "actionable" | "queued" | "resolved";

/** One live sample as the read DTO delivers it (LIVE-02, LIVE-10). Cadence never enters. */
export type LiveSample = LiveSampleDto;

/** One plan block as the graph draws it: its span, target in watts and zone. */
export interface PlanSegment {
  readonly tStartMs: number;
  readonly tEndMs: number;
  /** The block's target in watts; a ramp's mean, the strip's and zone's figure. */
  readonly targetW: number;
  /**
   * A ramp's resolved watt endpoints (ISSUE-324): the plan fill's top edge
   * runs from `fromW` at the block start to `toW` at the block end. A steady
   * block carries the same value as `targetW` on both sides; an absent pair
   * (older callers, steady blocks) reads as `targetW`.
   */
  readonly fromW?: number;
  readonly toW?: number;
  readonly zone: string;
}

/** A contiguous run of plan blocks in one zone: one fill colour, one fill series. */
export interface PlanRun {
  readonly zone: string;
  readonly tStartMs: number;
  readonly tEndMs: number;
  readonly segments: readonly PlanSegment[];
}

/** The inputs the plot is drawn from (the screen owns them; the element is a view). */
export interface LiveGraphInput {
  readonly mode: GraphWindowMode;
  readonly samples: readonly LiveSample[];
  readonly plan: readonly PlanSegment[];
  readonly elapsedMs: number;
  readonly totalMs: number;
  /**
   * True on a free ride (WKT-26, operator decision 2026-12-20): there is no
   * plan, so the plot draws the watts actually ridden only — the rolling
   * 10-minute window ends at the ride time (`freeRideRange`) instead of a
   * plan span, and the screen passes an empty `plan`.
   */
  readonly freeRide?: boolean;
}

export interface GraphTimeRange {
  readonly minS: number;
  readonly maxS: number;
}

/** The plan-shaping input of one block (LiveReadoutDto.overview fits structurally). */
export interface PlanBlockShape {
  readonly zone: string;
  readonly durationS: number;
  readonly targetW: number;
  /** A ramp's resolved watt endpoints; steady blocks repeat `targetW`. */
  readonly fromW?: number;
  readonly toW?: number;
}

/** The step vertex epsilon: 1 ms keeps the target line a step at a boundary, not a ramp. */
const STEP_EPSILON_MS = 1;

/** type.caption 11/400 on the canvas: uPlot draws axis values and titles itself. */
const PLOT_AXIS_FONT = "11px sans-serif";

/** The ANA-11 zone fill tokens (semantic.css, UI-20) — an explicit map, never a built name. */
export const ZONE_FILL_TOKENS: Readonly<Record<string, string>> = {
  z1: "--zone-z1-fill",
  z2: "--zone-z2-fill",
  z3: "--zone-z3-fill",
  z4: "--zone-z4-fill",
  z5: "--zone-z5-fill",
  z6: "--zone-z6-fill",
  z7: "--zone-z7-fill"
};

/** The x axis' label count (live-02-window.md: six labels at a 166.4 px pitch). */
export const X_AXIS_LABELS = 6;

/** The most ticks the live graph's minute scale draws ("do not add too many"). */
export const MAX_TIME_TICKS = 7;

/** Round-minute tick steps (seconds) of the live graph's whole-ride x axis. */
export const MINUTE_TICK_STEPS_S: readonly number[] = [
  60, 120, 300, 600, 900, 1200, 1800, 3600, 7200
];

/** Whole-bpm tick increments only: a heart rate is never labelled 142.25 (style-guide §13 rule 9). */
export const HR_AXIS_INCRS: readonly number[] = [1, 2, 5, 10, 20, 40, 60];

/**
 * The six evenly spaced x splits of the visible range: `0:00 … 50:00` over the
 * whole ride, `37:30 … 47:30` in the coming-10-minute window — the master's
 * rhythm, not uPlot's default split ladder.
 */
export function timeAxisSplits(scaleMin: number, scaleMax: number): number[] {
  const span = scaleMax - scaleMin;
  if (!Number.isFinite(span) || span <= 0) return [scaleMin];
  const splits: number[] = [];
  for (let index = 0; index < X_AXIS_LABELS; index += 1) {
    splits.push(scaleMin + (span * index) / (X_AXIS_LABELS - 1));
  }
  return splits;
}

/**
 * The x splits of the live graph — a round-minute scale derived from the
 * current workout (2026-12-19; ISSUE-332). A whole ride starting at 0:00
 * labels round minutes: the smallest step of MINUTE_TICK_STEPS_S whose ticks
 * stay within MAX_TIME_TICKS (`0:00 5:00 … 30:00` for a 30-minute plan,
 * `0:00 10:00 … 50:00` for 50 minutes). The right edge need not be a tick, so
 * a ride that continues past the plan end keeps its round minutes and grows
 * without relabelling on every poll (`0:00 10:00 … 50:00` over 51:40). A
 * rolling window anchored at now, a span shorter than two minutes and a span
 * that no ladder step fits (longer than the 2 h step covers in seven ticks,
 * about 14 h) fall back to the six even splits.
 */
export function liveTimeAxisSplits(scaleMin: number, scaleMax: number): number[] {
  const span = scaleMax - scaleMin;
  if (!Number.isFinite(span) || span <= 0) return [scaleMin];
  if (scaleMin > 0) return timeAxisSplits(scaleMin, scaleMax);
  const spanSeconds = Math.abs(span - Math.round(span)) < 1e-6 ? Math.round(span) : span;
  if (spanSeconds < 120) return timeAxisSplits(scaleMin, scaleMax);
  for (const stepS of MINUTE_TICK_STEPS_S) {
    const count = Math.floor(spanSeconds / stepS) + 1;
    if (count > MAX_TIME_TICKS) continue;
    const splits: number[] = [];
    for (let second = 0; second <= scaleMax + 1e-9; second += stepS) splits.push(second);
    return splits;
  }
  return timeAxisSplits(scaleMin, scaleMax);
}

function finiteOrNull(value: number | null | undefined): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/**
 * The plan blocks as graph segments: cumulative start/end times and the target
 * power in watts. The watts are the DTO's own `overview[].targetW` (a block's
 * mean) plus its resolved endpoints `fromW`/`toW` (a ramp's start and end, a
 * steady block's repeated wattage) — the graph projects no domain figure of
 * its own (ADR-0006). A block with a missing duration is dropped; a missing
 * target draws as 0 W.
 */
export function planSegments(
  overview: ReadonlyArray<PlanBlockShape> | null | undefined
): PlanSegment[] {
  const blocks = Array.isArray(overview) ? overview : [];
  const segments: PlanSegment[] = [];
  let tMs = 0;
  for (const block of blocks) {
    const durationS = Number(block?.durationS);
    if (!Number.isFinite(durationS) || durationS <= 0) continue;
    const targetW = Number(block?.targetW);
    const safeTarget = Number.isFinite(targetW) && targetW > 0 ? targetW : 0;
    const fromW = Number(block?.fromW);
    const toW = Number(block?.toW);
    const startMs = tMs;
    tMs += durationS * 1000;
    segments.push({
      tStartMs: startMs,
      tEndMs: tMs,
      targetW: safeTarget,
      fromW: Number.isFinite(fromW) && fromW > 0 ? fromW : safeTarget,
      toW: Number.isFinite(toW) && toW > 0 ? toW : safeTarget,
      zone: String(block?.zone ?? "").trim().toLowerCase()
    });
  }
  return segments;
}

/**
 * Merge consecutive plan segments of the same zone into runs (LIVE-03: the
 * fill changes at a zone boundary and nowhere else). Each run becomes one
 * fill series of the plot.
 */
export function planRuns(segments: readonly PlanSegment[]): PlanRun[] {
  const runs: PlanRun[] = [];
  for (const segment of segments) {
    if (!(segment.tEndMs > segment.tStartMs)) continue;
    const last = runs[runs.length - 1];
    if (last !== undefined && last.zone === segment.zone && last.tEndMs === segment.tStartMs) {
      runs[runs.length - 1] = {
        zone: last.zone,
        tStartMs: last.tStartMs,
        tEndMs: segment.tEndMs,
        segments: [...last.segments, segment]
      };
      continue;
    }
    runs.push({
      zone: segment.zone,
      tStartMs: segment.tStartMs,
      tEndMs: segment.tEndMs,
      segments: [segment]
    });
  }
  return runs;
}

/** The fill colour of one zone run: its zone token at 20 % over the surface. */
export function zoneFillColour(zone: string): string {
  const token = ZONE_FILL_TOKENS[String(zone ?? "").trim().toLowerCase()];
  return token === undefined ? "transparent" : cssToken(token, "transparent");
}

/** The rolling window's length for a workout: its full length when shorter than the 10:00 window. */
export function rollingWindowS(totalMs: number | null | undefined): number {
  const totalS = Math.max(1, Math.round((finiteOrNull(totalMs) ?? 0) / 1000));
  return Math.min(ROLLING_WINDOW_S, totalS);
}

/** The two windows of the live graph's switch. */
export interface LiveWindowOptions {
  readonly rollingLabel: string;
  readonly wholeLabel: string;
  /** False when the workout fits in the rolling window: one window, no switch. */
  readonly canWindow: boolean;
}

/**
 * The selector's two labels and whether it exists at all, derived from the
 * current workout (operator report 2026-12-20 on v0.1.5: "Der Button fuer das
 * ganze Workout muss den Text 'Full workout' tragen, NICHT die Dauer ('90 min'
 * ist irritierend)"): the rolling option prints the 10-minute window, the
 * other option is the word `Full workout` — never a duration, which read like
 * a second window length. A workout of 10 minutes or less has a single window
 * and no switch.
 */
export function liveGraphWindowOptions(totalMs: number | null | undefined): LiveWindowOptions {
  const totalS = Math.max(1, Math.round((finiteOrNull(totalMs) ?? 0) / 1000));
  return {
    rollingLabel: t("screens.workout.wide.window10"),
    wholeLabel: t("screens.workout.wide.windowWhole"),
    canWindow: totalS > ROLLING_WINDOW_S
  };
}

/**
 * The free ride's visible x-range: a rolling 10-minute window that ends at
 * the current ride time (WKT-26, operator decision 2026-12-20). A free ride
 * has no plan length, so the window starts as 0:00 … 10:00 and slides once
 * the ride runs past it; the newest watt sample always sits at the right
 * edge and the range only moves after the first ten minutes.
 */
export function freeRideRange(elapsedMs: number | null | undefined): GraphTimeRange {
  const elapsedS = Math.max(0, (finiteOrNull(elapsedMs) ?? 0) / 1000);
  const minS = Math.max(0, elapsedS - ROLLING_WINDOW_S);
  return { minS, maxS: minS + ROLLING_WINDOW_S };
}

/**
 * The visible x-range of the plot in seconds (LIVE-02).
 *   - `10min`: the 10-minute window around now with 30 s of the past for
 *     orientation — now sits 30 s inside the left edge and the next 9:30 of
 *     the plan fill the plot to the right (operator report 2026-12-20: bitte
 *     rendere noch 30 Sekunden der Vergangenheit). The span is always
 *     min(10 min, workout) wide and the left edge clamps at 0:00 at the
 *     workout start (the window then stays at 0:00 … 10:00 for the first
 *     30 s and slides on without a jump). It is not clamped to the plan end,
 *     so the scale keeps its span through the last minutes of the ride
 *     instead of rescaling on every poll.
 *   - `whole`: 0:00 to the plan's end (or now, if the ride ran past it).
 */
export function liveGraphRange(time: {
  readonly mode: GraphWindowMode;
  readonly elapsedMs: number;
  readonly totalMs: number;
}): GraphTimeRange {
  const totalS = Math.max(1, (finiteOrNull(time.totalMs) ?? 0) / 1000);
  const elapsedS = Math.max(0, (finiteOrNull(time.elapsedMs) ?? 0) / 1000);
  if (time.mode === "10min") {
    const minS = Math.max(0, elapsedS - TEN_MIN_LOOKBACK_S);
    return { minS, maxS: minS + rollingWindowS(time.totalMs) };
  }
  return { minS: 0, maxS: Math.max(totalS, elapsedS) };
}

/**
 * Where the current position stands on the visible x range, in percent of the
 * plot width (0 … 100); null when the elapsed time lies outside the range.
 */
export function playheadPercent(
  elapsedMs: number | null | undefined,
  range: GraphTimeRange
): number | null {
  const elapsed = finiteOrNull(elapsedMs);
  if (elapsed === null) return null;
  if (!(range.maxS > range.minS)) return null;
  const elapsedS = elapsed / 1000;
  if (elapsedS < range.minS || elapsedS > range.maxS) return null;
  return ((elapsedS - range.minS) / (range.maxS - range.minS)) * 100;
}

/**
 * Where a playhead marker sits vertically on its axis, in percent of the plot
 * height (ISSUE-275): 0 % at the axis minimum's bottom, 100 % at the maximum,
 * clamped outside the axis; null when the value or the axis is unusable.
 */
export function markerPercent(
  value: number | null | undefined,
  axis: PlotRange | readonly [number | null, number | null] | null | undefined
): number | null {
  const v = finiteOrNull(value);
  if (v === null || axis === null || axis === undefined) return null;
  const min = finiteOrNull(axis[0] ?? null);
  const max = finiteOrNull(axis[1] ?? null);
  if (min === null || max === null || !(max > min)) return null;
  const percent = (1 - (v - min) / (max - min)) * 100;
  return Math.min(100, Math.max(0, percent));
}

/** A percentage value as a CSS string: rounded to two decimals, no trailing zeros. */
function percentText(percent: number): string {
  return `${Math.round(percent * 100) / 100}%`;
}

/** The scene the plot renders: options, aligned data and the range that produced them. */
export interface LiveGraphScene {
  readonly options: PlotOptions;
  readonly data: PlotData;
  readonly range: GraphTimeRange;
  readonly runCount: number;
  /**
   * The resolved y-axis ranges of the scene (ISSUE-275, ISSUE-466): the power
   * axis is `[0, max(1.25 × visible peak, 400) rounded to 50]` and the
   * heart-rate axis style-guide §21's fixed 60–200 bpm — the drawn scales and
   * the playhead markers both read these, never uPlot's own auto range.
   */
  readonly axisRanges: AxisRanges;
}

/** The two y-axis ranges of a graph scene (left power, right heart rate). */
export interface AxisRanges {
  readonly power: PlotRange;
  readonly hr: PlotRange;
}

/**
 * Build the uPlot options and aligned data of the live graph.
 *
 * Data columns follow the series order: x, one column per zone run (the
 * plan fill), actual power (solid), heart rate (solid), stale power (dashed)
 * and stale heart rate (dashed). The series geometry comes from
 * `buildLiveSeries` (ISSUE-274): every column shares the common x list — the
 * range bounds, the plan's block boundaries (+1 ms), both channels' samples,
 * the stale endpoints and now — so the traces are continuous wherever fresh
 * data exists and dashed only where a source went stale.
 *
 * `height` is the plot's canvas height: the wide live screen hands the measured
 * height of its plot box (filling the window, 2026-12-19); RIDE_GRAPH_HEIGHT is
 * the default (340 px).
 */
export function liveGraphScene(
  input: LiveGraphInput,
  width: number,
  height: number = RIDE_GRAPH_HEIGHT
): LiveGraphScene {
  const segments = input.plan.filter((segment) => segment.tEndMs > segment.tStartMs);
  const runs = planRuns(segments);
  const range =
    input.freeRide === true
      ? freeRideRange(input.elapsedMs)
      : liveGraphRange({
          mode: input.mode,
          elapsedMs: input.elapsedMs,
          totalMs: input.totalMs
        });
  const { minS, maxS } = range;
  const minMs = Math.round(minS * 1000);
  const maxMs = Math.round(maxS * 1000);

  const planGrid: number[] = [];
  const addBoundary = (milliseconds: number): void => {
    if (!Number.isFinite(milliseconds)) return;
    const value = Math.round(milliseconds);
    if (value >= minMs && value <= maxMs) planGrid.push(value);
  };
  for (const segment of segments) {
    addBoundary(segment.tStartMs);
    addBoundary(segment.tEndMs);
    addBoundary(segment.tStartMs + STEP_EPSILON_MS);
    addBoundary(segment.tEndMs + STEP_EPSILON_MS);
  }

  const series = buildLiveSeries({
    samples: input.samples,
    range,
    nowMs: input.elapsedMs,
    extraGridMs: planGrid
  });
  const xs = series.xs;
  const xsMs = series.xsMs;

  // First match wins: at a shared boundary time the previous block still holds
  // (the step's top plateau); the next block takes over at boundary + 1 ms.
  // A ramp's top edge runs linearly from `fromW` to `toW` between its block
  // start and end (the same linear rule as the runtime's `momentary_target`);
  // a steady block (or a segment without endpoints) stays flat at `targetW`.
  const runValueAt = (run: PlanRun, xMs: number): number | null => {
    if (xMs < run.tStartMs || xMs > run.tEndMs) return null;
    for (const segment of run.segments) {
      if (xMs >= segment.tStartMs && xMs <= segment.tEndMs) {
        const fromW = segment.fromW ?? segment.targetW;
        const toW = segment.toW ?? segment.targetW;
        const span = segment.tEndMs - segment.tStartMs;
        if (fromW === toW || span <= 0) return segment.targetW;
        return fromW + ((toW - fromW) * (xMs - segment.tStartMs)) / span;
      }
    }
    return null;
  };

  const columns: Array<Array<number | null>> = [];
  for (const run of runs) columns.push(xsMs.map((xMs) => runValueAt(run, xMs)));
  columns.push(series.power);
  columns.push(series.heartRate);
  columns.push(series.powerStale);
  columns.push(series.heartRateStale);

  const data = [xs, ...columns] as PlotData;

  const theme = plotTheme();
  const plotSeries: PlotSeries[] = [{}];
  for (const run of runs) {
    plotSeries.push({
      label: run.zone.toUpperCase(),
      scale: "power",
      stroke: "transparent",
      width: 0,
      fill: zoneFillColour(run.zone),
      points: { show: false }
    });
  }
  plotSeries.push({
    label: t("screens.summary.graph.powerAxis"),
    scale: "power",
    stroke: theme.power,
    width: 2,
    points: { show: false }
  });
  plotSeries.push({
    label: t("screens.summary.graph.heartRateAxis"),
    scale: "hr",
    stroke: theme.heartRate,
    width: 1.5,
    points: { show: false }
  });
  // The stale continuation is the same series colour and width, dashed 4-4
  // (style-guide §10; `series.target` keeps 6-4 and is never recycled).
  plotSeries.push({
    scale: "power",
    stroke: theme.power,
    width: 2,
    dash: [4, 4],
    points: { show: false }
  });
  plotSeries.push({
    scale: "hr",
    stroke: theme.heartRate,
    width: 1.5,
    dash: [4, 4],
    points: { show: false }
  });

  const scales: PlotScales = {
    x: { time: false, range: [minS, maxS] },
    power: { range: [series.powerAxis[0], series.powerAxis[1]] },
    hr: { range: [series.hrAxis[0], series.hrAxis[1]] }
  };

  const axes: PlotAxis[] = [
    {
      scale: "x",
      side: 2,
      stroke: theme.text,
      font: PLOT_AXIS_FONT,
      labelFont: PLOT_AXIS_FONT,
      grid: { show: false },
      ticks: { show: true, stroke: theme.axis, width: 1 },
      border: { show: true, stroke: theme.axis },
      splits: (_self, _axisIdx, scaleMin, scaleMax) => liveTimeAxisSplits(scaleMin, scaleMax),
      values: (_self, splits) => splits.map((value) => formatDuration(value * 1000))
    },
    {
      scale: "power",
      side: 3,
      stroke: theme.text,
      font: PLOT_AXIS_FONT,
      labelFont: PLOT_AXIS_FONT,
      label: t("screens.workout.wide.axisUnit"),
      labelSize: 16,
      grid: { show: true, stroke: theme.grid, width: 1 },
      ticks: { show: true, stroke: theme.axis, width: 1 },
      border: { show: true, stroke: theme.axis }
    },
    {
      scale: "hr",
      side: 1,
      stroke: theme.text,
      font: PLOT_AXIS_FONT,
      labelFont: PLOT_AXIS_FONT,
      label: t("screens.summary.graph.heartRateAxis"),
      labelSize: 16,
      grid: { show: false },
      ticks: { show: true, stroke: theme.axis, width: 1 },
      border: { show: true, stroke: theme.axis },
      incrs: [...HR_AXIS_INCRS]
    }
  ];

  const options: PlotOptions = {
    width: Math.max(1, Math.floor(width)),
    height: Math.max(1, Math.floor(height)),
    // Top inset for the heart-rate trace at the axis ceiling, right gutter for
    // the rotated `Heart rate (bpm)` title (one constant shared with detail).
    padding: [...RIDE_GRAPH_PADDING],
    legend: { show: false },
    cursor: { show: false },
    scales,
    axes,
    series: plotSeries
  };

  return {
    options,
    data,
    range,
    runCount: runs.length,
    axisRanges: {
      power: [series.powerAxis[0], series.powerAxis[1]],
      hr: [series.hrAxis[0], series.hrAxis[1]]
    }
  };
}

/** The two faces of <sb-ride-graph>: L03 live and the finished ride's detail graph. */
export type RideGraphVariant = "live" | "detail";

/**
 * The summary graph's whole-ride x-range (UI-21): 0:00 to the recorded
 * duration; the last point's time wins when it runs past the duration. Never
 * shorter than one second so uPlot has a positive span.
 */
export function summaryGraphRange(
  samples: readonly LiveSample[],
  totalMs: number | null | undefined
): GraphTimeRange {
  let lastMs = 0;
  for (const sample of samples) {
    const tMs = finiteOrNull(sample.tMs);
    if (tMs !== null && tMs > lastMs) lastMs = tMs;
  }
  const durationMs = Math.max(0, finiteOrNull(totalMs) ?? 0, lastMs);
  return { minS: 0, maxS: Math.max(1, durationMs / 1000) };
}

/** The inputs of the summary graph: the decimated points of SummaryDto.graph. */
export interface SummaryGraphInput {
  readonly samples: readonly LiveSample[];
  readonly totalMs: number;
}

/**
 * Build the uPlot options and aligned data of the L11 Ride details graph
 * (UI-27, DATA-04): the whole-ride two-axis scene at 1152 x 520 with the
 * hover cursor enabled (options.cursor.show = true). The cursor is the one
 * interaction the frame draws on the chart; no legend, no plan fill, no third
 * axis and no cadence series exist.
 */
export function detailGraphScene(input: SummaryGraphInput, width: number): LiveGraphScene {
  return wholeRideGraphScene(input, width, DETAIL_GRAPH_HEIGHT, true);
}

function wholeRideGraphScene(
  input: SummaryGraphInput,
  width: number,
  height: number,
  cursor: boolean
): LiveGraphScene {
  const range = summaryGraphRange(input.samples, input.totalMs);
  const maxMs = Math.round(range.maxS * 1000);

  const sampleAt = new Map<number, LiveSample>();
  for (const sample of input.samples) {
    const tMs = finiteOrNull(sample.tMs);
    if (tMs === null) continue;
    const rounded = Math.round(tMs);
    if (rounded < 0 || rounded > maxMs) continue;
    sampleAt.set(rounded, sample);
  }
  const xsMs = [...sampleAt.keys()].sort((a, b) => a - b);
  const xs = xsMs.map((milliseconds) => milliseconds / 1000);

  const rawPower = xsMs.map((xMs) => finiteOrNull(sampleAt.get(xMs)?.powerW));
  const rawHeartRate = xsMs.map((xMs) => finiteOrNull(sampleAt.get(xMs)?.heartRateBpm));
  const power = rawPower.some((value) => value !== null);
  const heartRate = rawHeartRate.some((value) => value !== null);

  const columns: Array<Array<number | null>> = [];
  if (power) columns.push(fillRideGaps(xsMs, rawPower));
  if (heartRate) columns.push(fillRideGaps(xsMs, rawHeartRate));
  const data = [xs, ...columns] as PlotData;

  const theme = plotTheme();
  const series: PlotSeries[] = [{}];
  if (power) {
    series.push({
      label: t("screens.summary.graph.powerAxis"),
      scale: "power",
      stroke: theme.power,
      width: 2,
      points: { show: false }
    });
  }
  if (heartRate) {
    series.push({
      label: t("screens.summary.graph.heartRateAxis"),
      scale: "hr",
      stroke: theme.heartRate,
      width: 1.5,
      points: { show: false }
    });
  }

  const scales: PlotScales = { x: { time: false, range: [range.minS, range.maxS] } };
  const hrRange: PlotRange = hrAxisRange();
  if (power) scales.power = { range: [0, null] };
  if (heartRate) scales.hr = { range: hrRange };

  const axes: PlotAxis[] = [
    {
      scale: "x",
      side: 2,
      stroke: theme.text,
      font: PLOT_AXIS_FONT,
      labelFont: PLOT_AXIS_FONT,
      grid: { show: false },
      ticks: { show: true, stroke: theme.axis, width: 1 },
      border: { show: true, stroke: theme.axis },
      splits: (_self, _axisIdx, scaleMin, scaleMax) => timeAxisSplits(scaleMin, scaleMax),
      values: (_self, splits) => splits.map((value) => formatDuration(value * 1000))
    }
  ];
  if (power) {
    axes.push({
      scale: "power",
      side: 3,
      stroke: theme.text,
      font: PLOT_AXIS_FONT,
      labelFont: PLOT_AXIS_FONT,
      label: t("screens.summary.graph.powerAxis"),
      labelSize: 16,
      grid: { show: true, stroke: theme.grid, width: 1 },
      ticks: { show: true, stroke: theme.axis, width: 1 },
      border: { show: true, stroke: theme.axis }
    });
  }
  if (heartRate) {
    axes.push({
      scale: "hr",
      side: 1,
      stroke: theme.text,
      font: PLOT_AXIS_FONT,
      labelFont: PLOT_AXIS_FONT,
      label: t("screens.summary.graph.heartRateAxis"),
      labelSize: 16,
      grid: { show: false },
      ticks: { show: true, stroke: theme.axis, width: 1 },
      border: { show: true, stroke: theme.axis },
      incrs: [...HR_AXIS_INCRS]
    });
  }

  const options: PlotOptions = {
    width: Math.max(1, Math.floor(width)),
    height,
    // The same top inset and right gutter as the live graph.
    padding: [...RIDE_GRAPH_PADDING],
    legend: { show: false },
    cursor: { show: cursor },
    scales,
    axes,
    series
  };

  return {
    options,
    data,
    range,
    runCount: 0,
    axisRanges: { power: [0, null], hr: hrRange }
  };
}

/** A nullable number prop from a JS value or an attribute string; unusable values become null. */
function toNullableNumber(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined || input === "") return null;
  const next = typeof input === "number" ? input : Number(String(input).trim());
  return Number.isFinite(next) ? next : null;
}

/** A stable signature of the series structure: a change rebuilds the plot. */
function seriesSignature(segments: readonly PlanSegment[]): string {
  return segments
    .map(
      (segment) =>
        `${segment.zone}:${segment.targetW}:${segment.fromW ?? ""}:${segment.toW ?? ""}:${segment.tStartMs}:${segment.tEndMs}`
    )
    .join("|");
}

const RAIL_STATES: readonly RailState[] = ["empty", "recoverable", "actionable", "queued", "resolved"];

function normaliseRailState(value: string | null | undefined): RailState {
  const next = String(value ?? "").trim().toLowerCase();
  return (RAIL_STATES as readonly string[]).includes(next) ? (next as RailState) : "empty";
}

function normaliseMode(value: string | null | undefined): GraphWindowMode {
  return String(value ?? "").trim().toLowerCase() === "10min" ? "10min" : "whole";
}

function normaliseVariant(value: string | null | undefined): RideGraphVariant {
  const word = String(value ?? "").trim().toLowerCase();
  if (word === "detail") return "detail";
  return "live";
}

/** The summary graph's series structure (power / heart rate present): a change rebuilds the plot. */
function summarySeriesSignature(samples: readonly LiveSample[]): string {
  const power = samples.some((sample) => finiteOrNull(sample.powerW) !== null);
  const heartRate = samples.some((sample) => finiteOrNull(sample.heartRateBpm) !== null);
  return `summary:${power ? "p" : ""}${heartRate ? "h" : ""}`;
}

interface RideGraphParts {
  readonly band: HTMLDivElement;
  readonly rail: HTMLDivElement;
  readonly switchHost: HTMLDivElement;
  readonly btn10: HTMLButtonElement;
  readonly btnWhole: HTMLButtonElement;
  readonly plot: HTMLDivElement;
}

/** The aligned data columns of a plot, as plain numeric arrays for comparison. */
export type PlottedColumns = ReadonlyArray<ReadonlyArray<number | null>>;

/** True when two aligned data bodies carry the same numbers column for column. */
export function samePlotData(left: PlottedColumns | null, right: PlotData): boolean {
  const columns = right as unknown as PlottedColumns;
  if (left === null || left.length !== columns.length) return false;
  for (let column = 0; column < columns.length; column += 1) {
    const previous = left[column] as ReadonlyArray<number | null>;
    const next = columns[column] as ReadonlyArray<number | null>;
    if (previous.length !== next.length) return false;
    for (let row = 0; row < next.length; row += 1) {
      if (previous[row] !== next[row]) return false;
    }
  }
  return true;
}

export class RideGraph extends SbElement {
  static observedAttributes = ["mode", "rail-state", "variant", "free"];
  static override booleanAttributes = ["free"];

  #mode: GraphWindowMode = "whole";
  #railState: RailState = "empty";
  #variant: RideGraphVariant = "live";
  #free = false;
  #appliedVariant: RideGraphVariant | null = null;
  #samples: readonly LiveSample[] = [];
  #plan: readonly PlanSegment[] = [];
  #elapsedMs = 0;
  #totalMs = 0;
  #powerW: number | null = null;
  #heartRateBpm: number | null = null;
  #powerStale = false;
  #heartRateStale = false;
  #axisRanges: AxisRanges = { power: [0, null], hr: [0, null] };
  #parts: RideGraphParts | null = null;
  #plot: PlotHandle | null = null;
  #plotResize: ResizeObserver | null = null;
  #signature: string | null = null;
  #range: GraphTimeRange = { minS: 0, maxS: 1 };
  #plotHeight = RIDE_GRAPH_HEIGHT;
  #playhead: HTMLDivElement | null = null;
  #playheadHost: HTMLElement | null = null;
  #observedSize = "";
  // The size and data the current plot was last given, so an unchanged poll
  // tick neither reallocates the canvases nor redraws an identical frame.
  #plotSize = "";
  #plotData: PlottedColumns | null = null;

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
  }

  /**
   * Which graph the element draws: `live` (L03, default) or `detail` (the
   * finished ride's graph): the detail face has no reserved notice rail, no
   * window switch and no plan fill — the whole ride from 0:00, power and heart
   * rate only, with the hover cursor enabled.
   */
  get variant(): RideGraphVariant {
    return this.#variant;
  }

  set variant(value: string) {
    const next = normaliseVariant(value);
    if (next === this.#variant) return;
    this.#variant = next;
    this.reflectString("variant", next);
    this.requestRender();
  }

  /**
   * True on a free ride (WKT-26, operator decision 2026-12-20): the live
   * graph draws the ridden watts only — no plan fill (the screen passes no
   * plan), no window switch, the playhead runs from 0:00 with the ride time
   * and the rolling 10-minute window ends at the ride time (`freeRideRange`).
   * The element stays stateless.
   */
  get free(): boolean {
    return this.#free;
  }

  set free(value: boolean) {
    const next = value === true;
    if (next === this.#free) return;
    this.#free = next;
    this.reflectBoolean("free", next);
    this.requestRender();
  }

  /** The chart's window: the 10-minute rolling window or the whole ride. */
  get mode(): GraphWindowMode {
    return this.#mode;
  }

  set mode(value: string) {
    const next = normaliseMode(value);
    if (next === this.#mode) return;
    this.#mode = next;
    this.reflectString("mode", next);
    this.requestRender();
  }

  /** Which of the reserved rail's states the band shows (class-level evidence). */
  get railState(): RailState {
    return this.#railState;
  }

  set railState(value: string) {
    const next = normaliseRailState(value);
    if (next === this.#railState) return;
    this.#railState = next;
    this.reflectString("rail-state", next);
    this.requestRender();
  }

  /** The 1 Hz live samples of the visible traces (power, heart rate only). */
  get samples(): readonly LiveSample[] {
    return this.#samples;
  }

  set samples(value: readonly LiveSample[] | null) {
    const next = Array.isArray(value) ? value : [];
    if (next === this.#samples) return;
    this.#samples = next;
    this.requestRender();
  }

  /** The plan blocks as segments (see `planSegments`). */
  get plan(): readonly PlanSegment[] {
    return this.#plan;
  }

  set plan(value: readonly PlanSegment[] | null) {
    const next = Array.isArray(value) ? value : [];
    if (next === this.#plan) return;
    this.#plan = next;
    this.requestRender();
  }

  get elapsedMs(): number {
    return this.#elapsedMs;
  }

  set elapsedMs(input: number | string) {
    const next = typeof input === "number" ? input : Number(String(input).trim());
    if (!Number.isFinite(next) || next === this.#elapsedMs) return;
    this.#elapsedMs = next;
    this.requestRender();
  }

  get totalMs(): number {
    return this.#totalMs;
  }

  set totalMs(input: number | string) {
    const next = typeof input === "number" ? input : Number(String(input).trim());
    if (!Number.isFinite(next) || next === this.#totalMs) return;
    this.#totalMs = next;
    this.requestRender();
  }

  /** The current power in watts for the playhead marker (null hides it, ISSUE-275). */
  get powerW(): number | null {
    return this.#powerW;
  }

  set powerW(input: number | string | null | undefined) {
    const next = toNullableNumber(input);
    if (next === this.#powerW) return;
    this.#powerW = next;
    this.requestRender();
  }

  /** The current heart rate in bpm for the playhead marker (null hides it, ISSUE-275). */
  get heartRateBpm(): number | null {
    return this.#heartRateBpm;
  }

  set heartRateBpm(input: number | string | null | undefined) {
    const next = toNullableNumber(input);
    if (next === this.#heartRateBpm) return;
    this.#heartRateBpm = next;
    this.requestRender();
  }

  /** Whether power is stale: its playhead marker is drawn hollow (ISSUE-275). */
  get powerStale(): boolean {
    return this.#powerStale;
  }

  set powerStale(value: boolean) {
    const next = value === true;
    if (next === this.#powerStale) return;
    this.#powerStale = next;
    this.requestRender();
  }

  /** Whether heart rate is stale: its playhead marker is drawn hollow (ISSUE-275). */
  get heartRateStale(): boolean {
    return this.#heartRateStale;
  }

  set heartRateStale(value: boolean) {
    const next = value === true;
    if (next === this.#heartRateStale) return;
    this.#heartRateStale = next;
    this.requestRender();
  }

  /**
   * The reserved notice rail (§9.6, NTC-02): the chart's 56 px top band. The
   * screen fills it — notice row, queue count, Pause/Sim slots — and render()
   * never clears it. The band exists in every state.
   */
  get railSlot(): HTMLElement {
    return this.ensureParts().rail;
  }

  /** The plot target (tests and the resize observer read its box). */
  get plotSlot(): HTMLElement {
    return this.ensureParts().plot;
  }

  protected render(): void {
    if (!this.classList.contains("sb-ride-graph")) this.classList.add("sb-ride-graph");
    const detail = this.#variant === "detail";
    const free = !detail && this.#free;
    setAttributeIfChanged(this, "data-variant", this.#variant);
    const parts = this.ensureParts();

    this.#applyVariantChrome(detail, free, parts);
    this.#applyVariantChildren(detail, parts);

    setAttributeIfChanged(
      parts.plot,
      "aria-label",
      detail ? t("screens.summary.graph.label") : t("screens.workout.wide.chartLabel")
    );

    const size = this.#measurePlot(parts, detail);
    const scene = this.#buildScene(detail, free, size.width, size.height);
    // The visible x-range and both y-ranges move with every poll (the window
    // slides with now, the power ceiling follows the visible peak), so every
    // scale reads the element's current range on each redraw instead of
    // freezing the range of the creation call (ISSUE-466). uPlot normalises a
    // plain [min, max] array into a constant function once, at plot creation,
    // so the arrays a scene carries are never what the running plot sees.
    this.#range = scene.range;
    this.#axisRanges = scene.axisRanges;
    this.#bindPlotRanges(scene.options);
    const signature = this.#graphSignature(detail, free);
    this.#updatePlot(parts, scene, signature, size.width, detail);
  }

  /** The variant's chrome attributes and the window switch (or their absence). */
  #applyVariantChrome(detail: boolean, free: boolean, parts: RideGraphParts): void {
    if (detail) {
      removeAttributeIfPresent(this, "data-rail");
      removeAttributeIfPresent(this, "data-mode");
      removeAttributeIfPresent(this, "data-window");
      return;
    }
    // The selector's two windows are the rolling 10 minutes and the full
    // workout (`Full workout`, never a duration — operator report
    // 2026-12-20); a workout inside the rolling window has no switch at all.
    // A free ride has no plan length: its graph is always the rolling
    // 10-minute window ending at the ride time, with no switch (WKT-26).
    const windows = liveGraphWindowOptions(this.#totalMs);
    const canWindow = !free && windows.canWindow;
    const mode: GraphWindowMode = canWindow ? this.#mode : "whole";
    setAttributeIfChanged(this, "data-rail", this.#railState);
    setAttributeIfChanged(this, "data-mode", free ? "free" : mode);
    setAttributeIfChanged(this, "data-window", canWindow ? "on" : "off");
    this.#writeWindowSwitch(parts, windows, canWindow, mode);
  }

  /** Push the window switch's labels, visibility and pressed state. */
  #writeWindowSwitch(
    parts: RideGraphParts,
    windows: LiveWindowOptions,
    canWindow: boolean,
    mode: GraphWindowMode
  ): void {
    // Write-on-change: the ride screen polls at 10 Hz, and rewriting the
    // switch buttons' textContent/attributes on every poll replaced their
    // text nodes ten times a second — a click whose press and release fell
    // on two sides of a poll lost its target (operator report 2026-12-20:
    // the switch answered only about every tenth press). A render pass now
    // touches the DOM only when a value actually changed.
    setTextIfChanged(parts.btn10, windows.rollingLabel);
    setTextIfChanged(parts.btnWhole, windows.wholeLabel);
    setHiddenIfChanged(parts.btn10, !canWindow);
    setHiddenIfChanged(parts.btnWhole, !canWindow);
    setHiddenIfChanged(parts.switchHost, !canWindow);

    const tenActive = mode === "10min";
    setAttributeIfChanged(parts.btn10, "aria-pressed", tenActive ? "true" : "false");
    setAttributeIfChanged(parts.btnWhole, "aria-pressed", tenActive ? "false" : "true");
    setClassIfChanged(parts.btn10, "sb-ride-graph__window-button-active", tenActive);
    setClassIfChanged(parts.btnWhole, "sb-ride-graph__window-button-active", !tenActive);

    setAttributeIfChanged(parts.switchHost, "aria-label", t("screens.workout.wide.window"));
    setAttributeIfChanged(parts.rail, "aria-label", t("screens.workout.wide.railLabel"));
  }

  /** Swap the element's children when the variant changed. */
  #applyVariantChildren(detail: boolean, parts: RideGraphParts): void {
    // The ride-details graph has no reserved notice rail and no window switch:
    // the plot is the only region of the element (the rail band is for the
    // laptop ride, NTC-02).
    if (this.#appliedVariant === this.#variant) return;
    this.#appliedVariant = this.#variant;
    this.disposePlot();
    if (detail) this.replaceChildren(parts.plot);
    else this.replaceChildren(parts.band, parts.plot);
  }

  /** Measure the plot box and remember the height and observed size. */
  #measurePlot(
    parts: RideGraphParts,
    detail: boolean
  ): { readonly width: number; readonly height: number } {
    const width =
      parts.plot.clientWidth > 0 ? Math.floor(parts.plot.clientWidth) : RIDE_GRAPH_FALLBACK_WIDTH;
    // The live variant fills the height of its box (the wide L03 screen fills
    // the window, 2026-12-19); RIDE_GRAPH_HEIGHT is its floor and the
    // happy-dom fallback. The detail graph keeps its fixed height.
    const measuredHeight = Math.floor(parts.plot.clientHeight);
    const height = detail
      ? DETAIL_GRAPH_HEIGHT
      : Math.max(RIDE_GRAPH_HEIGHT, measuredHeight > 0 ? measuredHeight : RIDE_GRAPH_HEIGHT);
    this.#plotHeight = height;
    this.#observedSize = `${width}x${parts.plot.clientHeight}`;
    return { width, height };
  }

  /** Build the scene the current variant and measured box ask for. */
  #buildScene(
    detail: boolean,
    free: boolean,
    width: number,
    height: number
  ): LiveGraphScene {
    if (detail) return detailGraphScene({ samples: this.#samples, totalMs: this.#totalMs }, width);
    const windows = liveGraphWindowOptions(this.#totalMs);
    const canWindow = !free && windows.canWindow;
    const mode: GraphWindowMode = canWindow ? this.#mode : "whole";
    return liveGraphScene(
      {
        mode,
        freeRide: free,
        samples: this.#samples,
        plan: free ? [] : this.#plan,
        elapsedMs: this.#elapsedMs,
        totalMs: this.#totalMs
      },
      width,
      height
    );
  }

  /** Point the x and both y scales at the element's live ranges. */
  #bindPlotRanges(options: PlotOptions): void {
    if (options.scales === undefined) return;
    if (options.scales.x !== undefined) {
      options.scales.x.range = () => [this.#range.minS, this.#range.maxS];
    }
    this.bindAxisRange(options.scales.power, "power");
    this.bindAxisRange(options.scales.hr, "hr");
  }

  /** The data signature the plot was last built for. */
  #graphSignature(detail: boolean, free: boolean): string {
    if (detail) return `detail:${summarySeriesSignature(this.#samples)}`;
    if (free) return "free";
    return seriesSignature(this.#plan);
  }

  /** Create, resize or update the uPlot plot for the freshly built scene. */
  #updatePlot(
    parts: RideGraphParts,
    scene: LiveGraphScene,
    signature: string,
    width: number,
    detail: boolean
  ): void {
    // A whole-ride graph with no trace yet has nothing to draw: no plot exists
    // until the first sample arrives (the screen attaches the chart only when
    // the graph carries a trace at all).
    if (detail && signature === "detail:summary:") {
      this.disposePlot();
      return;
    }
    const plotWidth = scene.options.width ?? width;
    const sizeKey = `${plotWidth}x${this.#plotHeight}`;
    if (this.#plot === null || signature !== this.#signature) {
      this.#createPlotFor(parts, scene, signature, sizeKey);
      return;
    }
    // An unchanged poll tick writes nothing: setSize would reallocate the
    // canvases and setData would redraw an identical frame ten times a second.
    if (this.#plotSize !== sizeKey) {
      this.#plot.setSize(plotWidth, this.#plotHeight);
      this.#plotSize = sizeKey;
    }
    if (!samePlotData(this.#plotData, scene.data)) {
      this.#plot.setData(scene.data);
      this.#plotData = scene.data as unknown as PlottedColumns;
    }
    this.syncPlayhead(scene.range);
  }

  /** Replace the plot with a new one for the given scene and signature. */
  #createPlotFor(
    parts: RideGraphParts,
    scene: LiveGraphScene,
    signature: string,
    sizeKey: string
  ): void {
    this.disposePlot();
    this.#plot = createPlot(parts.plot, scene.options, scene.data);
    this.#signature = signature;
    this.#plotSize = sizeKey;
    this.#plotData = scene.data as unknown as PlottedColumns;
    this.observeResize(parts.plot);
    this.syncPlayhead(scene.range);
  }

  /**
   * Re-point a y scale at the element's current axis range (ISSUE-466). A plain
   * array range is frozen by uPlot once, at plot creation; a function is asked
   * on every rescale, so trace, ticks and playhead marker share one live
   * scale. A scale with an open bound (the detail graph's auto power maximum)
   * keeps uPlot's own auto range and is left untouched.
   */
  private bindAxisRange(scale: PlotScale | undefined, kind: "power" | "hr"): void {
    const range = this.#axisRanges[kind];
    if (scale === undefined) return;
    if (typeof range[0] !== "number" || typeof range[1] !== "number") return;
    scale.range = () => this.#axisRanges[kind];
  }

  /**
   * The playhead of the live graph: a bare 2 px line at the current elapsed
   * time, mounted inside uPlot's own plot box (`.u-over`, positioned
   * absolutely over the plot area) — no knob at its top (operator report
   * 2026-12-20). The node is reused across polls and only its left edge moves.
   * Outside the visible range — or in a whole-ride variant — there is no
   * marker and no DOM node.
   *
   * The two round value markers of ISSUE-275 ride on the same line and in the
   * same sync run (`syncPlayheadMarkers`): current power on the left axis,
   * current heart rate on the right axis, hollow while that source is stale,
   * hidden without a value. No line, no marker.
   */
  private syncPlayhead(range: GraphTimeRange): void {
    const plot = this.#parts?.plot ?? null;
    const percent =
      this.#variant === "live" ? playheadPercent(this.#elapsedMs, range) : null;
    if (percent === null) {
      this.#removePlayhead();
      removeAttributeIfPresent(this, "data-playhead");
      return;
    }
    const clamped = Math.min(100, Math.max(0, percent));
    setAttributeIfChanged(this, "data-playhead", String(Math.round(clamped)));
    const over = plot === null ? null : plot.querySelector<HTMLElement>(".u-over");
    if (over === null) {
      // The driver mounted no plot box (happy-dom's inert plot): no node.
      this.#removePlayhead();
      return;
    }
    const existing = over.querySelector<HTMLDivElement>(".sb-ride-graph__playhead");
    let playhead = existing;
    if (playhead === null) {
      playhead = document.createElement("div");
      playhead.className = "sb-ride-graph__playhead";
      playhead.setAttribute("aria-hidden", "true");
      over.append(playhead);
    }
    this.#playhead = playhead;
    this.#playheadHost = over;
    const left = `${clamped}%`;
    if (playhead.style.getPropertyValue("left") !== left) {
      playhead.style.setProperty("left", left);
    }
    this.syncPlayheadMarkers(over, left);
  }

  /** Place (or drop) the two value markers on the playhead line (ISSUE-275). */
  private syncPlayheadMarkers(over: HTMLElement, left: string): void {
    this.#syncMarker(over, "power", this.#powerW, this.#axisRanges.power, this.#powerStale, left);
    this.#syncMarker(
      over,
      "hr",
      this.#heartRateBpm,
      this.#axisRanges.hr,
      this.#heartRateStale,
      left
    );
  }

  #syncMarker(
    over: HTMLElement,
    kind: "power" | "hr",
    value: number | null,
    axis: PlotRange,
    stale: boolean,
    left: string
  ): void {
    const top = markerPercent(value, axis);
    const existing = over.querySelector<HTMLElement>(
      `.sb-ride-graph__marker[data-marker="${kind}"]`
    );
    if (top === null) {
      existing?.remove();
      return;
    }
    let marker = existing;
    if (marker === null) {
      marker = document.createElement("span");
      marker.className = "sb-ride-graph__marker";
      marker.setAttribute("data-marker", kind);
      marker.setAttribute("aria-hidden", "true");
      over.append(marker);
    }
    setAttributeIfChanged(marker, "data-stale", stale ? "true" : "false");
    const topValue = percentText(top);
    if (marker.style.getPropertyValue("left") !== left) {
      marker.style.setProperty("left", left);
    }
    if (marker.style.getPropertyValue("top") !== topValue) {
      marker.style.setProperty("top", topValue);
    }
  }

  /** Drop the mounted playhead line and its value markers, if any. */
  #removePlayhead(): void {
    if (this.#playheadHost !== null) {
      for (const marker of this.#playheadHost.querySelectorAll(".sb-ride-graph__marker")) {
        marker.remove();
      }
      this.#playheadHost = null;
    }
    if (this.#playhead !== null) {
      this.#playhead.remove();
      this.#playhead = null;
    }
  }

  disconnectedCallback(): void {
    this.disposePlot();
  }

  private observeResize(target: HTMLElement): void {
    if (typeof ResizeObserver === "undefined") return;
    this.#plotResize = new ResizeObserver(() => {
      const width = Math.floor(target.clientWidth);
      const height = Math.floor(target.clientHeight);
      if (width <= 0) return;
      const size = `${width}x${height}`;
      if (size === this.#observedSize) return;
      // The canvas height follows the plot box (the wide screen fills the
      // window), so a resize re-renders with the new width and height.
      this.requestRender();
    });
    this.#plotResize.observe(target);
  }

  private disposePlot(): void {
    if (this.#plotResize !== null) {
      this.#plotResize.disconnect();
      this.#plotResize = null;
    }
    if (this.#plot !== null) {
      this.#plot.destroy();
      this.#plot = null;
    }
    this.#removePlayhead();
    this.#observedSize = "";
    this.#signature = null;
    this.#plotSize = "";
    this.#plotData = null;
  }

  private ensureParts(): RideGraphParts {
    if (this.#parts !== null) return this.#parts;

    const band = document.createElement("div");
    band.className = "sb-ride-graph__band";

    const rail = document.createElement("div");
    rail.className = "sb-ride-graph__rail";

    const switchHost = document.createElement("div");
    switchHost.className = "sb-ride-graph__window";
    switchHost.setAttribute("role", "group");

    const btn10 = document.createElement("button");
    btn10.type = "button";
    btn10.className = "sb-ride-graph__window-button";
    btn10.setAttribute("data-mode", "10min");

    const btnWhole = document.createElement("button");
    btnWhole.type = "button";
    btnWhole.className = "sb-ride-graph__window-button";
    btnWhole.setAttribute("data-mode", "whole");

    switchHost.append(btn10, btnWhole);
    band.append(rail, switchHost);

    const plot = document.createElement("div");
    plot.className = "sb-ride-graph__plot";

    this.replaceChildren(band, plot);
    this.#parts = { band, rail, switchHost, btn10, btnWhole, plot };
    return this.#parts;
  }

  private readonly onClick = (event: Event): void => {
    const parts = this.#parts;
    if (parts === null) return;
    const target = event.target as Node | null;
    if (target === null) return;
    let requested: GraphWindowMode | null = null;
    if (parts.btn10.contains(target)) requested = "10min";
    else if (parts.btnWhole.contains(target)) requested = "whole";
    if (requested === null) return;
    // The screen owns the mode (the element is stateless): every press asks
    // for its window, even when the element's own copy already reads that
    // mode — a duplicated guard here swallowed the press whenever the two
    // copies drifted apart (the screen forces `whole` for a workout inside
    // the rolling window), so the switch looked dead. The screen answers
    // `window` and ignores a request that matches its current window.
    this.emit("sb-action", { name: RIDE_GRAPH_ACTION, mode: requested });
  };
}

if (!customElements.get("sb-ride-graph")) {
  customElements.define("sb-ride-graph", RideGraph);
}
