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
import { SbElement, textProp } from "../lib/element";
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

  #label = t("components.toggleRow.label");
  #meta = "";
  #state = "";
  #checked = false;
  #action = "";
  #parts: ToggleRowParts | null = null;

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

  get meta(): string {
    return this.#meta;
  }

  set meta(value: string) {
    const next = textProp(value);
    if (next === this.#meta) return;
    this.#meta = next;
    this.reflectString("meta", next);
    this.requestRender();
  }

  get state(): string {
    return this.#state;
  }

  set state(value: string) {
    const next = textProp(value);
    if (next === this.#state) return;
    this.#state = next;
    this.reflectString("state", next);
    this.requestRender();
  }

  get checked(): boolean {
    return this.#checked;
  }

  set checked(value: boolean) {
    const next = Boolean(value);
    if (next === this.#checked) return;
    this.#checked = next;
    this.reflectBoolean("checked", next);
    this.requestRender();
  }

  get action(): string {
    return this.#action;
  }

  set action(value: string) {
    const next = textProp(value);
    if (next === this.#action) return;
    this.#action = next;
    if (next === "") this.removeAttribute("action");
    else this.reflectString("action", next);
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-toggle-row");
    const parts = this.ensureParts();

    parts.label.textContent = this.#label;

    const metaHidden = this.#meta === "";
    parts.meta.hidden = metaHidden;
    parts.meta.textContent = metaHidden ? "" : this.#meta;

    const stateHidden = this.#state === "";
    parts.state.hidden = stateHidden;
    parts.state.textContent = stateHidden ? "" : this.#state;

    parts.control.applyProps({
      checked: this.#checked,
      label: this.#label,
      name: this.#action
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
