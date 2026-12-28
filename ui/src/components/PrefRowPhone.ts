// cmp / pref-row-phone -> PrefRowPhone (contract: docs/design-system/
// component-contract.json; master 358 x 48: label 15/600, value 13/400,
// chevron `›` 16/400, full-width 1 px divider color.border.subtle; tokens
// color.border.subtle, color.text.primary, color.text.secondary).
//
// The compact Settings row (09 Settings, DSN-08): one status/value word and
// one action that the row itself is. Light DOM, class `.sb-pref-row-phone` on
// the host; props label / value / action from `lib/prefRow.ts`. Fluid width
// (NFR-63): 358 is the master board, the row stretches to its column and a
// long value wraps instead of clipping (style-guide §7 rule 1).

import "./PrefRowPhone.css";
import { t } from "../copy/strings";
import { PrefRowBase, makeRule, type PrefRowSlots } from "../lib/prefRow";

export class PrefRowPhone extends PrefRowBase {
  constructor() {
    super({
      label: "components.prefRowPhone.label",
      value: "components.prefRowPhone.value"
    });
  }

  protected hostClass(): string {
    return "sb-pref-row-phone";
  }

  protected buildSlots(): PrefRowSlots {
    const row = document.createElement("div");
    row.className = "sb-pref-row-phone__row";

    const label = document.createElement("span");
    label.className = "sb-pref-row-phone__label";

    const value = document.createElement("span");
    value.className = "sb-pref-row-phone__value";

    const chevron = document.createElement("span");
    chevron.className = "sb-pref-row-phone__chevron";
    chevron.setAttribute("aria-hidden", "true");
    chevron.textContent = t("components.prefRowPhone.chevron");

    row.append(label, value, chevron);
    const rule = makeRule("sb-pref-row-phone__rule");
    this.replaceChildren(row, rule);
    return { label, value, chevron, rule };
  }
}

if (!customElements.get("sb-pref-row-phone")) {
  customElements.define("sb-pref-row-phone", PrefRowPhone);
}
