// cmp / scale-stepper -> ScaleStepper (contract: docs/design-system/
// component-contract.json; master 190 x 56, variant family State = default |
// at min | at max; overridable text label 11/400 "SCALE", glyph-minus 18/600
// "−", value-slot/value 24/600 "100", value-slot/unit 13/400 "%",
// glyph-plus 18/600 "+").
//
// The in-ride scale control of WKT-29 (plan §3 order 17, UI-13): one group
// ─ [− | value % | +] under the label SCALE, the same anatomy as cmp / stepper
// (190 x 96) without the pre-ride bounds line (fixes-2026-12-14-scale-stepper
// §2). Light DOM, class `.sb-scale-stepper` on the host.
//
// Regions in fixed order (NFR-30): label, the one control group
// [− | value slot | +]. The label is 11/400 color.text.secondary; the − / +
// hit areas are 44 x 44 (NFR-63), radius 4, transparent fill with the
// color.border.strong stroke and an 18/600 glyph; the 86 px value slot carries
// the number and the unit `%` on one line.
//
// Props (the master's layer names in brackets):
//   label          [label]       default the catalogue sample `SCALE`; "" hides it.
//   value          [value-slot/value] the scale percentage (default the sample 100).
//   unit           [value-slot/unit]  default `%`; "" hides it.
//   min / max      the range the derived bound state comes from (50 … 200,
//                  WKT-19/WKT-29). Unused when the explicit enable props are set.
//   step           the delta carried in the action (default 1 — one press is
//                  +1 % of the start FTP, WKT-19).
//   can-decrease / can-increase   explicit bound flags ("true" / "false").
//                  The ride screen passes the DTO's `canScaleDown` /
//                  `canScaleUp` (the core knows whether the scale can still
//                  move — it is false at the bound and while paused, WKT-29);
//                  absent, the bound follows value vs min/max like Stepper.
//   decrease-name / increase-name  sb-action names (default `decrease` /
//                  `increase`).
//
// Stateless view: a press emits ONE bubbling `sb-action` `{ name, delta }`
// and the screen owns the value. At a bound the control is a native disabled
// <button> — no error text, nothing emitted (WKT-08/WKT-29); the host carries
// `data-state="at max"` / `"at min"` / `"default"` for the master's variants.
//
// Type sizes: the master draws the value 24/600 while style-guide §16 names
// `type.metric.medium` (32/600) for a stepper value; the style guide is
// binding (the same call Stepper documents), so the value resolves from
// --type-metric-medium and the conflict is recorded in the PR body. The bound
// glyph dims to color.text.disabled — the master's raw 35 % opacity has no
// token and the component vocabulary already uses that token (Stepper).

import "./ScaleStepper.css";
import { t } from "../copy/strings";
import {
  SbElement,
  setAttributeIfChanged,
  setHiddenIfChanged,
  setTextIfChanged,
  textProp
} from "../lib/element";

const DEFAULT_DECREASE_NAME = "decrease";
const DEFAULT_INCREASE_NAME = "increase";
const DEFAULT_VALUE = 100;
const DEFAULT_MIN = 50;
const DEFAULT_MAX = 200;
const DEFAULT_STEP = 1;

interface ScaleStepperParts {
  label: HTMLParagraphElement;
  minus: HTMLButtonElement;
  minusGlyph: HTMLSpanElement;
  valueSlot: HTMLSpanElement;
  value: HTMLSpanElement;
  unit: HTMLSpanElement;
  plus: HTMLButtonElement;
  plusGlyph: HTMLSpanElement;
}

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

export class ScaleStepper extends SbElement {
  static readonly observedAttributes = [
    "label",
    "value",
    "unit",
    "min",
    "max",
    "step",
    "can-decrease",
    "can-increase",
    "decrease-name",
    "increase-name"
  ];

  #label = t("components.scaleStepper.label");
  #unit = t("components.scaleStepper.unit");
  #value = DEFAULT_VALUE;
  #min = DEFAULT_MIN;
  #max = DEFAULT_MAX;
  #step = DEFAULT_STEP;
  #canDecrease: boolean | null = null;
  #canIncrease: boolean | null = null;
  #decreaseName = "";
  #increaseName = "";
  #parts: ScaleStepperParts | null = null;

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
  }

  get label(): string {
    return this.#label;
  }

  set label(value: string) {
    const next = textProp(value);
    if (next === this.#label) return;
    this.#label = next;
    this.reflectString("label", next);
    this.requestRender();
  }

  get unit(): string {
    return this.#unit;
  }

  set unit(value: string) {
    const next = textProp(value);
    if (next === this.#unit) return;
    this.#unit = next;
    this.reflectString("unit", next);
    this.requestRender();
  }

  get value(): number {
    return this.#value;
  }

  set value(input: number | string) {
    const next = toNumber(input);
    if (next === null || next === this.#value) return;
    this.#value = next;
    this.reflectString("value", String(next));
    this.requestRender();
  }

  get min(): number {
    return this.#min;
  }

  set min(input: number | string) {
    const next = toNumber(input);
    if (next === null || next === this.#min) return;
    this.#min = next;
    this.reflectString("min", String(next));
    this.requestRender();
  }

  get max(): number {
    return this.#max;
  }

  set max(input: number | string) {
    const next = toNumber(input);
    if (next === null || next === this.#max) return;
    this.#max = next;
    this.reflectString("max", String(next));
    this.requestRender();
  }

  get step(): number {
    return this.#step;
  }

  set step(input: number | string) {
    const next = toNumber(input);
    if (next === null || next <= 0 || next === this.#step) return;
    this.#step = next;
    this.reflectString("step", String(next));
    this.requestRender();
  }

  set canDecrease(input: boolean | string | null) {
    const next = toBoundFlag(input);
    if (next === this.#canDecrease) return;
    this.#canDecrease = next;
    if (next === null) this.removeAttribute("can-decrease");
    else this.reflectString("can-decrease", next ? "true" : "false");
    this.requestRender();
  }

  set canIncrease(input: boolean | string | null) {
    const next = toBoundFlag(input);
    if (next === this.#canIncrease) return;
    this.#canIncrease = next;
    if (next === null) this.removeAttribute("can-increase");
    else this.reflectString("can-increase", next ? "true" : "false");
    this.requestRender();
  }

  get decreaseName(): string {
    return this.#decreaseName || DEFAULT_DECREASE_NAME;
  }

  set decreaseName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#decreaseName) return;
    this.#decreaseName = next;
    if (next === "") this.removeAttribute("decrease-name");
    else this.reflectString("decrease-name", next);
    this.requestRender();
  }

  get increaseName(): string {
    return this.#increaseName || DEFAULT_INCREASE_NAME;
  }

  set increaseName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#increaseName) return;
    this.#increaseName = next;
    if (next === "") this.removeAttribute("increase-name");
    else this.reflectString("increase-name", next);
    this.requestRender();
  }

  /** The − control is on unless a bound flag says no (WKT-29/WKT-08). */
  get canDecrease(): boolean {
    return this.#canDecrease ?? this.#value > this.#min;
  }

  /** The + control is on unless a bound flag says no (WKT-29/WKT-08). */
  get canIncrease(): boolean {
    return this.#canIncrease ?? this.#value < this.#max;
  }

  /** The master's variant word: `default`, `at min` or `at max`. */
  get stateWord(): "default" | "at min" | "at max" {
    if (!this.canIncrease) return "at max";
    if (!this.canDecrease) return "at min";
    return "default";
  }

  protected render(): void {
    if (!this.classList.contains("sb-scale-stepper")) this.classList.add("sb-scale-stepper");
    setAttributeIfChanged(this, "data-state", this.stateWord);
    const parts = this.ensureParts();

    // Write-on-change: the rider's 10 Hz poll re-renders the footer controls;
    // the stepper's text nodes stay put unless a value really changed.
    setHiddenIfChanged(parts.label, this.#label === "");
    setTextIfChanged(parts.label, this.#label === "" ? "" : this.#label);

    parts.minus.disabled = !this.canDecrease;
    parts.plus.disabled = !this.canIncrease;
    setAttributeIfChanged(parts.minus, "aria-label", this.controlName("decrease"));
    setAttributeIfChanged(parts.plus, "aria-label", this.controlName("increase"));

    setTextIfChanged(parts.value, String(this.#value));
    setHiddenIfChanged(parts.unit, this.#unit === "");
    setTextIfChanged(parts.unit, this.#unit === "" ? "" : this.#unit);
  }

  private controlName(direction: "decrease" | "increase"): string {
    const verb = t(
      direction === "decrease"
        ? "components.scaleStepper.decrease"
        : "components.scaleStepper.increase"
    );
    return this.#label === "" ? verb : `${verb} ${this.#label}`;
  }

  private ensureParts(): ScaleStepperParts {
    if (this.#parts !== null) return this.#parts;

    const label = document.createElement("p");
    label.className = "sb-scale-stepper__label";

    const controls = document.createElement("div");
    controls.className = "sb-scale-stepper__controls";

    const minus = document.createElement("button");
    minus.type = "button";
    minus.className = "sb-scale-stepper__button sb-scale-stepper__button-minus";
    const minusGlyph = document.createElement("span");
    minusGlyph.className = "sb-scale-stepper__glyph";
    minusGlyph.setAttribute("aria-hidden", "true");
    minusGlyph.textContent = t("components.scaleStepper.glyphMinus");
    minus.append(minusGlyph);

    const valueSlot = document.createElement("span");
    valueSlot.className = "sb-scale-stepper__value-slot";

    const value = document.createElement("span");
    value.className = "sb-scale-stepper__value";

    const unit = document.createElement("span");
    unit.className = "sb-scale-stepper__unit";

    valueSlot.append(value, unit);

    const plus = document.createElement("button");
    plus.type = "button";
    plus.className = "sb-scale-stepper__button sb-scale-stepper__button-plus";
    const plusGlyph = document.createElement("span");
    plusGlyph.className = "sb-scale-stepper__glyph";
    plusGlyph.setAttribute("aria-hidden", "true");
    plusGlyph.textContent = t("components.scaleStepper.glyphPlus");
    plus.append(plusGlyph);

    controls.append(minus, valueSlot, plus);

    this.replaceChildren(label, controls);
    this.#parts = { label, minus, minusGlyph, valueSlot, value, unit, plus, plusGlyph };
    return this.#parts;
  }

  private readonly onClick = (event: Event): void => {
    const parts = this.#parts;
    if (parts === null) return;
    const target = event.target as Node | null;
    if (target === null) return;
    if (parts.minus.contains(target)) {
      if (!this.canDecrease) return;
      this.emit("sb-action", { name: this.decreaseName, delta: -this.#step });
    } else if (parts.plus.contains(target)) {
      if (!this.canIncrease) return;
      this.emit("sb-action", { name: this.increaseName, delta: this.#step });
    }
  };
}

if (!customElements.get("sb-scale-stepper")) {
  customElements.define("sb-scale-stepper", ScaleStepper);
}
