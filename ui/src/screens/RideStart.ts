// <sb-screen-ride-start> — the Ride start screen (v0.1.6, operator report
// 2026-12-20): the entry behind the Ride nav item (NavRail and phone tab bar)
// when no ride is active. It sits between the workout library and a free ride
// and offers exactly the two ways to start:
//   - `Choose workout` (ButtonPrimary) — opens the workout library (`choose`,
//     the same destination as Home's `Start workout`);
//   - `Free ride` (ButtonSecondary) — emits the same `freeRide` action Home's
//     entry does, so the shell's `start_free_ride` handler starts the ride and
//     seeds the 04 Workout route (WKT-26).
// Nothing starts a ride on mount: the answers are a route and a command.
//
// Compact/medium: the contract ScreenHeaderPhone (`Ride`) over the two
// actions, with the phone tab bar at the bottom and the `ride` slot active —
// the screen is a nav destination, so the bar stays reachable. Wide (≥ 1200
// px): L01-family rail destination — the LaptopShell carries the header
// (`Ride`, `ride` active in the rail) and the screen draws the two actions in
// one centred column, without the phone header or tab bar.
//
// Layout only: every colour, type step, radius and spacing comes from the
// token layer; the buttons are the contract ButtonPrimary / ButtonSecondary.

import "./RideStart.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";
import { SbTabBar } from "../lib/tabBar";
import type { ScreenContext } from "./screen";

/** The sb-action names the ride-start screen handles (and the shell observes). */
export const RIDE_START_ACTIONS = {
  chooseWorkout: "chooseWorkout",
  freeRide: "freeRide"
} as const;

interface RideStartParts {
  readonly header: ScreenHeaderPhone;
  readonly body: HTMLDivElement;
  readonly actions: HTMLDivElement;
  readonly choose: ButtonPrimary;
  readonly freeRide: ButtonSecondary;
  readonly tabBar: SbTabBar;
}

export class ScreenRideStart extends SbElement {
  static observedAttributes = ["wide"];
  static override booleanAttributes = ["wide"];

  #wide = false;
  #parts: RideStartParts | null = null;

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

  protected render(): void {
    this.classList.add("sb-screen-ride-start");
    this.setAttribute("data-layout", this.#wide ? "wide" : "compact");
    const parts = this.ensureParts();
    if (this.#wide) {
      // Wide: the LaptopShell owns the header and the rail; the phone header
      // and tab bar are simply not attached.
      if (this.firstElementChild !== parts.body) this.replaceChildren(parts.body);
      return;
    }
    if (this.firstElementChild !== parts.header) {
      this.replaceChildren(parts.header, parts.body, parts.tabBar);
    }
  }

  private ensureParts(): RideStartParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-ride-start__header");
    header.applyProps({ title: t("screens.rideStart.title"), back: false });

    const body = document.createElement("div");
    body.className = "sb-screen-ride-start__body";

    const actions = document.createElement("div");
    actions.className = "sb-screen-ride-start__actions";

    const choose = document.createElement("sb-button-primary") as ButtonPrimary;
    choose.applyProps({
      label: t("screens.rideStart.chooseWorkout"),
      action: RIDE_START_ACTIONS.chooseWorkout
    });

    const freeRide = document.createElement("sb-button-secondary") as ButtonSecondary;
    freeRide.applyProps({
      label: t("screens.rideStart.freeRide"),
      action: RIDE_START_ACTIONS.freeRide
    });

    actions.append(choose, freeRide);
    body.append(actions);

    const tabBar = document.createElement("sb-tab-bar") as SbTabBar;
    tabBar.active = "ride";

    this.#parts = { header, body, actions, choose, freeRide, tabBar };
    return this.#parts;
  }

  private readonly onAction = (event: Event): void => {
    // Our own re-emit bubbles back to the host; ignore it.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;

    switch (name) {
      case RIDE_START_ACTIONS.chooseWorkout:
        this.emit("sb-action", { name: RIDE_START_ACTIONS.chooseWorkout, route: "choose" });
        break;
      case RIDE_START_ACTIONS.freeRide:
        // Opens the free-ride start step (v0.1.6 operator report 2026-12-20),
        // the same destination Home's Free ride entry reaches: one `Start`,
        // then the visible 5 s countdown before the ride runs.
        this.emit("sb-action", {
          name: RIDE_START_ACTIONS.freeRide,
          route: "freeRideStart"
        });
        break;
      default:
        break;
    }
  };
}

if (!customElements.get("sb-screen-ride-start")) {
  customElements.define("sb-screen-ride-start", ScreenRideStart);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenRideStart | null = null;

/** Render the ride-start screen into the shell's screen host. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-ride-start") as ScreenRideStart;
  screen.className = "sb-screen sb-screen-ride-start";
  screen.setAttribute("data-route", ctx.route);
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
}

/** The screen has no read of its own; the shell may deliver nothing to it. */
export function update(_dto: unknown): void {
  // No DTO-backed state: the two actions are static.
}

/** Remove everything mount created. */
export function unmount(): void {
  if (active === null) return;
  active.remove();
  active = null;
}
