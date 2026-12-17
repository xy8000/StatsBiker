// cmp / dialog — form -> DialogForm (contract: docs/design-system/
// component-contract.json; master 406 x 274: head/title 18/600, head/close
// 12/600, a body slot and the action row(s); tokens color.accent.brand,
// color.accent.on-brand, color.bg.raised, color.bg.surface,
// color.border.strong, color.border.subtle, color.text.disabled,
// color.text.primary, color.text.secondary).
//
// Light DOM, class `.sb-dialog-form` on the host — the card only. The scrim
// over the live screen belongs to the calling screen (or DialogShell, UI-14);
// the screen behind a dialog is the real screen, never a placeholder
// (style-guide §18).
//
// Regions in fixed order (NFR-30): head (title, optional close control),
// body line, action row. The actions reuse the contract action buttons, so
// emphasis, hit-target floor and focus ring come from their own stylesheets;
// this component only lays them out side by side (secondary left, primary
// right — the master's row-split) or as one full-width primary (row-single).
//
// Props:
//   title            [head/title]   default the catalogue sample `Dialog title`.
//   body             [body]         default the catalogue sample; "" hides it.
//   closable         show the [head/close] control (default true — the master
//                    ships it visible; the WKT-13 library-error dialog has no
//                    close control).
//   close-label      accessible name of the close control (default `Close`).
//   close-name       sb-action name of the close control (default `close`).
//   primary-label    label of the primary action; "" hides it.
//   primary-name     sb-action name of the primary action (default `primary`).
//   primary-disabled the primary action renders disabled and emits nothing
//                    (the DSN-14 `Resuming in 3` slot, UI-13).
//   secondary-label  label of the secondary action; default the catalogue
//                    sample `Cancel`; "" hides it (row-single).
//   secondary-name   sb-action name of the secondary action (default `secondary`).
//
// The action buttons are contract components that emit their own bubbling
// `sb-action { name }`; the close control is a native <button> and this
// component emits `sb-action { name: closeName }` for it.
//
// The master's body slot (`bodySlot`) is the region under the text body line
// the calling screen fills with its own board — the DSN-14 paused card's
// frozen ELAPSED figure and lead-in track (UI-13); it is not part of the
// string props and render() never clears it.

import "./DialogForm.css";
import "./ButtonPrimary";
import "./ButtonSecondary";
import { ButtonPrimary } from "./ButtonPrimary";
import { ButtonSecondary } from "./ButtonSecondary";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";

const DEFAULT_PRIMARY_NAME = "primary";
const DEFAULT_SECONDARY_NAME = "secondary";
const DEFAULT_CLOSE_NAME = "close";

let titleSequence = 0;

interface DialogFormParts {
  head: HTMLDivElement;
  title: HTMLHeadingElement;
  close: HTMLButtonElement;
  closeGlyph: HTMLSpanElement;
  body: HTMLParagraphElement;
  slot: HTMLDivElement;
  actions: HTMLDivElement;
  secondary: ButtonSecondary;
  primary: ButtonPrimary;
}

export class DialogForm extends SbElement {
  static observedAttributes = [
    "title",
    "body",
    "closable",
    "close-label",
    "close-name",
    "primary-label",
    "primary-name",
    "primary-disabled",
    "secondary-label",
    "secondary-name"
  ];
  static override booleanAttributes = ["closable", "primary-disabled"];

  #title = t("components.dialogForm.title");
  #body = t("components.dialogForm.body");
  #closable = true;
  #closeLabel = t("components.dialogForm.closeLabel");
  #closeName = "";
  #primaryLabel = t("components.dialogForm.primary");
  #primaryName = "";
  #primaryDisabled = false;
  #secondaryLabel = t("components.dialogForm.secondary");
  #secondaryName = "";
  #titleId = `sb-dialog-form-title-${++titleSequence}`;
  #parts: DialogFormParts | null = null;

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
  }

  get title(): string {
    return this.#title;
  }

  set title(value: string) {
    const next = value ?? "";
    if (next === this.#title) return;
    this.#title = next;
    this.reflectString("title", next);
    this.requestRender();
  }

  get body(): string {
    return this.#body;
  }

  set body(value: string) {
    const next = value ?? "";
    if (next === this.#body) return;
    this.#body = next;
    this.reflectString("body", next);
    this.requestRender();
  }

  get closable(): boolean {
    return this.#closable;
  }

  set closable(value: boolean) {
    const next = Boolean(value);
    if (next === this.#closable) return;
    this.#closable = next;
    this.reflectBoolean("closable", next);
    this.requestRender();
  }

  get closeLabel(): string {
    return this.#closeLabel;
  }

  set closeLabel(value: string) {
    const next = value ?? "";
    if (next === this.#closeLabel) return;
    this.#closeLabel = next;
    this.reflectString("close-label", next);
    this.requestRender();
  }

  get closeName(): string {
    return this.#closeName || DEFAULT_CLOSE_NAME;
  }

  set closeName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#closeName) return;
    this.#closeName = next;
    if (next === "") this.removeAttribute("close-name");
    else this.reflectString("close-name", next);
    this.requestRender();
  }

  get primaryLabel(): string {
    return this.#primaryLabel;
  }

  set primaryLabel(value: string) {
    const next = value ?? "";
    if (next === this.#primaryLabel) return;
    this.#primaryLabel = next;
    this.reflectString("primary-label", next);
    this.requestRender();
  }

  get primaryName(): string {
    return this.#primaryName || DEFAULT_PRIMARY_NAME;
  }

  set primaryName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#primaryName) return;
    this.#primaryName = next;
    if (next === "") this.removeAttribute("primary-name");
    else this.reflectString("primary-name", next);
    this.requestRender();
  }

  /** The primary action rendered disabled (the DSN-14 `Resuming in 3` slot). */
  get primaryDisabled(): boolean {
    return this.#primaryDisabled;
  }

  set primaryDisabled(value: boolean) {
    const next = Boolean(value);
    if (next === this.#primaryDisabled) return;
    this.#primaryDisabled = next;
    this.reflectBoolean("primary-disabled", next);
    this.requestRender();
  }

  /**
   * The master's body slot: a region under the text body line the calling
   * screen fills with its own board (DSN-14's frozen ELAPSED figure and
   * lead-in track; the body-slot mechanism of component-inventory). render()
   * never clears it.
   */
  get bodySlot(): HTMLDivElement {
    return this.ensureParts().slot;
  }

  get secondaryLabel(): string {
    return this.#secondaryLabel;
  }

  set secondaryLabel(value: string) {
    const next = value ?? "";
    if (next === this.#secondaryLabel) return;
    this.#secondaryLabel = next;
    this.reflectString("secondary-label", next);
    this.requestRender();
  }

  get secondaryName(): string {
    return this.#secondaryName || DEFAULT_SECONDARY_NAME;
  }

  set secondaryName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#secondaryName) return;
    this.#secondaryName = next;
    if (next === "") this.removeAttribute("secondary-name");
    else this.reflectString("secondary-name", next);
    this.requestRender();
  }

  /** True when a secondary action is rendered beside the primary (row-split). */
  get hasSecondary(): boolean {
    return this.#secondaryLabel !== "";
  }

  protected render(): void {
    this.classList.add("sb-dialog-form");
    this.setAttribute("role", "dialog");
    this.setAttribute("aria-modal", "true");
    this.setAttribute("aria-labelledby", this.#titleId);
    const parts = this.ensureParts();

    parts.title.id = this.#titleId;
    parts.title.textContent = this.#title;
    parts.title.hidden = this.#title === "";

    parts.close.hidden = !this.#closable;
    parts.close.setAttribute("aria-label", this.#closeLabel);
    parts.closeGlyph.textContent = t("components.dialogForm.closeGlyph");

    parts.body.hidden = this.#body === "";
    parts.body.textContent = this.#body === "" ? "" : this.#body;

    const hasPrimary = this.#primaryLabel !== "";
    const hasSecondary = this.hasSecondary;
    parts.primary.hidden = !hasPrimary;
    parts.primary.applyProps({
      label: this.#primaryLabel,
      action: this.primaryName,
      disabled: this.#primaryDisabled
    });
    parts.secondary.hidden = !hasSecondary;
    parts.secondary.applyProps({ label: this.#secondaryLabel, action: this.secondaryName });
    parts.actions.hidden = !hasPrimary && !hasSecondary;
  }

  private ensureParts(): DialogFormParts {
    if (this.#parts !== null) return this.#parts;

    const head = document.createElement("div");
    head.className = "sb-dialog-form__head";

    const title = document.createElement("h2");
    title.className = "sb-dialog-form__title";

    const close = document.createElement("button");
    close.type = "button";
    close.className = "sb-dialog-form__close";
    const closeGlyph = document.createElement("span");
    closeGlyph.className = "sb-dialog-form__close-glyph";
    closeGlyph.setAttribute("aria-hidden", "true");
    close.append(closeGlyph);

    head.append(title, close);

    const body = document.createElement("p");
    body.className = "sb-dialog-form__body";

    const slot = document.createElement("div");
    slot.className = "sb-dialog-form__slot";

    const actions = document.createElement("div");
    actions.className = "sb-dialog-form__actions";

    const secondary = document.createElement("sb-button-secondary") as ButtonSecondary;
    secondary.classList.add("sb-dialog-form__secondary");
    const primary = document.createElement("sb-button-primary") as ButtonPrimary;
    primary.classList.add("sb-dialog-form__primary");

    actions.append(secondary, primary);

    this.replaceChildren(head, body, slot, actions);
    this.#parts = { head, title, close, closeGlyph, body, slot, actions, secondary, primary };
    return this.#parts;
  }

  private readonly onClick = (event: Event): void => {
    const parts = this.#parts;
    if (parts === null) return;
    const target = event.target as Node | null;
    if (target === null) return;
    if (parts.close.contains(target)) {
      if (!this.#closable) return;
      this.emit("sb-action", { name: this.closeName });
    }
  };
}

if (!customElements.get("sb-dialog-form")) {
  customElements.define("sb-dialog-form", DialogForm);
}
