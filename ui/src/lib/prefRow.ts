// Shared base of the two Settings pref-row masters (cmp / pref-row-phone and
// cmp / pref-row-wide; contract docs/design-system/component-contract.json).
// Label, value and the `action` prop behave identically on both; each subclass
// owns its box, its stylesheet and (on the phone) the chevron glyph.
//
// Props (the masters' layer names in brackets):
//   label   [label]  15/600 in color.text.primary; "" hides the label slot.
//   value   [value]  13/400 in color.text.secondary at the row end; "" hides
//                    the value column.
//   action            sb-action name. Set => the row is a button
//                    (role="button", tabindex 0; click, Enter and Space emit
//                    one bubbling `sb-action` `{ name: action }`) like the
//                    contract ListTile row. Unset (the default) => an inert
//                    row.
//
// The row is the control on the Settings hub (issue 497): no extra button and
// no caption inside the row. [hidden] is honoured explicitly by the
// stylesheets.

import { t, type StringKey } from "../copy/strings";
import { SbElement, type TextProps } from "./element";

export interface PrefRowSlots {
  label: HTMLSpanElement;
  value: HTMLSpanElement;
  /** The phone's chevron (`›`, 16/400); null on the wide master (hidden). */
  chevron: HTMLSpanElement | null;
  /** The full-width 1 px color.border.subtle divider (cmp master). */
  rule: HTMLDivElement;
}

export abstract class PrefRowBase extends SbElement {
  static readonly observedAttributes = ["label", "value", "action"];

  static override readonly textProps: TextProps = {
    label: "",
    value: "",
    action: { initial: "", reflect: "non-empty" }
  };

  declare action: string;
  declare label: string;
  declare value: string;

  #slots: PrefRowSlots | null = null;

  protected constructor(sample: { label: StringKey; value: StringKey }) {
    super();
    this.initText("label", t(sample.label));
    this.initText("value", t(sample.value));
    this.addEventListener("click", this.onClick);
    this.addEventListener("keydown", this.onKeydown);
  }

  /** The class the host carries (`.sb-pref-row-phone` / `.sb-pref-row-wide`). */
  protected abstract hostClass(): string;

  /** Build the light-DOM regions once; render() never re-creates them. */
  protected abstract buildSlots(): PrefRowSlots;

  /** True when the row carries an action and is therefore a button. */
  get activatable(): boolean {
    return this.action !== "";
  }

  protected render(): void {
    this.classList.add(this.hostClass());
    const slots = this.ensureSlots();

    this.writeSlots(slots, { label: this.label, value: this.value });

    if (this.activatable) {
      this.setAttribute("role", "button");
      this.setAttribute("tabindex", "0");
    } else {
      this.removeAttribute("role");
      this.removeAttribute("tabindex");
    }
  }

  private ensureSlots(): PrefRowSlots {
    if (this.#slots !== null) return this.#slots;
    this.#slots = this.buildSlots();
    return this.#slots;
  }

  private readonly onClick = (): void => {
    if (!this.activatable) return;
    this.emit("sb-action", { name: this.action });
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (!this.activatable || event.repeat) return;
    if (event.key !== "Enter" && event.key !== " " && event.key !== "Spacebar") return;
    event.preventDefault();
    this.emit("sb-action", { name: this.action });
  };
}

/** The full-width 1 px divider element of both masters. */
export function makeRule(className: string): HTMLDivElement {
  const rule = document.createElement("div");
  rule.className = className;
  rule.setAttribute("aria-hidden", "true");
  return rule;
}
