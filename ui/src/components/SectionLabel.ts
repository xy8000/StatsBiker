// cmp / section-label -> SectionLabel (contract: docs/design-system/
// component-contract.json; master 464 x 20, label 12/600 in
// color.text.secondary; tokens color.text.secondary).
//
// Light DOM, class `.sb-section-label` on the host. The master is one text
// layer and no other geometry; style-guide §20 rule 5 fixes the rest: section
// labels are 12/600 uppercase (type.label), one line, naming the block beneath
// them — not a type.title.section heading. The screen's own title is its `h1`
// (the header), so the label is rendered as an `h2`: it names the block that
// follows it and reads as a heading to assistive technology. The uppercasing
// is CSS (text-transform), so the DOM text stays the sentence-case catalogue
// string.
//
// Props: label (string, defaults to the master sample `Preferences`).

import "./SectionLabel.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";

export class SectionLabel extends SbElement {
  static readonly observedAttributes = ["label"];

  #label = "";
  #text: HTMLHeadingElement | null = null;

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
    return this.#label || t("components.sectionLabel.label");
  }

  protected render(): void {
    this.classList.add("sb-section-label");
    if (!this.#text) {
      this.#text = document.createElement("h2");
      this.#text.className = "sb-section-label__label";
      this.replaceChildren(this.#text);
    }
    this.#text.textContent = this.displayLabel;
  }
}

if (!customElements.get("sb-section-label")) {
  customElements.define("sb-section-label", SectionLabel);
}
