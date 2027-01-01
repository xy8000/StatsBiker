// cmp / section-label -> SectionLabel (contract: docs/design-system/
// component-contract.json; master redrawn ~464 x 28, label 18/600/24 in
// color.text.primary; tokens color.text.primary and type.title.section).
//
// Light DOM, class `.sb-section-label` on the host. The master is one text
// layer and no other geometry; style-guide §20 rules 5 and 7 fix the rest:
// section headings are type.title.section 18/600, sentence case as the
// catalogue writes it (never uppercased), naming the block beneath them. The
// screen's own title is its `h1` (the header), so the heading is rendered as
// an `h2`: it names the block that follows it and reads as a heading to
// assistive technology.
//
// Props: label (string, defaults to the master sample `Preferences`).

import "./SectionLabel.css";
import { t } from "../copy/strings";
import { SbElement, type TextProps } from "../lib/element";

export class SectionLabel extends SbElement {
  static readonly observedAttributes = ["label"];

  static override readonly textProps: TextProps = {
    label: ""
  };

  declare label: string;

  #text: HTMLHeadingElement | null = null;

  /** The label actually rendered: the prop or the master sample. */
  get displayLabel(): string {
    return this.label || t("components.sectionLabel.label");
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
