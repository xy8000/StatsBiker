// cmp / bottom-bar-2 -> BottomBarTwoAction (contract: docs/design-system/
// component-contract.json; master 390 x 88, two slots in fixed order
// slot-secondary, slot-primary, labels 18/600; tokens color.accent.brand,
// color.accent.on-brand, color.bg.surface, color.border.strong,
// color.border.subtle, color.text.primary).
//
// Light DOM, class `.sb-bottom-bar-two-action` on the host. The slot
// behaviour — native buttons, fixed order, label/action props, sb-action per
// slot — is SbBottomBar in lib/bottomBar.ts; the shared box is
// lib/bottomBar.css; this file owns the class name, the two slot specs (which
// catalogue sample and which default action name each slot has) and the
// variant's slot layout (BottomBarTwoAction.css).
//
// Props: secondary-label / secondary-action, primary-label / primary-action.
// An unset label falls back to the master's sample (`Back` / `Finish`); a
// label set to "" hides that slot. Default action names are the slot names
// (`secondary`, `primary`); the screens override them (Back/GO, Quit/Done,
// Continue/End, Cancel/action — the contract's own notes).

import "./BottomBarTwoAction.css";
import { SbBottomBar, type BarSlotSpec } from "../lib/bottomBar";

const SLOTS: readonly BarSlotSpec[] = [
  {
    attr: "secondary",
    slot: "slot-secondary",
    role: "secondary",
    labelKey: "components.bottomBarTwoAction.secondaryLabel",
    action: "secondary"
  },
  {
    attr: "primary",
    slot: "slot-primary",
    role: "primary",
    labelKey: "components.bottomBarTwoAction.primaryLabel",
    action: "primary"
  }
];

export class BottomBarTwoAction extends SbBottomBar {
  static readonly observedAttributes = [
    "secondary-label",
    "secondary-action",
    "secondary-disabled",
    "primary-label",
    "primary-action",
    "primary-disabled"
  ];
  static override readonly booleanAttributes = ["secondary-disabled", "primary-disabled"];

  readonly baseClass = "sb-bottom-bar-two-action";
  readonly slotSpecs = SLOTS;

  get secondaryLabel(): string {
    return this.labelFor("secondary");
  }

  set secondaryLabel(value: string) {
    this.setLabel("secondary", value);
  }

  get secondaryAction(): string {
    return this.actionFor("secondary");
  }

  set secondaryAction(value: string) {
    this.setAction("secondary", value);
  }

  get primaryLabel(): string {
    return this.labelFor("primary");
  }

  set primaryLabel(value: string) {
    this.setLabel("primary", value);
  }

  get primaryAction(): string {
    return this.actionFor("primary");
  }

  set primaryAction(value: string) {
    this.setAction("primary", value);
  }

  /** Disables the secondary slot (visible, not activatable): Next at the last block. */
  get secondaryDisabled(): boolean {
    return this.disabledFor("secondary");
  }

  set secondaryDisabled(value: boolean) {
    this.setDisabled("secondary", value);
  }

  /** Disables the primary slot (visible, not activatable). */
  get primaryDisabled(): boolean {
    return this.disabledFor("primary");
  }

  set primaryDisabled(value: boolean) {
    this.setDisabled("primary", value);
  }
}

if (!customElements.get("sb-bottom-bar-two-action")) {
  customElements.define("sb-bottom-bar-two-action", BottomBarTwoAction);
}
