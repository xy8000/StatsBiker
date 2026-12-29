// <sb-workout-profile> — the workout profile renderer (plan §3 order 12,
// UI-08; WKT-03, WKT-04, WKT-05). A non-contract ride composite (Q17 = a):
// the frames draw it but no Penpot master exists yet, so it lives under
// ui/src/ride/, not ui/src/components/.
//
// ONE pure function `render(profile, mode, width?) -> scene` turns the read
// contract's WorkoutProfileDto into an SVG string (WKT-05: every preview is
// generated at runtime from the parsed model; no per-template image is stored
// or referenced):
//   - width is proportional to each block's `durationS`, height to its
//     `heightPermille` (the core already converted absolute targets to
//     per-mille of FTP, RC-01 — the renderer does no domain arithmetic); a
//     ramp (`fromPermille !== toPermille`, ISSUE-324) is a slanted polygon
//     whose left edge sits on `fromPermille` and whose right edge sits on
//     `toPermille`, while a steady block stays the stepped `<rect>` at its
//     height. Its `<title>` names the endpoints (`Warm-up · 55–70 %`);
//   - blocks are stepped bars in the zone colour of their DTO `zone` word
//     (`z1` … `z7`, ANA-11): `--zone-z1` … `--zone-z7`, fill at 40 % opacity.
//     The bar carries NO stroke (operator report 2026-12-19: "Rand gleiche
//     Farbe wie die Flaeche" — a contrasting outline drew a second frame around
//     every bar and overlaid itself across a run of red bars); the zone
//     palette of style-guide §13 rule 5, the renderer never derives a zone
//     from height;
//   - a cadence line is drawn where the DTO carries `cadenceRpm`: a contiguous
//     run of blocks with a cadence is one polyline, a null cadence breaks it
//     (a single block is a dot, so one reference cadence is still visible);
//   - the repeat bracket covers `blocks[firstIndex .. firstIndex + blockCount]`
//     exactly as RC-01's ProfileRepeatDto spans it — no arithmetic and no
//     between-segment special case;
//   - mode `full` draws at its REAL CSS width: the caller passes the measured
//     host width and one SVG user unit is one CSS pixel, so the axis/segment
//     labels stay on the 11 px caption step and the repeat count on the 12 px
//     label step at every panel width (operator report 2026-12-20: the old
//     358 x 240 viewBox was stretched to the detail panel and zoomed every
//     label with it — "Du hast aber einfach den Graph gezoomt"). Extra width
//     goes into the plot geometry, never into the typography;
//   - mode `full` adds the time axis (0:00 and the total duration always
//     print, interior block-boundary labels greedily while they stay apart;
//     no short tick marks at the block boundaries since v0.1.7), the watts
//     axis on the left only (`round(permille × ftpW / 1000)` from the DTO's
//     `ftpW` — ADR-0008; the `% FTP` tick column is gone, operator report
//     2026-12-20: "mach doch einfach die Wattzahl nur links"), with the
//     100 % FTP tick marked as `data-ftp="true"` and highlighted in the
//     stylesheet, one horizontal gridline per tick, a subtle vertical rule at
//     every internal interval boundary behind the bars, the repeat count and
//     the segment labels (single line where they fit, a single word too wide
//     for its block may overhang anchored under it, otherwise the existing
//     two-line wrap and `<title>` drop rule). A zero/non-finite `ftpW` omits
//     the y labels (defensive — WKT-16 resolves 200 W).
//   - mode `thumbnail` is geometry only — no
//     text at all, so no axis, no legend and nothing below the 12 px floor of
//     WKT-03/§8.3 (the repeat bracket keeps its shape as the grouping mark).
//
// Purity: the same input always yields the identical SVG string — the
// renderer reads no clock, no random source, no DOM and no module state.
//
// Zone colour source: the block's `zone` word is part of the read contract
// (sb-ipc ProfileBlockDto, computed by sb-domain's ANA-11 model), so the
// renderer only maps that word onto its zone token — no per-mille boundary
// table or height-to-zone logic lives in the UI.

import "./WorkoutProfile.css";
import { t } from "../copy/strings";
import type { ProfileBlockDto, ProfileRepeatDto, WorkoutProfileDto } from "../ipc";
import { formatDuration, formatRampPercent, formatWatts } from "../lib/format";
import { SbElement } from "../lib/element";

export type ProfileMode = "thumbnail" | "full";

/** The scene the pure renderer returns; `svg` is the complete SVG string. */
export interface ProfileScene {
  readonly mode: ProfileMode;
  readonly width: number;
  readonly height: number;
  readonly svg: string;
}

type ZoneWord = "z1" | "z2" | "z3" | "z4" | "z5" | "z6" | "z7";

// Explicit token names: the token lint reads `var(--x)` refs textually and a
// template-built `var(--zone-${word})` would be read as the unknown `--zone`.
const ZONE_FILLS: Readonly<Record<ZoneWord, string>> = {
  z1: "var(--zone-z1)",
  z2: "var(--zone-z2)",
  z3: "var(--zone-z3)",
  z4: "var(--zone-z4)",
  z5: "var(--zone-z5)",
  z6: "var(--zone-z6)",
  z7: "var(--zone-z7)"
};

// The bar never turns invisible on an unknown zone word (same fallback as
// <sb-zone-progress-bar>): neutral border colour, never an undefined fill.
const ZONE_FALLBACK_FILL = "var(--color-border-strong)";

function zoneFill(zone: string): string {
  return ZONE_FILLS[zone as ZoneWord] ?? ZONE_FALLBACK_FILL;
}

const CADENCE_STROKE = "var(--series-cadence)";

interface Metrics {
  readonly width: number;
  readonly height: number;
  readonly plotLeft: number;
  readonly plotRight: number;
  readonly plotTop: number;
  readonly plotBottom: number;
  readonly bracketY: number;
  readonly bracketTickY: number;
}

// Thumbnail: the 326 x 72 list-row pre-render of style-guide §17, plots
// without text: a 7 px top band holds the repeat bracket, the plot runs from
// y 8 to 68. All values are SVG user units, not page pixels.
const THUMBNAIL: Metrics = {
  width: 326,
  height: 72,
  plotLeft: 2,
  plotRight: 324,
  plotTop: 8,
  plotBottom: 68,
  bracketY: 3,
  bracketTickY: 7
};

// Full: the default 358 px phone profile panel (docs/penpot/master-gaps.md,
// the 390 panel's profile) — also the fallback before the host has a measured
// width. The width actually drawn is the measured host width (fullMetrics),
// one user unit per CSS pixel. Left gutter 56 holds the single right-anchored
// watts column (a 6-character "2500 W" at 7.2 px/char = 43.2 px plus the 6 px
// axis offset stays inside); the top band holds the repeat bracket and its
// count; the bottom two rows hold the time-axis labels and the segment labels.
const FULL_DEFAULT_WIDTH = 358;
const FULL_HEIGHT = 240;
const FULL_GUTTER_LEFT = 56;
const FULL_RIGHT_INSET = 8;
const FULL_PLOT_TOP = 28;
const FULL_PLOT_BOTTOM = 190;
const FULL_BRACKET_Y = 18;
const FULL_BRACKET_TICK_Y = 25;
const FULL_MIN_WIDTH = 96;

const FULL_COUNT_BASELINE_Y = 13;
const FULL_TICK_LABEL_Y = 204;
const FULL_SEGMENT_LABEL_Y = 220;

// The single y-axis label column sits 6 px left of the axis (right-anchored,
// so every watts figure ends on the axis rule).
const FULL_WATTS_LABEL_OFFSET = 6;

// Geometry-only constants (chart drawing, not domain values): the cadence
// line maps 40..140 rpm over the plot height; the axis steps by 25 % FTP
// (250 per-mille) and never caps below 100 %; a segment label is drawn on one
// line when it fits its block (a single word wider than the block may overhang
// anchored under it while it keeps the gap), otherwise wrapped to at most two
// lines inside its block, otherwise dropped to `<title>`; time labels are
// placed greedily with the same width estimate and gap. A pure string renderer
// has no text metrics — the per-character estimate is the documented stand-in,
// measured on the built SVG (11 px caption: the widest sample "Warm-up" renders
// 49.93 user units for 7 characters = 7.13/char; 7.2 covers it with margin).
const CADENCE_MIN_RPM = 40;
const CADENCE_SPAN_RPM = 100;
const LABEL_CHAR_WIDTH = 7.2;
const X_LABEL_GAP = 10;
const SEGMENT_LABEL_GAP = 6;
const Y_TICK_STEP_PERMILLE = 250;
const Y_TICK_MIN_PERMILLE = 1000;

/** Estimated rendered width of one label in SVG user units. */
function textWidth(text: string): number {
  return text.length * LABEL_CHAR_WIDTH;
}

/** Fixed two-decimal number text for the SVG string (stable across runs). */
function n(value: number): string {
  if (!Number.isFinite(value)) return "0";
  const rounded = Math.round(value * 100) / 100;
  return rounded === 0 ? "0" : String(rounded);
}

/**
 * Greedy word wrap for a segment label over the estimated 11 px width; null
 * when the label needs more than two lines or a single word does not fit.
 */
function wrapLabel(label: string, maxWidth: number): string[] | null {
  const words = label.trim().split(/\s+/).filter((word) => word !== "");
  if (words.length === 0 || maxWidth <= 0) return null;
  const lines: string[] = [];
  let current = "";
  for (const word of words) {
    const candidate = current === "" ? word : `${current} ${word}`;
    if (textWidth(candidate) <= maxWidth) {
      current = candidate;
      continue;
    }
    if (current !== "") lines.push(current);
    if (textWidth(word) > maxWidth) return null;
    current = word;
  }
  if (current !== "") lines.push(current);
  return lines.length <= 2 ? lines : null;
}

/** Escape the five XML-significant characters in DTO text. */
function escapeXml(text: string): string {
  return String(text)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&apos;");
}

interface BlockGeometry {
  readonly block: ProfileBlockDto;
  readonly zone: string;
  readonly x: number;
  readonly right: number;
  readonly width: number;
  /** The bar's start (left) top edge; a steady block is flat. */
  readonly top: number;
  /** The bar's start (left) height; a steady block's whole height. */
  readonly height: number;
  /** The bar's end (right) top edge; equal to `top` on a steady block. */
  readonly toTop: number;
  /** True when the target is a ramp: `fromPermille !== toPermille`. */
  readonly ramp: boolean;
  /** The target's start height in per-mille (the `<title>` endpoint). */
  readonly fromPermille: number;
  /** The target's end height in per-mille (the `<title>` endpoint). */
  readonly toPermille: number;
}

interface PlotGeometry {
  readonly blocks: BlockGeometry[];
  readonly yMaxPermille: number;
  readonly plotWidth: number;
  readonly plotHeight: number;
}

/** The full-mode frame for a measured host width (one user unit = one px). */
function fullMetrics(width: number | undefined): Metrics {
  const normalized =
    width === undefined || !Number.isFinite(width) || width <= 0
      ? FULL_DEFAULT_WIDTH
      : Math.max(FULL_MIN_WIDTH, Math.floor(width));
  const plotRight = normalized - FULL_RIGHT_INSET;
  return {
    width: normalized,
    height: FULL_HEIGHT,
    plotLeft: FULL_GUTTER_LEFT,
    plotRight,
    plotTop: FULL_PLOT_TOP,
    plotBottom: FULL_PLOT_BOTTOM,
    bracketY: FULL_BRACKET_Y,
    bracketTickY: FULL_BRACKET_TICK_Y
  };
}

function layout(profile: WorkoutProfileDto, metrics: Metrics): PlotGeometry {
  const source = Array.isArray(profile.blocks) ? profile.blocks : [];
  const plotWidth = Math.max(0, metrics.plotRight - metrics.plotLeft);
  const plotHeight = Math.max(0, metrics.plotBottom - metrics.plotTop);

  const durations = source.map((block) => {
    const value = Number(block.durationS);
    return Number.isFinite(value) && value > 0 ? value : 0;
  });
  const totalS = durations.reduce((sum, value) => sum + value, 0);

  let maxPermille = 0;
  for (const block of source) {
    // A ramp's end heights are drawn too: the ceiling must hold them, not
    // only the mean `heightPermille` (a ramp up to 125 % exceeds 1000).
    for (const raw of [block.heightPermille, block.fromPermille, block.toPermille]) {
      const value = Number(raw);
      if (Number.isFinite(value) && value > maxPermille) maxPermille = value;
    }
  }
  // 100 % FTP is the reference ceiling; a target above it raises the ceiling
  // to the next 25 %-step so every tick is a whole 25 % multiple.
  const reference = Math.max(Y_TICK_MIN_PERMILLE, maxPermille);
  const yMaxPermille = Math.ceil(reference / Y_TICK_STEP_PERMILLE) * Y_TICK_STEP_PERMILLE;

  const clampPermille = (value: number): number => Math.max(0, Math.min(value, yMaxPermille));
  const blocks: BlockGeometry[] = [];
  let offset = 0;
  source.forEach((block, position) => {
    const duration = durations[position] ?? 0;
    const x = totalS > 0 ? metrics.plotLeft + (plotWidth * offset) / totalS : metrics.plotLeft;
    const width = totalS > 0 ? (plotWidth * duration) / totalS : 0;
    const heightRaw = Number(block.heightPermille);
    const heightValue = Number.isFinite(heightRaw) ? heightRaw : 0;
    const fromRaw = Number(block.fromPermille);
    const toRaw = Number(block.toPermille);
    // A ramp is drawn from `fromPermille` to `toPermille`; a steady block (or
    // a DTO without endpoints) keeps the flat height `heightPermille`.
    const ramp = Number.isFinite(fromRaw) && Number.isFinite(toRaw) && fromRaw !== toRaw;
    const fromValue = ramp ? fromRaw : heightValue;
    const toValue = ramp ? toRaw : heightValue;
    const fromHeight = plotHeight * (clampPermille(fromValue) / yMaxPermille);
    const toHeight = plotHeight * (clampPermille(toValue) / yMaxPermille);
    blocks.push({
      block,
      zone: String(block.zone ?? ""),
      x,
      right: x + width,
      width,
      top: metrics.plotBottom - fromHeight,
      height: fromHeight,
      toTop: metrics.plotBottom - toHeight,
      ramp,
      fromPermille: fromValue,
      toPermille: toValue
    });
    offset += duration;
  });

  return { blocks, yMaxPermille, plotWidth, plotHeight };
}

function segmentMarkup(geometry: BlockGeometry, metrics: Metrics): string {
  const fill = zoneFill(geometry.zone);
  const label = geometry.block.label ?? "";
  const kind = escapeXml(geometry.block.kind ?? "");
  const zone = escapeXml(geometry.zone);
  // A ramp names its endpoints in the accessible title: `Warm-up · 55–70 %`.
  const title = geometry.ramp
    ? `${label} · ${formatRampPercent(geometry.fromPermille, geometry.toPermille)}`
    : label;
  const shape = geometry.ramp
    ? `<polygon class="sb-workout-profile__block" data-index="${geometry.block.index}"` +
      ` points="${n(geometry.x)},${n(metrics.plotBottom)} ${n(geometry.x)},${n(geometry.top)}` +
      ` ${n(geometry.right)},${n(geometry.toTop)} ${n(geometry.right)},${n(metrics.plotBottom)}"` +
      ` fill="${fill}" fill-opacity="0.4" stroke="none"/>`
    : `<rect class="sb-workout-profile__block" data-index="${geometry.block.index}"` +
      ` x="${n(geometry.x)}" y="${n(geometry.top)}" width="${n(geometry.width)}"` +
      ` height="${n(geometry.height)}" fill="${fill}"` +
      ` fill-opacity="0.4" stroke="none"/>`;
  return (
    `<g class="sb-workout-profile__segment" data-index="${geometry.block.index}"` +
    ` data-kind="${kind}" data-zone="${zone}"${geometry.ramp ? ` data-ramp="true"` : ""}>` +
    `<title>${escapeXml(title)}</title>` +
    shape +
    `</g>`
  );
}

interface CadencePoint {
  readonly x: number;
  readonly y: number;
}

function cadenceMarkup(plot: PlotGeometry, metrics: Metrics): string {
  const parts: string[] = [];
  let run: CadencePoint[] = [];

  const flush = (): void => {
    if (run.length > 1) {
      const points = run.map((point) => `${n(point.x)},${n(point.y)}`).join(" ");
      parts.push(
        `<polyline class="sb-workout-profile__cadence" fill="none" stroke="${CADENCE_STROKE}"` +
          ` stroke-width="1.5" points="${points}"/>`
      );
    } else if (run.length === 1) {
      const point = run[0];
      if (point !== undefined) {
        parts.push(
          `<circle class="sb-workout-profile__cadence-point" cx="${n(point.x)}" cy="${n(point.y)}"` +
            ` r="1.75" fill="${CADENCE_STROKE}"/>`
        );
      }
    }
    run = [];
  };

  for (const geometry of plot.blocks) {
    const rpm = geometry.block.cadenceRpm;
    if (rpm === null || rpm === undefined || !Number.isFinite(rpm)) {
      flush();
      continue;
    }
    const ratio = Math.max(0, Math.min(1, (rpm - CADENCE_MIN_RPM) / CADENCE_SPAN_RPM));
    run.push({
      x: geometry.x + geometry.width / 2,
      y: metrics.plotBottom - ratio * plot.plotHeight
    });
  }
  flush();
  return parts.join("");
}

interface Bracket {
  readonly x1: number;
  readonly x2: number;
  readonly times: number;
}

function bracketOf(repeat: ProfileRepeatDto | null, plot: PlotGeometry): Bracket | null {
  if (repeat === null || repeat === undefined) return null;
  const start = repeat.firstIndex;
  const count = repeat.blockCount;
  if (!Number.isInteger(start) || !Number.isInteger(count)) return null;
  if (start < 0 || count <= 0 || start >= plot.blocks.length) return null;
  const first = plot.blocks[start];
  const last = plot.blocks[Math.min(start + count, plot.blocks.length) - 1];
  if (first === undefined || last === undefined) return null;
  return { x1: first.x, x2: last.right, times: repeat.times };
}

function bracketMarkup(
  bracket: Bracket,
  metrics: Metrics,
  mode: ProfileMode
): string {
  const d =
    `M ${n(bracket.x1)} ${n(metrics.bracketTickY)} V ${n(metrics.bracketY)}` +
    ` H ${n(bracket.x2)} V ${n(metrics.bracketTickY)}`;
  const parts = [
    `<path class="sb-workout-profile__repeat-bracket" d="${d}" fill="none"` +
      ` stroke="var(--color-text-secondary)" stroke-width="1.5"/>`
  ];
  if (mode === "full") {
    const centre = (bracket.x1 + bracket.x2) / 2;
    const x = Math.max(metrics.plotLeft + 12, Math.min(metrics.width - 12, centre));
    const count = `${t("components.workoutProfile.repeatPrefix")}${bracket.times}`;
    parts.push(
      `<text class="sb-workout-profile__repeat-count" x="${n(x)}"` +
        ` y="${n(FULL_COUNT_BASELINE_Y)}" text-anchor="middle">${escapeXml(count)}</text>`
    );
  }
  return parts.join("");
}

/** The y ticks in per-mille: every 25 % from 0 up to the 25 %-raster ceiling. */
function yTicks(yMaxPermille: number): number[] {
  const ticks: number[] = [];
  for (let value = 0; value <= yMaxPermille; value += Y_TICK_STEP_PERMILLE) ticks.push(value);
  return ticks;
}

interface AxisLabel {
  readonly x: number;
  readonly anchor: "start" | "middle" | "end";
  readonly text: string;
  readonly left: number;
  readonly right: number;
}

/** One label box from its anchor point and estimated width. */
function axisLabel(text: string, x: number, anchor: AxisLabel["anchor"]): AxisLabel {
  const width = textWidth(text);
  const left = anchor === "start" ? x : anchor === "end" ? x - width : x - width / 2;
  return { x, anchor, text, left, right: left + width };
}

function gridlineMarkup(plot: PlotGeometry, metrics: Metrics): string {
  const parts: string[] = [];
  // One horizontal gridline per y tick above the baseline (the bottom tick is
  // the baseline rule itself), each carrying its watts label (style-guide §10:
  // a grid without labels is decoration). They sit behind the bars.
  for (const value of yTicks(plot.yMaxPermille)) {
    if (value <= 0) continue;
    const y = metrics.plotBottom - (plot.plotHeight * value) / plot.yMaxPermille;
    parts.push(
      `<line class="sb-workout-profile__gridline" x1="${n(metrics.plotLeft)}" y1="${n(y)}"` +
        ` x2="${n(metrics.plotRight)}" y2="${n(y)}" stroke="var(--color-data-grid)" stroke-width="1"/>`
    );
  }
  return parts.join("");
}

function boundaryMarkup(plot: PlotGeometry, metrics: Metrics): string {
  const parts: string[] = [];
  // The internal interval boundaries are back (operator report 2026-12-20:
  // "die Striche zu den einzelnen Intervallen, das waren gut"): one subtle,
  // full-height rule at every block start except the plot's own left edge,
  // drawn behind the bars so the zone fill stays on top.
  for (let position = 1; position < plot.blocks.length; position += 1) {
    const geometry = plot.blocks[position];
    if (geometry === undefined) continue;
    parts.push(
      `<line class="sb-workout-profile__boundary" x1="${n(geometry.x)}" y1="${n(metrics.plotTop)}"` +
        ` x2="${n(geometry.x)}" y2="${n(metrics.plotBottom)}"` +
        ` stroke="var(--color-border-subtle)" stroke-width="1"/>`
    );
  }
  return parts.join("");
}

interface SegmentLabelPlacement {
  readonly lines: readonly string[];
  readonly x: number;
  readonly width: number;
}

/**
 * Where one segment label goes, or null when it is dropped to `<title>`.
 * One line whenever it fits its block (or a single word wider than its block
 * that can overhang anchored under it while keeping the gap); otherwise the
 * existing two-line wrap inside the block; otherwise nothing.
 */
function placeSegmentLabel(
  label: string,
  geometry: BlockGeometry,
  metrics: Metrics,
  previousRight: number
): SegmentLabelPlacement | null {
  const trimmed = label.trim();
  if (trimmed === "") return null;
  const maxBlock = geometry.width - 2;
  if (maxBlock <= 0) return null;

  let lines = wrapLabel(trimmed, maxBlock);
  if (lines === null) {
    // A single word wider than its block keeps one line when it can sit
    // anchored under the block without touching the previous label (the
    // operator's "Duration" and "Trapez" side by side on one line).
    if (/\s/.test(trimmed)) return null;
    lines = [trimmed];
  }
  const widest = Math.max(...lines.map((line) => textWidth(line)));
  const centre = geometry.x + geometry.width / 2;

  // Anchored under its block: the label's centre stays inside the block (so a
  // single word wider than the block may overhang by at most half its width
  // on either side), the box stays inside the plot, and the centre may shift
  // right within the block to keep SEGMENT_LABEL_GAP to the previous printed
  // label.
  const low = Math.max(
    geometry.x,
    metrics.plotLeft + widest / 2,
    previousRight + SEGMENT_LABEL_GAP + widest / 2
  );
  const high = Math.min(geometry.right, metrics.plotRight - widest / 2);
  if (high < low) return null;
  const x = Math.max(low, Math.min(high, centre));
  return { lines, x, width: widest };
}

function axisMarkup(plot: PlotGeometry, metrics: Metrics, ftpW: number): string {
  const parts: string[] = [];
  const ticks = yTicks(plot.yMaxPermille);

  // Axis rules: the left watts axis and the 0 W baseline.
  parts.push(...axisRulesMarkup(metrics));
  parts.push(...wattsTickMarkup(plot, metrics, ftpW, ticks));
  parts.push(...timeAxisMarkup(plot, metrics));
  parts.push(...segmentLabelsMarkup(plot, metrics));

  return parts.join("");
}

/** The two axis rules: the left watts axis and the 0 W baseline. */
function axisRulesMarkup(metrics: Metrics): string[] {
  return [
    `<line class="sb-workout-profile__axis" x1="${n(metrics.plotLeft)}" y1="${n(metrics.plotTop)}"` +
      ` x2="${n(metrics.plotLeft)}" y2="${n(metrics.plotBottom)}"` +
      ` stroke="var(--color-border-subtle)" stroke-width="1"/>`,
    `<line class="sb-workout-profile__axis" x1="${n(metrics.plotLeft)}" y1="${n(metrics.plotBottom)}"` +
      ` x2="${n(metrics.plotRight)}" y2="${n(metrics.plotBottom)}"` +
      ` stroke="var(--color-border-subtle)" stroke-width="1"/>`
  ];
}

/**
 * Watts tick labels only (operator report 2026-12-20: "die Wattzahl nur
 * links. Die Prozentzahlen sind eigentlich egal."): the same tick heights
 * labelled by round(permille × ftpW / 1000) (ADR-0008). The 100 % FTP tick
 * — the athlete's current FTP — carries `data-ftp="true"` and is highlighted
 * in `text.primary` semibold by the stylesheet. A zero or non-finite base
 * FTP omits the labels defensively — never a "0 W" axis.
 */
function wattsTickMarkup(
  plot: PlotGeometry,
  metrics: Metrics,
  ftpW: number,
  ticks: readonly number[]
): string[] {
  if (!Number.isFinite(ftpW) || ftpW <= 0) return [];
  const labels: string[] = [];
  for (const value of ticks) {
    const y = metrics.plotBottom - (plot.plotHeight * value) / plot.yMaxPermille;
    const isFtp = value === Y_TICK_MIN_PERMILLE;
    labels.push(
      `<text class="sb-workout-profile__axis-label-watts"${isFtp ? ` data-ftp="true"` : ""}` +
        ` x="${n(metrics.plotLeft - FULL_WATTS_LABEL_OFFSET)}" y="${n(y + 4)}"` +
        ` text-anchor="end">${escapeXml(formatWatts((value * ftpW) / 1000))}</text>`
    );
  }
  return labels;
}

/** The time-axis labels' SVG markup (first, interior and total duration). */
function timeAxisMarkup(plot: PlotGeometry, metrics: Metrics): string[] {
  return timeAxisLabels(plot, metrics).map(axisLabelMarkup);
}

/** One axis label's SVG markup. */
function axisLabelMarkup(label: AxisLabel): string {
  return (
    `<text class="sb-workout-profile__axis-label" x="${n(label.x)}"` +
    ` y="${n(FULL_TICK_LABEL_Y)}" text-anchor="${label.anchor}">${escapeXml(label.text)}</text>`
  );
}

/** One block's duration in seconds, or 0 for a missing/non-finite value. */
function blockDurationS(geometry: BlockGeometry): number {
  const duration = Number(geometry.block.durationS);
  return Number.isFinite(duration) && duration > 0 ? duration : 0;
}

/** One interior boundary label, or null when it would leave the plot or touch. */
function interiorAxisLabel(
  geometry: BlockGeometry,
  elapsedS: number,
  metrics: Metrics,
  previousRight: number
): AxisLabel | null {
  const label = axisLabel(formatDuration(elapsedS * 1000), geometry.right, "middle");
  if (label.left < metrics.plotLeft || label.right > metrics.plotRight) return null;
  if (label.left < previousRight + X_LABEL_GAP) return null;
  return label;
}

interface TimeAxisScan {
  readonly labels: AxisLabel[];
  readonly lastX: number;
  readonly lastSeconds: number;
}

/** Walk the blocks once: their elapsed time and the interior labels that fit. */
function scanTimeAxisLabels(
  plot: PlotGeometry,
  metrics: Metrics,
  firstRight: number
): TimeAxisScan {
  const labels: AxisLabel[] = [];
  let previousRight = firstRight;
  let elapsedS = 0;
  let lastX = metrics.plotLeft;
  let lastSeconds = 0;
  const blockCount = plot.blocks.length;

  for (const [position, geometry] of plot.blocks.entries()) {
    elapsedS += blockDurationS(geometry);
    lastX = geometry.right;
    lastSeconds = elapsedS;
    if (position === blockCount - 1) continue;
    const label = interiorAxisLabel(geometry, elapsedS, metrics, previousRight);
    if (label === null) continue;
    labels.push(label);
    previousRight = label.right;
  }
  return { labels, lastX, lastSeconds };
}

/**
 * Drop interior labels that would touch the total duration and add the total
 * when it keeps the gap to the last kept interior label.
 */
function finishTimeAxisInterior(
  interior: AxisLabel[],
  firstLabel: AxisLabel,
  lastLabel: AxisLabel
): void {
  // The total duration yields to nothing: interior labels that would touch
  // it are dropped again.
  while (
    interior.length > 0 &&
    interior[interior.length - 1]!.right + X_LABEL_GAP > lastLabel.left
  ) {
    interior.pop();
  }
  const previous = interior.length > 0 ? interior[interior.length - 1]! : firstLabel;
  if (previous.right + X_LABEL_GAP <= lastLabel.left) interior.push(lastLabel);
}

/**
 * The time axis: no tick marks at the block boundaries (operator report
 * 2026-12-20: the short white strokes at every workout change are noise);
 * the baseline rule and the labels carry the axis. Labels are placed with
 * the measured width estimate: 0:00 (left-anchored) and the total duration
 * (right-anchored) always print; an interior boundary prints only when its
 * box stays inside the plot and keeps X_LABEL_GAP to the previous label and
 * to the total — anything else would touch or leave the plot, so it is
 * dropped (the segment labels carry the timeline).
 */
function timeAxisLabels(plot: PlotGeometry, metrics: Metrics): AxisLabel[] {
  const firstLabel = axisLabel(formatDuration(0), metrics.plotLeft, "start");
  const scan = scanTimeAxisLabels(plot, metrics, firstLabel.right);
  const labels: AxisLabel[] = [firstLabel];
  if (plot.blocks.length > 0) {
    const lastLabel = axisLabel(formatDuration(scan.lastSeconds * 1000), scan.lastX, "end");
    finishTimeAxisInterior(scan.labels, firstLabel, lastLabel);
  }
  labels.push(...scan.labels);
  return labels;
}

/** One placed segment label's SVG markup (its lines as `<tspan>` children). */
function segmentLabelMarkup(placement: SegmentLabelPlacement): string {
  const spans = placement.lines
    .map(
      (line, position) =>
        `<tspan x="${n(placement.x)}" dy="${position === 0 ? 0 : 12}">${escapeXml(line)}</tspan>`
    )
    .join("");
  return (
    `<text class="sb-workout-profile__segment-label" x="${n(placement.x)}"` +
    ` y="${n(FULL_SEGMENT_LABEL_Y)}" text-anchor="middle">${spans}</text>`
  );
}

/**
 * Segment labels: the DTO's own block label, centred under its block —
 * single line where it fits, a single word wider than its block may overhang
 * anchored under it while it keeps the gap, otherwise wrapped into at most
 * two lines inside the block. A label that still does not fit, or would
 * touch the previous printed one, is dropped and stays the segment's
 * `<title>`.
 */
function segmentLabelsMarkup(plot: PlotGeometry, metrics: Metrics): string[] {
  const labels: string[] = [];
  let segmentRight = Number.NEGATIVE_INFINITY;
  for (const geometry of plot.blocks) {
    const label = geometry.block.label ?? "";
    if (label === "") continue;
    const placement = placeSegmentLabel(label, geometry, metrics, segmentRight);
    if (placement === null) continue;
    segmentRight = placement.x + placement.width / 2;
    labels.push(segmentLabelMarkup(placement));
  }
  return labels;
}

/**
 * Render a profile scene (WKT-05). Pure: same `profile`, `mode` and width ->
 * the identical SVG string. `width` is the measured host width in CSS pixels
 * for `full` (ignored by `thumbnail` and by a missing/non-finite value, which
 * fall back to the 358 px phone panel).
 */
export function render(
  profile: WorkoutProfileDto,
  mode: ProfileMode,
  width?: number
): ProfileScene {
  const full = mode === "full";
  const metrics = full ? fullMetrics(width) : THUMBNAIL;
  const plot = layout(profile, metrics);

  const parts: string[] = [];
  // Full mode draws the gridlines and interval boundary rules behind the bars
  // (they are the "behind" part of the axis layer), then the bars, the cadence
  // line over them, the repeat bracket and finally the axis rules and labels
  // on top.
  if (full) {
    parts.push(gridlineMarkup(plot, metrics));
    parts.push(boundaryMarkup(plot, metrics));
  }
  for (const geometry of plot.blocks) {
    parts.push(segmentMarkup(geometry, metrics));
  }
  const cadence = cadenceMarkup(plot, metrics);
  if (cadence !== "") parts.push(cadence);
  const bracket = bracketOf(profile.repeat, plot);
  if (bracket !== null) parts.push(bracketMarkup(bracket, metrics, mode));
  if (full) parts.push(axisMarkup(plot, metrics, Number(profile.ftpW)));

  const svg =
    `<svg class="sb-workout-profile__svg sb-workout-profile__svg--${mode}"` +
    ` data-mode="${mode}" viewBox="0 0 ${metrics.width} ${metrics.height}"` +
    ` role="img" aria-label="${escapeXml(t("components.workoutProfile.label"))}"` +
    ` preserveAspectRatio="xMidYMid meet">${parts.join("")}</svg>`;

  return { mode, width: metrics.width, height: metrics.height, svg };
}

/** <sb-workout-profile> — the light-DOM host of one rendered scene. */
export class WorkoutProfile extends SbElement {
  static observedAttributes = ["mode"];

  #profile: WorkoutProfileDto = { blocks: [], repeat: null, ftpW: 0 };
  #mode: ProfileMode = "thumbnail";
  #resize: ResizeObserver | null = null;
  #renderedWidth = 0;

  get profile(): WorkoutProfileDto {
    return this.#profile;
  }

  set profile(value: WorkoutProfileDto) {
    this.#profile = value ?? { blocks: [], repeat: null, ftpW: 0 };
    this.requestRender();
  }

  get mode(): ProfileMode {
    return this.#mode;
  }

  set mode(value: ProfileMode) {
    const next: ProfileMode = value === "full" ? "full" : "thumbnail";
    if (next === this.#mode) return;
    this.#mode = next;
    this.reflectString("mode", next);
    this.requestRender();
  }

  connectedCallback(): void {
    super.connectedCallback();
    this.observeWidth();
  }

  disconnectedCallback(): void {
    if (this.#resize !== null) {
      this.#resize.disconnect();
      this.#resize = null;
    }
  }

  /**
   * The full profile is drawn at its real host width (one user unit = one CSS
   * px), so a panel resize re-renders it with the new geometry — the labels
   * keep their app font sizes instead of scaling.
   */
  private observeWidth(): void {
    if (this.#resize !== null || typeof ResizeObserver === "undefined") return;
    this.#resize = new ResizeObserver(() => {
      const width = Math.floor(this.clientWidth);
      if (width <= 0 || width === this.#renderedWidth) return;
      if (this.#mode !== "full") {
        this.#renderedWidth = width;
        return;
      }
      this.requestRender();
    });
    this.#resize.observe(this);
  }

  protected render(): void {
    this.classList.add("sb-workout-profile");
    this.setAttribute("data-mode", this.#mode);
    const measured = Math.floor(this.clientWidth);
    if (measured > 0) this.#renderedWidth = measured;
    const width = this.#mode === "full" && measured > 0 ? measured : undefined;
    this.innerHTML = render(this.#profile, this.#mode, width).svg;
  }
}

customElements.define("sb-workout-profile", WorkoutProfile);
