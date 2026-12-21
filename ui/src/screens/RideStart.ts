// <sb-screen-ride-start> — the Ride start screen (v0.1.6, operator report
// 2026-12-20; v0.1.7 design pass): the entry behind the Ride nav item
// (NavRail and phone tab bar) when no ride is active. It sits between the
// workout library and a free ride and offers exactly the two ways to start:
//   - `Choose workout` (ButtonPrimary) — opens the workout library (`choose`,
//     the same destination as Home's `Start workout`);
//   - `Free ride` (ButtonSecondary) — opens the free-ride start step (one
//     `Start` and the visible 5 s countdown before `start_free_ride`).
// Nothing starts a ride on mount: the answers are a route and a command.
//
// Design (operator report 2026-12-20: "wo befinde ich mich auf der Ride-Seite,
// … das sieht fuer mich ein bisschen unpassend aus"): the screen follows the
// other wide screens — the header carries the title `Ride` and the one
// subtitle that says where the athlete is (`Choose a workout or ride freely.`)
// in the LaptopShell header on the laptop and as the intro line under the
// phone header on the compact screen — and the two options are two choice
// cards in one grid (one column on the phone, two equal columns filling the
// content column on the laptop). The page gutter (style-guide §4, ISSUE-267)
// is 24 px on the wide screen via the shell content slot; the v0.1.8 "no
// gutter at the sides" bleed is superseded by the operator decision
// 2026-12-21. A card uses the shared
// `.sb-option-card` geometry (`lib/optionCard.css`: surface, 1 px border,
// 18/600 title, 13/400 caption, the contract button pinned to the bottom) and
// is not interactive itself: the contract ButtonPrimary / ButtonSecondary is
// the one control (the Settings screen's rule). No new component: one
// screen-local option builder draws both cards.
//
// Compact/medium: the contract ScreenHeaderPhone (`Ride`; the subtitle slot
// stays hidden — it is a row beside the title) over the intro and the option
// cards, with the phone tab bar at the bottom and the `ride` slot active —
// the screen is a nav destination, so the bar stays reachable. Wide (≥ 1200
// px): L01-family rail destination — the LaptopShell carries the header
// (`Ride` + subtitle, `ride` active in the rail) and the screen draws the
// option grid (the intro line is hidden), without the phone header or tab
// bar.
//
// Layout only: every colour, type step, radius and spacing comes from the
// token layer; the buttons are the contract ButtonPrimary / ButtonSecondary.

import "./RideStart.css";
import "../lib/optionCard.css";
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

/** One choice of the ride-start screen (the card and its one action). */
export interface RideStartOption {
  readonly id: "chooseWorkout" | "freeRide";
  readonly title: string;
  readonly caption: string;
  readonly actionLabel: string;
  readonly actionName: string;
  readonly primary: boolean;
}

/** The two choices in order: the planned workout first, the free ride second. */
export function rideStartOptions(): RideStartOption[] {
  return [
    {
      id: "chooseWorkout",
      title: t("screens.rideStart.workoutTitle"),
      caption: t("screens.rideStart.workoutCaption"),
      actionLabel: t("screens.rideStart.chooseWorkout"),
      actionName: RIDE_START_ACTIONS.chooseWorkout,
      primary: true
    },
    {
      id: "freeRide",
      title: t("screens.rideStart.freeRideTitle"),
      caption: t("screens.rideStart.freeRideCaption"),
      actionLabel: t("screens.rideStart.freeRide"),
      actionName: RIDE_START_ACTIONS.freeRide,
      primary: false
    }
  ];
}

interface RideStartOptionParts {
  readonly root: HTMLElement;
  readonly title: HTMLHeadingElement;
  readonly caption: HTMLParagraphElement;
  readonly button: ButtonPrimary | ButtonSecondary;
}

interface RideStartParts {
  readonly header: ScreenHeaderPhone;
  readonly body: HTMLDivElement;
  readonly options: HTMLDivElement;
  readonly cards: readonly RideStartOptionParts[];
  readonly tabBar: SbTabBar;
}

export class ScreenRideStart extends SbElement {
  static observedAttributes = ["wide"];
  static override booleanAttributes = ["wide"];

  #wide = false;
  #parts: RideStartParts | null = null;

  /**
   * Report the wide LaptopShell header (title, subtitle) — set by mount from
   * ScreenContext.setHeader; null in compact.
   */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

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
      // and tab bar are simply not attached. The subtitle travels through
      // ScreenContext.setHeader like L02's sensor line.
      this.setHeader?.(t("screens.rideStart.title"), t("screens.rideStart.subtitle"));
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
    header.applyProps({
      title: t("screens.rideStart.title"),
      back: false
    });

    const body = document.createElement("div");
    body.className = "sb-screen-ride-start__body";

    // Compact: the one-line explanation sits under the phone header as body
    // copy (the ScreenHeaderPhone subtitle slot is a row beside the title —
    // the phone header keeps the title alone); wide hides it because the
    // LaptopShell header subtitle carries the same sentence.
    const intro = document.createElement("p");
    intro.className = "sb-screen-ride-start__intro";
    intro.textContent = t("screens.rideStart.subtitle");

    const options = document.createElement("div");
    options.className = "sb-screen-ride-start__options";

    const cards = rideStartOptions().map((option) => this.createOption(option));
    options.append(...cards.map((card) => card.root));
    body.append(intro, options);

    const tabBar = document.createElement("sb-tab-bar") as SbTabBar;
    tabBar.active = "ride";

    this.#parts = { header, body, options, cards, tabBar };
    return this.#parts;
  }

  private createOption(option: RideStartOption): RideStartOptionParts {
    const root = document.createElement("section");
    root.className = "sb-option-card sb-screen-ride-start__option";
    root.setAttribute("data-option", option.id);

    const title = document.createElement("h2");
    title.className = "sb-option-card__title";
    title.textContent = option.title;

    const caption = document.createElement("p");
    caption.className = "sb-option-card__caption";
    caption.textContent = option.caption;

    const action = document.createElement("div");
    action.className = "sb-option-card__action";

    const button: ButtonPrimary | ButtonSecondary = option.primary
      ? (document.createElement("sb-button-primary") as ButtonPrimary)
      : (document.createElement("sb-button-secondary") as ButtonSecondary);
    button.applyProps({ label: option.actionLabel, action: option.actionName });

    action.append(button);
    root.append(title, caption, action);
    return { root, title, caption, button };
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
  screen.setHeader = ctx.setHeader ?? null;
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
}

/** The screen has no read of its own; the shell may deliver nothing to it. */
export function update(_dto: unknown): void {
  // No DTO-backed state: the two options are static.
}

/** Remove everything mount created. */
export function unmount(): void {
  if (active === null) return;
  active.setHeader = null;
  active.remove();
  active = null;
}
