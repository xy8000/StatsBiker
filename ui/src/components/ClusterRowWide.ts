// cmp / cluster-row-wide -> ClusterRowWide (contract: docs/design-system/
// component-contract.json; master 1152 x 56; overridable text name 16/600,
// role 12/600, owns 13/400, controls 13/400, fence 12/400, state 12/600;
// tokens color.border.subtle, color.status.success, color.text.disabled,
// color.text.primary, color.text.secondary).
//
// One cluster row for the wide cluster screen (DSN-10 decision 2/3, CLU-01,
// CLU-22; DSN-10 2026-12-30 one Devices table, issue 632/634): the scan dot,
// then name, role, owns, controls, fence and the action trail over the
// full-width 1 px divider. "A role never rests on hue": the dot is the scan
// aid and the state slot always carries the word. Light DOM, class
// `.sb-cluster-row-wide` on the host; fluid width (NFR-63) — 1152 is the
// master board, the row stretches to its column and a long value wraps instead
// of truncating (style-guide §7 rule 1).
//
// Captioned columns (issue 632 §3, 2026-12-30): the row's grid tracks live once
// in the layout custom property of ui/src/theme/base.css (`grid-template-
// columns: var(...)`) and the screen's caption row reads the same definition.
// On the Cluster screen the slots carry:
//   name     DEVICE cell — `Pixel 8 · phone`, optional subline 12/400 below
//            (`this device` / `id d47e`)
//   role     ROLE cell    — the session role word (`Main`, `Mirrored`, …)
//   owns     CONNECTION cell — the connection state / link indicator
//   controls STATE cell   — the CLU-23 state word (`synced` …), 12/600 primary
//   fence    PAIRED cell  — `paired 27 Dec 2026`, `remembered`, `refused …`
//   trail    action slot  — the trailing action-only column (no caption)
// The contract's sixth text layer `state` stays accepted (master sample, 12/600
// in the trail) so the generated contract keeps its prop; the Cluster screen
// moves the word into the captioned `controls` track per the design and
// collapses the `state` slot with `""`.
//
// Props (each defaults to the master sample from the string catalogue; `""`
// collapses that slot):
//   name      [name]     16/600 (15/600 type.body, no 16 step)
//   subline   [subline]  12/400 (code-side addition, issue 638: the DEVICE
//                        cell's second line)
//   role      [role]     12/600 (mirrored to data-role, never the ARIA role)
//   owns      [owns]     13/400
//   controls  [controls] 12/600 (the STATE cell)
//   fence     [fence]    12/400
//   state     [state]    12/600 (trail; `""` on the Cluster screen)
//
// Action slot (`actionSlot`, issue 513): the persistent
// `<div class="sb-cluster-row-wide__action">` in the row's trailing column. The
// owning screen appends its action buttons there; `render()` never clears it
// and an empty slot collapses, so a row without an action keeps the 56 px
// rhythm and the six-column geometry. The Penpot master 1152 x 56 carries the
// dot and the six facts only and the contract is generated from Penpot, so the
// slot and the `subline` prop are code-side additions recorded in
// docs/penpot/master-gaps.md.
//
// Table semantics (issue 634): the screen sets `role="row"` on the host and
// the text slots carry `role="cell"`; the dot and the rule are aria-hidden.
// Display-only: no tabindex, no action of its own, no hover — [hidden] is
// honoured explicitly.

import "./ClusterRowWide.css";
import { t } from "../copy/strings";
import { SbElement, type TextProps } from "../lib/element";
import { writeNameCell } from "../lib/nameCell";

interface ClusterRowWideParts {
  dot: HTMLSpanElement;
  name: HTMLSpanElement;
  nameText: HTMLSpanElement;
  subline: HTMLSpanElement;
  role: HTMLSpanElement;
  owns: HTMLSpanElement;
  ownsText: HTMLSpanElement;
  connection: HTMLDivElement;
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
    subline: "",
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
  declare subline: string;
  // `role` is deliberately not an observed/reflected ARIA attribute: the
  // contract's `role` prop is the role word, mirrored to `data-role` instead
  // so the host never carries a bogus `role="phone"`. The screen sets the
  // ARIA `role="row"` itself; `role` is not observed, so the property keeps
  // the role word while the attribute names the row.
  static readonly observedAttributes = ["name", "subline", "owns", "controls", "fence", "state"];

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
   * The row's action slot: a persistent, empty `<div>` in the row's trailing
   * column. The owner appends its action buttons there; `render()` never
   * clears it. An empty slot collapses (`:empty`), so an action-less row keeps
   * its geometry.
   */
  get actionSlot(): HTMLDivElement {
    return this.ensureParts().action;
  }

  /**
   * The CONNECTION cell's slot (issue 633): a persistent `<div>` inside the
   * `owns` cell that holds the three-bar link indicator of a paired row. Like
   * `actionSlot` a re-render never clears it; an empty slot collapses and the
   * cell falls back to its text prop (`—` on unpaired rows).
   */
  get connectionSlot(): HTMLDivElement {
    return this.ensureParts().connection;
  }

  protected render(): void {
    this.classList.add("sb-cluster-row-wide");
    const parts = this.ensureParts();

    this.writeSlots(parts, {
      role: this.role,
      controls: this.controls,
      fence: this.fence,
      state: this.state
    });
    // The CONNECTION cell: the text prop (`—` on unpaired rows) beside the
    // optional connection slot carrying the indicator; the cell collapses only
    // when both are empty.
    parts.ownsText.hidden = this.owns === "";
    parts.ownsText.textContent = this.owns;
    parts.owns.hidden = this.owns === "" && parts.connection.childNodes.length === 0;
    // The DEVICE cell holds the name line and the optional second line
    // (`this device` / `id d47e`, issue 638) — written as one text node plus
    // the subline span, so `textContent` stays the name while the subline is
    // empty.
    writeNameCell(parts.nameText, this.name);
    parts.subline.hidden = this.subline === "";
    parts.subline.textContent = this.subline;
    parts.name.hidden = this.name === "" && this.subline === "";
    parts.nameText.hidden = this.name === "";
  }

  private ensureParts(): ClusterRowWideParts {
    if (this.#parts !== null) return this.#parts;

    const dot = document.createElement("span");
    dot.className = "sb-cluster-row-wide__dot";
    dot.setAttribute("aria-hidden", "true");

    const name = document.createElement("span");
    name.className = "sb-cluster-row-wide__name";
    name.setAttribute("role", "cell");
    const nameText = document.createElement("span");
    nameText.className = "sb-cluster-row-wide__name-text";
    const subline = document.createElement("span");
    subline.className = "sb-cluster-row-wide__subline";
    subline.hidden = true;
    name.append(nameText, subline);

    const role = document.createElement("span");
    role.className = "sb-cluster-row-wide__role";
    role.setAttribute("role", "cell");
    const owns = document.createElement("span");
    owns.className = "sb-cluster-row-wide__owns";
    owns.setAttribute("role", "cell");
    const connection = document.createElement("div");
    connection.className = "sb-cluster-row-wide__connection";
    const ownsText = document.createElement("span");
    ownsText.className = "sb-cluster-row-wide__owns-text";
    owns.append(connection, ownsText);
    const controls = document.createElement("span");
    controls.className = "sb-cluster-row-wide__controls";
    controls.setAttribute("role", "cell");
    const fence = document.createElement("span");
    fence.className = "sb-cluster-row-wide__fence";
    fence.setAttribute("role", "cell");
    const state = document.createElement("span");
    state.className = "sb-cluster-row-wide__state";
    const action = document.createElement("div");
    action.className = "sb-cluster-row-wide__action";
    const trail = document.createElement("div");
    trail.className = "sb-cluster-row-wide__trail";
    trail.setAttribute("role", "cell");
    trail.append(state, action);

    const rule = document.createElement("div");
    rule.className = "sb-cluster-row-wide__rule";
    rule.setAttribute("aria-hidden", "true");

    this.replaceChildren(dot, name, role, owns, controls, fence, trail, rule);
    this.#parts = { dot, name, nameText, subline, role, owns, ownsText, connection, controls, fence, trail, state, action, rule };
    return this.#parts;
  }
}

if (!customElements.get("sb-cluster-row-wide")) {
  customElements.define("sb-cluster-row-wide", ClusterRowWide);
}
