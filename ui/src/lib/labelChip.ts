// Shared base of the two dot-and-word chip primitives (DeviceChip, StatusChip;
// contract docs/design-system/component-contract.json): one `label` prop, the
// master-sample fallback and the label element built once beside the
// aria-hidden status dot. A subclass owns its stylesheet and names its host
// class (`sb-device-chip` -> `sb-device-chip__dot` / `__label`) and the
// catalogue key of its master sample.

import { t, type StringKey } from "../copy/strings";
import { SbElement, type TextProps } from "./element";

export abstract class DotLabelChip extends SbElement {
  static override readonly textProps: TextProps = { label: "" };

  declare label: string;

  /** The host class; its children are `<hostClass>__dot` and `<hostClass>__label`. */
  protected abstract readonly hostClass: string;

  /** The catalogue key of the master sample an empty label renders. */
  protected abstract readonly sampleKey: StringKey;

  #text: HTMLSpanElement | null = null;

  /** The label actually rendered: the prop or the master sample. */
  get displayLabel(): string {
    return this.label || t(this.sampleKey);
  }

  protected render(): void {
    this.classList.add(this.hostClass);
    if (this.#text === null) {
      const dot = document.createElement("span");
      dot.className = `${this.hostClass}__dot`;
      dot.setAttribute("aria-hidden", "true");
      const text = document.createElement("span");
      text.className = `${this.hostClass}__label`;
      this.replaceChildren(dot, text);
      this.#text = text;
    }
    this.#text.textContent = this.displayLabel;
  }
}
