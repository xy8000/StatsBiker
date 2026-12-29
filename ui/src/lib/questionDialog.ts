// <sb-question-dialog> — the one reusable question dialog (Q48 = c, Q50 = c;
// operator note 2026-12-22: "this prompt and Q50's switch-on prompt use one
// reusable question dialog — one component, same wording structure, the same
// wherever the app asks such a question").
//
// Non-contract composition under `ui/src/lib/`: the contract DialogShell (the
// scrim and the centred card slot) around the contract DialogForm (title =
// the question, body = the consequence line, primary = the affirmative
// answer, secondary = the other answer). The card carries no close control
// (`closable: false`) — the two answers are its exits; a scrim tap or Escape
// emits the dismiss action, which the owner treats as "no answer" (nothing is
// written, the prompt's change does not happen).
//
// Props:
//   title          the question, e.g. `Upload the 3 earlier rides?`;
//   body           the consequence line; `""` hides it;
//   confirm-label  label of the affirmative action (primary, right);
//   confirm-name   its sb-action name (default `confirm`);
//   dismiss-label  label of the other answer (secondary, left);
//   dismiss-name   its sb-action name (default `dismiss`);
//   cancel-name    the scrim tap / Escape action name — the "no answer" exit
//                  (default: the dismiss name; a screen whose two answers both
//                  act, like Q50's switch-on prompt where `Keep local` turns
//                  the switch on and a scrim tap leaves it off, passes its
//                  own name here).
//
// The actions are DialogForm's own contract buttons, so their sb-action
// events bubble out of this host with the names above; the dialog sends
// nothing and owns no state — the owner attaches it while the question is
// open and detaches it on any answer.

import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { t } from "../copy/strings";
import { SbElement, textProp } from "./element";

const DEFAULT_CONFIRM_NAME = "confirm";
const DEFAULT_DISMISS_NAME = "dismiss";

interface QuestionDialogParts {
  readonly shell: DialogShell;
  readonly form: DialogForm;
}

export class QuestionDialog extends SbElement {
  static readonly observedAttributes = [
    "title",
    "body",
    "confirm-label",
    "confirm-name",
    "dismiss-label",
    "dismiss-name",
    "cancel-name"
  ];

  #title = t("components.questionDialog.title");
  #body = t("components.questionDialog.body");
  #confirmLabel = t("components.questionDialog.confirm");
  #confirmName = "";
  #dismissLabel = t("components.questionDialog.dismiss");
  #dismissName = "";
  #cancelName = "";
  #parts: QuestionDialogParts | null = null;

  /** Escape closes the question wherever the focus sits (the screen pattern). */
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

  get confirmLabel(): string {
    return this.#confirmLabel;
  }

  set confirmLabel(value: string) {
    const next = textProp(value);
    if (next === this.#confirmLabel) return;
    this.#confirmLabel = next;
    this.reflectString("confirm-label", next);
    this.requestRender();
  }

  /** The affirmative action's sb-action name; `""` falls back to `confirm`. */
  get confirmName(): string {
    return this.#confirmName || DEFAULT_CONFIRM_NAME;
  }

  set confirmName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#confirmName) return;
    this.#confirmName = next;
    if (next === "") this.removeAttribute("confirm-name");
    else this.reflectString("confirm-name", next);
    this.requestRender();
  }

  get dismissLabel(): string {
    return this.#dismissLabel;
  }

  set dismissLabel(value: string) {
    const next = textProp(value);
    if (next === this.#dismissLabel) return;
    this.#dismissLabel = next;
    this.reflectString("dismiss-label", next);
    this.requestRender();
  }

  /** The other answer's sb-action name; `""` falls back to `dismiss`. */
  get dismissName(): string {
    return this.#dismissName || DEFAULT_DISMISS_NAME;
  }

  set dismissName(value: string) {
    const next = value && value.trim() !== "" ? value : "";
    if (next === this.#dismissName) return;
    this.#dismissName = next;
    if (next === "") this.removeAttribute("dismiss-name");
    else this.reflectString("dismiss-name", next);
    this.requestRender();
  }

  /** The "no answer" exit's action name (scrim / Escape); defaults to dismiss. */
  get cancelName(): string {
    return this.#cancelName || this.dismissName;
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
    this.classList.add("sb-question-dialog");
    const parts = this.ensureParts();
    parts.shell.applyProps({ dismissName: this.cancelName });
    parts.form.applyProps({
      title: this.#title,
      body: this.#body,
      closable: false,
      primaryLabel: this.#confirmLabel,
      primaryName: this.confirmName,
      secondaryLabel: this.#dismissLabel,
      secondaryName: this.dismissName
    });
  }

  private ensureParts(): QuestionDialogParts {
    if (this.#parts !== null) return this.#parts;
    const shell = document.createElement("sb-dialog-shell") as DialogShell;
    shell.classList.add("sb-question-dialog__shell");
    const form = document.createElement("sb-dialog-form") as DialogForm;
    form.classList.add("sb-question-dialog__form");
    shell.cardSlot.append(form);
    this.replaceChildren(shell);
    this.#parts = { shell, form };
    return this.#parts;
  }

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    this.emit("sb-action", { name: this.cancelName });
  };
}

if (!customElements.get("sb-question-dialog")) {
  customElements.define("sb-question-dialog", QuestionDialog);
}
