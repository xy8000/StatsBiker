// cmp / dialog-shell -> DialogShell (contract: docs/design-system/
// component-contract.json; single master 390 x 844; scrim + centred card that
// nests the dialog instance; tokens color.accent.brand, color.accent.on-brand,
// color.bg.canvas, color.bg.raised, color.border.strong, color.border.subtle,
// color.status.warning, color.text.primary, color.text.secondary).
//
// The overlay frame every phone dialog sits in (component-inventory
// "cmp / dialog-shell — added 2026-12-15"): the full-frame scrim and one
// centred card — `cardW = min(frameW − 32, 406)`, `cardX = (frameW − cardW) /
// 2`, `cardY = (frameH − cardH) / 2`; the master is a flex column with
// align-items center, justify-content center and 16 px padding on all four
// sides, the scrim an absolute child filling the frame. The scrim paints
// --color-overlay-scrim (style-guide §18: the only surface that may cover the
// screen is a dialog, and the screen behind it is the real screen, dimmed —
// never a grey placeholder).
//
// Light DOM, class `.sb-dialog-shell` on the host. The host IS the scrim: a
// fixed overlay out of the document flow, so opening or closing it never
// reflows the screen behind (NFR-27) — the fixed positioning is in
// DialogShell.css and the screen adds only its z-order.
//
// The card is not built here: the calling screen fills `cardSlot` with its
// card (`<sb-notice-dialog>` on 04 Workout, UI-14; a confirm dialog elsewhere)
// — the master's `card` child is the swapped nested instance. `render()`
// never clears the slot.
//
// Props:
//   dismiss-name   sb-action name the shell emits when the scrim itself is
//                  tapped (the platform "not now" path of style-guide §18;
//                  default `dismiss`). A tap inside the card never dismisses.

import "./DialogShell.css";
import { SbElement } from "../lib/element";

const DEFAULT_DISMISS_NAME = "dismiss";

export class DialogShell extends SbElement {
  static readonly observedAttributes = ["dismiss-name"];

  #dismissName = "";
  #card: HTMLDivElement | null = null;

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
  }

  get dismissName(): string {
    return this.#dismissName || DEFAULT_DISMISS_NAME;
  }

  set dismissName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#dismissName) return;
    this.#dismissName = next;
    if (next === "") this.removeAttribute("dismiss-name");
    else this.reflectString("dismiss-name", next);
    this.requestRender();
  }

  /**
   * The centred card region the calling screen fills with its dialog card
   * (the master's nested `card` instance). render() never clears it.
   */
  get cardSlot(): HTMLDivElement {
    return this.ensureCard();
  }

  protected render(): void {
    this.classList.add("sb-dialog-shell");
    this.ensureCard();
  }

  private ensureCard(): HTMLDivElement {
    if (this.#card !== null) return this.#card;
    const card = document.createElement("div");
    card.className = "sb-dialog-shell__card";
    this.replaceChildren(card);
    this.#card = card;
    return card;
  }

  private readonly onClick = (event: Event): void => {
    const card = this.#card;
    if (card === null) return;
    const target = event.target as Node | null;
    if (target === null) return;
    // Only a tap on the scrim itself — outside the card — dismisses.
    if (target !== this && card.contains(target)) return;
    this.emit("sb-action", { name: this.dismissName });
  };
}

if (!customElements.get("sb-dialog-shell")) {
  customElements.define("sb-dialog-shell", DialogShell);
}
