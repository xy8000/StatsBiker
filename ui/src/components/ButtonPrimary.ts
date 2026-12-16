// cmp / button-primary -> ButtonPrimary (contract: docs/design-system/
// component-contract.json; master 200 x 40, overridable label 13/600, tokens
// color.accent.brand + color.accent.on-brand; variant scope `default`).
//
// Light DOM, class `.sb-button-primary` on the host. The host itself is the
// button: role="button", tabindex 0 when enabled, aria-disabled="true" and
// tabindex -1 when disabled. A pointer click, Enter and Space each emit one
// bubbling `sb-action` with `{ name: action }`; a disabled button emits
// nothing. Action emphasis resolves from --action-primary-* only (style-guide
// §8); the disabled state from --action-disabled-* — see ButtonPrimary.css.
//
// Props: label (string, defaults to the catalogue's master sample), disabled
// (boolean attribute), action (string, the name carried in sb-action).

import "./ButtonPrimary.css";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";

const DEFAULT_ACTION = "primary";

export class ButtonPrimary extends SbElement {
  static observedAttributes = ["label", "disabled", "action"];
  static booleanAttributes = ["disabled"];

  #label = "";
  #disabled = false;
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
    const next = value ?? "";
    if (next === this.#label) return;
    this.#label = next;
    this.reflectString("label", next);
    this.requestRender();
  }

  get disabled(): boolean {
    return this.#disabled;
  }

  set disabled(value: boolean) {
    const next = Boolean(value);
    if (next === this.#disabled) return;
    this.#disabled = next;
    this.reflectBoolean("disabled", next);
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

  /** The text actually rendered: the label prop or the catalogue default. */
  get displayLabel(): string {
    return this.#label || t("components.buttonPrimary.label");
  }

  protected render(): void {
    this.classList.add("sb-button-primary");
    this.setAttribute("role", "button");
    this.setAttribute("tabindex", this.#disabled ? "-1" : "0");
    if (this.#disabled) this.setAttribute("aria-disabled", "true");
    else this.removeAttribute("aria-disabled");

    let label = this.querySelector<HTMLSpanElement>(".sb-button-primary__label");
    if (!label) {
      label = document.createElement("span");
      label.className = "sb-button-primary__label";
      this.replaceChildren(label);
    }
    label.textContent = this.displayLabel;
  }

  private readonly onClick = (): void => {
    if (this.#disabled) return;
    this.emit("sb-action", { name: this.#action });
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (this.#disabled || event.repeat) return;
    if (event.key !== "Enter" && event.key !== " " && event.key !== "Spacebar") {
      return;
    }
    event.preventDefault();
    this.emit("sb-action", { name: this.#action });
  };
}

if (!customElements.get("sb-button-primary")) {
  customElements.define("sb-button-primary", ButtonPrimary);
}
