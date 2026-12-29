// cmp / stepper -> Stepper (contract: docs/design-system/component-contract.json;
// master 190 x 96, variant family State = at bound | default; overridable text
// label 11/400, glyph-minus 18/600, value-slot/value 24/600,
// value-slot/unit 13/400, glyph-plus 18/600, bounds 11/400; tokens
// color.bg.subtle, color.accent.brand, color.accent.on-brand,
// color.text.primary, color.text.secondary, color.text.disabled — the − / +
// cells draw in the SegmentedControl's look since the operator report
// 2026-12-20, the departure from the master's color.border.strong outline is
// recorded in the PR body).
//
// Light DOM, class `.sb-stepper` on the host. The master's regions in fixed
// order (NFR-30): label, the one control group [− | value slot | +], bounds.
//
// Props (the master's layer names in brackets):
//   label     [label]        default the catalogue sample `FTP`; "" hides it.
//   value     [value-slot/value]  the number shown (default the sample 225).
//   unit      [value-slot/unit]   default `W`; "" hides the unit.
//   bounds    [bounds]       default `150 – 300 W`; "" hides the line.
//   min       the lower bound — value <= min turns the − control off.
//   max       the upper bound — value >= max turns the + control off.
//   step      the delta carried in the action (default 1; the FTP stepper
//             passes 5 W per style-guide §16).
//   decrease-name / increase-name  sb-action names (default `decrease` /
//             `increase`).
//   name      the accessible subject of the two controls (default "" — the
//             label is the subject). A hidden label takes its words out of the
//             DOM, so a consumer that hides the label names the control here
//             instead (`decrease RESISTANCE` instead of a bare `decrease`); no
//             visual layer, no master change.
//
// Opt-in extension for the setup screen (operator findings 2026-12-26, issues
// #432 + #433: "Max HR looks off." / "FTP und Max HR lassen sich nicht per
// Textfeld eingeben") — every prop below defaults to the contract anatomy, so
// the existing screens render exactly the master:
//   editable  (boolean) the value slot is a native number field
//             (`inputmode="numeric"`, the metric-medium 32/600 step, a
//             color.bg.subtle / radius.md cell without a rim — the cell look
//             of the − / + controls). The field's `input` event bubbles out
//             like a native input's; the screen owns the draft and commits it.
//             `value` may then be a string, including "" (no value: both
//             controls stay off — nothing is invented).
//   set-label when non-empty, one more 44 x 44 cell `Set` is appended to the
//             control group (same filled cell look); a press emits
//             `sb-action { name: setName }` (default `set`).
//   set-name  the Set cell's sb-action name (default `set`).
//   input-label the number field's accessible name; falls back to `name`,
//             then `label`.
//   disabled  (boolean) turns the field and every cell off while a write runs.
//
// Stateless view: a press emits ONE bubbling `sb-action` with
// `{ name, delta }` and the screen owns the value. At a bound the control is
// a native disabled <button> — no error text, nothing emitted (WKT-08); the
// host carries `data-state="at bound"` for the master's variant.
//
// The label is rendered as the panel's overline (11/400, upper-cased), the
// value is 32/600 (style-guide §16; the master draws 24/600) and the cells are
// filled color.bg.subtle blocks with radius.md — the SegmentedControl's look
// (operator report 2026-12-20). The bound glyphs use the 18 px ramp step
// (--type-title-section) as the contract draws them.

import "./Stepper.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";

const DEFAULT_DECREASE_NAME = "decrease";
const DEFAULT_INCREASE_NAME = "increase";
const DEFAULT_SET_NAME = "set";
const DEFAULT_VALUE = 225;
const DEFAULT_MIN = 150;
const DEFAULT_MAX = 300;
const DEFAULT_STEP = 1;

interface StepperParts {
  label: HTMLParagraphElement;
  controls: HTMLDivElement;
  minus: HTMLButtonElement;
  minusGlyph: HTMLSpanElement;
  valueSlot: HTMLSpanElement;
  value: HTMLSpanElement;
  input: HTMLInputElement;
  unit: HTMLSpanElement;
  plus: HTMLButtonElement;
  plusGlyph: HTMLSpanElement;
  set: HTMLButtonElement;
  bounds: HTMLParagraphElement;
}

/** Attribute strings -> finite number; null keeps the current value. */
function toNumber(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  const value = typeof input === "number" ? input : Number(String(input).trim());
  return Number.isFinite(value) ? value : null;
}

/**
 * Parse the editable field's text: a whole number of at most six digits,
 * else null (empty, fractional, signed). Six digits keep the result finite —
 * every bound of every caller sits far below it.
 */
export function parseStepperText(text: string): number | null {
  const trimmed = text.trim();
  if (!/^\d{1,6}$/.test(trimmed)) return null;
  return Number(trimmed);
}

export class Stepper extends SbElement {
  static readonly observedAttributes = [
    "label",
    "value",
    "unit",
    "bounds",
    "min",
    "max",
    "step",
    "decrease-name",
    "increase-name",
    "name",
    "editable",
    "set-label",
    "set-name",
    "input-label",
    "disabled"
  ];
  static override readonly booleanAttributes = ["editable", "disabled"];

  #label = t("components.stepper.label");
  #name = "";
  #unit = t("components.stepper.unit");
  #bounds = t("components.stepper.bounds");
  #value = DEFAULT_VALUE;
  #min = DEFAULT_MIN;
  #max = DEFAULT_MAX;
  #step = DEFAULT_STEP;
  #decreaseName = "";
  #increaseName = "";
  #setLabel = "";
  #setName = "";
  #inputLabel = "";
  #editable = false;
  #disabled = false;
  // The editable field's text; null = not editing (the value slot shows #value).
  #text: string | null = null;
  #parts: StepperParts | null = null;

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

  get name(): string {
    return this.#name;
  }

  set name(value: string) {
    const next = textProp(value);
    if (next === this.#name) return;
    this.#name = next;
    if (next === "") this.removeAttribute("name");
    else this.reflectString("name", next);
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

  get bounds(): string {
    return this.#bounds;
  }

  set bounds(value: string) {
    const next = textProp(value);
    if (next === this.#bounds) return;
    this.#bounds = next;
    this.reflectString("bounds", next);
    this.requestRender();
  }

  get value(): number {
    return this.#value;
  }

  set value(input: number | string) {
    if (typeof input === "number" && !Number.isFinite(input)) return;
    if (this.#editable) {
      const next = String(input).trim();
      if (next === this.displayText()) return;
      this.#text = next;
      const parsed = parseStepperText(next);
      if (parsed !== null) this.#value = parsed;
      this.reflectString("value", next);
      this.requestRender();
      return;
    }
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

  get setLabel(): string {
    return this.#setLabel;
  }

  set setLabel(value: string) {
    const next = textProp(value);
    if (next === this.#setLabel) return;
    this.#setLabel = next;
    if (next === "") this.removeAttribute("set-label");
    else this.reflectString("set-label", next);
    this.requestRender();
  }

  get setName(): string {
    return this.#setName || DEFAULT_SET_NAME;
  }

  set setName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#setName) return;
    this.#setName = next;
    if (next === "") this.removeAttribute("set-name");
    else this.reflectString("set-name", next);
    this.requestRender();
  }

  get inputLabel(): string {
    return this.#inputLabel;
  }

  set inputLabel(value: string) {
    const next = textProp(value);
    if (next === this.#inputLabel) return;
    this.#inputLabel = next;
    if (next === "") this.removeAttribute("input-label");
    else this.reflectString("input-label", next);
    this.requestRender();
  }

  /** True when the value slot is the native number field (setup numbers). */
  get editable(): boolean {
    return this.#editable;
  }

  set editable(input: boolean | string | null) {
    const next = input === true || input === "" || input === "true";
    if (next === this.#editable) return;
    this.#editable = next;
    this.reflectBoolean("editable", next);
    this.requestRender();
  }

  /** True while the screen holds a write: every cell and the field are off. */
  get disabled(): boolean {
    return this.#disabled;
  }

  set disabled(input: boolean | string | null) {
    const next = input === true || input === "" || input === "true";
    if (next === this.#disabled) return;
    this.#disabled = next;
    this.reflectBoolean("disabled", next);
    this.requestRender();
  }

  /** The number field of the editable mode (tests, the screen's key listener). */
  get input(): HTMLInputElement {
    return this.ensureParts().input;
  }

  /** True while the value sits at either bound (the master's `at bound`). */
  get atBound(): boolean {
    const value = this.currentNumber();
    return value === null || value <= this.#min || value >= this.#max;
  }

  /** The − control is on only above the lower bound (WKT-08). */
  get canDecrease(): boolean {
    const value = this.currentNumber();
    return value !== null && value > this.#min;
  }

  /** The + control is on only below the upper bound (WKT-08). */
  get canIncrease(): boolean {
    const value = this.currentNumber();
    return value !== null && value < this.#max;
  }

  protected render(): void {
    this.classList.add("sb-stepper");
    this.dataset.state = this.atBound ? "at bound" : "default";
    const parts = this.ensureParts();

    parts.label.hidden = this.#label === "";
    parts.label.textContent = this.#label === "" ? "" : this.#label;

    parts.minus.disabled = this.#disabled || !this.canDecrease;
    parts.plus.disabled = this.#disabled || !this.canIncrease;
    parts.minus.setAttribute("aria-label", this.controlName("decrease"));
    parts.plus.setAttribute("aria-label", this.controlName("increase"));

    parts.value.hidden = this.#editable;
    parts.value.textContent = String(this.#value);
    parts.input.hidden = !this.#editable;
    if (this.#editable) {
      const text = this.displayText();
      if (parts.input.value !== text) parts.input.value = text;
      parts.input.min = String(this.#min);
      parts.input.max = String(this.#max);
      parts.input.disabled = this.#disabled;
      parts.input.setAttribute("aria-label", this.inputName());
    }

    parts.unit.hidden = this.#unit === "";
    parts.unit.textContent = this.#unit === "" ? "" : this.#unit;

    const showSet = this.#setLabel !== "";
    if (showSet !== (parts.set.parentElement === parts.controls)) {
      if (showSet) parts.controls.append(parts.set);
      else parts.set.remove();
    }
    if (showSet) {
      parts.set.textContent = this.#setLabel;
      parts.set.disabled = this.#disabled;
    }

    parts.bounds.hidden = this.#bounds === "";
    parts.bounds.textContent = this.#bounds === "" ? "" : this.#bounds;
  }

  private displayText(): string {
    return this.#text ?? String(this.#value);
  }

  private currentNumber(): number | null {
    return this.#editable ? parseStepperText(this.displayText()) : this.#value;
  }

  private inputName(): string {
    if (this.#inputLabel !== "") return this.#inputLabel;
    return this.#name !== "" ? this.#name : this.#label;
  }

  private controlName(direction: "decrease" | "increase"): string {
    const verb = t(
      direction === "decrease" ? "components.stepper.decrease" : "components.stepper.increase"
    );
    const subject = this.#name !== "" ? this.#name : this.#label;
    return subject === "" ? verb : `${verb} ${subject}`;
  }

  private ensureParts(): StepperParts {
    if (this.#parts !== null) return this.#parts;

    const label = document.createElement("p");
    label.className = "sb-stepper__label";

    const controls = document.createElement("div");
    controls.className = "sb-stepper__controls";

    const minus = document.createElement("button");
    minus.type = "button";
    minus.className = "sb-stepper__button sb-stepper__button-minus";
    const minusGlyph = document.createElement("span");
    minusGlyph.className = "sb-stepper__glyph";
    minusGlyph.setAttribute("aria-hidden", "true");
    minusGlyph.textContent = t("components.stepper.glyphMinus");
    minus.append(minusGlyph);

    const valueSlot = document.createElement("span");
    valueSlot.className = "sb-stepper__value-slot";

    const value = document.createElement("span");
    value.className = "sb-stepper__value";

    const input = document.createElement("input");
    input.className = "sb-stepper__input";
    input.type = "number";
    input.inputMode = "numeric";
    input.step = "1";
    input.autocomplete = "off";
    input.hidden = true;
    input.addEventListener("input", () => this.onInput(input));

    const unit = document.createElement("span");
    unit.className = "sb-stepper__unit";

    valueSlot.append(value, input, unit);

    const plus = document.createElement("button");
    plus.type = "button";
    plus.className = "sb-stepper__button sb-stepper__button-plus";
    const plusGlyph = document.createElement("span");
    plusGlyph.className = "sb-stepper__glyph";
    plusGlyph.setAttribute("aria-hidden", "true");
    plusGlyph.textContent = t("components.stepper.glyphPlus");
    plus.append(plusGlyph);

    controls.append(minus, valueSlot, plus);

    // The optional `Set` cell (editable mode): appended to the control group
    // only while `set-label` is set, so the contract anatomy stays untouched.
    const set = document.createElement("button");
    set.type = "button";
    set.className = "sb-stepper__button sb-stepper__button-set";

    const bounds = document.createElement("p");
    bounds.className = "sb-stepper__bounds";

    this.replaceChildren(label, controls, bounds);
    this.#parts = {
      label,
      controls,
      minus,
      minusGlyph,
      valueSlot,
      value,
      input,
      unit,
      plus,
      plusGlyph,
      set,
      bounds
    };
    return this.#parts;
  }

  private onInput(input: HTMLInputElement): void {
    const next = input.value;
    this.#text = next;
    const parsed = parseStepperText(next);
    if (parsed !== null) this.#value = parsed;
    this.reflectString("value", next);
    this.requestRender();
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
    } else if (parts.set.contains(target)) {
      this.emit("sb-action", { name: this.setName });
    }
  };
}

if (!customElements.get("sb-stepper")) {
  customElements.define("sb-stepper", Stepper);
}
