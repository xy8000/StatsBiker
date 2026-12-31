// cmp / device-chip -> DeviceChip (contract: docs/design-system/
// component-contract.json; master 96 x 20, a status dot in
// color.status.success next to the label 12/400 in color.text.secondary;
// tokens color.status.success, color.text.secondary).
//
// Light DOM, class `.sb-device-chip` on the host: the dot and the label,
// built once. A chip is not a button (style-guide §20 rule 6): it displays
// state, so it carries no role, no tabindex, no click and no hover. The dot
// is aria-hidden — the word carries the meaning (rule 3, a status is a dot
// plus a word) and the dot is the "live" mark of the one master state.
//
// Props: label (string, defaults to the master sample `Kickr`; a screen
// passes the peripheral as "role · product", e.g. `Trainer · Kickr`).

import "./DeviceChip.css";
import { type StringKey } from "../copy/strings";
import { DotLabelChip } from "../lib/labelChip";
import { writeNameCell } from "../lib/nameCell";

export class DeviceChip extends DotLabelChip {
  static readonly observedAttributes = ["label"];

  protected readonly hostClass = "sb-device-chip";
  protected readonly sampleKey: StringKey = "components.deviceChip.label";

  protected override render(): void {
    super.render();
    // The label truncates on one line (`.sb-name-cell`, issue 732): a long
    // device name keeps the chip at its 20 px master height.
    const label = this.querySelector<HTMLElement>(".sb-device-chip__label")!;
    writeNameCell(label, this.displayLabel);
  }
}

if (!customElements.get("sb-device-chip")) {
  customElements.define("sb-device-chip", DeviceChip);
}
