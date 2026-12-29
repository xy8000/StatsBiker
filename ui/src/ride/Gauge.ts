// <sb-gauge> — the zoned power gauge of 04 Workout (plan §3 order 15, UI-11;
// LIVE-01, WKT-26, NFR-59). A non-contract ride composite (Q17 = a): the
// frames draw it (04 Workout (gauge), group `gauge` 358 x 280) but no Penpot
// master exists yet, so it lives under ui/src/ride/, not ui/src/components/.
//
// ONE pure function `renderGauge(input) -> scene` turns the geometry inputs
// into the SVG string:
//   - a 240° arc, target at twelve o'clock (no mark for the target: the
//     centre of the band *is* the target), sweeping -120° … +120° clockwise;
//   - warning colour on the outer thirds and success colour on the middle
//     third, that middle BEING the tolerance band ±max(10 W, 5 % of target)
//     (style-guide §13, LIVE-01, ERG-02). The band half-width in watts
//     (`toleranceW`) is a geometry INPUT from the read contract — the gauge
//     only maps it onto the arc and never computes `max(10 W, 5 %)` itself;
//   - the arc spans ±15 % of the target (`DEVIATION_SPAN`), which is what
//     makes a ±5 % band a third of the arc rather than a seam: the band half
//     angle is `toleranceW / targetW / 0.15 x 120°`;
//   - the current value is a dot, 5 px in accent.brand with a 2 px canvas
//     ring, at `(power − target) / target / 0.15` of the half arc — a jump at
//     every sample and every block boundary (no needle, no easing, no
//     transition); beyond ±15 % the dot pins at the arc's end while the number
//     still carries the exact value;
//   - the readout inside the arc: the value 64/700, the unit on the 0.4 x
//     metric step (`--type-unit`), and the delta line `+15 W · effective FTP
//     225 W` (style-guide §10, WKT-19);
//   - `greyed` (WKT-26 free ride): no zone colours, no delta line, no dot —
//     and the SAME geometry: identical SVG box, identical child count and
//     identical arc paths, only the colours change (NFR-59 / NFR-27 shape
//     rule).
//
// The ERG-02 tolerance band arrives on the read contract as
// `LiveReadoutDto.toleranceW` (whole watts, from `sb_domain::erg_tolerance`),
// so `toleranceW` here is passed through as a geometry input and never
// computed.
//
// Purity: the same input always yields the identical SVG string — the
// renderer reads no clock, no random source, no DOM and no module state. The
// embedded text is the rounded number and the string catalogue, never DTO
// text, so no XML escaping is needed here.

import "./Gauge.css";
import { t } from "../copy/strings";
import { formatDeltaWatts, formatWatts } from "../lib/format";
import { SbElement } from "../lib/element";

export interface GaugeInput {
  /** Current power in watts; null = no power source (`N.A.`). */
  readonly powerW: number | null;
  /** The momentary target in watts (a ramp's target moves). */
  readonly targetW: number | null;
  /** The tolerance band half-width in watts, from the read contract. */
  readonly toleranceW: number | null;
  /** The live effective FTP for the delta line (style-guide §10). */
  readonly effectiveFtpW?: number | null;
  /** Free ride (WKT-26): no zone colours, no dot, no delta line. */
  readonly greyed?: boolean;
}

export interface GaugeScene {
  readonly greyed: boolean;
  /** The SVG box, in user units (the master's 358 x 280 gauge group). */
  readonly width: number;
  readonly height: number;
  readonly powerW: number | null;
  readonly targetW: number | null;
  /** `(power − target) / target / 0.15`, clamped to -1 … 1; null = no dot. */
  readonly deviationRatio: number | null;
  /** Signed dot angle from twelve o'clock, -120 … 120; null = no dot. */
  readonly dotAngleDeg: number | null;
  /** The dot's centre on the arc (mid radius); null when the dot is hidden. */
  readonly dotX: number | null;
  readonly dotY: number | null;
  /** Half of the tolerance band, in degrees around twelve o'clock (0 … 120). */
  readonly bandHalfAngleDeg: number;
  /** The band's full angular sweep in degrees (0 … 240). */
  readonly bandSweepDeg: number;
  /** The readout texts actually rendered. */
  readonly valueText: string;
  readonly unitText: string;
  readonly deltaText: string;
  readonly svg: string;
}

// The master's gauge geometry (04 Workout (gauge), group `gauge-graphic`
// 358 x 280 at frame 16, 80): one circle, centre at x 179 / y 149.5, arcs
// 10 px wide between radius 94.5 and 104.5 (mid radius 99.5). The readout
// baselines sit above the centre as the frame draws them.
export const GAUGE_WIDTH = 358;
export const GAUGE_HEIGHT = 280;
export const GAUGE_CENTRE_X = 179;
export const GAUGE_CENTRE_Y = 149.5;
export const GAUGE_RADIUS = 99.5;
export const GAUGE_STROKE_WIDTH = 10;
/** 240° arc: -120° … +120° from twelve o'clock. */
export const GAUGE_HALF_ARC_DEG = 120;
/** The arc spans ±15 % of the target — what makes a ±5 % band a third. */
export const GAUGE_DEVIATION_SPAN = 0.15;
export const GAUGE_DOT_RADIUS = 5;

const VALUE_BASELINE_Y = 145;
const UNIT_BASELINE_Y = 178;
const DELTA_BASELINE_Y = 191;

function finiteOrNull(value: number | null | undefined): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

/** Fixed two-decimal number text for the SVG string (stable across runs). */
function n(value: number): string {
  if (!Number.isFinite(value)) return "0";
  const rounded = Math.round(value * 100) / 100;
  return rounded === 0 ? "0" : String(rounded);
}

/** A point on the gauge circle at `angleDeg` from twelve o'clock (clockwise). */
function pointAt(angleDeg: number, radius: number): { x: number; y: number } {
  const radians = (angleDeg * Math.PI) / 180;
  return {
    x: GAUGE_CENTRE_X + radius * Math.sin(radians),
    y: GAUGE_CENTRE_Y - radius * Math.cos(radians)
  };
}

/** One clockwise arc path along the mid radius from startDeg to endDeg. */
function arcPath(startDeg: number, endDeg: number): string {
  const start = pointAt(startDeg, GAUGE_RADIUS);
  const end = pointAt(endDeg, GAUGE_RADIUS);
  const large = Math.abs(endDeg - startDeg) > 180 ? 1 : 0;
  return (
    `M ${n(start.x)} ${n(start.y)} A ${n(GAUGE_RADIUS)} ${n(GAUGE_RADIUS)} 0 ${large} 1` +
    ` ${n(end.x)} ${n(end.y)}`
  );
}

/** The delta line: `+15 W · effective FTP 225 W` (live, when known). */
function deltaCaption(deltaW: number, effectiveFtpW: number | null): string {
  const delta = formatDeltaWatts(deltaW);
  if (effectiveFtpW === null) return delta;
  return `${delta} · ${t("components.gauge.effectiveFtp")} ${formatWatts(effectiveFtpW)}`;
}

/** A positive finite target, or null when the value cannot drive the gauge. */
function positiveOrNull(value: number | null): number | null {
  return value !== null && value > 0 ? value : null;
}

/** The tolerance band's ratio of the ±15 % arc span (0 without a usable band). */
function bandRatioFor(targetW: number | null, toleranceW: number | null): number {
  if (targetW === null || toleranceW === null || toleranceW <= 0) return 0;
  return clamp(toleranceW / targetW / GAUGE_DEVIATION_SPAN, 0, 1);
}

/** The deviation from the momentary target on the ±15 % span, or null. */
function deviationRatioFor(
  greyed: boolean,
  targetW: number | null,
  powerW: number | null
): number | null {
  if (greyed || targetW === null || powerW === null) return null;
  return clamp((powerW - targetW) / targetW / GAUGE_DEVIATION_SPAN, -1, 1);
}

/** The dot's centre point at the given angle, or null when there is no dot. */
function dotAt(angleDeg: number | null): { x: number; y: number } | null {
  return angleDeg === null ? null : pointAt(angleDeg, GAUGE_RADIUS);
}

/** The three readout texts of the gauge (value, unit and delta caption). */
function readoutTexts(
  greyed: boolean,
  powerW: number | null,
  targetW: number | null,
  effectiveFtpW: number | null
): { valueText: string; unitText: string; deltaText: string } {
  const valueText = powerW === null ? t("common.notAvailable") : String(Math.round(powerW));
  const unitText = powerW === null ? "" : t("components.gauge.unit");
  const deltaText =
    greyed || powerW === null || targetW === null
      ? ""
      : deltaCaption(powerW - targetW, effectiveFtpW);
  return { valueText, unitText, deltaText };
}

/** One arc path of the gauge; a zero-span path is hidden, never dropped (NFR-59). */
function arcMarkup(className: string, startDeg: number, endDeg: number): string {
  const hidden = endDeg - startDeg <= 0 ? " visibility=\"hidden\"" : "";
  return `<path class="sb-gauge__arc ${className}" d="${arcPath(startDeg, endDeg)}"${hidden}/>`;
}

/** The dot element, parked at twelve o'clock while there is no dot. */
function dotMarkupFor(dot: { x: number; y: number } | null): string {
  const dotX = dot === null ? GAUGE_CENTRE_X : dot.x;
  const dotY = dot === null ? GAUGE_CENTRE_Y - GAUGE_RADIUS : dot.y;
  return (
    `<circle class="sb-gauge__dot" cx="${n(dotX)}" cy="${n(dotY)}" r="${GAUGE_DOT_RADIUS}"` +
    `${dot === null ? " visibility=\"hidden\"" : ""}/>`
  );
}

/** The complete SVG string of one gauge scene. */
function gaugeSvg(
  bandHalfAngleDeg: number,
  dot: { x: number; y: number } | null,
  readout: { valueText: string; unitText: string; deltaText: string }
): string {
  return (
    `<svg class="sb-gauge__svg" viewBox="0 0 ${GAUGE_WIDTH} ${GAUGE_HEIGHT}"` +
    ` role="img" aria-label="${t("components.gauge.label")}"` +
    ` preserveAspectRatio="xMidYMid meet">` +
    `<g class="sb-gauge__arcs">` +
    arcMarkup("sb-gauge__arc-left", -GAUGE_HALF_ARC_DEG, -bandHalfAngleDeg) +
    arcMarkup("sb-gauge__arc-right", bandHalfAngleDeg, GAUGE_HALF_ARC_DEG) +
    arcMarkup("sb-gauge__arc-band", -bandHalfAngleDeg, bandHalfAngleDeg) +
    `</g>` +
    dotMarkupFor(dot) +
    `<g class="sb-gauge__readout">` +
    `<text class="sb-gauge__value" x="${GAUGE_CENTRE_X}" y="${VALUE_BASELINE_Y}"` +
    ` text-anchor="middle">${readout.valueText}</text>` +
    `<text class="sb-gauge__unit" x="${GAUGE_CENTRE_X}" y="${UNIT_BASELINE_Y}"` +
    ` text-anchor="middle">${readout.unitText}</text>` +
    `<text class="sb-gauge__delta" x="${GAUGE_CENTRE_X}" y="${DELTA_BASELINE_Y}"` +
    ` text-anchor="middle">${readout.deltaText}</text>` +
    `</g>` +
    `</svg>`
  );
}

/**
 * Render the gauge scene. Pure: the same input always yields the identical
 * SVG string.
 */
export function renderGauge(input: GaugeInput): GaugeScene {
  const greyed = input.greyed === true;
  const powerW = finiteOrNull(input.powerW);
  const targetRAW = finiteOrNull(input.targetW);
  const targetW = positiveOrNull(targetRAW);
  const toleranceW = finiteOrNull(input.toleranceW);
  const effectiveFtpW = finiteOrNull(input.effectiveFtpW);

  // The tolerance band arrives as a figure (ERG-02: max(10 W, 5 % of target));
  // the gauge maps it onto the ±15 % arc and never computes it.
  const bandRatio = bandRatioFor(targetW, toleranceW);
  const bandHalfAngleDeg = bandRatio * GAUGE_HALF_ARC_DEG;
  const bandSweepDeg = 2 * bandHalfAngleDeg;

  // The dot: the deviation from the momentary target, mapped onto ±15 % and
  // pinned at the ends beyond it (LIVE-01).
  const deviationRatio = deviationRatioFor(greyed, targetW, powerW);
  const dotAngleDeg = deviationRatio === null ? null : deviationRatio * GAUGE_HALF_ARC_DEG;
  const dot = dotAt(dotAngleDeg);

  const readout = readoutTexts(greyed, powerW, targetW, effectiveFtpW);
  // Three arc paths in every state (left warning, right warning, the success
  // band on top); a zero-span path is hidden rather than dropped so the child
  // count never changes between live and greyed (NFR-59). The dot element is
  // always present; hidden in greyed and without a target or power reading
  // (parked at twelve o'clock).
  const svg = gaugeSvg(bandHalfAngleDeg, dot, readout);

  return {
    greyed,
    width: GAUGE_WIDTH,
    height: GAUGE_HEIGHT,
    powerW,
    targetW,
    deviationRatio,
    dotAngleDeg,
    dotX: dot === null ? null : dot.x,
    dotY: dot === null ? null : dot.y,
    bandHalfAngleDeg,
    bandSweepDeg,
    valueText: readout.valueText,
    unitText: readout.unitText,
    deltaText: readout.deltaText,
    svg
  };
}

/** Attribute strings -> finite number (null clears the figure). */
function toNumberOrNull(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  if (typeof input === "number") return Number.isFinite(input) ? input : null;
  const text = String(input).trim();
  if (text === "") return null;
  const value = Number(text);
  return Number.isFinite(value) ? value : null;
}

/** <sb-gauge> — the light-DOM host of one rendered gauge scene. */
export class Gauge extends SbElement {
  static readonly observedAttributes = ["power-w", "target-w", "tolerance-w", "effective-ftp-w", "greyed"];
  static override readonly booleanAttributes = ["greyed"];

  #powerW: number | null = null;
  #targetW: number | null = null;
  #toleranceW: number | null = null;
  #effectiveFtpW: number | null = null;
  #greyed = false;

  get powerW(): number | null {
    return this.#powerW;
  }

  set powerW(input: number | string | null) {
    const next = toNumberOrNull(input);
    if (next === this.#powerW) return;
    this.#powerW = next;
    this.#reflectFigure("power-w", next);
    this.requestRender();
  }

  get targetW(): number | null {
    return this.#targetW;
  }

  set targetW(input: number | string | null) {
    const next = toNumberOrNull(input);
    if (next === this.#targetW) return;
    this.#targetW = next;
    this.#reflectFigure("target-w", next);
    this.requestRender();
  }

  get toleranceW(): number | null {
    return this.#toleranceW;
  }

  set toleranceW(input: number | string | null) {
    const next = toNumberOrNull(input);
    if (next === this.#toleranceW) return;
    this.#toleranceW = next;
    this.#reflectFigure("tolerance-w", next);
    this.requestRender();
  }

  get effectiveFtpW(): number | null {
    return this.#effectiveFtpW;
  }

  set effectiveFtpW(input: number | string | null) {
    const next = toNumberOrNull(input);
    if (next === this.#effectiveFtpW) return;
    this.#effectiveFtpW = next;
    this.#reflectFigure("effective-ftp-w", next);
    this.requestRender();
  }

  get greyed(): boolean {
    return this.#greyed;
  }

  set greyed(input: boolean | string | null) {
    const next = input === true || input === "" || input === "true" || input === "greyed";
    if (next === this.#greyed) return;
    this.#greyed = next;
    this.reflectBoolean("greyed", next);
    this.requestRender();
  }

  /** The scene the last render produced (the pure function's output). */
  get scene(): GaugeScene {
    return renderGauge(this.input());
  }

  protected render(): void {
    this.classList.add("sb-gauge");
    this.setAttribute("data-state", this.#greyed ? "greyed" : "live");
    const scene = renderGauge(this.input());
    this.setAttribute("data-dot", scene.dotAngleDeg === null ? "hidden" : "shown");
    this.innerHTML = scene.svg;
  }

  private input(): GaugeInput {
    return {
      powerW: this.#powerW,
      targetW: this.#targetW,
      toleranceW: this.#toleranceW,
      effectiveFtpW: this.#effectiveFtpW,
      greyed: this.#greyed
    };
  }

  #reflectFigure(attribute: string, value: number | null): void {
    if (value === null) this.removeAttribute(attribute);
    else this.reflectString(attribute, String(value));
  }
}

if (!customElements.get("sb-gauge")) {
  customElements.define("sb-gauge", Gauge);
}
