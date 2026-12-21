// The live graph's series geometry (ISSUE-274): one common x list, solid
// traces without null holes, dashed stale continuations and an explicit power
// axis range. Pure functions over the read DTO's samples — no DOM, no chart
// library, no screen state.
//
// Clock (ISSUE-274, style-guide §21): a sample carries the ride clock `tMs`
// (freshness and gaps) and the plan clock `planTMs` (`null` on a free ride).
// The plot's x value is `planTMs ?? tMs`; a skipped block (`Next`) shifts the
// plan clock, so consecutive own samples show `planΔ > rideΔ + 1 ms` and the
// trace breaks (hard cut) — the playhead, zone band and overview cursor already
// read the plan clock, so everything moves together.
//
// Freshness (style-guide §21, operator decision 2026-12-21):
//   - up to 2 s between own samples the trace stays solid (foreign samples of
//     the other channel do not create a hole: their x is filled by linear
//     interpolation between the channel's own neighbours);
//   - past 2 s the gap is drawn dashed (4-4): a straight connector from the
//     last measurement to the new one when the new value arrives within 10 s,
//     a horizontal hold at the last value followed by nothing when it arrives
//     later (the line simply ends after 10 s);
//   - an open tail (last sample, no new one) holds dashed for at most 10 s and
//     then ends; freshness of the tail is measured on the plot clock, so a
//     `Next` jump ends the old tail at once;
//   - a jump is a gap: no connector bridges it.

import type { LiveSampleDto } from "../ipc";

/** LIVE-06's staleness threshold: 2 s, twice the 1 Hz sample period. */
export const SERIES_STALE_AFTER_MS = 2_000;

/** The longest a stale source is continued dashed at its last value (10 s). */
export const SERIES_HOLD_MAX_MS = 10_000;

/** The power axis floor of style-guide §21: 0 → max(1.25 × peak, 400) rounded to 50. */
export const POWER_AXIS_FLOOR_W = 400;

/** The right axis fallback span when the ride has no heart-rate samples: 60–200 bpm. */
export const DEFAULT_HR_RANGE: readonly [number, number] = [60, 200];

/** The visible window in seconds (the plot's x range). */
export interface SeriesRange {
  readonly minS: number;
  readonly maxS: number;
}

export interface LiveSeriesInput {
  /** The read DTO's samples (ride clock + plan clock + channels). */
  readonly samples: readonly LiveSampleDto[];
  /** The visible window in seconds. */
  readonly range: SeriesRange;
  /** "Now" on the plot clock in ms (plan clock on a planned ride, ride clock on a free ride). */
  readonly nowMs: number;
  /** Optional extra x grid points in ms (the plan's block boundaries). */
  readonly extraGridMs?: readonly number[];
  readonly staleAfterMs?: number;
  readonly holdMaxMs?: number;
}

/** The plotted columns, all aligned to the common x list `xs` (seconds). */
export interface LiveSeries {
  /** The common x list in seconds. */
  readonly xs: number[];
  /** The same x list in milliseconds (for the zone fills and tests). */
  readonly xsMs: number[];
  /** The solid power trace (fresh runs only; null outside). */
  readonly power: Array<number | null>;
  /** The solid heart-rate trace. */
  readonly heartRate: Array<number | null>;
  /** The dashed stale continuation/connector of power (4-4). */
  readonly powerStale: Array<number | null>;
  /** The dashed stale continuation/connector of heart rate (4-4). */
  readonly heartRateStale: Array<number | null>;
  /** The explicit left axis range: [0, max(400, ceil50(1.25 × visible peak))]. */
  readonly powerAxis: [number, number];
  /** The right axis range: the observed heart-rate span of the visible window. */
  readonly hrAxis: [number, number];
}

interface OwnPoint {
  readonly tMs: number;
  readonly xMs: number;
  readonly value: number;
}

interface Span {
  readonly x1: number;
  readonly v1: number;
  readonly x2: number;
  readonly v2: number;
}

interface ChannelGeometry {
  readonly runs: readonly (readonly OwnPoint[])[];
  readonly spans: readonly Span[];
}

function finiteOrNull(value: number | null | undefined): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/** The plot clock of one sample: `planTMs` on a planned ride, `tMs` otherwise. */
function plotTimeMs(sample: LiveSampleDto): number | null {
  const tMs = finiteOrNull(sample.tMs);
  if (tMs === null) return null;
  return finiteOrNull(sample.planTMs) ?? tMs;
}

/** One channel's own samples: finite values only, ordered by plot time, one per x. */
function ownPoints(
  samples: readonly LiveSampleDto[],
  pick: (sample: LiveSampleDto) => number | null | undefined
): OwnPoint[] {
  const points: OwnPoint[] = [];
  for (const sample of samples) {
    const value = finiteOrNull(pick(sample));
    if (value === null) continue;
    const xMs = plotTimeMs(sample);
    if (xMs === null) continue;
    points.push({ tMs: finiteOrNull(sample.tMs) as number, xMs, value });
  }
  points.sort((a, b) => a.xMs - b.xMs || a.tMs - b.tMs);
  const deduped: OwnPoint[] = [];
  for (const point of points) {
    const last = deduped[deduped.length - 1];
    if (last !== undefined && last.xMs === point.xMs) {
      // Two samples of one channel on the same plot instant: the later wins.
      deduped[deduped.length - 1] = point;
      continue;
    }
    deduped.push(point);
  }
  return deduped;
}

/** The stale length of the gap `rideΔ` between two own samples, in ms, or null when fresh. */
function staleKind(
  a: OwnPoint,
  b: OwnPoint,
  staleAfterMs: number,
  holdMaxMs: number
): "fresh" | "connector" | "hold" | "cut" {
  const rideDelta = b.tMs - a.tMs;
  const planDelta = b.xMs - a.xMs;
  // A skip moved the plan clock further than the ride clock did: hard cut.
  if (planDelta > rideDelta + 1) return "cut";
  if (rideDelta <= staleAfterMs) return "fresh";
  if (rideDelta <= holdMaxMs) return "connector";
  return "hold";
}

/** Split one channel's own samples into solid runs and dashed stale spans. */
function channelGeometry(
  points: readonly OwnPoint[],
  nowMs: number | null,
  staleAfterMs: number,
  holdMaxMs: number
): ChannelGeometry {
  const runs: OwnPoint[][] = [];
  const spans: Span[] = [];
  if (points.length === 0) return { runs, spans };
  let run: OwnPoint[] = [points[0] as OwnPoint];
  runs.push(run);
  for (let index = 1; index < points.length; index += 1) {
    const previous = points[index - 1] as OwnPoint;
    const current = points[index] as OwnPoint;
    const kind = staleKind(previous, current, staleAfterMs, holdMaxMs);
    if (kind === "fresh") {
      run.push(current);
      continue;
    }
    if (kind === "connector") {
      spans.push({
        x1: previous.xMs,
        v1: previous.value,
        x2: current.xMs,
        v2: current.value
      });
    } else if (kind === "hold") {
      spans.push({
        x1: previous.xMs,
        v1: previous.value,
        x2: Math.min(previous.xMs + holdMaxMs, current.xMs),
        v2: previous.value
      });
    }
    // A cut bridges nothing; every non-fresh edge starts a new solid run.
    run = [current];
    runs.push(run);
  }
  // The open tail: past 2 s at the last value the line continues dashed for at
  // most 10 s, then it ends.
  const last = points[points.length - 1] as OwnPoint;
  if (nowMs !== null) {
    const age = nowMs - last.xMs;
    if (age > staleAfterMs && age <= holdMaxMs) {
      spans.push({
        x1: last.xMs,
        v1: last.value,
        x2: Math.min(last.xMs + holdMaxMs, nowMs),
        v2: last.value
      });
    }
  }
  return { runs, spans };
}

function interpolate(span: Span, x: number): number {
  if (!(span.x2 > span.x1)) return span.v1;
  const share = (x - span.x1) / (span.x2 - span.x1);
  return span.v1 + (span.v2 - span.v1) * share;
}

/** The solid column: a value at every grid x inside a solid run, linear between own samples. */
function solidColumn(runs: readonly (readonly OwnPoint[])[], xsMs: readonly number[]): Array<number | null> {
  const out: Array<number | null> = new Array<number | null>(xsMs.length).fill(null);
  let runIndex = 0;
  let cursor = 0;
  for (let index = 0; index < xsMs.length; index += 1) {
    const x = xsMs[index] as number;
    while (runIndex < runs.length) {
      const run = runs[runIndex] as readonly OwnPoint[];
      const last = run[run.length - 1] as OwnPoint;
      if (last.xMs >= x) break;
      runIndex += 1;
      cursor = 0;
    }
    const run = runs[runIndex];
    if (run === undefined) break;
    const first = run[0] as OwnPoint;
    const last = run[run.length - 1] as OwnPoint;
    if (x < first.xMs || x > last.xMs) continue;
    while (cursor < run.length - 2 && (run[cursor + 1] as OwnPoint).xMs < x) cursor += 1;
    const a = run[cursor] as OwnPoint;
    const b = run[Math.min(cursor + 1, run.length - 1)] as OwnPoint;
    out[index] = interpolate({ x1: a.xMs, v1: a.value, x2: b.xMs, v2: b.value }, x);
  }
  return out;
}

/** The stale column: a value at every grid x inside a dashed span, null elsewhere. */
function staleColumn(spans: readonly Span[], xsMs: readonly number[]): Array<number | null> {
  const out: Array<number | null> = new Array<number | null>(xsMs.length).fill(null);
  let spanIndex = 0;
  for (let index = 0; index < xsMs.length; index += 1) {
    const x = xsMs[index] as number;
    while (spanIndex < spans.length && (spans[spanIndex] as Span).x2 < x) spanIndex += 1;
    const span = spans[spanIndex];
    if (span === undefined) break;
    if (x < span.x1 || x > span.x2) continue;
    out[index] = interpolate(span, x);
  }
  return out;
}

function gridBounds(range: SeriesRange): { minMs: number; maxMs: number } {
  const minMs = Math.round(Math.min(range.minS, range.maxS) * 1000);
  const maxMs = Math.round(Math.max(range.minS, range.maxS) * 1000);
  return { minMs, maxMs };
}

/** The common x list: range bounds, plan boundaries, own samples, stale endpoints and now. */
function commonGrid(
  minMs: number,
  maxMs: number,
  extraGridMs: readonly number[],
  channels: readonly (readonly OwnPoint[])[],
  spans: readonly Span[],
  nowMs: number | null
): number[] {
  const grid = new Set<number>([minMs, maxMs]);
  const add = (milliseconds: number | null): void => {
    if (milliseconds === null || !Number.isFinite(milliseconds)) return;
    const value = Math.round(milliseconds);
    if (value >= minMs && value <= maxMs) grid.add(value);
  };
  for (const milliseconds of extraGridMs) add(milliseconds);
  for (const points of channels) for (const point of points) add(point.xMs);
  for (const span of spans) {
    add(span.x1);
    add(span.x2);
  }
  add(nowMs);
  return [...grid].sort((a, b) => a - b);
}

/** The explicit left axis: 0 → max(400, ceil50(1.25 × peak of the visible power samples)). */
export function powerAxisRange(
  points: readonly { readonly xMs: number; readonly value: number }[],
  range: SeriesRange
): [number, number] {
  const { minMs, maxMs } = gridBounds(range);
  let peak: number | null = null;
  for (const point of points) {
    if (point.xMs < minMs || point.xMs > maxMs) continue;
    peak = peak === null ? point.value : Math.max(peak, point.value);
  }
  if (peak === null) return [0, POWER_AXIS_FLOOR_W];
  const scaled = Math.ceil((peak * 1.25) / 50) * 50;
  return [0, Math.max(POWER_AXIS_FLOOR_W, scaled)];
}

function heartRateAxis(points: readonly OwnPoint[], range: SeriesRange): [number, number] {
  const { minMs, maxMs } = gridBounds(range);
  let lo: number | null = null;
  let hi: number | null = null;
  for (const point of points) {
    if (point.xMs < minMs || point.xMs > maxMs) continue;
    lo = lo === null ? point.value : Math.min(lo, point.value);
    hi = hi === null ? point.value : Math.max(hi, point.value);
  }
  if (lo === null || hi === null) return [DEFAULT_HR_RANGE[0], DEFAULT_HR_RANGE[1]];
  if (hi > lo) return [lo, hi];
  return [lo - 1, lo + 1];
}

/**
 * Build the live graph's common x list, the solid and dashed columns of both
 * channels and the two axis ranges from the read DTO's samples.
 */
export function buildLiveSeries(input: LiveSeriesInput): LiveSeries {
  const staleAfterMs = input.staleAfterMs ?? SERIES_STALE_AFTER_MS;
  const holdMaxMs = input.holdMaxMs ?? SERIES_HOLD_MAX_MS;
  const { minMs, maxMs } = gridBounds(input.range);
  const nowMs = finiteOrNull(input.nowMs);
  const powerPoints = ownPoints(input.samples, (sample) => sample.powerW);
  const hrPoints = ownPoints(input.samples, (sample) => sample.heartRateBpm);
  const power = channelGeometry(powerPoints, nowMs, staleAfterMs, holdMaxMs);
  const heartRate = channelGeometry(hrPoints, nowMs, staleAfterMs, holdMaxMs);
  const spans = [...power.spans, ...heartRate.spans];
  const xsMs = commonGrid(
    minMs,
    maxMs,
    input.extraGridMs ?? [],
    [powerPoints, hrPoints],
    spans,
    nowMs
  );
  return {
    xs: xsMs.map((milliseconds) => milliseconds / 1000),
    xsMs,
    power: solidColumn(power.runs, xsMs),
    heartRate: solidColumn(heartRate.runs, xsMs),
    powerStale: staleColumn(power.spans, xsMs),
    heartRateStale: staleColumn(heartRate.spans, xsMs),
    powerAxis: powerAxisRange(powerPoints, input.range),
    hrAxis: heartRateAxis(hrPoints, input.range)
  };
}
