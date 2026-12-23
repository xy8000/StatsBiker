// <sb-screen-sync> — the sync route (UI-36, v0.4 implementation plan order 19;
// the DSN-07 surface itself lands with UI-37 … UI-41).
//
// `sync` is the destination's sync surface (SYNC-07, SYNC-16, PLT-19). The
// route exists from UI-36 so the ipc surface, the four sync fixtures and the
// route/back wiring can boot in the fixture harness at the six NFR-63 widths
// before the screen cards fill the composition:
//
//   - compact/medium: the contract ScreenHeaderPhone (`Sync`, back) over the
//     screen's own body — the back control returns to the route the sync
//     surface was entered from (`#syncOrigin` in the shell, the settings rule:
//     `settings` when opened from Settings, `home` on a direct boot — the
//     screen carries no back logic of its own, `sb-action { name: "back" }`
//     bubbles to the shell);
//   - wide (≥ 1200 px): the LaptopShell owns the header (`Sync`, back
//     chevron), the rail (the `settings` item stays lit — WIDE_NAV_BY_ROUTE)
//     and the content column, so the screen attaches only its body and no
//     phone header (the RideStart / Pair rule).
//
// The body carries no text and no control until UI-37 fills the destination
// line, the `Ride upload` switch row (Q49 = a — one row now, the core,
// contract and store keep all four), the `QUEUE` section and `Sync now`: the
// placeholder boots without a read or a command, so the fixture shell boots
// the route with no console error and no command the fixtures lack.

import "./Sync.css";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";
import type { ScreenContext } from "./screen";

interface SyncParts {
  readonly header: ScreenHeaderPhone;
  readonly body: HTMLDivElement;
}

export class ScreenSync extends SbElement {
  static observedAttributes = ["wide"];
  static override booleanAttributes = ["wide"];

  #wide = false;
  #parts: SyncParts | null = null;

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
    this.classList.add("sb-screen-sync");
    this.setAttribute("data-layout", this.#wide ? "wide" : "compact");
    const parts = this.ensureParts();
    if (this.#wide) {
      // The LaptopShell owns the header and the rail; the phone header is
      // simply not attached in the wide composition.
      if (this.firstElementChild !== parts.body) this.replaceChildren(parts.body);
      return;
    }
    if (this.firstElementChild !== parts.header) {
      this.replaceChildren(parts.header, parts.body);
    }
  }

  private ensureParts(): SyncParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-sync__header");
    header.applyProps({ title: t("screens.sync.title"), back: true });

    const body = document.createElement("div");
    body.className = "sb-screen-sync__body";

    this.#parts = { header, body };
    return this.#parts;
  }
}

if (!customElements.get("sb-screen-sync")) {
  customElements.define("sb-screen-sync", ScreenSync);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenSync | null = null;

/** Render the sync route placeholder into the shell's screen host. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-sync") as ScreenSync;
  screen.className = "sb-screen sb-screen-sync";
  screen.setAttribute("data-route", ctx.route);
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
}

/** The placeholder has no read of its own; the shell delivers nothing to it. */
export function update(_dto: unknown): void {
  // No DTO-backed state until UI-37 mounts the L10 Sync / 12 Sync surface.
}

/** Remove everything mount created. */
export function unmount(): void {
  if (active === null) return;
  active.remove();
  active = null;
}
