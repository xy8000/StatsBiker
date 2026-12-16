// <sb-zone-progress-bar> — the workout progress bar of 04 Workout (plan §3
// order 15, UI-11; LIVE-11, WKT-26, style-guide §15). A non-contract ride
// composite (Q17 = a): the frames draw it (04's `progress-bar`, 358 x 12)
// but no Penpot master exists yet, so it lives under ui/src/ride/, not
// ui/src/components/.
//
// ONE pure function `barGeometry(input) -> geometry` turns the read
// contract's overview segments into the bar:
//   - time-proportional across the whole plan: each segment's width is its
//     `durationS` share of the plan total (a 20-minute block is four times a
//     5-minute one, LIVE-11);
//   - coloured per segment's `zone` word (`z1` … `z7`, ANA-11) through the
//     zone tokens in ZoneProgressBar.css;
//   - the completed part whitened: per segment, the share of that segment
//     already ridden gets a --color-progress-overlay sheet over the zone
//     colour (white at 85 %, style-guide §15) — a hard edge, never a gradient;
//   - no labels, no ticks, no scrolling, no animation beyond the linear
//     advance (the stylesheet carries no transition);
//   - `freeRide` (WKT-26): no plan, no zones — one neutral elapsed bar in
//     --color-border-strong on a --color-border-subtle track.
//
// Recorded conflict (PR body): LIVE-11 asks for that neutral elapsed bar on a
// free ride while WKT-26 and the `07 Free ride` frame draw no bar at all; this
// card's scope names the neutral bar, so the component renders it and the
// screen card (UI-13) decides whether to mount the bar on a free ride.
//
// Props:
//   segments            one entry per plan block: `{ zone, durationS }` —
//                       `LiveReadoutDto.overview` fits it structurally.
//   progress-permille   0 … 1000, the plan progress from the read contract.
//   free-ride           boolean; the neutral elapsed bar.

import "./ZoneProgressBar.css";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";

export interface ZoneSegmentInput {
  /** The ANA-11 zone word, `z1` … `z7`. */
  readonly zone: string;
  readonly durationS: number;
}

export interface ZoneBarInput {
  readonly segments: ReadonlyArray<ZoneSegmentInput>;
  /** Progress through the plan, 0 … 1000 per-mille. */
  readonly progressPermille: number;
  readonly freeRide?: boolean;
}

export interface ZoneSegmentGeometry {
  /** Position in the rendered bar (the data-index of the DOM segment). */
  readonly index: number;
  readonly zone: string;
  readonly durationS: number;
  /** The segment's width share of the whole bar, per-mille 0 … 1000. */
  readonly sharePermille: number;
  /** The completed part of this segment, per-mille of the segment. */
  readonly completedPermille: number;
}

export interface ZoneBarGeometry {
  readonly freeRide: boolean;
  readonly progressPermille: number;
  /** Free ride only: the elapsed width of the neutral bar, 0 … 1000. */
  readonly elapsedPermille: number;
  /** Plan segments in plan order; empty on a free ride or without a plan. */
  readonly segments: ReadonlyArray<ZoneSegmentGeometry>;
}

const MAX_PERMILLE = 1000;

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

/** One decimal is enough for a 358 px-wide bar (0.1 ‰ = 0.036 px). */
function round1(value: number): number {
  return Math.round(value * 10) / 10;
}

function finiteOrZero(value: number | null | undefined): number {
  return typeof value === "number" && Number.isFinite(value) ? value : 0;
}

/** The bar's geometry: widths proportional to `durationS`, completed shares. */
export function barGeometry(input: ZoneBarInput): ZoneBarGeometry {
  const progressPermille = clamp(finiteOrZero(input.progressPermille), 0, MAX_PERMILLE);
  const freeRide = input.freeRide === true;

  if (freeRide) {
    return {
      freeRide: true,
      progressPermille,
      elapsedPermille: progressPermille,
      segments: []
    };
  }

  const source = Array.isArray(input.segments) ? input.segments : [];
  const durations = source.map((segment) => {
    const value = finiteOrZero(segment.durationS);
    return value > 0 ? value : 0;
  });
  const total = durations.reduce((sum, value) => sum + value, 0);
  if (total <= 0) {
    return { freeRide: false, progressPermille, elapsedPermille: 0, segments: [] };
  }

  const riddenS = (progressPermille / MAX_PERMILLE) * total;
  const segments: ZoneSegmentGeometry[] = [];
  let offsetS = 0;
  source.forEach((segment, position) => {
    const durationS = durations[position] ?? 0;
    if (durationS <= 0) return;
    const completedS = clamp(riddenS - offsetS, 0, durationS);
    segments.push({
      index: segments.length,
      zone: String(segment.zone ?? ""),
      durationS,
      sharePermille: round1((durationS / total) * MAX_PERMILLE),
      completedPermille: round1((completedS / durationS) * MAX_PERMILLE)
    });
    offsetS += durationS;
  });

  return {
    freeRide: false,
    progressPermille,
    elapsedPermille: progressPermille,
    segments
  };
}

/** Attribute strings -> finite number, keeping the current value otherwise. */
function toNumber(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  if (typeof input === "number") return Number.isFinite(input) ? input : null;
  const text = String(input).trim();
  if (text === "") return null;
  const value = Number(text);
  return Number.isFinite(value) ? value : null;
}

function segmentSignature(segments: ReadonlyArray<ZoneSegmentInput>): string {
  return segments.map((segment) => `${segment.zone}:${segment.durationS}`).join("|");
}

/** <sb-zone-progress-bar> — the light-DOM host of the bar. */
export class ZoneProgressBar extends SbElement {
  static observedAttributes = ["progress-permille", "free-ride"];
  static override booleanAttributes = ["free-ride"];

  #segments: ReadonlyArray<ZoneSegmentInput> = [];
  #signature = "";
  #progressPermille = 0;
  #freeRide = false;

  get segments(): ReadonlyArray<ZoneSegmentInput> {
    return this.#segments;
  }

  set segments(value: ReadonlyArray<ZoneSegmentInput> | null) {
    const next = Array.isArray(value)
      ? value.map((segment) => ({
          zone: String(segment.zone ?? ""),
          durationS: Number(segment.durationS)
        }))
      : [];
    const signature = segmentSignature(next);
    if (signature === this.#signature) return;
    this.#segments = next;
    this.#signature = signature;
    this.requestRender();
  }

  get progressPermille(): number {
    return this.#progressPermille;
  }

  set progressPermille(input: number | string | null) {
    const next = toNumber(input);
    if (next === null || next === this.#progressPermille) return;
    this.#progressPermille = next;
    this.reflectString("progress-permille", String(next));
    this.requestRender();
  }

  get freeRide(): boolean {
    return this.#freeRide;
  }

  set freeRide(input: boolean | string | null) {
    const next = input === true || input === "" || input === "true" || input === "free-ride";
    if (next === this.#freeRide) return;
    this.#freeRide = next;
    this.reflectBoolean("free-ride", next);
    this.requestRender();
  }

  /** The geometry the last render used (the pure function's output). */
  get geometry(): ZoneBarGeometry {
    return barGeometry(this.input());
  }

  protected render(): void {
    this.classList.add("sb-zone-progress-bar");
    this.setAttribute("role", "img");
    this.setAttribute("aria-label", t("components.zoneProgressBar.label"));
    this.setAttribute("data-state", this.#freeRide ? "free-ride" : "workout");
    const geometry = barGeometry(this.input());

    if (geometry.freeRide) {
      this.replaceChildren(this.elapsedChild(geometry.elapsedPermille));
      return;
    }
    this.replaceChildren(...geometry.segments.map((segment) => this.segmentChild(segment)));
  }

  private input(): ZoneBarInput {
    return {
      segments: this.#segments,
      progressPermille: this.#progressPermille,
      freeRide: this.#freeRide
    };
  }

  private segmentChild(segment: ZoneSegmentGeometry): HTMLSpanElement {
    const element = document.createElement("span");
    element.className = "sb-zone-progress-bar__segment";
    element.setAttribute("data-zone", segment.zone);
    element.setAttribute("data-index", String(segment.index));
    // Time-proportional width (LIVE-11): flex-grow is the block's duration in
    // seconds; the segments share the row in those proportions.
    element.style.setProperty("flex-grow", String(segment.durationS));

    const completed = document.createElement("span");
    completed.className = "sb-zone-progress-bar__completed";
    completed.style.setProperty("width", `${segment.completedPermille / 10}%`);
    element.append(completed);
    return element;
  }

  private elapsedChild(elapsedPermille: number): HTMLSpanElement {
    const element = document.createElement("span");
    element.className = "sb-zone-progress-bar__elapsed";
    element.style.setProperty("width", `${elapsedPermille / 10}%`);
    return element;
  }
}

if (!customElements.get("sb-zone-progress-bar")) {
  customElements.define("sb-zone-progress-bar", ZoneProgressBar);
}
