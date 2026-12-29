// <sb-lead-in-countdown> — one shared lead-in countdown (v0.1.7 operator
// report 2026-12-20: "die normalen 5 Sekunden Countdown sollten hier einfach
// wieder verwendet werden" and "hoer auf, Komponenten doppelt zu entwickeln").
//
// The DSN-14 lead-in look — caption over the large figure over the
// five-segment track — existed twice: the 04 Workout paused/resuming card
// (`Workout.ts`) and the free-ride start step (`FreeRideStart.ts`, with its
// own 100 ms timer). Both screens now mount this one component and no screen
// keeps its own countdown DOM or CSS.
//
// It is a non-contract shared module beside `ftpStepper.ts` / `tabBar.ts` /
// `menu.ts` / `iconButton.ts`: the component-coverage gate only admits Penpot
// contract codeNames under `ui/src/components/`, so a shared screen composite
// lives here (Penpot is shut down, so no new master can be read).
//
// Two modes:
//   - DTO-driven (default): the calling screen owns the values — `caption`,
//     `figure` (the frozen `ELAPSED` time on the resuming card that is NOT the
//     countdown figure), optional `context` line and `seconds` (how many of
//     the `segments` are lit; 0 hides the track, the paused card's state).
//     No timer, no arithmetic: the screen passes `resumeSeconds(live)` in.
//   - self-running (`self-running` attribute): the component owns the
//     countdown — `start()` counts `seconds` (default `segments`, five) down
//     to 1, updates `figure` and the lit segments itself, and emits one
//     bubbling `sb-lead-in-complete` when the full duration has elapsed.
//     `stop()` (and `disconnectedCallback`) kills the timer and resets the
//     figure, so leaving the step never fires a late completion.
//
// Props:
//   caption      overline 12/600 uppercase (`ELAPSED`, `Starting in`); "" hides.
//   figure       the large metric figure (controlled mode); "" hides.
//   context      the one 13/400 context line (`Sweet Spot · interval 6 of 7`);
//                "" hides.
//   seconds      whole seconds 1…segments that light the track (0 = hidden);
//                in self-running mode the starting seconds.
//   segments     total track segments (default 5, DSN-14).
//   surface      boolean: the host draws the surface card itself (the
//                free-ride start step on the canvas); absent inside a dialog.
//   self-running boolean: the component runs the countdown timer.
//   centered     boolean: the readout's text is centred in its card (the
//                free-ride start step, v0.1.8); absent leaves the DSN-14
//                start alignment of the paused dialog card.

import "./leadInCountdown.css";
import {
  SbElement,
  setAttributeIfChanged,
  setHiddenIfChanged,
  setTextIfChanged,
  textProp
} from "./element";

/** The five segments of the DSN-14 lead-in track. */
export const LEAD_IN_SEGMENTS = 5;

/** The timer cadence: four looks a second keep the figure and the completion
 * close to the exact millisecond mark without a 1 Hz overshoot. */
export const LEAD_IN_TICK_MS = 100;

/** The event the self-running mode emits once the countdown has elapsed. */
export const LEAD_IN_COMPLETE = "sb-lead-in-complete";

const DEFAULT_SEGMENTS = LEAD_IN_SEGMENTS;

/** A whole-number text as an integer, else null. */
function parseCount(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  const text = typeof input === "number" ? String(input) : input.trim();
  if (text === "") return null;
  const value = Number(text);
  return Number.isFinite(value) ? Math.trunc(value) : null;
}

/**
 * Which of the `segments` track segments are lit for `seconds` (DSN-14:
 * `Resuming in 3` with 3 of 5 lit; a fresh countdown starts fully lit).
 */
export function leadInLit(seconds: number, segments: number = LEAD_IN_SEGMENTS): boolean[] {
  const total = Math.max(1, Math.trunc(segments));
  const lit = Math.min(total, Math.max(0, Math.trunc(seconds)));
  const result: boolean[] = [];
  for (let index = 0; index < total; index += 1) result.push(index < lit);
  return result;
}

interface LeadInCountdownParts {
  caption: HTMLParagraphElement;
  figure: HTMLParagraphElement;
  context: HTMLParagraphElement;
  track: HTMLDivElement;
  segments: HTMLSpanElement[];
}

export class LeadInCountdown extends SbElement {
  static readonly observedAttributes = [
    "caption",
    "figure",
    "context",
    "seconds",
    "segments",
    "surface",
    "self-running",
    "centered"
  ];
  static override readonly booleanAttributes = ["surface", "self-running", "centered"];

  #caption = "";
  #figure = "";
  #context = "";
  #seconds = 0;
  #segments = DEFAULT_SEGMENTS;
  #surface = false;
  #selfRunning = false;
  #centered = false;
  #running = false;
  #startSeconds = DEFAULT_SEGMENTS;
  #startedAt = 0;
  #timer: ReturnType<typeof setInterval> | null = null;
  #parts: LeadInCountdownParts | null = null;

  get caption(): string {
    return this.#caption;
  }

  set caption(value: string | null) {
    const next = textProp(value);
    if (next === this.#caption) return;
    this.#caption = next;
    this.reflectString("caption", next);
    this.requestRender();
  }

  get figure(): string {
    return this.#figure;
  }

  set figure(value: string | null) {
    const next = textProp(value);
    if (next === this.#figure) return;
    this.#figure = next;
    this.reflectString("figure", next);
    this.requestRender();
  }

  get context(): string {
    return this.#context;
  }

  set context(value: string | null) {
    const next = textProp(value);
    if (next === this.#context) return;
    this.#context = next;
    this.reflectString("context", next);
    this.requestRender();
  }

  /** Whole seconds shown on the track; 0 hides the track. */
  get seconds(): number {
    return this.#seconds;
  }

  set seconds(input: number | string | null | undefined) {
    const parsed = parseCount(input);
    const next = parsed === null ? 0 : Math.max(0, parsed);
    if (next === this.#seconds) return;
    this.#seconds = next;
    this.reflectString("seconds", String(next));
    this.requestRender();
  }

  /** The number of track segments (default the DSN-14 five). */
  get segments(): number {
    return this.#segments;
  }

  set segments(input: number | string | null | undefined) {
    const parsed = parseCount(input);
    if (parsed === null || parsed < 1) return;
    if (parsed === this.#segments) return;
    this.#segments = parsed;
    this.reflectString("segments", String(parsed));
    this.requestRender();
  }

  /** True when the host draws its own surface card (free-ride start step). */
  get surface(): boolean {
    return this.#surface;
  }

  set surface(value: boolean | string | null) {
    const next = value === true || value === "" || value === "true";
    if (next === this.#surface) return;
    this.#surface = next;
    this.reflectBoolean("surface", next);
    this.requestRender();
  }

  /** True when the component owns the countdown timer (free-ride start). */
  get selfRunning(): boolean {
    return this.#selfRunning;
  }

  set selfRunning(value: boolean | string | null) {
    const next = value === true || value === "" || value === "true";
    if (next === this.#selfRunning) return;
    this.#selfRunning = next;
    this.reflectBoolean("self-running", next);
    if (!next) this.stop();
    this.requestRender();
  }

  /** True when the readout's text is centred in its card (free-ride step). */
  get centered(): boolean {
    return this.#centered;
  }

  set centered(value: boolean | string | null) {
    const next = value === true || value === "" || value === "true";
    if (next === this.#centered) return;
    this.#centered = next;
    this.reflectBoolean("centered", next);
    this.requestRender();
  }

  /** True while the self-running countdown is ticking. */
  get running(): boolean {
    return this.#running;
  }

  /**
   * Begin the self-running countdown. A no-op outside self-running mode and
   * while a countdown is already running (one press, one countdown).
   */
  start(): void {
    if (!this.#selfRunning || this.#running) return;
    const startSeconds = this.#seconds > 0 ? Math.min(this.#seconds, this.#segments) : this.#segments;
    this.#startSeconds = startSeconds;
    this.#seconds = startSeconds;
    this.#running = true;
    this.#startedAt = Date.now();
    this.reflectString("seconds", String(startSeconds));
    this.#timer = setInterval(() => this.tick(), LEAD_IN_TICK_MS);
    this.requestRender();
  }

  /** Kill a running countdown and reset it to the starting figure. */
  stop(): void {
    this.stopTimer();
    if (!this.#running) return;
    this.#running = false;
    this.#seconds = this.#startSeconds;
    this.reflectString("seconds", String(this.#seconds));
    this.requestRender();
  }

  /** Leaving the DOM aborts a running countdown (the ride never starts). */
  disconnectedCallback(): void {
    this.stop();
  }

  protected render(): void {
    this.classList.add("sb-lead-in-countdown");
    setAttributeIfChanged(this, "data-running", this.#running ? "true" : "false");
    const parts = this.ensureParts();

    setHiddenIfChanged(parts.caption, this.#caption === "");
    setTextIfChanged(parts.caption, this.#caption);

    const figure = this.#selfRunning ? String(this.#seconds) : this.#figure;
    setHiddenIfChanged(parts.figure, figure === "");
    setTextIfChanged(parts.figure, figure);

    setHiddenIfChanged(parts.context, this.#context === "");
    setTextIfChanged(parts.context, this.#context);

    this.syncSegments(parts);
    const lit = leadInLit(this.#seconds, this.#segments);
    parts.segments.forEach((segment, index) => {
      setAttributeIfChanged(segment, "data-lit", lit[index] === true ? "true" : "false");
    });
    setHiddenIfChanged(parts.track, this.#seconds <= 0);
  }

  private ensureParts(): LeadInCountdownParts {
    if (this.#parts !== null) return this.#parts;

    const caption = document.createElement("p");
    caption.className = "sb-lead-in-countdown__caption";

    const figure = document.createElement("p");
    figure.className = "sb-lead-in-countdown__figure";
    figure.setAttribute("aria-live", "polite");

    const context = document.createElement("p");
    context.className = "sb-lead-in-countdown__context";

    const track = document.createElement("div");
    track.className = "sb-lead-in-countdown__track";

    this.replaceChildren(caption, figure, context, track);
    this.#parts = { caption, figure, context, track, segments: [] };
    return this.#parts;
  }

  private syncSegments(parts: LeadInCountdownParts): void {
    if (parts.segments.length === this.#segments) return;
    const segments: HTMLSpanElement[] = [];
    for (let index = 0; index < this.#segments; index += 1) {
      const segment = document.createElement("span");
      segment.className = "sb-lead-in-countdown__segment";
      segment.dataset.lit = "false";
      segments.push(segment);
    }
    parts.track.replaceChildren(...segments);
    parts.track.style.setProperty(
      "grid-template-columns",
      `repeat(${this.#segments}, minmax(0, 1fr))`
    );
    parts.segments = segments;
  }

  private tick(): void {
    const elapsed = Date.now() - this.#startedAt;
    if (elapsed >= this.#startSeconds * 1000) {
      this.stopTimer();
      this.#running = false;
      this.emit(LEAD_IN_COMPLETE);
      this.requestRender();
      return;
    }
    const remaining = this.#startSeconds - Math.floor(elapsed / 1000);
    const seconds = Math.min(this.#startSeconds, Math.max(1, remaining));
    if (seconds === this.#seconds) return;
    this.#seconds = seconds;
    this.reflectString("seconds", String(seconds));
    this.requestRender();
  }

  private stopTimer(): void {
    if (this.#timer === null) return;
    clearInterval(this.#timer);
    this.#timer = null;
  }
}

if (!customElements.get("sb-lead-in-countdown")) {
  customElements.define("sb-lead-in-countdown", LeadInCountdown);
}
