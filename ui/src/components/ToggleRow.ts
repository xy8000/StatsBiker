// cmp / toggle-row -> ToggleRow (contract: docs/design-system/
// component-contract.json; master 1152 x 56: label 15/600 in
// color.text.primary, meta 13/400 and state 13/600 in color.text.secondary
// (both hidden in the master), nested switch; tokens color.bg.subtle,
// color.text.primary, color.text.secondary).
//
// Light DOM, class `.sb-toggle-row` on the host: the label block (label, meta,
// state — built once, render() toggles `hidden`) and the switch control at the
// row end. The switch is the non-contract `ui/src/lib/switch.ts` control (the
// DSN-07 `cmp / toggle` gap: no adopted master of its own; the contract
// `Switch` family's On/Off tokens are what it paints).
//
// Props:
//   label   [label]  default the catalogue sample.
//   meta    [meta]   hidden in the master: "" (the default) hides it.
//   state   [state]  hidden in the master: "" (the default) hides it.
//   checked the switch's On/Off state (the screen owns the value).
//   action  the switch's sb-action name (default `toggle`); the switch emits
//           `sb-action { name, checked: <the value the press asks for> }`,
//           which bubbles out of this host unchanged.

import "./ToggleRow.css";
import { t } from "../copy/strings";
import { SbElement, type BoolProps, type TextProps } from "../lib/element";
import { SbSwitch } from "../lib/switch";

interface ToggleRowParts {
  label: HTMLSpanElement;
  meta: HTMLSpanElement;
  state: HTMLSpanElement;
  control: SbSwitch;
}

export class ToggleRow extends SbElement {
  static readonly observedAttributes = ["label", "meta", "state", "checked", "action"];
  static override readonly booleanAttributes = ["checked"];

  static override readonly textProps: TextProps = {
    label: t("components.toggleRow.label"),
    meta: "",
    state: "",
    action: { initial: "", reflect: "non-empty" }
  };

  static override readonly boolProps: BoolProps = {
    checked: false
  };

  declare action: string;
  declare checked: boolean;
  declare label: string;
  declare meta: string;
  declare state: string;

  #parts: ToggleRowParts | null = null;

  protected render(): void {
    this.classList.add("sb-toggle-row");
    const parts = this.ensureParts();

    parts.label.textContent = this.label;

    this.writeSlots(parts, { meta: this.meta, state: this.state });

    parts.control.applyProps({
      checked: this.checked,
      label: this.label,
      name: this.action
    });
  }

  private ensureParts(): ToggleRowParts {
    if (this.#parts !== null) return this.#parts;

    const text = document.createElement("div");
    text.className = "sb-toggle-row__text";

    const label = document.createElement("span");
    label.className = "sb-toggle-row__label";
    const meta = document.createElement("span");
    meta.className = "sb-toggle-row__meta";
    const state = document.createElement("span");
    state.className = "sb-toggle-row__state";

    text.append(label, meta, state);

    const control = document.createElement("sb-switch") as SbSwitch;
    control.classList.add("sb-toggle-row__switch");

    this.replaceChildren(text, control);
    this.#parts = { label, meta, state, control };
    return this.#parts;
  }
}

if (!customElements.get("sb-toggle-row")) {
  customElements.define("sb-toggle-row", ToggleRow);
}
