// <sb-screen-free-ride-start> — the free-ride start step (v0.1.6 operator
// report 2026-12-20: a free ride started too fast).
//
// A Free ride tap (Home's entry and the ride-start screen's option) no longer
// calls `start_free_ride` immediately: the shell navigates here instead. The
// step draws the mode it will start (`Free ride · Manual resistance` — SIM
// with manual resistance, WKT-26) and exactly ONE primary action, `Start`.
//
// Pressing `Start` runs the shared DSN-14 lead-in countdown —
// `<sb-lead-in-countdown>` in self-running mode (`ui/src/lib/leadInCountdown`),
// the same component the 04 Workout paused/resuming card mounts:
//   - the figure counts 5, 4, 3, 2, 1 in whole seconds, the track lights the
//     seconds left;
//   - the component emits `sb-lead-in-complete` once, when the full 5 000 ms
//     have elapsed; the screen turns that into the single `startFreeRide`
//     action (the shell then calls `start_free_ride` and routes `workout`
//     with the snapshot) — no extra 1 Hz tick delay, no 6th second;
//   - leaving the screen during the countdown (back chevron, unmount) kills
//     the timer (the countdown's disconnectedCallback), so the ride never
//     starts;
//   - a disabled `Start` ignores a second press and a repeated completion
//     event: one countdown, one command.
// The planned-workout GO flow is untouched: it still starts at once.
//
// Unfinished ride (issue 462 finding 11): the step reads `home_state` on mount
// (`fetchUnfinishedRideId`, tolerant) and, while an unfinished ride waits,
// mounts the shared `<sb-unfinished-ride-offer>` instead of the mode line,
// hint, countdown and `Start` — no countdown runs and no launch is emitted.
//
// Compact/medium: the contract ScreenHeaderPhone (`Free ride`, with the back
// chevron) over the body, no tab bar (the step is inside the flow, like 02
// Choose workout and 03 Pre-ride check). Wide (≥ 1200 px): a LaptopShell route
// — the shell carries the header (with its back chevron) and the rail, and
// the screen draws the same full-width choice card the RideStart screen draws
// (v0.1.8 operator report 2026-12-20: "Wenn ich auf Freeride klicke, bekomme
// ich noch mal den Startscreen. Der ist zu klein"): one shared
// `.sb-option-card` (`lib/optionCard.css` — no own card look) filling the
// content column, with the title `Free ride`, the mode
// line, the hint, the countdown (centred figure) and the `Start` primary across
// the card width. The page gutter (style-guide §4, ISSUE-267) is the shell's
// 24 px content inset; the v0.1.8 bleed is superseded. The countdown is the
// one shared `<sb-lead-in-countdown>` in
// its `centered` opt-in (the paused dialog card keeps DSN-14 start alignment).
//
// Layout only: every colour, type step, radius and spacing comes from the
// token layer; the button is the contract ButtonPrimary and the countdown is
// the one shared <sb-lead-in-countdown>.

import "./FreeRideStart.css";
import "../lib/optionCard.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { t } from "../copy/strings";
import {
  SbElement,
  nullableTextProp,
  setAttributeIfChanged,
  setHiddenIfChanged
} from "../lib/element";
import {
  LeadInCountdown,
  LEAD_IN_COMPLETE
} from "../lib/leadInCountdown";
import {
  fetchUnfinishedRideId,
  SbUnfinishedRideOffer,
  UNFINISHED_OFFER_ACTIONS
} from "../lib/unfinishedRideOffer";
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

type CountdownState = "idle" | "counting" | "launching";

interface FreeRideStartParts {
  readonly header: ScreenHeaderPhone;
  readonly body: HTMLDivElement;
  /** The one wide choice card (the shared `.sb-option-card`); compact never attaches it. */
  readonly card: HTMLElement;
  readonly title: HTMLHeadingElement;
  readonly mode: HTMLParagraphElement;
  readonly countdown: LeadInCountdown;
  readonly hint: HTMLParagraphElement;
  readonly actions: HTMLDivElement;
  readonly start: ButtonPrimary;
  /** The shared unfinished-ride offer (issue 462 finding 11); attached only while blocked. */
  readonly offer: SbUnfinishedRideOffer;
}

function ensureChildren(host: HTMLElement, children: readonly HTMLElement[]): void {
  const current = host.children;
  if (current.length === children.length) {
    let same = true;
    for (let index = 0; index < children.length; index += 1) {
      if (current[index] !== children[index]) {
        same = false;
        break;
      }
    }
    if (same) return;
  }
  host.replaceChildren(...children);
}

export class ScreenFreeRideStart extends SbElement {
  static readonly observedAttributes = ["wide"];
  static override readonly booleanAttributes = ["wide"];

  #wide = false;
  #parts: FreeRideStartParts | null = null;
  #state: CountdownState = "idle";
  #unfinishedRideId: string | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
    this.addEventListener(LEAD_IN_COMPLETE, this.onCountdownComplete);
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

  /** The whole seconds the shared countdown currently shows. */
  get seconds(): number {
    return this.ensureParts().countdown.seconds;
  }

  /**
   * The unfinished ride waiting in the core, or null (issue 462 finding 11). While
   * set, the offer replaces the countdown card and nothing starts a ride.
   */
  get unfinishedRideId(): string | null {
    return this.#unfinishedRideId;
  }

  set unfinishedRideId(value: string | null) {
    const next = nullableTextProp(value);
    if (next === this.#unfinishedRideId) return;
    this.#unfinishedRideId = next;
    this.requestRender();
  }

  /**
   * Leaving the screen kills the countdown: the countdown's own
   * disconnectedCallback stops the timer, and the step returns to idle so a
   * re-attached screen offers `Start` again — nothing starts the ride.
   */
  disconnectedCallback(): void {
    if (this.#state !== "idle") {
      this.#state = "idle";
      this.requestRender();
    }
  }

  protected render(): void {
    this.classList.add("sb-screen-free-ride-start");
    setAttributeIfChanged(this, "data-layout", this.#wide ? "wide" : "compact");
    const parts = this.ensureParts();
    const blocked = this.#unfinishedRideId !== null;
    // A gate that appears mid-countdown cancels it: nothing launches (issue 462).
    if (blocked && this.#state !== "idle") this.#state = "idle";
    setAttributeIfChanged(this, "data-state", this.#state);
    parts.offer.rideId = this.#unfinishedRideId ?? "";
    if (this.#wide) {
      // Wide: the LaptopShell owns the header and the rail; the phone header
      // is simply not attached. The body carries the one full-width choice
      // card (the shared `.sb-option-card`) with its title, the mode line, the
      // hint, the countdown and the Start action in one fixed order. While an
      // unfinished ride waits (issue 462), the offer stands in for all but the title.
      ensureChildren(
        parts.card,
        blocked
          ? [parts.title, parts.offer]
          : [parts.title, parts.mode, parts.hint, parts.countdown, parts.actions]
      );
      ensureChildren(parts.body, [parts.card]);
      if (this.firstElementChild !== parts.body) this.replaceChildren(parts.body);
    } else {
      // Compact: the body carries the same nodes directly (no card, no
      // second title — the phone header carries `Free ride`).
      ensureChildren(
        parts.body,
        blocked
          ? [parts.offer]
          : [parts.mode, parts.hint, parts.countdown, parts.actions]
      );
      if (this.firstElementChild !== parts.header) {
        this.replaceChildren(parts.header, parts.body);
      }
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

    // The wide choice card (the shared RideStart card look) and its title;
    // compact leaves both detached (the phone header carries the title).
    const card = document.createElement("section");
    card.className = "sb-option-card sb-screen-free-ride-start__card";

    const title = document.createElement("h2");
    title.className = "sb-option-card__title";
    title.textContent = t("screens.freeRideStart.title");

    const mode = document.createElement("p");
    mode.className = "sb-screen-free-ride-start__mode";
    mode.textContent = `${t("screens.workout.freeRide")} · ${t("screens.workout.manualResistance")}`;

    // The one shared DSN-14 lead-in countdown (self-running), on its own
    // surface card; hidden until Start is pressed. `centered` opts the figure
    // into the middle of the card (v0.1.8 operator report: "die Zahl bitte
    // zentrieren, nicht linksbuendig"); the paused dialog card stays
    // DSN-14 start-aligned.
    const countdown = document.createElement("sb-lead-in-countdown") as LeadInCountdown;
    countdown.classList.add("sb-screen-free-ride-start__countdown");
    countdown.applyProps({
      caption: t("screens.freeRideStart.startingIn"),
      seconds: FREE_RIDE_COUNTDOWN_SECONDS,
      selfRunning: true,
      surface: true,
      centered: true
    });
    countdown.hidden = true;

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

    // The shared unfinished-ride offer (issue 462 finding 11); attached to the
    // body/card only while an unfinished ride waits (render).
    const offer = document.createElement("sb-unfinished-ride-offer") as SbUnfinishedRideOffer;

    this.#parts = { header, body, card, title, mode, countdown, hint, actions, start, offer };
    return this.#parts;
  }

  private renderCountdown(parts: FreeRideStartParts): void {
    const counting = this.#state !== "idle";
    setHiddenIfChanged(parts.countdown, !counting);
    setHiddenIfChanged(parts.hint, counting);
    parts.start.disabled = counting;
  }

  // ---- the 5 s countdown (owned by <sb-lead-in-countdown>) -----------------

  private beginCountdown(): void {
    // One press, one countdown: a disabled Start cannot press again and a
    // synthetic second action is ignored while the countdown runs. An
    // unfinished ride (issue 462) never starts one.
    if (this.#state !== "idle" || this.#unfinishedRideId !== null) return;
    this.#state = "counting";
    this.requestRender();
    this.ensureParts().countdown.start();
  }

  private readonly onCountdownComplete = (): void => {
    // One countdown, one launch: a repeated completion is ignored (a blocked
    // screen is always idle — render cancels a countdown the gate interrupts).
    if (this.#state !== "counting") return;
    this.#state = "launching";
    this.requestRender();
    this.emit("sb-action", { name: FREE_RIDE_START_ACTIONS.launch });
  };

  private readonly onAction = (event: Event): void => {
    // Our own launch re-emit bubbles back to the host; ignore it.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;
    if (name === UNFINISHED_OFFER_ACTIONS.resume) {
      // The offer is the one start path while an unfinished ride waits (issue 462).
      this.emit("sb-action", {
        name: UNFINISHED_OFFER_ACTIONS.resume,
        route: "workout",
        rideId: this.#unfinishedRideId
      });
      return;
    }
    if (name === UNFINISHED_OFFER_ACTIONS.startFresh) {
      this.emit("sb-action", { name: UNFINISHED_OFFER_ACTIONS.startFresh, route: "choose" });
      return;
    }
    if (name === FREE_RIDE_START_ACTIONS.countdown) this.beginCountdown();
  };
}

if (!customElements.get("sb-screen-free-ride-start")) {
  customElements.define("sb-screen-free-ride-start", ScreenFreeRideStart);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenFreeRideStart | null = null;

/** Read `home_state` once for the unfinished-ride gate (tolerant, issue 462). */
function load(screen: ScreenFreeRideStart): void {
  void fetchUnfinishedRideId().then((rideId) => {
    if (active === screen) screen.unfinishedRideId = rideId;
  });
}

/** Render the free-ride start step into the shell's screen host. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-free-ride-start") as ScreenFreeRideStart;
  screen.className = "sb-screen sb-screen-free-ride-start";
  screen.dataset.route = ctx.route;
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
  load(screen);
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
