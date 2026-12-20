// <sb-screen-free-ride-start> — the free-ride start step (v0.1.6 operator
// report 2026-12-20: a free ride started too fast).
//
// A Free ride tap (Home's entry and the ride-start screen's option) no longer
// calls `start_free_ride` immediately: the shell navigates here instead. The
// step draws the mode it will start (`Free ride · Manual resistance` — SIM
// with manual resistance, WKT-26) and exactly ONE primary action, `Start`.
//
// Pressing `Start` runs a visible 5 s countdown in the screen itself (the
// DSN-14 resuming card's five numbers 5 … 1 and five-segment lead-in track):
//   - the figure counts 5, 4, 3, 2, 1 in whole seconds, the track lights the
//     seconds left;
//   - `startFreeRide` is emitted on the host exactly once, when the full
//     5 000 ms have elapsed (the shell then calls `start_free_ride` and routes
//     `workout` with the snapshot) — no extra 1 Hz tick delay, no 6th second;
//   - leaving the screen during the countdown (back chevron, unmount) kills
//     the timer, so the ride never starts;
//   - a disabled `Start` ignores a second press: one countdown, one command.
// The planned-workout GO flow is untouched: it still starts at once.
//
// Compact/medium: the contract ScreenHeaderPhone (`Free ride`, with the back
// chevron) over the body, no tab bar (the step is inside the flow, like 02
// Choose workout and 03 Pre-ride check). Wide (≥ 1200 px): a LaptopShell route
// — the shell carries the header (with its back chevron) and the rail, and
// the screen draws the body in one centred column.
//
// Layout only: every colour, type step, radius and spacing comes from the
// token layer; the button is the contract ButtonPrimary.

import "./FreeRideStart.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { t } from "../copy/strings";
import {
  SbElement,
  setAttributeIfChanged,
  setHiddenIfChanged,
  setTextIfChanged
} from "../lib/element";
import type { ScreenContext } from "./screen";

/** The sb-action names of the free-ride start step. */
export const FREE_RIDE_START_ACTIONS = {
  /** The Start button's own action: begin the visible countdown (screen-local). */
  countdown: "startCountdown",
  /** Emitted on the host once the full countdown has elapsed: the shell calls
   * `start_free_ride` and opens the workout route with its snapshot. */
  launch: "startFreeRide"
} as const;

/** The countdown length in whole seconds (operator: 5 s, numbers 5 … 1). */
export const FREE_RIDE_COUNTDOWN_SECONDS = 5;

/** The countdown timer cadence: four looks a second keep the figure and the
 * launch close to the 5 000 ms mark without a 1 Hz overshoot. */
export const FREE_RIDE_COUNTDOWN_TICK_MS = 100;

const COUNTDOWN_MS = FREE_RIDE_COUNTDOWN_SECONDS * 1000;

type CountdownState = "idle" | "counting" | "launching";

interface FreeRideStartParts {
  readonly header: ScreenHeaderPhone;
  readonly body: HTMLDivElement;
  readonly mode: HTMLParagraphElement;
  readonly countdown: HTMLDivElement;
  readonly figure: HTMLParagraphElement;
  readonly leadIn: HTMLDivElement;
  readonly segments: readonly HTMLSpanElement[];
  readonly hint: HTMLParagraphElement;
  readonly actions: HTMLDivElement;
  readonly start: ButtonPrimary;
}

export class ScreenFreeRideStart extends SbElement {
  static observedAttributes = ["wide"];
  static override booleanAttributes = ["wide"];

  #wide = false;
  #parts: FreeRideStartParts | null = null;
  #state: CountdownState = "idle";
  #seconds = FREE_RIDE_COUNTDOWN_SECONDS;
  #countdownStart = 0;
  #timer: ReturnType<typeof setInterval> | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  /** True when the screen draws its wide composition (the LaptopShell route). */
  get wide(): boolean {
    return this.#wide;
  }

  set wide(value: boolean) {
    const next = value === true;
    if (next === this.#wide) return;
    this.#wide = next;
    this.reflectBoolean("wide", next);
    this.requestRender();
  }

  /** The countdown state for tests and the `data-state` attribute. */
  get state(): CountdownState {
    return this.#state;
  }

  /** The whole seconds the countdown figure currently shows. */
  get seconds(): number {
    return this.#seconds;
  }

  /**
   * Leaving the screen kills the countdown: when the shell unmounts the step
   * (back chevron, another route) nothing starts the ride.
   */
  disconnectedCallback(): void {
    this.stopTimer();
    if (this.#state === "counting") {
      this.#state = "idle";
      this.requestRender();
    }
  }

  protected render(): void {
    this.classList.add("sb-screen-free-ride-start");
    setAttributeIfChanged(this, "data-layout", this.#wide ? "wide" : "compact");
    setAttributeIfChanged(this, "data-state", this.#state);
    const parts = this.ensureParts();
    if (this.#wide) {
      // Wide: the LaptopShell owns the header and the rail; the phone header
      // is simply not attached.
      if (this.firstElementChild !== parts.body) this.replaceChildren(parts.body);
    } else if (this.firstElementChild !== parts.header) {
      this.replaceChildren(parts.header, parts.body);
    }
    this.renderCountdown(parts);
  }

  private ensureParts(): FreeRideStartParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-free-ride-start__header");
    header.applyProps({ title: t("screens.freeRideStart.title"), back: true });

    const body = document.createElement("div");
    body.className = "sb-screen-free-ride-start__body";

    const mode = document.createElement("p");
    mode.className = "sb-screen-free-ride-start__mode";
    mode.textContent = `${t("screens.workout.freeRide")} · ${t("screens.workout.manualResistance")}`;

    // The DSN-14 resuming card's countdown (5 … 1 over a five-segment track),
    // hidden until Start is pressed.
    const countdown = document.createElement("div");
    countdown.className = "sb-screen-free-ride-start__countdown";
    countdown.hidden = true;

    const caption = document.createElement("p");
    caption.className = "sb-screen-free-ride-start__countdown-caption";
    caption.textContent = t("screens.freeRideStart.startingIn");

    const figure = document.createElement("p");
    figure.className = "sb-screen-free-ride-start__countdown-figure";
    figure.setAttribute("aria-live", "polite");
    figure.textContent = String(FREE_RIDE_COUNTDOWN_SECONDS);

    const leadIn = document.createElement("div");
    leadIn.className = "sb-screen-free-ride-start__lead-in";
    const segments: HTMLSpanElement[] = [];
    for (let index = 0; index < FREE_RIDE_COUNTDOWN_SECONDS; index += 1) {
      const segment = document.createElement("span");
      segment.className = "sb-screen-free-ride-start__lead-in-segment";
      segment.setAttribute("data-lit", "false");
      segments.push(segment);
    }
    leadIn.append(...segments);
    countdown.append(caption, figure, leadIn);

    const hint = document.createElement("p");
    hint.className = "sb-screen-free-ride-start__hint";
    hint.textContent = t("screens.freeRideStart.hint");

    const actions = document.createElement("div");
    actions.className = "sb-screen-free-ride-start__actions";

    const start = document.createElement("sb-button-primary") as ButtonPrimary;
    start.applyProps({
      label: t("screens.freeRideStart.start"),
      action: FREE_RIDE_START_ACTIONS.countdown
    });

    actions.append(start);
    body.append(mode, hint, countdown, actions);

    this.#parts = { header, body, mode, countdown, figure, leadIn, segments, hint, actions, start };
    return this.#parts;
  }

  private renderCountdown(parts: FreeRideStartParts): void {
    const counting = this.#state !== "idle";
    setHiddenIfChanged(parts.countdown, !counting);
    setHiddenIfChanged(parts.hint, counting);
    parts.start.disabled = counting;
    if (!counting) return;
    setTextIfChanged(parts.figure, String(this.#seconds));
    parts.segments.forEach((segment, index) => {
      setAttributeIfChanged(segment, "data-lit", index < this.#seconds ? "true" : "false");
    });
  }

  // ---- the 5 s countdown ---------------------------------------------------

  private beginCountdown(): void {
    // One press, one countdown: a disabled Start cannot press again and a
    // synthetic second action is ignored while the timer runs.
    if (this.#state !== "idle") return;
    this.#state = "counting";
    this.#seconds = FREE_RIDE_COUNTDOWN_SECONDS;
    this.#countdownStart = Date.now();
    this.#timer = setInterval(() => this.tick(), FREE_RIDE_COUNTDOWN_TICK_MS);
    this.requestRender();
  }

  private tick(): void {
    const elapsed = Date.now() - this.#countdownStart;
    if (elapsed >= COUNTDOWN_MS) {
      this.stopTimer();
      this.#state = "launching";
      this.requestRender();
      this.emit("sb-action", { name: FREE_RIDE_START_ACTIONS.launch });
      return;
    }
    const remaining = FREE_RIDE_COUNTDOWN_SECONDS - Math.floor(elapsed / 1000);
    const seconds = Math.min(FREE_RIDE_COUNTDOWN_SECONDS, Math.max(1, remaining));
    if (seconds !== this.#seconds) {
      this.#seconds = seconds;
      this.requestRender();
    }
  }

  private stopTimer(): void {
    if (this.#timer === null) return;
    clearInterval(this.#timer);
    this.#timer = null;
  }

  private readonly onAction = (event: Event): void => {
    // Our own launch re-emit bubbles back to the host; ignore it.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;
    if (name === FREE_RIDE_START_ACTIONS.countdown) this.beginCountdown();
  };
}

if (!customElements.get("sb-screen-free-ride-start")) {
  customElements.define("sb-screen-free-ride-start", ScreenFreeRideStart);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenFreeRideStart | null = null;

/** Render the free-ride start step into the shell's screen host. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-free-ride-start") as ScreenFreeRideStart;
  screen.className = "sb-screen sb-screen-free-ride-start";
  screen.setAttribute("data-route", ctx.route);
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
}

/** The screen ignores the shell's DTO pushes; its state is the countdown only. */
export function update(_dto: unknown): void {
  // No DTO-backed state: the step renders the same copy on every push.
}

/** Remove everything mount created (the disconnect kills any running countdown). */
export function unmount(): void {
  if (active === null) return;
  active.remove();
  active = null;
}
