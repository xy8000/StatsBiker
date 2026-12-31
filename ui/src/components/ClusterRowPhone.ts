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
// Action slot (`actionSlot`, issue 513): the persistent
// `<div class="sb-cluster-row-phone__action">` at the trailing end of the row,
// beside the state word and before the rule. The owning screen appends its
// action buttons there (docs/planning/cluster-mvp-plan.md 4.1: `Pair…` /
// `Connect` / `Disconnect` / `Unpair` sit on the row, right); `render()` never
// clears it and an empty slot collapses, so a row without an action keeps the
// 64 px rhythm and the state word keeps the row edge. The Penpot master
// 358 x 64 carries dot, name, meta, state and rule only and the contract is
// generated from Penpot, so the slot is a code-side addition recorded in
// docs/penpot/master-gaps.md.
//
// Display-only: no role, no tabindex, no action of its own. [hidden] is
// honoured explicitly.

import "./ClusterRowPhone.css";
import { t } from "../copy/strings";
import { SbElement, type TextProps } from "../lib/element";
import { writeNameCell } from "../lib/nameCell";

interface ClusterRowPhoneParts {
  dot: HTMLSpanElement;
  name: HTMLSpanElement;
  meta: HTMLSpanElement;
  trail: HTMLDivElement;
  connection: HTMLDivElement;
  state: HTMLSpanElement;
  action: HTMLDivElement;
  rule: HTMLDivElement;
}

export class ClusterRowPhone extends SbElement {
  static readonly observedAttributes = ["name", "meta", "state"];

  static override readonly textProps: TextProps = {
    name: t("components.clusterRowPhone.name"),
    meta: t("components.clusterRowPhone.meta"),
    state: t("components.clusterRowPhone.state")
  };

  declare meta: string;
  declare name: string;
  declare state: string;

  #parts: ClusterRowPhoneParts | null = null;

  /** The name actually rendered: the prop or the master sample. */
  get displayName(): string {
    return this.name;
  }

  /** The state word actually rendered: the prop or the master sample. */
  get displayState(): string {
    return this.state;
  }

  /**
   * The row's action slot: a persistent, empty `<div>` at the trailing end
   * (after the state word, before the rule). The owner appends its action
   * buttons there; `render()` never clears it. An empty slot collapses
   * (`:empty`), so an action-less row keeps its geometry.
   */
  get actionSlot(): HTMLDivElement {
    return this.ensureParts().action;
  }

  /**
   * The connection slot of the trail (issue 633): a persistent `<div>` ahead
   * of the state word that holds the three-bar link indicator of a paired row.
   * Equal to the action slot in contract: a re-render never clears it and an
   * empty slot collapses (`:empty`), so an unpaired row keeps the state word
   * on the row edge.
   */
  get connectionSlot(): HTMLDivElement {
    return this.ensureParts().connection;
  }

  protected render(): void {
    this.classList.add("sb-cluster-row-phone");
    const parts = this.ensureParts();

    this.writeSlots(parts, { name: this.name, meta: this.meta, state: this.state });
    writeNameCell(parts.name, this.name);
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
    const action = document.createElement("div");
    action.className = "sb-cluster-row-phone__action";
    const connection = document.createElement("div");
    connection.className = "sb-cluster-row-phone__connection";
    const trail = document.createElement("div");
    trail.className = "sb-cluster-row-phone__trail";
    trail.append(connection, state, action);

    const rule = document.createElement("div");
    rule.className = "sb-cluster-row-phone__rule";
    rule.setAttribute("aria-hidden", "true");

    this.replaceChildren(dot, name, meta, trail, rule);
    this.#parts = { dot, name, meta, trail, connection, state, action, rule };
    return this.#parts;
  }
}

if (!customElements.get("sb-cluster-row-phone")) {
  customElements.define("sb-cluster-row-phone", ClusterRowPhone);
}
