// <sb-settings-card> — the one read-only card template of the Settings screen
// (v0.1.6; the card is a screen-level composite, not a Penpot contract master).
//
// Every Settings card has the same anatomy and the same box: a title heading,
// a large value with its unit, one caption line, an optional body slot (the
// five heart-rate bands of the zones card / the backup actions) and one action
// button of one style (`Edit`) that opens the dialog for that setting. The card
// itself is NOT interactive: no role, no tabindex, no click handler — the
// action button is the only control, and it emits its own bubbling
// `sb-action { name }` through the contract ButtonSecondary.
//
// Issue 497: the title is an `h3` in the body step 15/600 (line box 1.4667,
// color.text.primary) instead of a second SectionLabel overline — the sections
// of the hub carry the `h2` (SectionLabel), so the heading order reads
// `h1 Settings -> h2 section -> h3 card`. 15/600 is the same step as the pref
// rows' label, and the value keeps being the loudest line of the card.
//
// Props:
//   label         the card title (`h3`, 15/600; "" hides it).
//   value         the large value text ("" hides the value row).
//   unit          the unit beside the value ("" hides the unit).
//   caption       the one caption line under the value ("" hides it).
//   muted         boolean attribute: the value reads as the body step in
//                 color.text.secondary (the `Not set` state of Max heart rate).
//   action-label  the action button label ("" hides the button).
//   action-name   the sb-action name the action button carries.
//
// `bodySlot` is the master's extra-content region (DialogForm's bodySlot
// mechanism): render() never clears it, so the zones card projects its band
// list and the backup card its three actions there. Empty, the slot collapses
// out of the flex gap.

import { ButtonSecondary } from "../components/ButtonSecondary";
import { SbElement, textProp } from "../lib/element";

interface SettingsCardParts {
  label: HTMLHeadingElement;
  value: HTMLParagraphElement;
  number: HTMLSpanElement;
  unit: HTMLSpanElement;
  caption: HTMLParagraphElement;
  slot: HTMLDivElement;
  action: HTMLDivElement;
  button: ButtonSecondary;
}

export class SettingsCard extends SbElement {
  static readonly observedAttributes = [
    "label",
    "value",
    "unit",
    "caption",
    "muted",
    "action-label",
    "action-name"
  ];
  static override readonly booleanAttributes = ["muted"];

  #label = "";
  #value = "";
  #unit = "";
  #caption = "";
  #muted = false;
  #actionLabel = "";
  #actionName = "";
  #parts: SettingsCardParts | null = null;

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

  get value(): string {
    return this.#value;
  }

  set value(value: string) {
    const next = textProp(value);
    if (next === this.#value) return;
    this.#value = next;
    this.reflectString("value", next);
    this.requestRender();
  }

  get unit(): string {
    return this.#unit;
  }

  set unit(value: string) {
    const next = textProp(value);
    if (next === this.#unit) return;
    this.#unit = next;
    this.reflectString("unit", next);
    this.requestRender();
  }

  get caption(): string {
    return this.#caption;
  }

  set caption(value: string) {
    const next = textProp(value);
    if (next === this.#caption) return;
    this.#caption = next;
    this.reflectString("caption", next);
    this.requestRender();
  }

  get muted(): boolean {
    return this.#muted;
  }

  set muted(value: boolean) {
    const next = Boolean(value);
    if (next === this.#muted) return;
    this.#muted = next;
    this.reflectBoolean("muted", next);
    this.requestRender();
  }

  get actionLabel(): string {
    return this.#actionLabel;
  }

  set actionLabel(value: string) {
    const next = textProp(value);
    if (next === this.#actionLabel) return;
    this.#actionLabel = next;
    this.reflectString("action-label", next);
    this.requestRender();
  }

  get actionName(): string {
    return this.#actionName;
  }

  set actionName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#actionName) return;
    this.#actionName = next;
    if (next === "") this.removeAttribute("action-name");
    else this.reflectString("action-name", next);
    this.requestRender();
  }

  /** The extra-content region under the caption; render() never clears it. */
  get bodySlot(): HTMLDivElement {
    return this.ensureParts().slot;
  }

  /** The card's one action button (the screen restores focus to it). */
  get actionButton(): ButtonSecondary {
    return this.ensureParts().button;
  }

  protected render(): void {
    this.classList.add("sb-settings-card");
    const parts = this.ensureParts();

    const labelHidden = this.#label === "";
    parts.label.hidden = labelHidden;
    parts.label.textContent = labelHidden ? "" : this.#label;

    const valueHidden = this.#value === "";
    parts.value.hidden = valueHidden;
    parts.number.textContent = valueHidden ? "" : this.#value;
    parts.unit.textContent = this.#unit;
    parts.unit.hidden = this.#unit === "" || valueHidden;

    parts.caption.hidden = this.#caption === "";
    parts.caption.textContent = this.#caption;

    parts.action.hidden = this.#actionLabel === "";
    parts.button.applyProps({ label: this.#actionLabel, action: this.#actionName });
  }

  private ensureParts(): SettingsCardParts {
    if (this.#parts !== null) return this.#parts;

    const label = document.createElement("h3");
    label.className = "sb-settings-card__label";

    const value = document.createElement("p");
    value.className = "sb-settings-card__value";
    const number = document.createElement("span");
    number.className = "sb-settings-card__number";
    const unit = document.createElement("span");
    unit.className = "sb-settings-card__unit";
    value.append(number, unit);

    const caption = document.createElement("p");
    caption.className = "sb-settings-card__caption";

    const slot = document.createElement("div");
    slot.className = "sb-settings-card__slot";

    const action = document.createElement("div");
    action.className = "sb-settings-card__action";
    const button = document.createElement("sb-button-secondary") as ButtonSecondary;
    action.append(button);

    this.replaceChildren(label, value, caption, slot, action);
    this.#parts = { label, value, number, unit, caption, slot, action, button };
    return this.#parts;
  }
}

if (!customElements.get("sb-settings-card")) {
  customElements.define("sb-settings-card", SettingsCard);
}
