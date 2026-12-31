// cmp / ride-topbar -> RideTopbar (contract: docs/design-system/
// component-contract.json; laptop ride topbar, master 1440 x 64; overridable
// text exit/exit-glyph "×" 18/600, name-block/name "Sweet Spot · 40 min"
// 24/600 and the nested cmp / scale-stepper; tokens color.bg.surface,
// color.border.subtle, color.text.primary; requirements LIVE-02, WKT-29).
//
// Light DOM, class `.sb-ride-topbar` on the host. Regions in fixed order
// (NFR-30): the exit glyph button, the workout name (the ride's h1), the
// nested contract `ScaleStepper` at the trailing edge (master 1226, 4 — the
// in-ride scale control of WKT-29) and the consumer-owned trailing slot (issue
// 691: the ride's OS fullscreen toggle, filled by the screen). No clock lives
// in the topbar (style-guide §19, 2026-12-06): the header carries identity,
// the scale, the exit and the trailing slot only.
//
// The ride is full screen and its navigation is locked (laptop-ride-brief R5):
// the exit control is a native <button type="button"> with an accessible name
// and a glyph; it emits ONE bubbling `sb-action` `{ name: exitName }` and never
// navigates by itself — the guarded mid-workout leave is UI-22's dialog, so the
// screen decides what the exit means.
//
// Props (the master's layer names in brackets):
//   name            [name-block/name]        default the catalogue sample
//                                             `Sweet Spot · 40 min`; "" hides it.
//   exit-label      accessible name of the exit glyph (default `Exit ride`).
//   exit-name       sb-action name the exit glyph emits (default `exit`).
//   scale           [cmp / scale-stepper/value-slot/value] default 100.
//   scale-can-decrease / scale-can-increase   tri-state bound flags passed to
//                   the nested ScaleStepper (true / false / absent = derive).
//   scale-decrease-name / scale-increase-name  sb-action names passed through.
//   scale-hidden    boolean attribute: WKT-29 hides the scale control on a free
//                   ride (no plan, no target, no scale).
//
// Type sizes: the master's name 24/600 resolves from --type-title-screen and
// its line box from the 28 px metric line (1.1667); the exit glyph is 18/600
// (--type-title-section at 600). Every colour, radius and gap resolves from the
// token layer; [hidden] is honoured explicitly.

import "./RideTopbar.css";
import { t } from "../copy/strings";
import { SbElement, setSlotText, type BoolProps, type TextProps } from "../lib/element";
import { ScaleStepper } from "./ScaleStepper";

const DEFAULT_EXIT_NAME = "exit";
const DEFAULT_SCALE = 100;

/** Attribute strings -> finite number; null keeps the current value. */
function toNumber(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  const value = typeof input === "number" ? input : Number(String(input).trim());
  return Number.isFinite(value) ? value : null;
}

/** Tri-state bound flag: true / false explicitly, null = derive from min/max. */
function toBoundFlag(input: boolean | string | null | undefined): boolean | null {
  if (input === true || input === "true") return true;
  if (input === false || input === "false") return false;
  return null;
}

interface RideTopbarParts {
  readonly exit: HTMLButtonElement;
  readonly exitGlyph: HTMLSpanElement;
  readonly name: HTMLHeadingElement;
  readonly scaleHost: HTMLDivElement;
  readonly scale: ScaleStepper;
  readonly trailing: HTMLDivElement;
}

export class RideTopbar extends SbElement {
  static readonly observedAttributes = [
    "name",
    "exit-label",
    "exit-name",
    "scale",
    "scale-can-decrease",
    "scale-can-increase",
    "scale-decrease-name",
    "scale-increase-name",
    "scale-hidden"
  ];
  static override readonly booleanAttributes = ["scale-hidden"];

  static override readonly textProps: TextProps = {
    name: t("components.rideTopbar.name"),
    exitLabel: t("components.rideTopbar.exit"),
    scaleDecreaseName: { initial: "", trimmed: true, reflect: "non-empty" },
    scaleIncreaseName: { initial: "", trimmed: true, reflect: "non-empty" }
  };

  static override readonly boolProps: BoolProps = {
    scaleHidden: false
  };

  declare exitLabel: string;
  declare name: string;
  declare scaleDecreaseName: string;
  declare scaleHidden: boolean;
  declare scaleIncreaseName: string;

  #exitName = DEFAULT_EXIT_NAME;
  #scale = DEFAULT_SCALE;
  #scaleCanDecrease: boolean | null = null;
  #scaleCanIncrease: boolean | null = null;
  #parts: RideTopbarParts | null = null;

  get exitName(): string {
    return this.#exitName;
  }

  set exitName(value: string) {
    const next = value && value.trim() !== "" ? value : DEFAULT_EXIT_NAME;
    if (next === this.#exitName) return;
    this.#exitName = next;
    if (next === DEFAULT_EXIT_NAME) this.removeAttribute("exit-name");
    else this.reflectString("exit-name", next);
    this.requestRender();
  }

  get scale(): number {
    return this.#scale;
  }

  set scale(input: number | string) {
    const next = toNumber(input);
    if (next === null || next === this.#scale) return;
    this.#scale = next;
    this.reflectString("scale", String(next));
    this.requestRender();
  }

  set scaleCanDecrease(input: boolean | string | null) {
    const next = toBoundFlag(input);
    if (next === this.#scaleCanDecrease) return;
    this.#scaleCanDecrease = next;
    if (next === null) this.removeAttribute("scale-can-decrease");
    else this.reflectString("scale-can-decrease", next ? "true" : "false");
    this.requestRender();
  }

  set scaleCanIncrease(input: boolean | string | null) {
    const next = toBoundFlag(input);
    if (next === this.#scaleCanIncrease) return;
    this.#scaleCanIncrease = next;
    if (next === null) this.removeAttribute("scale-can-increase");
    else this.reflectString("scale-can-increase", next ? "true" : "false");
    this.requestRender();
  }

  /**
   * The consumer-owned trailing slot (issue 691): the screen fills it with the
   * ride's OS fullscreen toggle. Built once by `ensureParts()`, never cleared by
   * `render()`, and reachable before the element is connected.
   */
  get trailingSlot(): HTMLDivElement {
    return this.ensureParts().trailing;
  }

  /** True when the nested scale stepper is hidden (WKT-29 free ride). */
  protected render(): void {
    this.classList.add("sb-ride-topbar");
    const parts = this.ensureParts();

    parts.exit.setAttribute("aria-label", this.exitLabel);
    setSlotText(parts.name, this.name);
    parts.scaleHost.hidden = this.scaleHidden;

    parts.scale.applyProps({
      value: this.#scale,
      canDecrease: this.#scaleCanDecrease,
      canIncrease: this.#scaleCanIncrease,
      decreaseName: this.scaleDecreaseName,
      increaseName: this.scaleIncreaseName
    });
  }

  private ensureParts(): RideTopbarParts {
    if (this.#parts !== null) return this.#parts;

    const exit = document.createElement("button");
    exit.type = "button";
    exit.className = "sb-ride-topbar__exit";
    exit.addEventListener("click", () => {
      this.emit("sb-action", { name: this.#exitName });
    });
    const exitGlyph = document.createElement("span");
    exitGlyph.className = "sb-ride-topbar__exit-glyph";
    exitGlyph.setAttribute("aria-hidden", "true");
    exitGlyph.textContent = t("components.rideTopbar.exitGlyph");
    exit.append(exitGlyph);

    const name = document.createElement("h1");
    name.className = "sb-ride-topbar__name";

    const scaleHost = document.createElement("div");
    scaleHost.className = "sb-ride-topbar__scale";

    const scale = document.createElement("sb-scale-stepper") as ScaleStepper;
    scale.classList.add("sb-ride-topbar__stepper");
    scaleHost.append(scale);

    const trailing = document.createElement("div");
    trailing.className = "sb-ride-topbar__trailing";

    this.replaceChildren(exit, name, scaleHost, trailing);
    this.#parts = { exit, exitGlyph, name, scaleHost, scale, trailing };
    return this.#parts;
  }
}

if (!customElements.get("sb-ride-topbar")) {
  customElements.define("sb-ride-topbar", RideTopbar);
}
