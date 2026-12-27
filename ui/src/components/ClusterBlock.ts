// cmp / cluster-block -> ClusterBlock (contract: docs/design-system/
// component-contract.json; master 1152 x 774; tokens color.bg.raised,
// color.border.subtle, color.status.success, color.text.disabled,
// color.text.primary, color.text.secondary).
//
// The wide cluster surface (DSN-10 `Cluster — laptop`): one raised block of
// the 1152 content column that carries the screen's sections (THIS DEVICE,
// NEARBY, PAIRED DEVICES, REFUSED, WHAT TRUST MEANS). The block owns its
// light-DOM children (`render()` calls replaceChildren), so a consumer never
// projects children into it: it fills the persistent `contentSlot` getter, the
// DialogForm bodySlot / LaptopShell contentSlot pattern. Fluid width (NFR-63):
// 1152 is the master board and the column cap, the block stretches below it.

import "./ClusterBlock.css";
import { SbElement } from "../lib/element";

export class ClusterBlock extends SbElement {
  #content: HTMLDivElement | null = null;

  /** The persistent content column the screen fills with its sections. */
  get contentSlot(): HTMLDivElement {
    const parts = this.ensureParts();
    return parts.content;
  }

  protected render(): void {
    this.classList.add("sb-cluster-block");
    this.ensureParts();
  }

  private ensureParts(): { content: HTMLDivElement } {
    if (this.#content !== null) return { content: this.#content };
    const content = document.createElement("div");
    content.className = "sb-cluster-block__content";
    this.replaceChildren(content);
    this.#content = content;
    return { content };
  }
}

if (!customElements.get("sb-cluster-block")) {
  customElements.define("sb-cluster-block", ClusterBlock);
}
