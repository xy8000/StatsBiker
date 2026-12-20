// <sb-screen-devices> — the Devices route (UI-32, BLE plan order 10; the L08
// surface itself lands with UI-34).
//
// `devices` is the wide (laptop) device surface behind the NavRail's
// `devices` item (A-BLE-9): inside the LaptopShell the shell header reads
// `Devices` (WIDE_TITLE_KEYS), the rail marks `devices` active and the route
// table's back edge is home. The route exists from UI-32 so the rail item is
// no longer inert and the Devices surface can boot in the fixture harness at
// the six NFR-63 widths.
//
// Compact/medium: the contract ScreenHeaderPhone (`Devices`, back) over the
// screen's own body — the shell the unfilled v0.2 routes carried in UI-24.
// Wide (≥ 1200 px): the LaptopShell owns the header and the rail, so the
// screen attaches only its body and no phone header (the RideStart rule). The
// body carries no text and no control until UI-34 fills the five-column table,
// the detail panel, the role/priority sheets and the Forget dialog: the
// placeholder boots without a read or a command.

import "./Devices.css";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";
import type { ScreenContext } from "./screen";

interface DevicesParts {
  readonly header: ScreenHeaderPhone;
  readonly body: HTMLDivElement;
}

export class ScreenDevices extends SbElement {
  static observedAttributes = ["wide"];
  static override booleanAttributes = ["wide"];

  #wide = false;
  #parts: DevicesParts | null = null;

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
    this.classList.add("sb-screen-devices");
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

  private ensureParts(): DevicesParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-devices__header");
    header.applyProps({ title: t("screens.devices.title"), back: true });

    const body = document.createElement("div");
    body.className = "sb-screen-devices__body";

    this.#parts = { header, body };
    return this.#parts;
  }
}

if (!customElements.get("sb-screen-devices")) {
  customElements.define("sb-screen-devices", ScreenDevices);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenDevices | null = null;

/** Render the devices route placeholder into the shell's screen host. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-devices") as ScreenDevices;
  screen.className = "sb-screen sb-screen-devices";
  screen.setAttribute("data-route", ctx.route);
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
}

/** The placeholder has no read of its own; the shell delivers nothing to it. */
export function update(_dto: unknown): void {
  // No DTO-backed state until UI-34 mounts the L08 devices surface.
}

/** Remove everything mount created. */
export function unmount(): void {
  if (active === null) return;
  active.remove();
  active = null;
}
