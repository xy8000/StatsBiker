// <sb-ftp-stepper> — the one four-button FTP stepper (operator report
// 2026-12-20: "bitte nutze die gleiche Komponente wie beim Workout" and "hoer
// auf, Komponenten doppelt zu entwickeln").
//
// The wide pre-ride check (L02) and the Settings FTP dialog mount this one
// component — never a second copy. It is a non-contract shared module beside
// `tabBar.ts` / `menu.ts` / `iconButton.ts`: the component-coverage gate only
// admits Penpot contract codeNames under `ui/src/components/`, so a shared
// screen composite lives here.
//
// Anatomy: an optional overline label above the controls, then one full-width
// row of [−5][−1] · value slot · [+1][+5] (operator report 2026-12-20: ±1 and
// ±5 so the athlete can move fast or fine). Every step button is a native
// button with a 44 px target floor, the `Decrease/Increase FTP by n W`
// accessible name and a per-button disabled state at the min/max bounds: a
// step that cannot move the value any more is disabled (WKT-08 — no error
// text, nothing emitted). A press emits one bubbling `sb-action`
// `{ name, delta }` (`ftpDecrease` / `ftpIncrease` by default) and the screen
// owns the value.
//
// Two value modes:
//   - display (default): the read-only value slot (`225` + `W`) of the wide
//     pre-ride stepper, 86 wide, value at the metric-medium step;
//   - `editable` (boolean attribute): a native number field in the slot plus
//     the unit, growing across the full width of the card — the Settings FTP
//     dialog's field. Native `input` events bubble out of the component so the
//     screen owns the draft; the component syncs its own value and the
//     per-button bounds as the field changes.
//
// On a narrow card the controls wrap cleanly: [−5][−1] + field on the first
// line, [+1][+5] right-aligned on the second (operator requirement: full card
// width, clean mobile wrap).

import "./ftpStepper.css";
import { t } from "../copy/strings";
import { SbElement } from "./element";

/**
 * The four FTP step deltas, left to right around the value (operator report
 * 2026-12-20: −5 / −1 / +1 / +5 beside the value). Shared by the wide
 * pre-ride check and the Settings FTP dialog.
 */
export const FTP_STEPS = [-5, -1, 1, 5] as const;

/** The visible glyph of one FTP step button: `−5`, `−1`, `+1`, `+5`. */
export function ftpStepGlyph(delta: number): string {
  const sign = delta < 0 ? t("components.stepper.glyphMinus") : t("components.stepper.glyphPlus");
  return `${sign}${Math.abs(delta)}`;
}

/** The accessible name of one FTP step button: `Decrease FTP by 5 W`. */
export function ftpStepLabel(delta: number): string {
  const verb = t(delta < 0 ? "components.stepper.decrease" : "components.stepper.increase");
  return `${verb} ${t("components.stepper.label")} by ${Math.abs(delta)} ${t("components.stepper.unit")}`;
}

const DEFAULT_MIN = 150;
const DEFAULT_MAX = 400;
const DEFAULT_DECREASE_NAME = "ftpDecrease";
const DEFAULT_INCREASE_NAME = "ftpIncrease";

/** A whole-number text as a number, else null (the bounds check needs one). */
function parseValue(text: string): number | null {
  const trimmed = text.trim();
  if (!/^\d+$/.test(trimmed)) return null;
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? parsed : null;
}

function clampValue(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function toNumber(input: number | string | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  const value = typeof input === "number" ? input : Number(String(input).trim());
  return Number.isFinite(value) ? value : null;
}

interface StepButton {
  readonly delta: number;
  readonly button: HTMLButtonElement;
}

interface FtpStepperParts {
  label: HTMLParagraphElement;
  controls: HTMLDivElement;
  buttons: StepButton[];
  valueSlot: HTMLSpanElement;
  value: HTMLSpanElement;
  input: HTMLInputElement;
  unit: HTMLSpanElement;
}

export class FtpStepper extends SbElement {
  static observedAttributes = [
    "value",
    "min",
    "max",
    "label",
    "editable",
    "decrease-name",
    "increase-name"
  ];
  static override booleanAttributes = ["editable"];

  // The raw text of the value: the display value or the number field's draft.
  #value = "";
  #min = DEFAULT_MIN;
  #max = DEFAULT_MAX;
  #label = "";
  #editable = false;
  #decreaseName = DEFAULT_DECREASE_NAME;
  #increaseName = DEFAULT_INCREASE_NAME;
  #parts: FtpStepperParts | null = null;

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
  }

  /** The current value text (`"225"` / the dialog draft). */
  get value(): string {
    return this.#value;
  }

  set value(input: number | string | null | undefined) {
    const next = input === null || input === undefined ? "" : String(input);
    if (next === this.#value) return;
    this.#value = next;
    this.reflectString("value", next);
    this.requestRender();
  }

  get min(): number {
    return this.#min;
  }

  set min(input: number | string | null) {
    const next = toNumber(input);
    if (next === null || next === this.#min) return;
    this.#min = next;
    this.reflectString("min", String(next));
    this.requestRender();
  }

  get max(): number {
    return this.#max;
  }

  set max(input: number | string | null) {
    const next = toNumber(input);
    if (next === null || next === this.#max) return;
    this.#max = next;
    this.reflectString("max", String(next));
    this.requestRender();
  }

  get label(): string {
    return this.#label;
  }

  set label(value: string | null) {
    const next = value ?? "";
    if (next === this.#label) return;
    this.#label = next;
    this.reflectString("label", next);
    this.requestRender();
  }

  /** True when the value slot is the native number field (Settings dialog). */
  get editable(): boolean {
    return this.#editable;
  }

  set editable(value: boolean | string | null) {
    const next = value === true || value === "" || value === "true";
    if (next === this.#editable) return;
    this.#editable = next;
    this.reflectBoolean("editable", next);
    this.requestRender();
  }

  get decreaseName(): string {
    return this.#decreaseName || DEFAULT_DECREASE_NAME;
  }

  set decreaseName(value: string | null) {
    const next = value && value.trim() !== "" ? value.trim() : "";
    if (next === this.#decreaseName) return;
    this.#decreaseName = next;
    this.requestRender();
  }

  get increaseName(): string {
    return this.#increaseName || DEFAULT_INCREASE_NAME;
  }

  set increaseName(value: string | null) {
    const next = value && value.trim() !== "" ? value.trim() : "";
    if (next === this.#increaseName) return;
    this.#increaseName = next;
    this.requestRender();
  }

  /** The number field of the editable mode (the screen focuses it on open). */
  get input(): HTMLInputElement {
    return this.ensureParts().input;
  }

  /** Focus the number field (the Settings FTP dialog opens with focus in it). */
  focusInput(): void {
    this.ensureParts().input.focus();
  }

  protected render(): void {
    this.classList.add("sb-ftp-stepper");
    const parts = this.ensureParts();

    parts.label.hidden = this.#label === "";
    parts.label.textContent = this.#label;

    parts.input.hidden = !this.#editable;
    parts.value.hidden = this.#editable;
    parts.input.min = String(this.#min);
    parts.input.max = String(this.#max);
    parts.input.setAttribute("aria-label", t("components.ftpStepper.inputAria"));
    if (parts.input.value !== this.#value) parts.input.value = this.#value;
    parts.value.textContent = this.#value;
    parts.unit.textContent = t("components.stepper.unit");

    // A step is disabled once it cannot move the value any more (WKT-08):
    // the bounds only stop the buttons, they are never printed here.
    const current = parseValue(this.#value);
    for (const step of parts.buttons) {
      step.button.disabled =
        current === null || clampValue(current + step.delta, this.#min, this.#max) === current;
    }
  }

  private ensureParts(): FtpStepperParts {
    if (this.#parts !== null) return this.#parts;

    const label = document.createElement("p");
    label.className = "sb-ftp-stepper__label";

    const controls = document.createElement("div");
    controls.className = "sb-ftp-stepper__controls";

    const buttons: StepButton[] = FTP_STEPS.map((delta) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "sb-ftp-stepper__step";
      button.setAttribute("data-ftp-delta", String(delta));
      button.setAttribute("aria-label", ftpStepLabel(delta));
      button.textContent = ftpStepGlyph(delta);
      return { delta, button };
    });

    const minusGroup = document.createElement("div");
    minusGroup.className = "sb-ftp-stepper__group";
    minusGroup.append(
      ...buttons.filter((step) => step.delta < 0).map((step) => step.button)
    );

    const valueSlot = document.createElement("span");
    valueSlot.className = "sb-ftp-stepper__value-slot";

    const value = document.createElement("span");
    value.className = "sb-ftp-stepper__value";

    const input = document.createElement("input");
    input.className = "sb-ftp-stepper__input";
    input.type = "number";
    input.inputMode = "numeric";
    input.step = "1";
    input.autocomplete = "off";
    input.addEventListener("input", this.onInput);

    const unit = document.createElement("span");
    unit.className = "sb-ftp-stepper__unit";

    valueSlot.append(value, input, unit);

    const plusGroup = document.createElement("div");
    plusGroup.className = "sb-ftp-stepper__group sb-ftp-stepper__group-plus";
    plusGroup.append(...buttons.filter((step) => step.delta > 0).map((step) => step.button));

    controls.append(minusGroup, valueSlot, plusGroup);
    this.replaceChildren(label, controls);

    this.#parts = { label, controls, buttons, valueSlot, value, input, unit };
    return this.#parts;
  }

  private readonly onInput = (): void => {
    const parts = this.#parts;
    if (parts === null) return;
    const next = parts.input.value;
    if (next === this.#value) return;
    this.#value = next;
    this.reflectString("value", next);
    this.requestRender();
  };

  private readonly onClick = (event: Event): void => {
    const target = event.target as Element | null;
    if (target === null || typeof target.closest !== "function") return;
    const button = target.closest<HTMLButtonElement>("button[data-ftp-delta]");
    if (button === null || button.disabled) return;
    const delta = Number(button.getAttribute("data-ftp-delta"));
    if (!Number.isFinite(delta)) return;
    const name = delta < 0 ? this.decreaseName : this.increaseName;
    this.emit("sb-action", { name, delta });
  };
}

if (!customElements.get("sb-ftp-stepper")) {
  customElements.define("sb-ftp-stepper", FtpStepper);
}
