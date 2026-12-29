// <sb-conflict-sheet> — the conflict sheet of the Sync screen (UI-40, v0.4
// implementation plan order 23; SYNC-05, `DSN-07 · Conflict — phone`, wide as
// the same dialog).
//
// Non-contract composition under `ui/src/lib/` (the question / credential
// dialog pattern): the contract DialogShell (scrim + centred card) around the
// contract DialogForm (title, body slot, the two-action row). The sheet is the
// card only — the calling screen attaches it while open and detaches it on any
// answer. It sends nothing and owns no state beyond the conflict record it is
// fed (`setConflict(dto)`):
//
//   - the reason line (`remoteEdited` / `remoteMissing`);
//   - the differing `fields`, every row (`field`, local value, remote value)
//     under the two column captions `On this device` / `At Intervals.icu`
//     (the master prints `FTP 285 W on this device vs 292 W at
//     Intervals.icu`); `remoteMissing` carries no fields and states that only
//     a repair uploads the ride again;
//   - the audit-log consequence line: the chosen action is written to the
//     audit log as a `manual` row (SYNC-07);
//   - `Keep local` (primary) / `Keep remote` (secondary) in the DialogForm
//     action row and the quiet full-width `Detach` action above it (the
//     master's `action-detach` line), each an sb-action of its own:
//     `CONFLICT_ACTIONS.keepLocal` / `keepRemote` / `detach`. The screen maps
//     them to the `resolve_conflict` literals `keepLocal`,
//     `keepRemoteMetadata` and `detach`;
//   - the close control, the scrim tap and Escape emit
//     `CONFLICT_ACTIONS.close`.
//
// Props:
//   busy     disables the three choices and `Detach` while the resolve runs;
//   failure  the refusal line under the actions (`""` hides it).

import "./conflictSheet.css";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { t } from "../copy/strings";
import type { ConflictFieldDto, SyncConflictDto } from "../ipc";
import { SbElement } from "./element";

/** The sb-action names the conflict sheet emits (the screen answers them). */
export const CONFLICT_ACTIONS = {
  /** `Keep local` — the primary slot. */
  keepLocal: "conflictKeepLocal",
  /** `Keep remote` — the secondary slot (metadata). */
  keepRemote: "conflictKeepRemote",
  /** `Detach` — the quiet text action. */
  detach: "conflictDetach",
  /** Close control, scrim tap, Escape — no choice written. */
  close: "conflictClose"
} as const;

/** The reason word as the sheet prints it; an unknown word prints the generic line. */
export function conflictReasonText(reason: string): string {
  if (reason === "remoteEdited") return t("screens.sync.conflict.reasonEdited");
  if (reason === "remoteMissing") return t("screens.sync.conflict.reasonMissing");
  return t("screens.sync.conflict.reasonOther");
}

/** A differing field's name as the sheet prints it; blank falls back to the em dash. */
export function conflictFieldName(field: ConflictFieldDto): string {
  const name = typeof field.field === "string" ? field.field.trim() : "";
  return name === "" ? t("screens.sync.conflict.noValue") : name;
}

/** A differing field's value as the sheet prints it; blank falls back to the em dash. */
export function conflictFieldValue(value: unknown): string {
  const text = typeof value === "string" ? value.trim() : "";
  return text === "" ? t("screens.sync.conflict.noValue") : text;
}

interface ConflictSheetParts {
  readonly shell: DialogShell;
  readonly form: DialogForm;
  readonly reason: HTMLParagraphElement;
  readonly missingNote: HTMLParagraphElement;
  readonly fields: HTMLDivElement;
  readonly consequence: HTMLParagraphElement;
  readonly detach: HTMLButtonElement;
  readonly failure: HTMLParagraphElement;
}

export class ConflictSheet extends SbElement {
  static readonly observedAttributes = ["busy", "failure"];
  static override readonly booleanAttributes = ["busy"];

  #dto: SyncConflictDto | null = null;
  #busy = false;
  #failure = "";
  #parts: ConflictSheetParts | null = null;

  /** Escape closes the sheet wherever the focus sits (the dialog pattern). */
  override connectedCallback(): void {
    super.connectedCallback();
    document.addEventListener("keydown", this.onKeydown);
  }

  disconnectedCallback(): void {
    document.removeEventListener("keydown", this.onKeydown);
  }

  /** The conflict record the sheet is showing, or null before `setConflict`. */
  get conflict(): SyncConflictDto | null {
    return this.#dto;
  }

  get busy(): boolean {
    return this.#busy;
  }

  set busy(value: boolean) {
    const next = Boolean(value);
    if (next === this.#busy) return;
    this.#busy = next;
    this.reflectBoolean("busy", next);
    this.requestRender();
  }

  get failure(): string {
    return this.#failure;
  }

  set failure(value: string) {
    const next = String(value ?? "");
    if (next === this.#failure) return;
    this.#failure = next;
    this.reflectString("failure", next);
    this.requestRender();
  }

  /** Feed the sheet the `sync_conflict` answer (the screen re-sets it per open). */
  setConflict(dto: SyncConflictDto): void {
    this.#dto = dto;
    this.requestRender();
  }

  /** Drop the shown record (the screen calls it when the sheet closes). */
  clear(): void {
    this.#dto = null;
    this.#failure = "";
    this.#busy = false;
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-conflict-sheet");
    const parts = this.ensureParts();
    const dto = this.#dto;

    parts.shell.applyProps({ dismissName: CONFLICT_ACTIONS.close });
    parts.form.applyProps({
      title: t("screens.sync.conflict.title"),
      body: "",
      closable: true,
      closeLabel: t("screens.sync.conflict.closeLabel"),
      closeName: CONFLICT_ACTIONS.close,
      primaryLabel: t("screens.sync.conflict.keepLocal"),
      primaryName: CONFLICT_ACTIONS.keepLocal,
      primaryDisabled: this.#busy,
      secondaryLabel: t("screens.sync.conflict.keepRemote"),
      secondaryName: CONFLICT_ACTIONS.keepRemote
    });

    parts.reason.textContent = conflictReasonText(dto?.reason ?? "");
    parts.missingNote.hidden = dto?.reason !== "remoteMissing";
    parts.missingNote.textContent =
      dto?.reason === "remoteMissing" ? t("screens.sync.conflict.missingNote") : "";

    parts.fields.replaceChildren(...this.buildFields(dto));

    parts.consequence.textContent = t("screens.sync.conflict.consequence");

    parts.detach.disabled = this.#busy;
    parts.detach.textContent = t("screens.sync.conflict.detach");

    const showFailure = this.#failure !== "";
    parts.failure.hidden = !showFailure;
    parts.failure.textContent = showFailure ? this.#failure : "";
    parts.failure.setAttribute("data-busy", this.#busy ? "true" : "false");
  }

  /** The differing-field block: captions, then one row per field (rebuilt per render). */
  private buildFields(dto: SyncConflictDto | null): HTMLElement[] {
    const rows = dto !== null && Array.isArray(dto.fields) ? dto.fields : [];
    const header = document.createElement("div");
    header.className = "sb-conflict-sheet__columns";
    const captions: Array<[string, string]> = [
      ["sb-conflict-sheet__column-field", t("screens.sync.conflict.columnField")],
      ["sb-conflict-sheet__column-local", t("screens.sync.conflict.columnLocal")],
      ["sb-conflict-sheet__column-remote", t("screens.sync.conflict.columnRemote")]
    ];
    for (const [className, text] of captions) {
      const span = document.createElement("span");
      span.className = className;
      span.textContent = text;
      header.append(span);
    }
    if (rows.length === 0) {
      const empty = document.createElement("p");
      empty.className = "sb-conflict-sheet__empty";
      empty.textContent = t("screens.sync.conflict.emptyFields");
      return [empty];
    }
    const blocks: HTMLElement[] = [header];
    for (const field of rows) {
      const row = document.createElement("div");
      row.className = "sb-conflict-sheet__field";
      row.setAttribute("data-field", conflictFieldName(field));
      const name = document.createElement("span");
      name.className = "sb-conflict-sheet__field-name";
      name.textContent = conflictFieldName(field);
      const local = document.createElement("span");
      local.className = "sb-conflict-sheet__field-local";
      local.textContent = conflictFieldValue(field.localValue);
      const remote = document.createElement("span");
      remote.className = "sb-conflict-sheet__field-remote";
      remote.textContent = conflictFieldValue(field.remoteValue);
      row.append(name, local, remote);
      blocks.push(row);
    }
    return blocks;
  }

  private ensureParts(): ConflictSheetParts {
    if (this.#parts !== null) return this.#parts;

    const shell = document.createElement("sb-dialog-shell") as DialogShell;
    shell.classList.add("sb-conflict-sheet__shell");
    const form = document.createElement("sb-dialog-form") as DialogForm;
    form.classList.add("sb-conflict-sheet__form");
    shell.cardSlot.append(form);

    const reason = document.createElement("p");
    reason.className = "sb-conflict-sheet__reason";

    const missingNote = document.createElement("p");
    missingNote.className = "sb-conflict-sheet__missing";
    missingNote.hidden = true;

    const fields = document.createElement("div");
    fields.className = "sb-conflict-sheet__fields";

    const consequence = document.createElement("p");
    consequence.className = "sb-conflict-sheet__consequence";

    const detach = document.createElement("button");
    detach.type = "button";
    detach.className = "sb-conflict-sheet__detach";
    detach.addEventListener("click", this.onDetach);

    const failure = document.createElement("p");
    failure.className = "sb-conflict-sheet__failure";
    failure.setAttribute("role", "alert");
    failure.hidden = true;

    form.bodySlot.append(reason, missingNote, fields, consequence, detach, failure);

    this.replaceChildren(shell);
    this.#parts = { shell, form, reason, missingNote, fields, consequence, detach, failure };
    return this.#parts;
  }

  private readonly onDetach = (): void => {
    if (this.#busy) return;
    this.emit("sb-action", { name: CONFLICT_ACTIONS.detach });
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    this.emit("sb-action", { name: CONFLICT_ACTIONS.close });
  };
}

if (!customElements.get("sb-conflict-sheet")) {
  customElements.define("sb-conflict-sheet", ConflictSheet);
}
