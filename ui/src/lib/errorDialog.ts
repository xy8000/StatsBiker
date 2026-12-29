// <sb-error-dialog> — the one shared error dialog (F3, device report 2026-12-28;
// DEV-01, PLT-19, PLT-25, style-guide §18).
//
// Non-contract composition under `ui/src/lib/` (the `questionDialog` /
// `conflictSheet` pattern — no Copy, one component for every screen that has
// to name a failure): the contract DialogShell (the scrim over the real screen
// and the centred card slot) around the contract DialogForm (title = what
// failed, body = the reason in athlete language, the optional second note
// line, the at-most-two actions). The card carries no close control
// (`closable: false`) — the offered actions are the exits; a scrim tap or
// Escape emits the cancel action, which the owner answers like any other.
//
// Recorded deviation from style-guide §18: the guide draws a severity icon
// plus label above the title; the app's dialog contract (DialogForm) carries
// no icon slot (the same deviation as the question dialog), so severity is
// carried by the title alone (`Pairing failed`, `Connection failed`).
//
// Props:
//   title           the dialog title, e.g. `Pairing failed`;
//   body            the reason sentence; `""` hides it;
//   note            an optional second line under the reason (the chest-strap
//                   secure-connection hint); `""` hides it;
//   primary-label   label of the primary action (right); `""` hides it;
//   primary-name    its sb-action name (default `primary`);
//   secondary-label label of the secondary action (left); `""` hides it;
//   secondary-name  its sb-action name (default `secondary`);
//   cancel-name     scrim tap / Escape action name (default `dismiss`).
//
// The actions are DialogForm's own contract buttons, so their sb-action
// events bubble out of this host with the names above; the dialog sends
// nothing and owns no state — the owner attaches it while the failure shows
// and detaches it on any action.

import "./errorDialog.css";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { t } from "../copy/strings";
import { SbElement, textProp } from "./element";

const DEFAULT_PRIMARY_NAME = "primary";
const DEFAULT_SECONDARY_NAME = "secondary";
const DEFAULT_CANCEL_NAME = "dismiss";

interface ErrorDialogParts {
  readonly shell: DialogShell;
  readonly form: DialogForm;
  readonly note: HTMLParagraphElement;
}

export class ErrorDialog extends SbElement {
  static readonly observedAttributes = [
    "title",
    "body",
    "note",
    "primary-label",
    "primary-name",
    "secondary-label",
    "secondary-name",
    "cancel-name"
  ];

  #title = t("components.errorDialog.title");
  #body = "";
  #note = "";
  #primaryLabel = t("components.errorDialog.primary");
  #primaryName = "";
  #secondaryLabel = "";
  #secondaryName = "";
  #cancelName = "";
  #parts: ErrorDialogParts | null = null;

  /** Escape emits the cancel action wherever the focus sits. */
  override connectedCallback(): void {
    super.connectedCallback();
    document.addEventListener("keydown", this.onKeydown);
  }

  disconnectedCallback(): void {
    document.removeEventListener("keydown", this.onKeydown);
  }

  get title(): string {
    return this.#title;
  }

  set title(value: string) {
    const next = textProp(value);
    if (next === this.#title) return;
    this.#title = next;
    this.reflectString("title", next);
    this.requestRender();
  }

  get body(): string {
    return this.#body;
  }

  set body(value: string) {
    const next = textProp(value);
    if (next === this.#body) return;
    this.#body = next;
    this.reflectString("body", next);
    this.requestRender();
  }

  get note(): string {
    return this.#note;
  }

  set note(value: string) {
    const next = textProp(value);
    if (next === this.#note) return;
    this.#note = next;
    this.reflectString("note", next);
    this.requestRender();
  }

  get primaryLabel(): string {
    return this.#primaryLabel;
  }

  set primaryLabel(value: string) {
    const next = textProp(value);
    if (next === this.#primaryLabel) return;
    this.#primaryLabel = next;
    this.reflectString("primary-label", next);
    this.requestRender();
  }

  /** The primary action's sb-action name; `""` falls back to `primary`. */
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
    const next = textProp(value);
    if (next === this.#secondaryLabel) return;
    this.#secondaryLabel = next;
    this.reflectString("secondary-label", next);
    this.requestRender();
  }

  /** The secondary action's sb-action name; `""` falls back to `secondary`. */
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

  /** The scrim tap / Escape action name; `""` falls back to `dismiss`. */
  get cancelName(): string {
    return this.#cancelName || DEFAULT_CANCEL_NAME;
  }

  set cancelName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#cancelName) return;
    this.#cancelName = next;
    if (next === "") this.removeAttribute("cancel-name");
    else this.reflectString("cancel-name", next);
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-error-dialog");
    const parts = this.ensureParts();
    parts.shell.applyProps({ dismissName: this.cancelName });
    parts.form.applyProps({
      title: this.#title,
      body: this.#body,
      closable: false,
      primaryLabel: this.#primaryLabel,
      primaryName: this.primaryName,
      secondaryLabel: this.#secondaryLabel,
      secondaryName: this.secondaryName
    });
    const hasNote = this.#note !== "";
    parts.note.hidden = !hasNote;
    parts.note.textContent = hasNote ? this.#note : "";
  }

  private ensureParts(): ErrorDialogParts {
    if (this.#parts !== null) return this.#parts;
    const shell = document.createElement("sb-dialog-shell") as DialogShell;
    shell.classList.add("sb-error-dialog__shell");
    const form = document.createElement("sb-dialog-form") as DialogForm;
    form.classList.add("sb-error-dialog__form");
    const note = document.createElement("p");
    note.className = "sb-error-dialog__note";
    note.hidden = true;
    form.bodySlot.append(note);
    shell.cardSlot.append(form);
    this.replaceChildren(shell);
    this.#parts = { shell, form, note };
    return this.#parts;
  }

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    this.emit("sb-action", { name: this.cancelName });
  };
}

if (!customElements.get("sb-error-dialog")) {
  customElements.define("sb-error-dialog", ErrorDialog);
}
