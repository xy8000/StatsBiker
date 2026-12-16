// cmp / button-secondary -> ButtonSecondary (contract: docs/design-system/
// component-contract.json; master 200 x 40, overridable label 13/600, tokens
// color.border.strong + color.text.primary; variant scope `default`).
//
// The button behaviour (label / disabled / action props, sb-action on click,
// Enter and Space, disabled silence) is SbButton in lib/button.ts; the shared
// box is lib/button.css. This file owns the class name, the catalogue default
// of the master's sample label and the secondary emphasis
// (--action-secondary-* only, style-guide §8; disabled from
// --action-disabled-*). Its default action name is `secondary`.

import "./ButtonSecondary.css";
import { SbButton } from "../lib/button";

export class ButtonSecondary extends SbButton {
  readonly baseClass = "sb-button-secondary";
  readonly labelKey = "components.buttonSecondary.label" as const;
  readonly defaultActionName = "secondary";
}

if (!customElements.get("sb-button-secondary")) {
  customElements.define("sb-button-secondary", ButtonSecondary);
}
