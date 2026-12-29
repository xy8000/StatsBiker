// <sb-upload-failed-sheet> — the upload-failed retry-and-repair sheet of the
// Sync screen (UI-40, v0.4 implementation plan order 23; SYNC-06, SYNC-08,
// `DSN-07 · Upload failed — retry and repair — phone`).
//
// Non-contract composition under `ui/src/lib/` (the conflict sheet's pattern):
// the contract DialogShell (scrim + centred card) around the contract
// DialogForm (title, body line, body slot, the two-action row). The sheet is
// the card only — the calling screen attaches it while open and detaches it
// on any answer. It sends nothing and owns no state beyond the queue row it
// is fed (`setFailed(row, queuedCount)`):
//
//   - the body line `HTTP <status> · next attempt <HH:MM> (in <wait>)` built
//     from the row's `httpStatus` and `nextAttemptAtEpochMs` (the clock time
//     and the remaining wait; `no automatic attempt` when the core scheduled
//     none — a permanent 4xx failure, D-V4-10); the destination state word is
//     printed, never a percentage or a job type — there is no progress bar;
//   - `Attempts <n>` from the row's `attempts` and `<n> rides waiting` from
//     `SyncStatusDto.queuedCount` (the sheet's two facts);
//   - `Retry now` (primary: `sync_now`, the screen answers) and `Repair`
//     (secondary: `repair_ride(rideId)`) — the screen maps the sb-actions;
//   - the footnote that repair re-uploads the ride from the local copy and
//     resets the backoff;
//   - the close control, the scrim tap and Escape emit
//     `UPLOAD_FAILED_ACTIONS.close`.
//
// Props:
//   busy     disables the primary action while the command runs;
//   failure  the refusal line under the footnote (`""` hides it).
//
// D-V4-16 says the core computes the waits; `SyncQueueRowDto` carries only
// `nextAttemptAtEpochMs` (no remaining-wait field), so the sheet derives the
// displayed `in <wait>` from that instant and the wall clock — recorded as a
// follow-up (a core-supplied wait would remove the subtraction).

import "./uploadFailedSheet.css";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { t } from "../copy/strings";
import type { SyncQueueRowDto } from "../ipc";
import { SbElement } from "./element";
import { formatClockTime } from "./format";

/** The sb-action names the upload-failed sheet emits (the screen answers). */
export const UPLOAD_FAILED_ACTIONS = {
  /** `Retry now` — the primary slot (`sync_now`). */
  retryNow: "failedRetryNow",
  /** `Repair` — the secondary slot (`repair_ride`). */
  repair: "failedRepair",
  /** Close control, scrim tap, Escape — nothing written. */
  close: "failedClose"
} as const;

/**
 * The remaining wait as `2 h` / `15 min` / `30 s` from the core's next-attempt
 * instant and the wall clock; `""` when the row carries no instant. Rounds to
 * the largest whole unit (the master prints `in 2 h`).
 */
export function remainingWaitText(
  nextAttemptAtEpochMs: number | null | undefined,
  nowMs: number
): string {
  if (nextAttemptAtEpochMs === null || nextAttemptAtEpochMs === undefined) return "";
  if (!Number.isFinite(nextAttemptAtEpochMs)) return "";
  const delta = Math.max(0, nextAttemptAtEpochMs - nowMs);
  if (delta >= 3_600_000) {
    return `${Math.round(delta / 3_600_000)} ${t("screens.sync.failed.unitHours")}`;
  }
  if (delta >= 60_000) {
    return `${Math.max(1, Math.round(delta / 60_000))} ${t("screens.sync.failed.unitMinutes")}`;
  }
  return `${Math.max(1, Math.ceil(delta / 1000))} ${t("screens.sync.failed.unitSeconds")}`;
}

/**
 * The sheet's body line: `HTTP 429 · next attempt 15:10 (in 2 h)`. Parts are
 * dropped when the row carries no HTTP status; a row with no scheduled attempt
 * reads `no automatic attempt` instead of a time.
 */
export function failedStatusLine(row: SyncQueueRowDto, nowMs: number): string {
  const separator = t("screens.sync.failed.separator");
  const parts: string[] = [];
  const status = row.httpStatus;
  if (status !== null && status !== undefined && Number.isFinite(status)) {
    parts.push(`${t("screens.sync.failed.httpPrefix")} ${status}`);
  }
  const attemptAt = formatClockTime(row.nextAttemptAtEpochMs);
  if (attemptAt === "") {
    parts.push(t("screens.sync.failed.noAttempt"));
  } else {
    const wait = remainingWaitText(row.nextAttemptAtEpochMs, nowMs);
    const suffix = ` (${t("screens.sync.failed.inWait")} ${wait})`;
    parts.push(`${t("screens.sync.failed.nextAttempt")} ${attemptAt}${suffix}`);
  }
  return parts.join(separator);
}

/** `Attempts 4` from the row's attempt count (never negative, never NaN). */
export function failedAttemptsText(attempts: unknown): string {
  const count = typeof attempts === "number" && Number.isFinite(attempts) ? Math.round(attempts) : 0;
  return `${t("screens.sync.failed.attempts")} ${Math.max(0, count)}`;
}

/** `3 rides waiting` from `SyncStatusDto.queuedCount`. */
export function failedQueuedText(queuedCount: unknown): string {
  const count =
    typeof queuedCount === "number" && Number.isFinite(queuedCount) ? Math.round(queuedCount) : 0;
  const safe = Math.max(0, count);
  const word =
    safe === 1
      ? t("screens.sync.failed.waitingOne")
      : t("screens.sync.failed.waitingOther");
  return `${safe} ${word}`;
}

interface UploadFailedParts {
  readonly shell: DialogShell;
  readonly form: DialogForm;
  readonly facts: HTMLDivElement;
  readonly attempts: HTMLParagraphElement;
  readonly queued: HTMLParagraphElement;
  readonly footnote: HTMLParagraphElement;
  readonly failure: HTMLParagraphElement;
}

export class UploadFailedSheet extends SbElement {
  static readonly observedAttributes = ["busy", "failure"];
  static override readonly booleanAttributes = ["busy"];

  #row: SyncQueueRowDto | null = null;
  #queuedCount = 0;
  #busy = false;
  #failure = "";
  #parts: UploadFailedParts | null = null;

  /** Escape closes the sheet wherever the focus sits (the dialog pattern). */
  override connectedCallback(): void {
    super.connectedCallback();
    document.addEventListener("keydown", this.onKeydown);
  }

  disconnectedCallback(): void {
    document.removeEventListener("keydown", this.onKeydown);
  }

  /** The queue row the sheet is showing, or null before `setFailed`. */
  get row(): SyncQueueRowDto | null {
    return this.#row;
  }

  /** The queued count shown from `SyncStatusDto.queuedCount`. */
  get queuedCount(): number {
    return this.#queuedCount;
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

  /** Feed the sheet the failed queue row and the status's queued count. */
  setFailed(row: SyncQueueRowDto, queuedCount: number): void {
    this.#row = row;
    this.#queuedCount = queuedCount;
    this.requestRender();
  }

  /** Drop the shown row (the screen calls it when the sheet closes). */
  clear(): void {
    this.#row = null;
    this.#queuedCount = 0;
    this.#failure = "";
    this.#busy = false;
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-upload-failed-sheet");
    const parts = this.ensureParts();
    const row = this.#row;

    parts.shell.applyProps({ dismissName: UPLOAD_FAILED_ACTIONS.close });
    parts.form.applyProps({
      title: t("screens.sync.failed.title"),
      body: row === null ? "" : failedStatusLine(row, Date.now()),
      closable: true,
      closeLabel: t("screens.sync.failed.closeLabel"),
      closeName: UPLOAD_FAILED_ACTIONS.close,
      primaryLabel: t("screens.sync.failed.retryNow"),
      primaryName: UPLOAD_FAILED_ACTIONS.retryNow,
      primaryDisabled: this.#busy,
      secondaryLabel: t("screens.sync.failed.repair"),
      secondaryName: UPLOAD_FAILED_ACTIONS.repair
    });

    parts.attempts.textContent = row === null ? "" : failedAttemptsText(row.attempts);
    parts.queued.textContent = row === null ? "" : failedQueuedText(this.#queuedCount);
    parts.footnote.textContent = t("screens.sync.failed.footnote");

    const showFailure = this.#failure !== "";
    parts.failure.hidden = !showFailure;
    parts.failure.textContent = showFailure ? this.#failure : "";
  }

  private ensureParts(): UploadFailedParts {
    if (this.#parts !== null) return this.#parts;

    const shell = document.createElement("sb-dialog-shell") as DialogShell;
    shell.classList.add("sb-upload-failed-sheet__shell");
    const form = document.createElement("sb-dialog-form") as DialogForm;
    form.classList.add("sb-upload-failed-sheet__form");
    shell.cardSlot.append(form);

    const facts = document.createElement("div");
    facts.className = "sb-upload-failed-sheet__facts";
    const attempts = document.createElement("p");
    attempts.className = "sb-upload-failed-sheet__attempts";
    const queued = document.createElement("p");
    queued.className = "sb-upload-failed-sheet__queued";
    facts.append(attempts, queued);

    const footnote = document.createElement("p");
    footnote.className = "sb-upload-failed-sheet__footnote";

    const failure = document.createElement("p");
    failure.className = "sb-upload-failed-sheet__failure";
    failure.setAttribute("role", "alert");
    failure.hidden = true;

    form.bodySlot.append(facts, footnote, failure);

    this.replaceChildren(shell);
    this.#parts = { shell, form, facts, attempts, queued, footnote, failure };
    return this.#parts;
  }

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    this.emit("sb-action", { name: UPLOAD_FAILED_ACTIONS.close });
  };
}

if (!customElements.get("sb-upload-failed-sheet")) {
  customElements.define("sb-upload-failed-sheet", UploadFailedSheet);
}
