// cmp / chip-status -> StatusChip (contract: docs/design-system/
// component-contract.json; master 120 x 24, a pill in color.bg.raised with a
// 6 px dot and the label 12/600 in color.text.secondary; tokens
// color.bg.raised, color.text.secondary).
//
// Light DOM, class `.sb-status-chip` on the host: the dot and the label, built
// once. The master binds only color.bg.raised and color.text.secondary, so
// the dot is `currentColor` — the state word is the label (style-guide §20
// rule 3: a status is a dot plus a word; rule 6: chips are never buttons), and
// the state-coloured variant of the family is SyncStateChip.
//
// Props: label (string, defaults to the master sample `Synced`).

import "./StatusChip.css";
import { type StringKey } from "../copy/strings";
import { DotLabelChip } from "../lib/labelChip";

export class StatusChip extends DotLabelChip {
  static readonly observedAttributes = ["label"];

  protected readonly hostClass = "sb-status-chip";
  protected readonly sampleKey: StringKey = "components.statusChip.label";
}

if (!customElements.get("sb-status-chip")) {
  customElements.define("sb-status-chip", StatusChip);
}
