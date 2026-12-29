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
//   devices    the rail-foot device rows (`{ label, tone, state? }`; default the
//              master's three samples `Trainer · Kickr`, `Power · Assioma`,
//              `Heart rate · HRM` in the master's success tone). The app
//              always passes the real rows of `devices_state()` (ISSUE-234:
//              `<kind> · <name> · <state>`, every row with a live or
//              establishing link — `ready`, `degraded`, `connecting`,
//              `reconnecting` — `[]` when none is); an empty list hides the
//              whole strip (caption and rows), never a sample or a
//              placeholder. The tone drives the dot colour as `data-tone`
//              (`success` | `warning` | `danger`), the word beside it stays
//              the status word (§20 rule 3); a `connecting`/`reconnecting`
//              row draws the shared busy ring beside the word
//              (ui/src/lib/deviceStatus.ts).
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
import { createDeviceStatus } from "../lib/deviceStatus";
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

/** The semantic tone of one rail-foot device row (its dot colour). */
export type NavRailDeviceTone = "success" | "warning" | "danger";

/** One rail-foot device row: the whole line as text plus its tone. */
export type NavRailDeviceRow = {
  readonly label: string;
  readonly tone: NavRailDeviceTone;
  /**
   * DEV-05 state key of the device (the rail foot maps `devices_state()` rows
   * through `ui/src/lib/deviceRail.ts`): while it is `connecting` or
   * `reconnecting` the shared busy ring (`.sb-spinner`) sits beside the row's
   * word (ui/src/lib/deviceStatus.ts; style-guide §20 rule 8).
   */
  readonly state?: string;
};

/** The master's three sample device rows (component fallback; the app passes `devices_state()`). */
export function defaultNavDevices(): NavRailDeviceRow[] {
  return [
    { label: t("components.navRail.devices.trainer"), tone: "success" },
    { label: t("components.navRail.devices.power"), tone: "success" },
    { label: t("components.navRail.devices.heartRate"), tone: "success" }
  ];
}

/** Normalise one device row: unknown tones fall back to the master's success. */
function normaliseDeviceRow(row: NavRailDeviceRow): NavRailDeviceRow {
  const tone: NavRailDeviceTone =
    row.tone === "warning" || row.tone === "danger" ? row.tone : "success";
  const label = String(row.label);
  const state = typeof row.state === "string" && row.state !== "" ? row.state : undefined;
  return state === undefined ? { label, tone } : { label, tone, state };
}

/** One rail-foot device row element (its dot and the shared status line). */
function deviceRowElement(entry: NavRailDeviceRow): HTMLLIElement {
  const row = document.createElement("li");
  row.className = "sb-nav-rail__device";
  row.setAttribute("data-tone", entry.tone);
  const dot = document.createElement("span");
  dot.className = "sb-nav-rail__dot";
  dot.setAttribute("aria-hidden", "true");
  // The row line is the shared device status presentation: its word is
  // the whole `<kind> · <name> · <state>` label and, while the device is
  // connecting/reconnecting, the shared busy ring sits before it
  // (ui/src/lib/deviceStatus.ts; style-guide §20 rules 3 and 8).
  row.append(
    dot,
    createDeviceStatus({
      state: entry.state,
      word: entry.label,
      wordClass: "sb-nav-rail__device-label"
    })
  );
  return row;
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
  static readonly observedAttributes = ["active", "collapsed", "athlete"];
  static override readonly booleanAttributes = ["collapsed"];

  #active = "history";
  #collapsed = false;
  #devices: NavRailDeviceRow[] = defaultNavDevices();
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

  get devices(): readonly NavRailDeviceRow[] {
    return this.#devices;
  }

  set devices(value: readonly NavRailDeviceRow[]) {
    const next = Array.isArray(value) ? value.map(normaliseDeviceRow) : [];
    if (
      next.length === this.#devices.length &&
      next.every(
        (row, i) =>
          row.label === this.#devices[i]?.label &&
          row.tone === this.#devices[i]?.tone &&
          row.state === this.#devices[i]?.state
      )
    ) {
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
    this.#renderItems(parts.items, collapsed);
    const showStrip = this.#devices.length > 0;
    this.#renderStrip(parts, showStrip, collapsed);
    this.#renderAthlete(parts, showStrip, collapsed);
  }

  #renderItems(items: NavItemParts[], collapsed: boolean): void {
    for (const entry of items) {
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
  }

  #renderStrip(parts: NavRailParts, showStrip: boolean, collapsed: boolean): void {
    // A strip with no row is not rendered at all (ISSUE-234): no caption
    // above an empty list and never a sample row — the app passes the real
    // `devices_state()` rows (`[]` when nothing is live).
    parts.caption.textContent = t("components.navRail.caption");
    parts.caption.hidden = collapsed || !showStrip;
    parts.devices.hidden = collapsed || !showStrip;
    parts.devices.replaceChildren(...this.#devices.map(deviceRowElement));
  }

  #renderAthlete(parts: NavRailParts, showStrip: boolean, collapsed: boolean): void {
    // The athlete line (operator request 2026-12-20) is attached only while a
    // name is set and the rail is expanded — an empty name leaves the foot
    // caption + device rows only, with no divider and no placeholder. The
    // divider separates strip and name, so it is attached only when both are.
    const showAthlete = !collapsed && this.#athlete.trim() !== "";
    if (!showAthlete) {
      parts.divider.remove();
      parts.athlete.remove();
      return;
    }
    parts.athlete.textContent = this.#athlete;
    if (showStrip) {
      if (parts.divider.parentElement !== parts.foot) {
        parts.foot.append(parts.divider, parts.athlete);
      }
      return;
    }
    parts.divider.remove();
    if (parts.athlete.parentElement !== parts.foot) parts.foot.append(parts.athlete);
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
