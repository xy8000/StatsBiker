// SbButton — the one action-button behaviour behind the two button masters
// (cmp / button-primary -> ButtonPrimary, cmp / button-secondary ->
// ButtonSecondary; plan §3 order 04).
//
// The variant decides emphasis only (style-guide §8: "a screen names the
// variant and nothing else"): a subclass supplies its class name, its
// catalogue key for the master sample label and its default action name; the
// geometry lives in lib/button.css, the emphasis in each variant's CSS.
//
// Light DOM, the host itself is the button: role="button", tabindex 0 when
// enabled, aria-disabled="true" and tabindex -1 when disabled. A pointer
// click, Enter and Space each emit one bubbling `sb-action` with
// `{ name: action }`; a disabled button emits nothing.
//
// Props: label (string, defaults to the catalogue's master sample), disabled
// (boolean attribute), action (string, the name carried in sb-action).

import "./button.css";
import { t, type StringKey } from "../copy/strings";
import {
  SbElement,
  removeAttributeIfPresent,
  setAttributeIfChanged,
  setTextIfChanged,
  textProp
} from "./element";

export abstract class SbButton extends SbElement {
  static readonly observedAttributes = ["label", "disabled", "action"];
  static override readonly booleanAttributes = ["disabled"];

  /** Root class of the variant, e.g. `sb-button-primary`. */
  abstract readonly baseClass: string;
  /** Catalogue key of the master's sample label. */
  abstract readonly labelKey: StringKey;
  /** Name carried in `sb-action` when no `action` prop is set. */
  abstract readonly defaultActionName: string;

  #label = "";
  #disabled = false;
  #action = "";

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
    return this.#action || this.defaultActionName;
  }

  set action(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#action) return;
    this.#action = next;
    if (next === "") this.removeAttribute("action");
    else this.reflectString("action", next);
    this.requestRender();
  }

  /** The text actually rendered: the label prop or the catalogue default. */
  get displayLabel(): string {
    return this.#label || t(this.labelKey);
  }

  protected render(): void {
    if (!this.classList.contains("sb-button")) this.classList.add("sb-button");
    if (!this.classList.contains(this.baseClass)) this.classList.add(this.baseClass);
    setAttributeIfChanged(this, "role", "button");
    setAttributeIfChanged(this, "tabindex", this.#disabled ? "-1" : "0");
    if (this.#disabled) setAttributeIfChanged(this, "aria-disabled", "true");
    else removeAttributeIfPresent(this, "aria-disabled");

    const labelClass = `${this.baseClass}__label`;
    let label = this.querySelector<HTMLSpanElement>(`.${labelClass}`);
    if (!label) {
      label = document.createElement("span");
      label.className = labelClass;
      this.replaceChildren(label);
    }
    // Write-on-change: the poll re-renders the controls every 100 ms; the label
    // text node stays put unless the label really changed.
    setTextIfChanged(label, this.displayLabel);
  }

  private readonly onClick = (): void => {
    if (this.#disabled) return;
    this.emit("sb-action", { name: this.action });
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (this.#disabled || event.repeat) return;
    if (event.key !== "Enter" && event.key !== " " && event.key !== "Spacebar") {
      return;
    }
    event.preventDefault();
    this.emit("sb-action", { name: this.action });
  };
}
