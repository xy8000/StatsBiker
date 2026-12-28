// cmp / pref-row-wide -> PrefRowWide (contract: docs/design-system/
// component-contract.json; master 1152 x 56: label 15/600, value 13/400,
// meta and chevron hidden in the master, full-width 1 px divider
// color.border.subtle; tokens color.border.subtle, color.text.primary,
// color.text.secondary).
//
// The laptop Settings row (L07 Settings, DSN-08): the master's meta layer
// (13/400) and chevron ship hidden, so the row renders the label block over
// the value block only. Light DOM, class `.sb-pref-row-wide` on the host; props
// label / value / action from `lib/prefRow.ts`. Fluid width (NFR-63): 1152 is
// the master board, the row stretches to its column.

import "./PrefRowWide.css";
import { PrefRowBase, makeRule, type PrefRowSlots } from "../lib/prefRow";

export class PrefRowWide extends PrefRowBase {
  constructor() {
    super({
      label: "components.prefRowWide.label",
      value: "components.prefRowWide.value"
    });
  }

  protected hostClass(): string {
    return "sb-pref-row-wide";
  }

  protected buildSlots(): PrefRowSlots {
    const row = document.createElement("div");
    row.className = "sb-pref-row-wide__row";

    const labelBlock = document.createElement("div");
    labelBlock.className = "sb-pref-row-wide__label-block";
    const label = document.createElement("span");
    label.className = "sb-pref-row-wide__label";
    labelBlock.append(label);

    const valueBlock = document.createElement("div");
    valueBlock.className = "sb-pref-row-wide__value-block";
    const value = document.createElement("span");
    value.className = "sb-pref-row-wide__value";
    valueBlock.append(value);

    row.append(labelBlock, valueBlock);
    const rule = makeRule("sb-pref-row-wide__rule");
    this.replaceChildren(row, rule);
    return { label, value, chevron: null, rule };
  }
}

if (!customElements.get("sb-pref-row-wide")) {
  customElements.define("sb-pref-row-wide", PrefRowWide);
}
