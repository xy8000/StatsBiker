// cmp / cluster-row-phone -> ClusterRowPhone (contract: docs/design-system/
// component-contract.json; master 358 x 64; overridable text name 15/600,
// meta 12/400, state 12/600; tokens color.border.subtle, color.text.primary,
// color.text.secondary).
//
// The compact cluster row (DSN-10 `Cluster — phone`, DSN-13): the scan dot,
// the name over its meta line, the state word at the row end and the
// full-width 1 px divider. "A role never rests on hue": the state word always
// carries the message (style-guide §20 rule 3). Light DOM, class
// `.sb-cluster-row-phone` on the host; fluid width (NFR-63) — 358 is the
// master board, the row stretches to its column and a long name or meta wraps
// and grows the row (style-guide §7 rule 1).
//
// Props (each defaults to the master sample from the string catalogue; `""`
// collapses that slot):
//   name   [name] 15/600
//   meta   [meta] 12/400
//   state  [state] 12/600
//
// Display-only: no role, no tabindex, no action. [hidden] is honoured
// explicitly.

import "./ClusterRowPhone.css";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";

interface ClusterRowPhoneParts {
  dot: HTMLSpanElement;
  name: HTMLSpanElement;
  meta: HTMLSpanElement;
  state: HTMLSpanElement;
  rule: HTMLDivElement;
}

export class ClusterRowPhone extends SbElement {
  static observedAttributes = ["name", "meta", "state"];

  #name = t("components.clusterRowPhone.name");
  #meta = t("components.clusterRowPhone.meta");
  #state = t("components.clusterRowPhone.state");
  #parts: ClusterRowPhoneParts | null = null;

  get name(): string {
    return this.#name;
  }

  set name(value: string) {
    const next = value ?? "";
    if (next === this.#name) return;
    this.#name = next;
    this.reflectString("name", next);
    this.requestRender();
  }

  get meta(): string {
    return this.#meta;
  }

  set meta(value: string) {
    const next = value ?? "";
    if (next === this.#meta) return;
    this.#meta = next;
    this.reflectString("meta", next);
    this.requestRender();
  }

  get state(): string {
    return this.#state;
  }

  set state(value: string) {
    const next = value ?? "";
    if (next === this.#state) return;
    this.#state = next;
    this.reflectString("state", next);
    this.requestRender();
  }

  /** The name actually rendered: the prop or the master sample. */
  get displayName(): string {
    return this.#name;
  }

  /** The state word actually rendered: the prop or the master sample. */
  get displayState(): string {
    return this.#state;
  }

  protected render(): void {
    this.classList.add("sb-cluster-row-phone");
    const parts = this.ensureParts();

    const write = (slot: HTMLSpanElement, text: string): void => {
      const hidden = text === "";
      slot.hidden = hidden;
      slot.textContent = hidden ? "" : text;
    };
    write(parts.name, this.#name);
    write(parts.meta, this.#meta);
    write(parts.state, this.#state);
  }

  private ensureParts(): ClusterRowPhoneParts {
    if (this.#parts !== null) return this.#parts;

    const dot = document.createElement("span");
    dot.className = "sb-cluster-row-phone__dot";
    dot.setAttribute("aria-hidden", "true");

    const name = document.createElement("span");
    name.className = "sb-cluster-row-phone__name";
    const meta = document.createElement("span");
    meta.className = "sb-cluster-row-phone__meta";
    const state = document.createElement("span");
    state.className = "sb-cluster-row-phone__state";

    const rule = document.createElement("div");
    rule.className = "sb-cluster-row-phone__rule";
    rule.setAttribute("aria-hidden", "true");

    this.replaceChildren(dot, name, meta, state, rule);
    this.#parts = { dot, name, meta, state, rule };
    return this.#parts;
  }
}

if (!customElements.get("sb-cluster-row-phone")) {
  customElements.define("sb-cluster-row-phone", ClusterRowPhone);
}
