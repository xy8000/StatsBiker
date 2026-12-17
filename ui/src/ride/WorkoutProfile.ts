// <sb-workout-profile> — the workout profile renderer (plan §3 order 12,
// UI-08; WKT-03, WKT-04, WKT-05). A non-contract ride composite (Q17 = a):
// the frames draw it but no Penpot master exists yet, so it lives under
// ui/src/ride/, not ui/src/components/.
//
// ONE pure function `render(profile, mode) -> scene` turns the read contract's
// WorkoutProfileDto into an SVG string (WKT-05: every preview is generated at
// runtime from the parsed model; no per-template image is stored or referenced):
//   - width is proportional to each block's `durationS`, height to its
//     `heightPermille` (the core already converted absolute targets to
//     per-mille of FTP, RC-01 — the renderer does no domain arithmetic);
//   - blocks are stepped bars in their zone colour (`--zone-z1` … `--zone-z7`),
//     fill at 40 % opacity with a 1.5 px stroke in the same colour, the zone
//     palette of style-guide §13 rule 5;
//   - a cadence line is drawn where the DTO carries `cadenceRpm`: a contiguous
//     run of blocks with a cadence is one polyline, a null cadence breaks it
//     (a single block is a dot, so one reference cadence is still visible);
//   - the repeat bracket covers `blocks[firstIndex .. firstIndex + blockCount]`
//     exactly as RC-01's ProfileRepeatDto spans it — no arithmetic and no
//     between-segment special case;
//   - mode `full` adds the time axis (block-boundary ticks and labels), the
//     `% FTP` axis (from `heightPermille`) with the watts tick axis beside it
//     (ADR-0008: `round(permille × ftpW / 1000)` from the DTO's `ftpW`, the
//     base FTP the heights were computed against — the renderer computes no
//     target watts), the segment boundaries, the repeat count and the segment
//     labels; a zero/non-finite `ftpW` omits the W labels and keeps `% FTP`.
//     Mode `thumbnail` is geometry only — no
//     text at all, so no axis, no legend and nothing below the 12 px floor of
//     WKT-03/§8.3 (the repeat bracket keeps its shape as the grouping mark).
//
// Purity: the same input always yields the identical SVG string — the
// renderer reads no clock, no random source, no DOM and no module state.
//
// Zone colour source (recorded contract conflict, RC-01): UI-08's card draws
// zone colours "via the block's zone word — the DTO's heightPermille/zone
// mapping comes from WorkoutProfileDto", but RC-01's ProfileBlockDto has no
// zone field and ANA-11's seven-zone model lands with BE-02 in sb-domain.
// `zoneOfHeightPermille` below applies the fixed style-guide §13 boundaries to
// the height the DTO carries — in this ONE place, so swapping to a DTO zone
// word later is a one-function change. The conflict is recorded in the PR body
// and a follow-up card tracks the zone field.

import "./WorkoutProfile.css";
import { t } from "../copy/strings";
import type { ProfileBlockDto, ProfileRepeatDto, WorkoutProfileDto } from "../ipc";
import { formatDuration, formatPercent, formatWatts } from "../lib/format";
import { SbElement } from "../lib/element";

export type ProfileMode = "thumbnail" | "full";

/** The scene the pure renderer returns; `svg` is the complete SVG string. */
export interface ProfileScene {
  readonly mode: ProfileMode;
  readonly width: number;
  readonly height: number;
  readonly svg: string;
}

export type ZoneWord = "z1" | "z2" | "z3" | "z4" | "z5" | "z6" | "z7";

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

// Full: the 358 x 240 phone profile panel (docs/penpot/master-gaps.md, the
// 390 panel's profile). Left gutter 86 holds two tick columns — the watts
// labels at the left, the `% FTP` labels against the axis (ADR-0008: §8.3
// "power axis in W and % FTP") — the top band holds the repeat bracket and
// its count, the bottom two rows hold the time-axis labels and the segment
// labels.
const FULL: Metrics = {
  width: 358,
  height: 240,
  plotLeft: 86,
  plotRight: 350,
  plotTop: 28,
  plotBottom: 190,
  bracketY: 18,
  bracketTickY: 25
};

const FULL_COUNT_BASELINE_Y = 13;
const FULL_TICK_LABEL_Y = 204;
const FULL_SEGMENT_LABEL_Y = 220;

// The two y-axis label columns of the left gutter: the watts labels sit 38 px
// left of the `% FTP` labels (both right-anchored, so 0 W / 0 % line up at the
// bottom and the numbers stay paired on every tick). 5.6 px/char puts a
// 6-character watts label ("2500 W") at x >= 8 inside the 358 viewBox.
const FULL_PERCENT_LABEL_OFFSET = 6;
const FULL_WATTS_LABEL_OFFSET = 44;

// Geometry-only constants (chart drawing, not domain values): the cadence
// line maps 40..140 rpm over the plot height; a segment label is drawn when
// its estimated 11 px width fits the block; time-axis labels keep >= 40 px
// pitch so two never touch. A pure string renderer has no text metrics — the
// per-character estimate is the documented stand-in.
const CADENCE_MIN_RPM = 40;
const CADENCE_SPAN_RPM = 100;
const LABEL_CHAR_WIDTH = 5.6;
const X_LABEL_MIN_PITCH = 40;

/**
 * The zone word of a block's target height (style-guide §13 / ANA-11):
 * Z1 < 56 %, Z2 56–75 %, Z3 76–90 %, Z4 91–105 %, Z5 106–120 %, Z6 121–150 %,
 * Z7 > 150 % (per-mille thresholds 560 / 760 / 910 / 1060 / 1210 / 1510).
 *
 * Temporary stand-in until RC-01's ProfileBlockDto carries the zone word
 * (BE-02's sb-domain model); the renderer is the only caller.
 */
export function zoneOfHeightPermille(heightPermille: number): ZoneWord {
  if (!Number.isFinite(heightPermille)) return "z1";
  if (heightPermille < 560) return "z1";
  if (heightPermille < 760) return "z2";
  if (heightPermille < 910) return "z3";
  if (heightPermille < 1060) return "z4";
  if (heightPermille < 1210) return "z5";
  if (heightPermille < 1510) return "z6";
  return "z7";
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
    if (candidate.length * LABEL_CHAR_WIDTH <= maxWidth) {
      current = candidate;
      continue;
    }
    if (current !== "") lines.push(current);
    if (word.length * LABEL_CHAR_WIDTH > maxWidth) return null;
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
  readonly zone: ZoneWord;
  readonly x: number;
  readonly right: number;
  readonly width: number;
  readonly top: number;
  readonly height: number;
}

interface PlotGeometry {
  readonly blocks: BlockGeometry[];
  readonly yMaxPermille: number;
  readonly plotWidth: number;
  readonly plotHeight: number;
}

function layout(profile: WorkoutProfileDto, metrics: Metrics): PlotGeometry {
  const source = Array.isArray(profile.blocks) ? profile.blocks : [];
  const plotWidth = metrics.plotRight - metrics.plotLeft;
  const plotHeight = metrics.plotBottom - metrics.plotTop;

  const durations = source.map((block) => {
    const value = Number(block.durationS);
    return Number.isFinite(value) && value > 0 ? value : 0;
  });
  const totalS = durations.reduce((sum, value) => sum + value, 0);

  let maxPermille = 0;
  for (const block of source) {
    const value = Number(block.heightPermille);
    if (Number.isFinite(value) && value > maxPermille) maxPermille = value;
  }
  // 100 % FTP is the reference ceiling; a target above it raises the ceiling
  // to the next 50 %-step so the axis label stays a clean whole number.
  const reference = Math.max(1000, maxPermille);
  const yMaxPermille = reference > 1000 ? Math.ceil(reference / 500) * 500 : 1000;

  const blocks: BlockGeometry[] = [];
  let offset = 0;
  source.forEach((block, position) => {
    const duration = durations[position] ?? 0;
    const x = totalS > 0 ? metrics.plotLeft + (plotWidth * offset) / totalS : metrics.plotLeft;
    const width = totalS > 0 ? (plotWidth * duration) / totalS : 0;
    const raw = Number(block.heightPermille);
    const clamped = Number.isFinite(raw) ? Math.max(0, Math.min(raw, yMaxPermille)) : 0;
    const height = plotHeight * (clamped / yMaxPermille);
    blocks.push({
      block,
      zone: zoneOfHeightPermille(clamped),
      x,
      right: x + width,
      width,
      top: metrics.plotBottom - height,
      height
    });
    offset += duration;
  });

  return { blocks, yMaxPermille, plotWidth, plotHeight };
}

function segmentMarkup(geometry: BlockGeometry): string {
  const fill = ZONE_FILLS[geometry.zone];
  const label = escapeXml(geometry.block.label ?? "");
  const kind = escapeXml(geometry.block.kind ?? "");
  return (
    `<g class="sb-workout-profile__segment" data-index="${geometry.block.index}"` +
    ` data-kind="${kind}" data-zone="${geometry.zone}">` +
    `<title>${label}</title>` +
    `<rect class="sb-workout-profile__block" data-index="${geometry.block.index}"` +
    ` x="${n(geometry.x)}" y="${n(geometry.top)}" width="${n(geometry.width)}"` +
    ` height="${n(geometry.height)}" fill="${fill}" stroke="${fill}"` +
    ` fill-opacity="0.4" stroke-width="1.5"/>` +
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

function gridlineMarkup(plot: PlotGeometry, metrics: Metrics): string {
  const parts: string[] = [];
  // Mid and top tick of the % FTP axis (the bottom tick is the baseline
  // itself), each carrying its number (style-guide §10: a grid without labels
  // is decoration). They sit behind the bars.
  for (const value of [plot.yMaxPermille / 2, plot.yMaxPermille]) {
    const y = metrics.plotBottom - (plot.plotHeight * value) / plot.yMaxPermille;
    parts.push(
      `<line class="sb-workout-profile__gridline" x1="${n(metrics.plotLeft)}" y1="${n(y)}"` +
        ` x2="${n(metrics.plotRight)}" y2="${n(y)}" stroke="var(--color-data-grid)" stroke-width="1"/>`
    );
  }
  return parts.join("");
}

function axisMarkup(plot: PlotGeometry, metrics: Metrics, ftpW: number): string {
  const parts: string[] = [];
  const ticks = [0, plot.yMaxPermille / 2, plot.yMaxPermille];

  // Axis rules: the left % FTP axis and the 0 % baseline.
  parts.push(
    `<line class="sb-workout-profile__axis" x1="${n(metrics.plotLeft)}" y1="${n(metrics.plotTop)}"` +
      ` x2="${n(metrics.plotLeft)}" y2="${n(metrics.plotBottom)}"` +
      ` stroke="var(--color-border-subtle)" stroke-width="1"/>`,
    `<line class="sb-workout-profile__axis" x1="${n(metrics.plotLeft)}" y1="${n(metrics.plotBottom)}"` +
      ` x2="${n(metrics.plotRight)}" y2="${n(metrics.plotBottom)}"` +
      ` stroke="var(--color-border-subtle)" stroke-width="1"/>`
  );

  // % FTP tick labels (heightPermille / 10 is the DTO's own percentage) and,
  // beside them, the watts tick labels of the same heights (ADR-0008):
  // round(permille × ftpW / 1000). A zero or non-finite base FTP omits the W
  // column defensively — never a "0 W" axis; the % FTP axis stays.
  const watts = Number.isFinite(ftpW) && ftpW > 0;
  for (const value of ticks) {
    const y = metrics.plotBottom - (plot.plotHeight * value) / plot.yMaxPermille;
    if (watts) {
      parts.push(
        `<text class="sb-workout-profile__axis-label-watts" x="${n(metrics.plotLeft - FULL_WATTS_LABEL_OFFSET)}"` +
          ` y="${n(y + 4)}" text-anchor="end">${escapeXml(formatWatts((value * ftpW) / 1000))}</text>`
      );
    }
    parts.push(
      `<text class="sb-workout-profile__axis-label" x="${n(metrics.plotLeft - FULL_PERCENT_LABEL_OFFSET)}"` +
        ` y="${n(y + 4)}" text-anchor="end">${escapeXml(formatPercent(value / 10))}</text>`
    );
  }

  // Segment boundaries: one vertical rule at every internal block boundary.
  for (let position = 0; position < plot.blocks.length - 1; position += 1) {
    const block = plot.blocks[position];
    if (block === undefined) continue;
    parts.push(
      `<line class="sb-workout-profile__boundary" x1="${n(block.right)}" y1="${n(metrics.plotTop)}"` +
        ` x2="${n(block.right)}" y2="${n(metrics.plotBottom)}"` +
        ` stroke="var(--color-border-subtle)" stroke-width="1"/>`
    );
  }

  // Time axis: every block boundary carries a tick (style-guide: the x axis
  // marks every block boundary, not a round-number grid); a tick is labelled
  // when it sits at least 40 px after the previous labelled one, the first
  // boundary is left-anchored and the last right-anchored.
  interface Boundary {
    readonly x: number;
    readonly seconds: number;
  }
  const boundaries: Boundary[] = [{ x: metrics.plotLeft, seconds: 0 }];
  let elapsedS = 0;
  for (const geometry of plot.blocks) {
    const duration = Number(geometry.block.durationS);
    elapsedS += Number.isFinite(duration) && duration > 0 ? duration : 0;
    boundaries.push({ x: geometry.right, seconds: elapsedS });
  }
  let lastLabelX = Number.NEGATIVE_INFINITY;
  boundaries.forEach((boundary, position) => {
    const isLast = position === boundaries.length - 1;
    parts.push(
      `<line class="sb-workout-profile__tick" x1="${n(boundary.x)}" y1="${n(metrics.plotBottom)}"` +
        ` x2="${n(boundary.x)}" y2="${n(metrics.plotBottom + 6)}"` +
        ` stroke="var(--color-text-secondary)" stroke-width="1"/>`
    );
    if (position > 0 && boundary.x - lastLabelX < X_LABEL_MIN_PITCH) return;
    lastLabelX = boundary.x;
    const anchor = position === 0 ? "start" : isLast ? "end" : "middle";
    const label = formatDuration(boundary.seconds * 1000);
    parts.push(
      `<text class="sb-workout-profile__axis-label" x="${n(boundary.x)}"` +
        ` y="${n(FULL_TICK_LABEL_Y)}" text-anchor="${anchor}">${escapeXml(label)}</text>`
    );
  });

  // Segment labels: the DTO's own block label, centred under its block, wrapped
  // into at most two lines when the 11 px estimate fits the block width. A
  // block too narrow for even that keeps its label as the segment's <title>
  // instead of printing a truncated one.
  for (const geometry of plot.blocks) {
    const label = geometry.block.label ?? "";
    if (label === "") continue;
    const lines = wrapLabel(label, geometry.width - 4);
    if (lines === null) continue;
    const widest = Math.max(...lines.map((line) => line.length)) * LABEL_CHAR_WIDTH;
    if (widest > plot.plotWidth) continue;
    const minX = metrics.plotLeft + widest / 2;
    const maxX = metrics.plotRight - widest / 2;
    const x = Math.max(minX, Math.min(maxX, geometry.x + geometry.width / 2));
    const spans = lines
      .map(
        (line, position) =>
          `<tspan x="${n(x)}" dy="${position === 0 ? 0 : 12}">${escapeXml(line)}</tspan>`
      )
      .join("");
    parts.push(
      `<text class="sb-workout-profile__segment-label" x="${n(x)}"` +
        ` y="${n(FULL_SEGMENT_LABEL_Y)}" text-anchor="middle">${spans}</text>`
    );
  }

  return parts.join("");
}

/**
 * Render a profile scene (WKT-05). Pure: same `profile` and `mode` -> the
 * identical SVG string.
 */
export function render(profile: WorkoutProfileDto, mode: ProfileMode): ProfileScene {
  const full = mode === "full";
  const metrics = full ? FULL : THUMBNAIL;
  const plot = layout(profile, metrics);

  const parts: string[] = [];
  // Full mode draws the gridlines behind the bars (they are the "behind" part
  // of the axis layer), then the bars, the cadence line over them, the repeat
  // bracket and finally the axis rules, ticks and labels on top.
  if (full) parts.push(gridlineMarkup(plot, metrics));
  for (const geometry of plot.blocks) {
    parts.push(segmentMarkup(geometry));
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

  protected render(): void {
    this.classList.add("sb-workout-profile");
    this.setAttribute("data-mode", this.#mode);
    this.innerHTML = render(this.#profile, this.#mode).svg;
  }
}

customElements.define("sb-workout-profile", WorkoutProfile);
