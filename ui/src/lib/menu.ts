// <sb-menu> — the phone overflow menu (UI-28; docs/penpot/menu-overlay.md).
//
// Non-contract module under `ui/src/lib/` like the tab bar (Q27 = a): the
// design file's one menu surface is a scrim over the screen (the dialog
// family's scrim opacity -> --color-overlay-scrim) and a 190 px card
// right-aligned under the header's `⋯` slot. The rows carry the destinations
// that have no visible control of their own; the first row of the design's
// overlay is `Export ride · FIT`, the phone's one export entry (DATA-05).
//
// Light DOM, class `.sb-menu` on the host. Props:
//   open   boolean attribute — closed renders nothing and is `hidden` (the
//          host is position: fixed, so a closed menu must take no hit area);
//   rows   property only — `{ action, label }` entries in visual order; each
//          is a native `<button type="button" role="menuitem">` carrying its
//          sb-action name in `data-action`;
//   label  the card's accessible name (role="menu" aria-label).
//
// A row click emits ONE bubbling `sb-action` `{ name: row.action }`; a scrim
// tap or Escape emits `sb-action` `{ name: MENU_CLOSE_ACTION }` — the owner
// holds the open state and decides what the row means. The module never
// navigates and never reads a route.

import "./menu.css";
import { SbElement } from "./element";

/** The sb-action a scrim tap or Escape emits (the owner closes the menu). */
export const MENU_CLOSE_ACTION = "menuClose";

/** One row of the menu: its sb-action name and its visible label. */
export interface MenuRow {
  readonly action: string;
  readonly label: string;
}

export class SbMenu extends SbElement {
  static readonly observedAttributes = ["open", "label"];
  static override readonly booleanAttributes = ["open"];

  #open = false;
  #label = "";
  #rows: MenuRow[] = [];

  /** True while the scrim and the card are shown. */
  get open(): boolean {
    return this.#open;
  }

  set open(value: boolean) {
    const next = Boolean(value);
    if (next === this.#open) return;
    this.#open = next;
    this.reflectBoolean("open", next);
    this.requestRender();
  }

  /** The card's accessible name (`role="menu"` aria-label). */
  get label(): string {
    return this.#label;
  }

  set label(value: string) {
    const next = value ?? "";
    if (next === this.#label) return;
    this.#label = next;
    this.requestRender();
  }

  /** The rows in visual order. */
  get rows(): readonly MenuRow[] {
    return this.#rows;
  }

  set rows(value: readonly MenuRow[]) {
    const next = Array.isArray(value) ? [...value] : [];
    this.#rows = next;
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-menu");
    this.hidden = !this.#open;
    if (!this.#open) {
      document.removeEventListener("keydown", this.onKeydown);
      this.replaceChildren();
      return;
    }
    // One document listener while open (render may run more than once).
    document.removeEventListener("keydown", this.onKeydown);
    document.addEventListener("keydown", this.onKeydown);

    const scrim = document.createElement("div");
    scrim.className = "sb-menu__scrim";
    scrim.setAttribute("data-role", "scrim");
    scrim.setAttribute("aria-hidden", "true");
    scrim.addEventListener("click", this.onScrim);

    const card = document.createElement("div");
    card.className = "sb-menu__card";
    card.setAttribute("role", "menu");
    if (this.#label !== "") card.setAttribute("aria-label", this.#label);

    for (const row of this.#rows) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "sb-menu__row";
      button.setAttribute("role", "menuitem");
      button.setAttribute("data-action", row.action);
      button.textContent = row.label;
      button.addEventListener("click", () => {
        this.emit("sb-action", { name: row.action });
      });
      card.append(button);
    }

    this.replaceChildren(scrim, card);
  }

  disconnectedCallback(): void {
    document.removeEventListener("keydown", this.onKeydown);
  }

  private readonly onScrim = (): void => {
    this.emit("sb-action", { name: MENU_CLOSE_ACTION });
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    this.emit("sb-action", { name: MENU_CLOSE_ACTION });
  };
}

if (!customElements.get("sb-menu")) {
  customElements.define("sb-menu", SbMenu);
}
