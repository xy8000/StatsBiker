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
import { SbElement, type TextProps } from "./element";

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

  static override readonly textProps: TextProps = {
    title: t("components.errorDialog.title"),
    body: "",
    note: "",
    primaryLabel: t("components.errorDialog.primary"),
    /** The primary action's sb-action name; `""` falls back to `primary`. */
    primaryName: { initial: "", fallback: DEFAULT_PRIMARY_NAME, trimmed: true, reflect: "non-empty" },
    secondaryLabel: "",
    /** The secondary action's sb-action name; `""` falls back to `secondary`. */
    secondaryName: { initial: "", fallback: DEFAULT_SECONDARY_NAME, trimmed: true, reflect: "non-empty" },
    /** The scrim tap / Escape action name; `""` falls back to `dismiss`. */
    cancelName: { initial: "", fallback: DEFAULT_CANCEL_NAME, trimmed: true, reflect: "non-empty" }
  };

  declare body: string;
  declare cancelName: string;
  declare note: string;
  declare primaryLabel: string;
  declare primaryName: string;
  declare secondaryLabel: string;
  declare secondaryName: string;
  declare title: string;

  #parts: ErrorDialogParts | null = null;

  /** Escape emits the cancel action wherever the focus sits. */
  override connectedCallback(): void {
    super.connectedCallback();
    document.addEventListener("keydown", this.onKeydown);
  }

  disconnectedCallback(): void {
    document.removeEventListener("keydown", this.onKeydown);
  }

  protected render(): void {
    this.classList.add("sb-error-dialog");
    const parts = this.ensureParts();
    parts.shell.applyProps({ dismissName: this.cancelName });
    parts.form.applyProps({
      title: this.title,
      body: this.body,
      closable: false,
      primaryLabel: this.primaryLabel,
      primaryName: this.primaryName,
      secondaryLabel: this.secondaryLabel,
      secondaryName: this.secondaryName
    });
    const hasNote = this.note !== "";
    parts.note.hidden = !hasNote;
    parts.note.textContent = hasNote ? this.note : "";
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
