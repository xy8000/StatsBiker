// cmp / pref-row -> PrefRow (contract: docs/design-system/
// component-contract.json; master 464 x 56; overridable text row/label
// 13/400 in color.text.secondary and row/value 13/600 in color.text.primary;
// divider color.border.subtle; tokens color.border.subtle,
// color.text.primary, color.text.secondary).
//
// One label / value row — the read-only value rows of the pre-ride check
// (FTP, SCALE; PLT-15, WKT-16, WKT-19; Q19 = a: no MAX HR row in v0.1). Light
// DOM, class `.sb-pref-row` on the host: the flex row (label fills, the value
// sits at the row end, space-4 gap) over the full-width 1 px divider
// (component-inventory 2026-12-15: pref-row is flex already — column with the
// flex row and the divider; label fill, value at the row end). Fluid width
// (NFR-63): 464 is the master board, the row stretches to its column.
//
// Props:
//   label  [row/label]  default the catalogue sample `Units`.
//   value  [row/value]  default `BLE / ANT+`.
//
// The row is display-only: no role, no tabindex, no action, no hover — the
// phone composition is read-only (PLT-15: the laptop L02 steppers are UI-19).
// [hidden] is honoured explicitly for a cleared label or value.

import "./PrefRow.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";

interface PrefRowParts {
  label: HTMLSpanElement;
  value: HTMLSpanElement;
}

export class PrefRow extends SbElement {
  static readonly observedAttributes = ["label", "value"];

  #label = t("components.prefRow.label");
  #value = t("components.prefRow.value");
  #parts: PrefRowParts | null = null;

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

  get value(): string {
    return this.#value;
  }

  set value(value: string) {
    const next = textProp(value);
    if (next === this.#value) return;
    this.#value = next;
    this.reflectString("value", next);
    this.requestRender();
  }

  /** The label actually rendered: the prop or the master sample. */
  get displayLabel(): string {
    return this.#label;
  }

  /** The value actually rendered: the prop or the master sample. */
  get displayValue(): string {
    return this.#value;
  }

  protected render(): void {
    this.classList.add("sb-pref-row");
    const parts = this.ensureParts();

    const labelHidden = this.#label === "";
    parts.label.hidden = labelHidden;
    parts.label.textContent = labelHidden ? "" : this.#label;

    const valueHidden = this.#value === "";
    parts.value.hidden = valueHidden;
    parts.value.textContent = valueHidden ? "" : this.#value;
  }

  private ensureParts(): PrefRowParts {
    if (this.#parts !== null) return this.#parts;

    const row = document.createElement("div");
    row.className = "sb-pref-row__row";

    const label = document.createElement("span");
    label.className = "sb-pref-row__label";

    const value = document.createElement("span");
    value.className = "sb-pref-row__value";

    row.append(label, value);

    const divider = document.createElement("div");
    divider.className = "sb-pref-row__divider";
    divider.setAttribute("aria-hidden", "true");

    this.replaceChildren(row, divider);
    this.#parts = { label, value };
    return this.#parts;
  }
}

if (!customElements.get("sb-pref-row")) {
  customElements.define("sb-pref-row", PrefRow);
}
