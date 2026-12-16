// cmp / button-primary -> ButtonPrimary (contract: docs/design-system/
// component-contract.json; master 200 x 40, overridable label 13/600, tokens
// color.accent.brand + color.accent.on-brand; variant scope `default`).
//
// The button behaviour (label / disabled / action props, sb-action on click,
// Enter and Space, disabled silence) is SbButton in lib/button.ts; the shared
// box is lib/button.css. This file owns the class name, the catalogue default
// of the master's sample label and the action emphasis of the primary variant
// (--action-primary-* only, style-guide §8; disabled from --action-disabled-*).

import "./ButtonPrimary.css";
import { SbButton } from "../lib/button";

export class ButtonPrimary extends SbButton {
  readonly baseClass = "sb-button-primary";
  readonly labelKey = "components.buttonPrimary.label" as const;
  readonly defaultActionName = "primary";
}

if (!customElements.get("sb-button-primary")) {
  customElements.define("sb-button-primary", ButtonPrimary);
}
