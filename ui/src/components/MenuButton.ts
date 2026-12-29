// cmp / menu -> MenuButton (contract: docs/design-system/component-contract.json;
// master 44 x 44, three dots, no text layer, token color.text.secondary;
// variant scope `default`).
//
// Light DOM, class `.sb-menu-button` on the host. The host is the button:
// role="button", tabindex 0, aria-label from the `label` prop (the master has
// no text layer, so the accessible name is the only copy). A pointer click,
// Enter and Space each emit one bubbling `sb-action` with `{ name: action }`.
// The dots are the three-dot affordance of style-guide §20 (`dot-1`, `dot-2`,
// `dot-3`); the ring comes from `--color-focus-ring` through the global
// :focus-visible rule.
//
// Props: label (string, the accessible name — defaults to the catalogue's
// "More actions"), action (string, default `menu`). The master carries the
// default state only; there is no disabled state in the contract.

import "./MenuButton.css";
import { t } from "../copy/strings";
import { SbElement, textProp } from "../lib/element";

const DEFAULT_ACTION = "menu";
const DOT_COUNT = 3;

export class MenuButton extends SbElement {
  static readonly observedAttributes = ["label", "action"];

  #label = "";
  #action = DEFAULT_ACTION;

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
    this.addEventListener("keydown", this.onKeydown);
  }

  get label(): string {
    return this.#label;
  }

  set label(value: string) {
    const next = textProp(value);
    if (next === this.#label) return;
    this.#label = next;
    this.reflectString("label", next);
    this.requestRender();
  }

  get action(): string {
    return this.#action;
  }

  set action(value: string) {
    const next = value && value.trim() !== "" ? value : DEFAULT_ACTION;
    if (next === this.#action) return;
    this.#action = next;
    this.reflectString("action", next);
    this.requestRender();
  }

  /** The accessible name: the label prop or the catalogue default. */
  get displayLabel(): string {
    return this.#label || t("components.menuButton.label");
  }

  protected render(): void {
    this.classList.add("sb-menu-button");
    this.setAttribute("role", "button");
    this.setAttribute("tabindex", "0");
    this.setAttribute("aria-label", this.displayLabel);

    if (this.querySelectorAll(".sb-menu-button__dot").length !== DOT_COUNT) {
      const dots: HTMLSpanElement[] = [];
      for (let index = 0; index < DOT_COUNT; index += 1) {
        const dot = document.createElement("span");
        dot.className = "sb-menu-button__dot";
        dot.setAttribute("aria-hidden", "true");
        dots.push(dot);
      }
      this.replaceChildren(...dots);
    }
  }

  private readonly onClick = (): void => {
    this.emit("sb-action", { name: this.#action });
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.repeat) return;
    if (event.key !== "Enter" && event.key !== " " && event.key !== "Spacebar") {
      return;
    }
    event.preventDefault();
    this.emit("sb-action", { name: this.#action });
  };
}

if (!customElements.get("sb-menu-button")) {
  customElements.define("sb-menu-button", MenuButton);
}
