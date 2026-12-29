// cmp / bottom-bar-3 -> BottomBarThreeAction (contract: docs/design-system/
// component-contract.json; master 390 x 88, three slots in fixed order
// slot-prev, slot-primary, slot-next, labels 18/600; tokens color.accent.brand,
// color.accent.on-brand, color.bg.surface, color.border.strong,
// color.border.subtle, color.text.primary).
//
// Light DOM, class `.sb-bottom-bar-three-action` on the host. The slot
// behaviour — native buttons, fixed order, label/action props, sb-action per
// slot — is SbBottomBar in lib/bottomBar.ts; the shared box is
// lib/bottomBar.css; this file owns the class name, the three slot specs and
// the variant's even layout (BottomBarThreeAction.css).
//
// Props: prev-label / prev-action, primary-label / primary-action,
// next-label / next-action. An unset label falls back to the master's sample
// (`Back` / `Start` / `Next`); a label set to "" hides that slot — the frames
// hide slot-prev on every copy (LIVE-12: the phone bar has no back control).
// Default action names are the slot names (`prev`, `primary`, `next`); the
// ride screens override them (e.g. Pause / Next).

import "./BottomBarThreeAction.css";
import { SbBottomBar, type BarSlotSpec } from "../lib/bottomBar";

const SLOTS: readonly BarSlotSpec[] = [
  {
    attr: "prev",
    slot: "slot-prev",
    role: "secondary",
    labelKey: "components.bottomBarThreeAction.prevLabel",
    action: "prev"
  },
  {
    attr: "primary",
    slot: "slot-primary",
    role: "primary",
    labelKey: "components.bottomBarThreeAction.primaryLabel",
    action: "primary"
  },
  {
    attr: "next",
    slot: "slot-next",
    role: "secondary",
    labelKey: "components.bottomBarThreeAction.nextLabel",
    action: "next"
  }
];

export class BottomBarThreeAction extends SbBottomBar {
  static readonly observedAttributes = [
    "prev-label",
    "prev-action",
    "primary-label",
    "primary-action",
    "next-label",
    "next-action"
  ];

  readonly baseClass = "sb-bottom-bar-three-action";
  readonly slotSpecs = SLOTS;

  get prevLabel(): string {
    return this.labelFor("prev");
  }

  set prevLabel(value: string) {
    this.setLabel("prev", value);
  }

  get prevAction(): string {
    return this.actionFor("prev");
  }

  set prevAction(value: string) {
    this.setAction("prev", value);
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

  get nextLabel(): string {
    return this.labelFor("next");
  }

  set nextLabel(value: string) {
    this.setLabel("next", value);
  }

  get nextAction(): string {
    return this.actionFor("next");
  }

  set nextAction(value: string) {
    this.setAction("next", value);
  }
}

if (!customElements.get("sb-bottom-bar-three-action")) {
  customElements.define("sb-bottom-bar-three-action", BottomBarThreeAction);
}
