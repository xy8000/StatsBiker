// <sb-tab-bar> — the phone tab bar (UI-24, Q27 = a).
//
// Non-contract module: the design system has no adopted tab-bar master (the
// contract's `cmp / tab-bar` carries 0 instances; 01 Home and 13 History
// hand-build the same four-slot bar), so Q27 = a builds the drawn bar as a
// `ui/src/lib/` module instead of a contract component. It sits on the phone
// composition of `home` and `history` only — the laptop has the NavRail.
//
// Light DOM, class `.sb-tab-bar` on the host. Four slots in the master's
// fixed order (NFR-30): Home · Workouts · Ride · History. Each slot is a
// native <button type="button"> carrying the frame's glyph (aria-hidden) over
// its caption label (11/400, the frame's tab-bar text). The active slot turns
// brand colour on glyph and label and 600 on the label plus `aria-current` —
// a state never carried by colour alone (style-guide §2 rule 3; audit P2).
//
// Props:
//   active   the active slot id (`home | workouts | ride | history`); default
//            `home` (01 Home is the entry). Reflects to the `active`
//            attribute.
//
// A click emits ONE bubbling `sb-action` `{ name: "nav", item }` — the same
// action name the wide NavRail emits, so the shell answers both navigation
// surfaces in one place. The module never navigates and never reads a route.

import "./tabBar.css";
import "./compactFooterBar.css";
import { t, type StringKey } from "../copy/strings";
import { SbElement } from "./element";

/** The sb-action name a tab emits; detail carries `{ item }` (the NavRail's). */
export const TAB_BAR_ACTION = "nav";

/** The four slots of the phone bar in the master's fixed order. */
export const TAB_BAR_ITEMS = ["home", "workouts", "ride", "history"] as const;

export type TabBarItem = (typeof TAB_BAR_ITEMS)[number];

const ITEM_KEYS: Readonly<
  Record<TabBarItem, { icon: StringKey; label: StringKey }>
> = {
  home: { icon: "components.tabBar.items.home.icon", label: "components.tabBar.items.home.label" },
  workouts: {
    icon: "components.tabBar.items.workouts.icon",
    label: "components.tabBar.items.workouts.label"
  },
  ride: { icon: "components.tabBar.items.ride.icon", label: "components.tabBar.items.ride.label" },
  history: {
    icon: "components.tabBar.items.history.icon",
    label: "components.tabBar.items.history.label"
  }
};

interface TabSlotParts {
  readonly id: TabBarItem;
  readonly button: HTMLButtonElement;
  readonly glyph: HTMLSpanElement;
  readonly label: HTMLSpanElement;
}

export class SbTabBar extends SbElement {
  static readonly observedAttributes = ["active"];

  #active = "home";
  #parts: TabSlotParts[] | null = null;

  /** The active slot id; default `home`. */
  get active(): string {
    return this.#active;
  }

  set active(value: string) {
    const next = value ?? "";
    if (next === this.#active) return;
    this.#active = next;
    this.reflectString("active", next);
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-tab-bar", "sb-compact-footer-bar");
    this.setAttribute("role", "navigation");
    this.setAttribute("aria-label", t("components.tabBar.label"));
    // Reflect the effective active slot so the attribute always names it
    // (a fresh bar is on `home` without a setter call).
    this.reflectString("active", this.#active);

    for (const part of this.ensureParts()) {
      const keys = ITEM_KEYS[part.id];
      const active = part.id === this.#active;
      part.glyph.textContent = t(keys.icon);
      part.label.textContent = t(keys.label);
      part.button.setAttribute("data-item", part.id);
      part.button.setAttribute("data-active", active ? "true" : "false");
      if (active) part.button.setAttribute("aria-current", "page");
      else part.button.removeAttribute("aria-current");
    }
  }

  private ensureParts(): TabSlotParts[] {
    if (this.#parts !== null) return this.#parts;

    const parts = TAB_BAR_ITEMS.map((id) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "sb-tab-bar__slot";
      button.addEventListener("click", () => {
        this.emit("sb-action", { name: TAB_BAR_ACTION, item: id });
      });

      const glyph = document.createElement("span");
      glyph.className = "sb-tab-bar__glyph";
      glyph.setAttribute("aria-hidden", "true");

      const label = document.createElement("span");
      label.className = "sb-tab-bar__label";

      button.append(glyph, label);
      return { id, button, glyph, label };
    });

    this.replaceChildren(...parts.map((part) => part.button));
    this.#parts = parts;
    return parts;
  }
}

if (!customElements.get("sb-tab-bar")) {
  customElements.define("sb-tab-bar", SbTabBar);
}
