// cmp / device-chip -> DeviceChip (contract: docs/design-system/
// component-contract.json; master 96 x 20, a status dot in
// color.status.success next to the label 12/400 in color.text.secondary;
// tokens color.status.success, color.text.secondary).
//
// Light DOM, class `.sb-device-chip` on the host: the dot and the label,
// built once. A chip is not a button (style-guide §20 rule 6): it displays
// state, so it carries no role, no tabindex, no click and no hover. The dot
// is aria-hidden — the word carries the meaning (rule 3, a status is a dot
// plus a word) and the dot is the "live" mark of the one master state.
//
// Props: label (string, defaults to the master sample `Kickr`; a screen
// passes the peripheral as "role · product", e.g. `Trainer · Kickr`).

import "./DeviceChip.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";

export class DeviceChip extends SbElement {
  static readonly observedAttributes = ["label"];

  #label = "";
  #text: HTMLSpanElement | null = null;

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

  /** The label actually rendered: the prop or the master sample. */
  get displayLabel(): string {
    return this.#label || t("components.deviceChip.label");
  }

  protected render(): void {
    this.classList.add("sb-device-chip");
    if (!this.#text) {
      const dot = document.createElement("span");
      dot.className = "sb-device-chip__dot";
      dot.setAttribute("aria-hidden", "true");
      const text = document.createElement("span");
      text.className = "sb-device-chip__label";
      this.replaceChildren(dot, text);
      this.#text = text;
    }
    this.#text.textContent = this.displayLabel;
  }
}

if (!customElements.get("sb-device-chip")) {
  customElements.define("sb-device-chip", DeviceChip);
}
