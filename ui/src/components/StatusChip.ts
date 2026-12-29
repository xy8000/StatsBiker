// cmp / chip-status -> StatusChip (contract: docs/design-system/
// component-contract.json; master 120 x 24, a pill in color.bg.raised with a
// 6 px dot and the label 12/600 in color.text.secondary; tokens
// color.bg.raised, color.text.secondary).
//
// Light DOM, class `.sb-status-chip` on the host: the dot and the label, built
// once. The master binds only color.bg.raised and color.text.secondary, so
// the dot is `currentColor` — the state word is the label (style-guide §20
// rule 3: a status is a dot plus a word; rule 6: chips are never buttons), and
// the state-coloured variant of the family is SyncStateChip.
//
// Props: label (string, defaults to the master sample `Synced`).

import "./StatusChip.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";

export class StatusChip extends SbElement {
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
    return this.#label || t("components.statusChip.label");
  }

  protected render(): void {
    this.classList.add("sb-status-chip");
    if (!this.#text) {
      const dot = document.createElement("span");
      dot.className = "sb-status-chip__dot";
      dot.setAttribute("aria-hidden", "true");
      const text = document.createElement("span");
      text.className = "sb-status-chip__label";
      this.replaceChildren(dot, text);
      this.#text = text;
    }
    this.#text.textContent = this.displayLabel;
  }
}

if (!customElements.get("sb-status-chip")) {
  customElements.define("sb-status-chip", StatusChip);
}
