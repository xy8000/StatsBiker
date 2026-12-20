// cmp / nav-rail -> NavRail (contract: docs/design-system/component-contract.json;
// laptop navigation rail, master 240 x 900; five nav items with icon + label,
// rail-foot with a DEVICES caption, three device rows and — only when the
// athlete's own display name is set — the athlete name under a 1 px divider;
// tokens color.accent.brand, color.bg.subtle, color.bg.surface,
// color.border.subtle, color.status.success, color.text.secondary).
//
// Light DOM, class `.sb-nav-rail` on the host. Regions in fixed order (NFR-30):
// the five-item list ride, workouts, history, devices, settings, then the
// foot (caption, device rows, optional divider + athlete). render() owns the
// host's children and builds the parts once, then updates text, hidden flags
// and the active marker.
//
// Props (the master's layer names in brackets):
//   active     the active item id (`ride | workouts | history | devices |
//              settings`); default `history` — the master's visible active-bar
//              (every copy switches it). The active item carries the 3 px
//              accent.brand bar at its leading edge alone and `aria-current`
//              (style-guide §19; master-gaps: the active-bg slot stays hidden
//              and unused).
//   collapsed  boolean attribute: the 64 px icon rail of responsive.md §3 R4
//              for the 1200…1439 band. Set by the LaptopShell from its media
//              query, expressed as the `.sb-nav-rail-collapsed` class — never
//              from a JS width read. Labels, caption and device rows are
//              hidden; every item keeps its aria-label.
//   devices    the rail-foot device lines (default the master's three samples:
//              `Trainer · Kickr`, `Power · Assioma`, `Heart rate · HRM`, type
//              first then the product — style-guide §19).
//   athlete    the athlete's own display name (operator request 2026-12-20):
//              the rail-foot line under a 1 px divider, shown only while
//              non-empty — there is no placeholder default. `""` (the
//              default) attaches neither the divider nor the line.
//
// Interaction: each item is a native <button type="button"> (tabbable, Enter
// and Space activate it) emitting ONE bubbling `sb-action` `{ name: "nav",
// item }`. Components never navigate — the shell decides what an item shows.

import "./NavRail.css";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";

/** The sb-action name a nav item emits; detail carries `{ item }`. */
export const NAV_RAIL_ACTION = "nav";

/** The five rail items of style-guide §19, in the master's fixed order. */
export const NAV_RAIL_ITEMS = ["ride", "workouts", "history", "devices", "settings"] as const;

export type NavRailItem = (typeof NAV_RAIL_ITEMS)[number];

const ITEM_KEYS: Readonly<
  Record<NavRailItem, { icon: Parameters<typeof t>[0]; label: Parameters<typeof t>[0] }>
> = {
  ride: { icon: "components.navRail.items.ride.icon", label: "components.navRail.items.ride.label" },
  workouts: {
    icon: "components.navRail.items.workouts.icon",
    label: "components.navRail.items.workouts.label"
  },
  history: {
    icon: "components.navRail.items.history.icon",
    label: "components.navRail.items.history.label"
  },
  devices: {
    icon: "components.navRail.items.devices.icon",
    label: "components.navRail.items.devices.label"
  },
  settings: {
    icon: "components.navRail.items.settings.icon",
    label: "components.navRail.items.settings.label"
  }
};

/** The master's three sample device lines (type first, then the product). */
export function defaultNavDevices(): string[] {
  return [
    t("components.navRail.devices.trainer"),
    t("components.navRail.devices.power"),
    t("components.navRail.devices.heartRate")
  ];
}

interface NavItemParts {
  readonly id: NavRailItem;
  readonly item: HTMLLIElement;
  readonly button: HTMLButtonElement;
  readonly icon: HTMLSpanElement;
  readonly label: HTMLSpanElement;
}

interface NavRailParts {
  readonly nav: HTMLElement;
  readonly list: HTMLUListElement;
  readonly items: NavItemParts[];
  readonly foot: HTMLElement;
  readonly caption: HTMLSpanElement;
  readonly devices: HTMLUListElement;
  readonly divider: HTMLHRElement;
  readonly athlete: HTMLSpanElement;
}

export class NavRail extends SbElement {
  static observedAttributes = ["active", "collapsed", "athlete"];
  static override booleanAttributes = ["collapsed"];

  #active = "history";
  #collapsed = false;
  #devices: string[] = defaultNavDevices();
  #athlete = "";
  #parts: NavRailParts | null = null;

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

  get collapsed(): boolean {
    return this.#collapsed;
  }

  set collapsed(value: boolean) {
    const next = Boolean(value);
    if (next === this.#collapsed) return;
    this.#collapsed = next;
    this.reflectBoolean("collapsed", next);
    this.requestRender();
  }

  get devices(): readonly string[] {
    return this.#devices;
  }

  set devices(value: readonly string[]) {
    const next = Array.isArray(value) ? value.map((line) => String(line)) : [];
    if (next.length === this.#devices.length && next.every((line, i) => line === this.#devices[i])) {
      return;
    }
    this.#devices = next;
    this.requestRender();
  }

  get athlete(): string {
    return this.#athlete;
  }

  set athlete(value: string) {
    const next = value ?? "";
    if (next === this.#athlete) return;
    this.#athlete = next;
    this.reflectString("athlete", next);
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-nav-rail");
    this.classList.toggle("sb-nav-rail-collapsed", this.#collapsed);
    this.setAttribute("role", "navigation");
    this.setAttribute("aria-label", t("components.navRail.label"));

    const parts = this.ensureParts();
    const collapsed = this.#collapsed;

    for (const entry of parts.items) {
      const keys = ITEM_KEYS[entry.id];
      const label = t(keys.label);
      const active = entry.id === this.#active;
      entry.icon.textContent = t(keys.icon);
      entry.label.textContent = label;
      entry.label.hidden = collapsed;
      entry.button.setAttribute("aria-label", label);
      entry.button.setAttribute("data-item", entry.id);
      entry.button.setAttribute("data-active", active ? "true" : "false");
      entry.button.setAttribute("data-collapsed", collapsed ? "true" : "false");
      if (active) entry.button.setAttribute("aria-current", "page");
      else entry.button.removeAttribute("aria-current");
    }

    parts.caption.textContent = t("components.navRail.caption");
    parts.caption.hidden = collapsed;
    parts.devices.hidden = collapsed;
    parts.devices.replaceChildren(
      ...this.#devices.map((line) => {
        const row = document.createElement("li");
        row.className = "sb-nav-rail__device";
        const dot = document.createElement("span");
        dot.className = "sb-nav-rail__dot";
        dot.setAttribute("aria-hidden", "true");
        const text = document.createElement("span");
        text.className = "sb-nav-rail__device-label";
        text.textContent = line;
        row.append(dot, text);
        return row;
      })
    );
    // The athlete line (operator request 2026-12-20) is attached only while a
    // name is set and the rail is expanded — an empty name leaves the foot
    // caption + device rows only, with no divider and no placeholder.
    const showAthlete = !collapsed && this.#athlete.trim() !== "";
    if (showAthlete) {
      parts.athlete.textContent = this.#athlete;
      if (parts.divider.parentElement !== parts.foot) {
        parts.foot.append(parts.divider, parts.athlete);
      }
    } else {
      parts.divider.remove();
      parts.athlete.remove();
    }
  }

  private ensureParts(): NavRailParts {
    if (this.#parts !== null) return this.#parts;

    const list = document.createElement("ul");
    list.className = "sb-nav-rail__items";
    const items: NavItemParts[] = [];
    for (const id of NAV_RAIL_ITEMS) {
      const item = document.createElement("li");
      item.className = "sb-nav-rail__item";
      const button = document.createElement("button");
      button.type = "button";
      button.className = "sb-nav-rail__button";
      button.addEventListener("click", () => {
        this.emit("sb-action", { name: NAV_RAIL_ACTION, item: id });
      });
      const icon = document.createElement("span");
      icon.className = "sb-nav-rail__icon";
      icon.setAttribute("aria-hidden", "true");
      const label = document.createElement("span");
      label.className = "sb-nav-rail__label";
      button.append(icon, label);
      item.append(button);
      list.append(item);
      items.push({ id, item, button, icon, label });
    }

    const foot = document.createElement("div");
    foot.className = "sb-nav-rail__foot";
    const caption = document.createElement("span");
    caption.className = "sb-nav-rail__caption";
    const devices = document.createElement("ul");
    devices.className = "sb-nav-rail__devices";
    const divider = document.createElement("hr");
    divider.className = "sb-nav-rail__divider";
    const athlete = document.createElement("span");
    athlete.className = "sb-nav-rail__athlete";
    foot.append(caption, devices);

    const nav = document.createElement("div");
    nav.className = "sb-nav-rail__body";
    nav.append(list, foot);
    this.replaceChildren(nav);
    this.#parts = { nav, list, items, foot, caption, devices, divider, athlete };
    return this.#parts;
  }
}

if (!customElements.get("sb-nav-rail")) {
  customElements.define("sb-nav-rail", NavRail);
}
