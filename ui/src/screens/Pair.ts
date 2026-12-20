// <sb-screen-pair> — the Pair device route (UI-32, BLE plan order 10; the
// surface itself lands with UI-33).
//
// The route exists from UI-32 so every pairing entry point can navigate to
// it — Settings' Devices card and the wide Devices `Add device` action
// (UI-34/UI-35), the pre-ride check's 3 + 1 missing-metric line (UI-33) — and
// so the back edge works: `pair` returns to the route it was entered from
// (`#pairOrigin` in the shell, the settings rule), home on a direct boot.
//
// Compact/medium: the contract ScreenHeaderPhone (`Add device`, back) over
// the screen's own body — the shell the unfilled v0.2 routes carried in UI-24.
// Wide (≥ 1200 px): the LaptopShell owns the header (`Add device`, back
// chevron), the rail and the content column, so the screen attaches only its
// body and no phone header (the RideStart rule). The body carries no text and
// no control until UI-33 fills the capability state, the scan, the nearby
// list and the 3 + 1 entry: the placeholder boots without a read or a command.
//
// `sb-action { name: "back" }` from the phone header bubbles to the shell,
// which resolves the origin; the screen carries no back logic of its own.

import "./Pair.css";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";
import type { ScreenContext } from "./screen";

interface PairParts {
  readonly header: ScreenHeaderPhone;
  readonly body: HTMLDivElement;
}

export class ScreenPair extends SbElement {
  static observedAttributes = ["wide"];
  static override booleanAttributes = ["wide"];

  #wide = false;
  #parts: PairParts | null = null;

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
    this.classList.add("sb-screen-pair");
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

  private ensureParts(): PairParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-pair__header");
    header.applyProps({ title: t("screens.pair.title"), back: true });

    const body = document.createElement("div");
    body.className = "sb-screen-pair__body";

    this.#parts = { header, body };
    return this.#parts;
  }
}

if (!customElements.get("sb-screen-pair")) {
  customElements.define("sb-screen-pair", ScreenPair);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenPair | null = null;

/** Render the pair route placeholder into the shell's screen host. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-pair") as ScreenPair;
  screen.className = "sb-screen sb-screen-pair";
  screen.setAttribute("data-route", ctx.route);
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
}

/** The placeholder has no read of its own; the shell delivers nothing to it. */
export function update(_dto: unknown): void {
  // No DTO-backed state until UI-33 mounts the pair surface.
}

/** Remove everything mount created. */
export function unmount(): void {
  if (active === null) return;
  active.remove();
  active = null;
}
