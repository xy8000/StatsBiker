// cmp / cluster-row-wide -> ClusterRowWide (contract: docs/design-system/
// component-contract.json; master 1152 x 56; overridable text name 16/600,
// role 12/600, owns 13/400, controls 13/400, fence 12/400, state 12/600;
// tokens color.border.subtle, color.status.success, color.text.disabled,
// color.text.primary, color.text.secondary).
//
// One six-fact cluster row for the wide cluster screen (DSN-10 decision 2/3,
// CLU-01, CLU-22, MVP): the scan dot, then name, role, owns, controls, fence
// and the state word over the full-width 1 px divider. "A role never rests on
// hue": the dot is the scan aid and the state slot always carries the word.
// Light DOM, class `.sb-cluster-row-wide` on the host; fluid width (NFR-63) —
// 1152 is the master board, the row stretches to its column and a long value
// wraps instead of truncating (style-guide §7 rule 1).
//
// Props (each defaults to the master sample from the string catalogue; `""`
// collapses that slot):
//   name      [name]     16/600
//   role      [role]     12/600
//   owns      [owns]     13/400
//   controls  [controls] 13/400
//   fence     [fence]    12/400
//   state     [state]    12/600
//
// Action slot (`actionSlot`, issue 513): the persistent
// `<div class="sb-cluster-row-wide__action">` in the row's last trail (the
// state column), beside the state word. The owning screen appends its action
// buttons there (docs/planning/cluster-mvp-plan.md 4.1: the action sits on the
// row, right — `Connect`/`Disconnect` in NEARBY, `Unpair` in PAIRED DEVICES);
// `render()` never clears it and an empty slot collapses, so a row without an
// action keeps the 56 px rhythm and the six-column geometry. The Penpot master
// 1152 x 56 carries the dot and the six facts only and the contract is
// generated from Penpot, so the slot is a code-side addition recorded in
// docs/penpot/master-gaps.md.
//
// Display-only: no role, no tabindex, no action of its own, no hover —
// [hidden] is honoured explicitly.

import "./ClusterRowWide.css";
import { t } from "../copy/strings";
import { SbElement, type TextProps } from "../lib/element";

interface ClusterRowWideParts {
  dot: HTMLSpanElement;
  name: HTMLSpanElement;
  role: HTMLSpanElement;
  owns: HTMLSpanElement;
  controls: HTMLSpanElement;
  fence: HTMLSpanElement;
  trail: HTMLDivElement;
  state: HTMLSpanElement;
  action: HTMLDivElement;
  rule: HTMLDivElement;
}

export class ClusterRowWide extends SbElement {

  static override readonly textProps: TextProps = {
    name: t("components.clusterRowWide.name"),
    role: { initial: t("components.clusterRowWide.role"), attr: "data-role" },
    owns: t("components.clusterRowWide.owns"),
    controls: t("components.clusterRowWide.controls"),
    fence: t("components.clusterRowWide.fence"),
    state: t("components.clusterRowWide.state")
  };

  declare controls: string;
  declare fence: string;
  declare name: string;
  declare owns: string;
  declare role: string;
  declare state: string;
  // `role` is deliberately not an observed/reflected ARIA attribute: the
  // contract's `role` prop is the role word (e.g. the platform), mirrored to
  // `data-role` instead so the host never carries a bogus `role="phone"`.
  static readonly observedAttributes = ["name", "owns", "controls", "fence", "state"];

  #parts: ClusterRowWideParts | null = null;

  /** The name actually rendered: the prop or the master sample. */
  get displayName(): string {
    return this.name;
  }

  /** The state word actually rendered: the prop or the master sample. */
  get displayState(): string {
    return this.state;
  }

  /**
   * The row's action slot: a persistent, empty `<div>` beside the state word
   * in the row's trailing column. The owner appends its action buttons there;
   * `render()` never clears it. An empty slot collapses (`:empty`), so an
   * action-less row keeps its geometry.
   */
  get actionSlot(): HTMLDivElement {
    return this.ensureParts().action;
  }

  protected render(): void {
    this.classList.add("sb-cluster-row-wide");
    const parts = this.ensureParts();

    this.writeSlots(parts, { name: this.name, role: this.role, owns: this.owns, controls: this.controls, fence: this.fence, state: this.state });
  }

  private ensureParts(): ClusterRowWideParts {
    if (this.#parts !== null) return this.#parts;

    const dot = document.createElement("span");
    dot.className = "sb-cluster-row-wide__dot";
    dot.setAttribute("aria-hidden", "true");

    const name = document.createElement("span");
    name.className = "sb-cluster-row-wide__name";
    const role = document.createElement("span");
    role.className = "sb-cluster-row-wide__role";
    const owns = document.createElement("span");
    owns.className = "sb-cluster-row-wide__owns";
    const controls = document.createElement("span");
    controls.className = "sb-cluster-row-wide__controls";
    const fence = document.createElement("span");
    fence.className = "sb-cluster-row-wide__fence";
    const state = document.createElement("span");
    state.className = "sb-cluster-row-wide__state";
    const action = document.createElement("div");
    action.className = "sb-cluster-row-wide__action";
    const trail = document.createElement("div");
    trail.className = "sb-cluster-row-wide__trail";
    trail.append(state, action);

    const rule = document.createElement("div");
    rule.className = "sb-cluster-row-wide__rule";
    rule.setAttribute("aria-hidden", "true");

    this.replaceChildren(dot, name, role, owns, controls, fence, trail, rule);
    this.#parts = { dot, name, role, owns, controls, fence, trail, state, action, rule };
    return this.#parts;
  }
}

if (!customElements.get("sb-cluster-row-wide")) {
  customElements.define("sb-cluster-row-wide", ClusterRowWide);
}
