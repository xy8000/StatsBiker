// cmp / dialog — danger -> DialogDanger (contract: docs/design-system/
// component-contract.json; master 406 x 190: head/title 18/600, body/line
// 15/400, the 1 px danger rule, the action row split into the secondary
// (btn-1 Cancel) and the primary (btn-2); tokens color.accent.on-brand,
// color.bg.raised, color.status.danger, color.text.primary,
// color.text.secondary).
//
// Light DOM, class `.sb-dialog-danger` on the host — the card only. The scrim
// over the live screen belongs to the calling screen (or DialogShell); the
// screen behind a dialog is the real screen, never a placeholder
// (style-guide §18).
//
// Regions in fixed order (NFR-30): head (title), body line, the question slot
// (`bodySlot`, empty unless the calling screen fills it — Q48 = c, issue 417),
// the tone rule, the action row. No close control: the master's `Cancel` is the only exit
// (component-inventory "cmp / dialog — rebuilt 2026-12-13"). The actions
// reuse the contract action buttons, so hit-target floor and focus ring come
// from their own stylesheets; this component lays them out side by side
// (secondary left, primary right — the master's row-split).
//
// Props:
//   title            [head/title]   default the catalogue sample `Dialog title`.
//   body             [body/line]    default the catalogue sample; "" hides it.
//   primary-label    label of the primary action; "" hides it.
//   primary-name     sb-action name of the primary action (default `primary`).
//   secondary-label  label of the secondary action; default the catalogue
//                    sample `Cancel`; "" hides it (single-action row).
//   secondary-name   sb-action name of the secondary action (default `secondary`).
//
// Slot:
//   bodySlot         the question region under the body line: the calling
//                    screen appends its own row (the opt-in `Also delete in
//                    Intervals.icu` of a delete confirmation, Q48 = c). The
//                    master's body area grows with it; an empty slot renders
//                    nothing (`:empty`) and render() never clears the slot.
//
// The action buttons are contract components that emit their own bubbling
// `sb-action { name }`.

import "./DialogDanger.css";
import "./ButtonPrimary";
import "./ButtonSecondary";
import { ButtonPrimary } from "./ButtonPrimary";
import { ButtonSecondary } from "./ButtonSecondary";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";

const DEFAULT_PRIMARY_NAME = "primary";
const DEFAULT_SECONDARY_NAME = "secondary";

let titleSequence = 0;

interface DialogDangerParts {
  head: HTMLDivElement;
  title: HTMLHeadingElement;
  body: HTMLParagraphElement;
  slot: HTMLDivElement;
  rule: HTMLDivElement;
  actions: HTMLDivElement;
  secondary: ButtonSecondary;
  primary: ButtonPrimary;
}

export class DialogDanger extends SbElement {
  static observedAttributes = [
    "title",
    "body",
    "primary-label",
    "primary-name",
    "secondary-label",
    "secondary-name"
  ];

  #title = t("components.dialogDanger.title");
  #body = t("components.dialogDanger.body");
  #primaryLabel = t("components.dialogDanger.primary");
  #primaryName = "";
  #secondaryLabel = t("components.dialogDanger.secondary");
  #secondaryName = "";
  #titleId = `sb-dialog-danger-title-${++titleSequence}`;
  #parts: DialogDangerParts | null = null;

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

  /**
   * The question slot under the body line (Q48 = c, issue 417): the calling
   * screen appends its own opt-in row (`Also delete in Intervals.icu`). An
   * empty slot renders nothing (`:empty` in DialogDanger.css) and render()
   * never clears it.
   */
  get bodySlot(): HTMLDivElement {
    return this.ensureParts().slot;
  }

  protected render(): void {
    this.classList.add("sb-dialog-danger");
    this.setAttribute("role", "dialog");
    this.setAttribute("aria-modal", "true");
    this.setAttribute("aria-labelledby", this.#titleId);
    const parts = this.ensureParts();

    parts.title.id = this.#titleId;
    parts.title.textContent = this.#title;
    parts.title.hidden = this.#title === "";

    parts.body.hidden = this.#body === "";
    parts.body.textContent = this.#body === "" ? "" : this.#body;

    const hasPrimary = this.#primaryLabel !== "";
    const hasSecondary = this.hasSecondary;
    parts.primary.hidden = !hasPrimary;
    parts.primary.applyProps({ label: this.#primaryLabel, action: this.primaryName });
    parts.secondary.hidden = !hasSecondary;
    parts.secondary.applyProps({ label: this.#secondaryLabel, action: this.secondaryName });
    const hasActions = hasPrimary || hasSecondary;
    parts.rule.hidden = !hasActions;
    parts.actions.hidden = !hasActions;
  }

  private ensureParts(): DialogDangerParts {
    if (this.#parts !== null) return this.#parts;

    const head = document.createElement("div");
    head.className = "sb-dialog-danger__head";

    const title = document.createElement("h2");
    title.className = "sb-dialog-danger__title";
    head.append(title);

    const body = document.createElement("p");
    body.className = "sb-dialog-danger__body";

    const slot = document.createElement("div");
    slot.className = "sb-dialog-danger__slot";

    const rule = document.createElement("div");
    rule.className = "sb-dialog-danger__rule";

    const actions = document.createElement("div");
    actions.className = "sb-dialog-danger__actions";

    const secondary = document.createElement("sb-button-secondary") as ButtonSecondary;
    secondary.classList.add("sb-dialog-danger__secondary");
    const primary = document.createElement("sb-button-primary") as ButtonPrimary;
    primary.classList.add("sb-dialog-danger__primary");

    actions.append(secondary, primary);

    this.replaceChildren(head, body, slot, rule, actions);
    this.#parts = { head, title, body, slot, rule, actions, secondary, primary };
    return this.#parts;
  }
}

if (!customElements.get("sb-dialog-danger")) {
  customElements.define("sb-dialog-danger", DialogDanger);
}
