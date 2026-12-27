// <sb-settings-card> — the one read-only card template of the Settings screen
// (v0.1.6; the card is a screen-level composite, not a Penpot contract master).
//
// Every Settings card has the same anatomy and the same box: a SectionLabel
// overline, a large value with its unit, one caption line, an optional body
// slot (the five heart-rate bands of the zones card) and one action button of
// one style (`Edit` / `Change…`) that opens the dialog for that setting. The
// card itself is NOT interactive: no role, no tabindex, no click handler — the
// action button is the only control, and it emits its own bubbling
// `sb-action { name }` through the contract ButtonSecondary.
//
// Props:
//   label         the SectionLabel overline ("" hides it).
//   value         the large value text ("" hides the value row).
//   unit          the unit beside the value ("" hides the unit).
//   caption       the one caption line under the value ("" hides it).
//   muted         boolean attribute: the value reads as the body step in
//                 color.text.secondary (the `Not set` state of Max heart rate).
//   action-label  the action button label ("" hides the button).
//   action-name   the sb-action name the action button carries.
//   credential-state  the credential word the Sync card (v0.4, issue 344) carries
//                 over from the Sync screen (`saved` / `none` / `rejected`); it
//                 goes on the value row as `data-credential-state` (the same
//                 attribute Sync.ts writes) so the DOM tests read the state
//                 without text search; "" drops it.
//   lines         the Sync card's per-destination lines (issue 456): one
//                 `{ destination, text }` entry per provider, rendered as one
//                 `.sb-settings-card__line` span in the value row, each with
//                 `data-destination`. Non-empty, the lines replace the single
//                 value text and print stacked in the body step (the same step
//                 the muted value reads); single-value cards leave it empty.
//
// `bodySlot` is the master's extra-content region (DialogForm's bodySlot
// mechanism): render() never clears it, so the zones card projects its band
// list there. Empty, the slot collapses out of the flex gap.

import "../components/ButtonSecondary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { SectionLabel } from "../components/SectionLabel";
import { SbElement } from "../lib/element";

/** One line of the card's value area (`Intervals.icu · ••••`, issue 456). */
export interface SettingsCardLine {
  /** The provider word the line belongs to (`intervals` / `strava` / `garmin`), carried as `data-destination`. */
  destination: string;
  /** The line's text, in the Sync screen's own words. */
  text: string;
}

interface SettingsCardParts {
  label: SectionLabel;
  value: HTMLParagraphElement;
  number: HTMLSpanElement;
  unit: HTMLSpanElement;
  lines: HTMLSpanElement[];
  caption: HTMLParagraphElement;
  slot: HTMLDivElement;
  action: HTMLDivElement;
  button: ButtonSecondary;
}

export class SettingsCard extends SbElement {
  static observedAttributes = [
    "label",
    "value",
    "unit",
    "caption",
    "muted",
    "action-label",
    "action-name",
    "credential-state"
  ];
  static override booleanAttributes = ["muted"];

  #label = "";
  #value = "";
  #unit = "";
  #caption = "";
  #muted = false;
  #actionLabel = "";
  #actionName = "";
  #credentialState = "";
  #lines: SettingsCardLine[] = [];
  #parts: SettingsCardParts | null = null;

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

  get value(): string {
    return this.#value;
  }

  set value(value: string) {
    const next = value ?? "";
    if (next === this.#value) return;
    this.#value = next;
    this.reflectString("value", next);
    this.requestRender();
  }

  get unit(): string {
    return this.#unit;
  }

  set unit(value: string) {
    const next = value ?? "";
    if (next === this.#unit) return;
    this.#unit = next;
    this.reflectString("unit", next);
    this.requestRender();
  }

  get caption(): string {
    return this.#caption;
  }

  set caption(value: string) {
    const next = value ?? "";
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
    const next = value ?? "";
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

  /** The credential state word carried on the value row (`data-credential-state`), or "". */
  get credentialState(): string {
    return this.#credentialState;
  }

  set credentialState(value: string) {
    const next = value ?? "";
    if (next === this.#credentialState) return;
    this.#credentialState = next;
    if (next === "") this.removeAttribute("credential-state");
    else this.reflectString("credential-state", next);
    this.requestRender();
  }

  /** The per-destination lines of the value area (issue 456); empty on single-value cards. */
  get lines(): readonly SettingsCardLine[] {
    return this.#lines;
  }

  set lines(value: readonly SettingsCardLine[]) {
    const next = value.map((line) => ({ destination: line.destination, text: line.text }));
    const same =
      next.length === this.#lines.length &&
      next.every((line, index) => {
        const current = this.#lines[index] as SettingsCardLine;
        return current.text === line.text && current.destination === line.destination;
      });
    if (same) return;
    this.#lines = next;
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
    parts.label.hidden = this.#label === "";
    parts.label.applyProps({ label: this.#label });

    const hasLines = this.#lines.length > 0;
    parts.value.hidden = this.#value === "" && !hasLines;
    parts.value.classList.toggle("sb-settings-card__value--lines", hasLines);
    parts.number.textContent = hasLines ? "" : this.#value;
    parts.number.hidden = hasLines;
    parts.unit.textContent = this.#unit;
    parts.unit.hidden = this.#unit === "" || hasLines;
    this.renderLines(parts);
    if (this.#credentialState === "") parts.value.removeAttribute("data-credential-state");
    else parts.value.setAttribute("data-credential-state", this.#credentialState);

    parts.caption.hidden = this.#caption === "";
    parts.caption.textContent = this.#caption;

    parts.action.hidden = this.#actionLabel === "";
    parts.button.applyProps({ label: this.#actionLabel, action: this.#actionName });
  }

  /** One span per line inside the value row, each carrying its `data-destination`. */
  private renderLines(parts: SettingsCardParts): void {
    while (parts.lines.length > this.#lines.length) parts.lines.pop()?.remove();
    while (parts.lines.length < this.#lines.length) {
      const line = document.createElement("span");
      line.className = "sb-settings-card__line";
      parts.value.append(line);
      parts.lines.push(line);
    }
    this.#lines.forEach((entry, index) => {
      const node = parts.lines[index] as HTMLSpanElement;
      node.textContent = entry.text;
      node.setAttribute("data-destination", entry.destination);
    });
  }

  private ensureParts(): SettingsCardParts {
    if (this.#parts !== null) return this.#parts;

    const label = document.createElement("sb-section-label") as SectionLabel;
    label.classList.add("sb-settings-card__label");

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
    this.#parts = { label, value, number, unit, lines: [], caption, slot, action, button };
    return this.#parts;
  }
}

if (!customElements.get("sb-settings-card")) {
  customElements.define("sb-settings-card", SettingsCard);
}
