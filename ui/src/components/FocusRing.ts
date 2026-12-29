// cmp / focus-ring -> FocusRing (contract: docs/design-system/
// component-contract.json; master 206 x 46 = the ring around a 200 x 40
// button; zero tokens in the master because its stroke is a raw hex; the code
// resolves it from color.focus.ring).
//
// The master is the keyboard/remote focus ring of docs/penpot/focus.md
// (NFR-23): a 2 px stroke in `--color-focus-ring`, 2 px outside the box,
// corner radius following the control's own radius. In the design file it is
// an overlay appended last in z-order so the control itself is never resized
// or re-filled (focus.md R1/R3). In code that is this element: a
// non-interactive, absolutely positioned box the screen lays over (or around)
// the target — `aria-hidden`, `pointer-events: none`, never focusable, no
// event of its own. It is shown by the `visible` boolean attribute and takes
// the target's corner radius from `radius`.
//
// Slots: none. Props: visible (boolean attribute, default false), radius
// (`none` | `sm` | `md` | `lg` | `pill`, default `md`).

import "./FocusRing.css";
import { SbElement } from "../lib/element";

export const FOCUS_RING_RADII = ["none", "sm", "md", "lg", "pill"] as const;
export type FocusRingRadius = (typeof FOCUS_RING_RADII)[number];
export const DEFAULT_FOCUS_RING_RADIUS: FocusRingRadius = "md";

function isRadius(value: string): value is FocusRingRadius {
  return (FOCUS_RING_RADII as readonly string[]).includes(value);
}

export class FocusRing extends SbElement {
  static readonly observedAttributes = ["visible", "radius"];
  static readonly booleanAttributes = ["visible"];

  #visible = false;
  #radius: FocusRingRadius = DEFAULT_FOCUS_RING_RADIUS;

  get visible(): boolean {
    return this.#visible;
  }

  set visible(value: boolean) {
    const next = Boolean(value);
    if (next === this.#visible) return;
    this.#visible = next;
    this.reflectBoolean("visible", next);
    this.requestRender();
  }

  get radius(): FocusRingRadius {
    return this.#radius;
  }

  set radius(value: string) {
    const next = isRadius(value) ? value : DEFAULT_FOCUS_RING_RADIUS;
    if (next === this.#radius) return;
    this.#radius = next;
    this.reflectString("radius", next);
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-focus-ring");
    this.setAttribute("aria-hidden", "true");
    this.reflectString("radius", this.#radius);
  }
}

if (!customElements.get("sb-focus-ring")) {
  customElements.define("sb-focus-ring", FocusRing);
}
