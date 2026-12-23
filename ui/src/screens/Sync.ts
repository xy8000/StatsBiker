// <sb-screen-sync> — L10 Sync (wide) / 12 Sync (compact) (UI-37, v0.4
// implementation plan order 20; SYNC-07, SYNC-16, SYNC-02, SYNC-06; Q49 = a,
// Q50 = c, Q51 = a).
//
// Built from the written record (Penpot is out of the infrastructure since
// 2026-12-20): `docs/penpot/dsn-07-sync.md` (the 2026-12-12 titles and
// headers, the 2026-12-15 five-row queue) and the card's scope:
//
//   - header: title `Sync`. Compact: the contract ScreenHeaderPhone with the
//     back control and the `⟳` action slot (glyph = accessible name `Sync
//     now`); wide: the LaptopShell header — `Sync` with the aggregate state
//     line as its subtitle (`setHeader`) and the `Sync now` text action
//     (`setHeaderAction`). Both call `sync_now()` and re-read `sync_status()`;
//   - the aggregate state line (`1 conflict · 3 waiting`, or the state word
//     when nothing waits): the phone body line, the wide header subtitle;
//   - the destination line: `Intervals.icu`, the state word, `synced HH:MM`
//     from `lastSyncedAtEpochMs`;
//   - the switch row(s): ONE row now — `Ride upload` (Q49 = a: the core, the
//     contract and the store keep all four rows; the screen renders the
//     `rideUpload` row only) as the contract ToggleRow with the non-contract
//     switch control (ui/src/lib/switch.ts). Switching off keeps the queued
//     rows and stops the attempts (Q51 = a). Switching on asks once `Upload
//     the N earlier rides?` with `Upload` / `Keep local` (Q50 = c) through
//     the one reusable question dialog (ui/src/lib/questionDialog.ts) when
//     `sync_earlier_count()` > 0; the switch is written only after the answer
//     — a scrim tap or Escape leaves it off — and `Upload` queues the earlier
//     rides through `enqueue_earlier_rides("upload")`;
//   - `QUEUE` overline + one contract QueueRow per `SyncQueueRowDto` (label =
//     `workoutName` or `—`, meta = `<date> · HTTP 429 · next attempt HH:MM ·
//     N attempts` from the DTO's fields, chip = the state word in the five
//     drawn states); the quiet empty line when the queue is empty. The
//     conflict row's sheet and its open action are UI-40's;
//   - NO `Disconnect` control: UI-41 owns the sheet (Q42 = a).
//
// Reads: `sync_status()` on mount; `sync_now()` + `sync_status()` on `Sync
// now`; `set_sync_switch()` (+ `sync_earlier_count()` /
// `enqueue_earlier_rides()`) on the switch. Loading and error are the contract
// EmptyState; Retry re-reads. Late answers are dropped by a generation token.
//
// Recorded conflicts (PR body + README): the card's acceptance names "all
// four switch rows" and the 2026-12-04/12-12 masters draw four; Q49 = a
// (2026-12-22, binding) makes the screen show `Ride upload` only. The masters
// print `synced 4 min ago`; the DTO carries no clock, so the screen prints
// `synced HH:MM` (24-hour, the operator convention).
//
// Every colour, type step, radius and spacing resolves from the token layer;
// no colour literal, no new token.

import "./Sync.css";
import { EmptyState } from "../components/EmptyState";
import { QueueRow } from "../components/QueueRow";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { ToggleRow } from "../components/ToggleRow";
import { t, type StringKey } from "../copy/strings";
import {
  enqueueEarlierRides,
  setSyncSwitch,
  syncEarlierCount,
  syncNow,
  syncStatus,
  toErrorDto,
  type EarlierRidesAnswer,
  type SyncQueueRowDto,
  type SyncStatusDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { formatClockTime } from "../lib/format";
import { QuestionDialog } from "../lib/questionDialog";
import { formatHistoryWhen } from "./History";
import type { ScreenContext } from "./screen";

/** The sb-action names the Sync screen answers (and emits to the shell). */
export const SYNC_ACTIONS = {
  /** `Sync now` — the compact header `⟳` and the wide header text action. */
  syncNow: "syncNow",
  /** The error state's `Retry` — re-reads `sync_status()`. */
  retry: "retrySync",
  /** The `Ride upload` switch — `{ checked }` carries the asked-for value. */
  toggle: "syncToggle",
  /** The switch-on prompt's `Upload` answer (Q50 = c). */
  promptUpload: "promptUpload",
  /** The switch-on prompt's `Keep local` answer (Q50 = c). */
  promptKeepLocal: "promptKeepLocal",
  /** A scrim tap or Escape on the prompt — no answer, nothing written. */
  promptDismiss: "promptDismiss"
} as const;

const DESTINATION_KEYS: Readonly<Record<string, StringKey>> = {
  intervals: "screens.sync.destination.intervals"
};

const STATE_KEYS: Readonly<Record<string, StringKey>> = {
  notConfigured: "screens.sync.state.notConfigured",
  queued: "screens.sync.state.queued",
  uploading: "screens.sync.state.uploading",
  synced: "screens.sync.state.synced",
  conflict: "screens.sync.state.conflict",
  failed: "screens.sync.state.failed"
};

/** The destination word as the screen prints it (`intervals` → `Intervals.icu`). */
export function destinationLabel(destination: string): string {
  const key = DESTINATION_KEYS[destination];
  return key === undefined ? destination : t(key);
}

/** The state word as the screen prints it; an unknown word prints as-is. */
export function stateWordLabel(word: string): string {
  const key = STATE_KEYS[word];
  return key === undefined ? word : t(key);
}

/**
 * The aggregate state line (the wide header subtitle and the phone's line):
 * `1 conflict · 3 waiting` while anything waits or conflicts, else the state
 * word (`Synced`, `Not configured`, …). The counts come from the DTO; the
 * screen adds no arithmetic.
 */
export function aggregateStateLine(dto: SyncStatusDto): string {
  const parts: string[] = [];
  const conflicts = Number.isFinite(dto.conflictCount) ? Math.max(0, Math.round(dto.conflictCount)) : 0;
  const queued = Number.isFinite(dto.queuedCount) ? Math.max(0, Math.round(dto.queuedCount)) : 0;
  const separator = t("screens.sync.line.separator");
  if (conflicts > 0) {
    const word =
      conflicts === 1
        ? t("screens.sync.line.conflictOne")
        : t("screens.sync.line.conflictOther");
    parts.push(`${conflicts} ${word}`);
  }
  if (queued > 0) parts.push(`${queued} ${t("screens.sync.line.waiting")}`);
  if (parts.length === 0) parts.push(stateWordLabel(dto.state));
  return parts.join(separator);
}

/** `synced HH:MM` from `lastSyncedAtEpochMs`, or "" before the first upload. */
export function destinationSyncedText(dto: SyncStatusDto): string {
  const clock = formatClockTime(dto.lastSyncedAtEpochMs);
  return clock === "" ? "" : `${t("screens.sync.line.synced")} ${clock}`;
}

/** True when the DTO's `rideUpload` switch (one of the four rows) is on. */
export function rideUploadEnabled(dto: SyncStatusDto): boolean {
  const rows = dto.switches !== null && Array.isArray(dto.switches.switches) ? dto.switches.switches : [];
  return rows.some((row) => row.kind === "rideUpload" && row.enabled === true);
}

/** The queue row's label: the workout name, or the em dash on a free ride. */
export function queueRowLabel(row: SyncQueueRowDto): string {
  const name = row.workoutName ?? "";
  return name === "" ? t("screens.sync.queue.noWorkout") : name;
}

/**
 * The queue row's meta line: the ride's own start (`2 Dec · 08:12`), the last
 * HTTP status (`HTTP 429`), the core's next attempt instant (`next attempt
 * 15:10` from `nextAttemptAtEpochMs`) and the attempt count — each part only
 * when the DTO carries it. Empty only when a row carries none of them.
 */
export function queueRowMeta(row: SyncQueueRowDto): string {
  const separator = t("screens.sync.queue.separator");
  const parts: string[] = [];
  const when = formatHistoryWhen(row.startedAtEpochMs);
  if (when !== "") parts.push(when);
  if (row.httpStatus !== null && row.httpStatus !== undefined) {
    parts.push(`${t("screens.sync.queue.httpPrefix")} ${row.httpStatus}`);
  }
  const attemptAt = formatClockTime(row.nextAttemptAtEpochMs);
  if (attemptAt !== "") {
    parts.push(`${t("screens.sync.queue.nextAttempt")} ${attemptAt}`);
  }
  const attempts = Number.isFinite(row.attempts) ? Math.max(0, Math.round(row.attempts)) : 0;
  if (attempts > 0) {
    const word =
      attempts === 1
        ? t("screens.sync.queue.attemptOne")
        : t("screens.sync.queue.attemptOther");
    parts.push(`${attempts} ${word}`);
  }
  return parts.join(separator);
}

/** The switch-on prompt's question: `Upload the N earlier rides?`. */
export function promptTitle(count: number): string {
  const rides =
    count === 1 ? t("screens.sync.prompt.rideOne") : t("screens.sync.prompt.rideOther");
  return `${t("screens.sync.prompt.titlePrefix")} ${count} ${rides}?`;
}

interface SyncParts {
  readonly header: ScreenHeaderPhone;
  readonly body: HTMLDivElement;
  readonly content: HTMLDivElement;
  readonly stateLine: HTMLParagraphElement;
  readonly destination: HTMLDivElement;
  readonly destinationName: HTMLSpanElement;
  readonly destinationState: HTMLSpanElement;
  readonly destinationSynced: HTMLSpanElement;
  readonly toggle: ToggleRow;
  readonly queueLabel: SectionLabel;
  readonly queue: HTMLDivElement;
  readonly queueEmpty: HTMLParagraphElement;
  readonly actionError: HTMLParagraphElement;
  readonly loading: EmptyState;
  readonly errorView: EmptyState;
  readonly question: QuestionDialog;
}

export class ScreenSync extends SbElement {
  static observedAttributes = ["wide"];
  static override booleanAttributes = ["wide"];

  #wide = false;
  #parts: SyncParts | null = null;
  #dto: SyncStatusDto | null = null;
  #errorMessage = "";
  #actionError: string | null = null;
  #promptCount: number | null = null;
  #arrangement = "";
  #busy = false;
  #generation = 0;
  #loadToken = 0;
  #toggleToken = 0;

  /** The wide shell header writer (mount passes ScreenContext.setHeader). */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  /** The wide shell header action writer (`Sync now`). */
  public setHeaderAction: ((label: string, actionName: string) => void) | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  disconnectedCallback(): void {
    // Leaving the route drops every answer still on its way.
    this.#generation += 1;
    this.#toggleToken += 1;
  }

  /** True when the screen draws its wide composition (the LaptopShell route). */
  get wide(): boolean {
    return this.#wide;
  }

  set wide(value: boolean) {
    const next = value === true;
    if (next === this.#wide) return;
    this.#wide = next;
    this.reflectBoolean("wide", next);
    this.requestRender();
  }

  /** The last `sync_status` answer, or null before it arrived. */
  get dto(): SyncStatusDto | null {
    return this.#dto;
  }

  /** The screen error message (the failed `sync_status` read), or "". */
  get errorMessage(): string {
    return this.#errorMessage;
  }

  /** The failed command's message line, or null. */
  get actionError(): string | null {
    return this.#actionError;
  }

  /** The open switch-on prompt's earlier-ride count, or null when closed. */
  get promptEarlierCount(): number | null {
    return this.#promptCount;
  }

  /** Start the surface: clear the state and read `sync_status()`. */
  begin(): void {
    this.#generation += 1;
    this.#toggleToken += 1;
    this.#dto = null;
    this.#errorMessage = "";
    this.#actionError = null;
    this.#promptCount = null;
    this.#busy = false;
    this.requestRender();
    this.load();
  }

  protected render(): void {
    this.classList.add("sb-screen-sync");
    this.setAttribute("data-layout", this.#wide ? "wide" : "compact");
    const parts = this.ensureParts();
    if (this.#wide) {
      // The LaptopShell owns the header and the rail; the phone header is
      // simply not attached in the wide composition.
      this.setHeader?.(
        t("screens.sync.title"),
        this.#dto === null ? "" : aggregateStateLine(this.#dto)
      );
      this.setHeaderAction?.(t("screens.sync.syncNow"), SYNC_ACTIONS.syncNow);
    } else {
      parts.header.applyProps({
        title: t("screens.sync.title"),
        back: true,
        actionLabel: t("screens.sync.syncNow"),
        actionGlyph: t("screens.sync.syncGlyph"),
        actionName: SYNC_ACTIONS.syncNow
      });
    }
    this.renderBody(parts);
    this.compose(parts);
  }

  // ---- reads / commands -----------------------------------------------------

  /** Read `sync_status()`; a late or disconnected answer is dropped. */
  private load(): void {
    const token = ++this.#loadToken;
    syncStatus().then(
      (dto) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.applyDto(dto);
      },
      (error: unknown) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#errorMessage = toErrorDto(error).message;
        this.#dto = null;
        this.#promptCount = null;
        this.requestRender();
      }
    );
  }

  /** Apply a `SyncStatusDto` answer and re-render. */
  private applyDto(dto: SyncStatusDto): void {
    this.#errorMessage = "";
    this.#dto = dto;
    this.requestRender();
  }

  /** `Sync now`: `sync_now()` then re-read `sync_status()` (the card's flow). */
  private runSyncNow(): void {
    if (this.#busy) return;
    const generation = this.#generation;
    this.#busy = true;
    this.#actionError = null;
    this.requestRender();
    syncNow().then(
      (status) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#busy = false;
        this.applyDto(status);
        this.load();
      },
      (error: unknown) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#busy = false;
        this.#actionError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  /**
   * A switch press with the asked-for value. Switching off writes the switch
   * at once (Q51 = a: the queue rows stay, the attempts stop). Switching on
   * counts the earlier rides first (Q50 = c): none → write the switch; some →
   * ask `Upload the N earlier rides?` and write nothing until the answer.
   */
  private requestToggle(next: boolean): void {
    if (this.#dto === null || this.#busy || this.#promptCount !== null) return;
    this.#actionError = null;
    if (!next) {
      this.writeSwitch(false, null);
      return;
    }
    const generation = this.#generation;
    const token = ++this.#toggleToken;
    this.#busy = true;
    this.requestRender();
    syncEarlierCount().then(
      (count) => {
        if (generation !== this.#generation || token !== this.#toggleToken || !this.isConnected) {
          return;
        }
        this.#busy = false;
        if (Number.isFinite(count) && count > 0) {
          this.#promptCount = Math.round(count);
          this.requestRender();
          return;
        }
        this.writeSwitch(true, null);
      },
      (error: unknown) => {
        if (generation !== this.#generation || token !== this.#toggleToken || !this.isConnected) {
          return;
        }
        this.#busy = false;
        this.#actionError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  /**
   * Write the `rideUpload` switch and re-render the core's answer; when the
   * answer to the switch-on prompt was `upload`, queue the earlier rides next
   * and render the status the command answers.
   */
  private writeSwitch(enabled: boolean, answer: EarlierRidesAnswer | null): void {
    const generation = this.#generation;
    this.#busy = true;
    this.requestRender();
    setSyncSwitch("rideUpload", enabled).then(
      (switches) => {
        if (generation !== this.#generation || !this.isConnected) return;
        const dto = this.#dto;
        if (dto !== null) {
          this.#dto = { ...dto, switches };
          this.requestRender();
        }
        if (answer !== "upload") {
          this.#busy = false;
          this.requestRender();
          this.load();
          return;
        }
        enqueueEarlierRides(answer).then(
          (status) => {
            if (generation !== this.#generation || !this.isConnected) return;
            this.#busy = false;
            this.applyDto(status);
          },
          (error: unknown) => {
            if (generation !== this.#generation || !this.isConnected) return;
            this.#busy = false;
            this.#actionError = toErrorDto(error).message;
            this.requestRender();
          }
        );
      },
      (error: unknown) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#busy = false;
        this.#actionError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  /** Apply the switch-on prompt's answer: write the switch on, then upload. */
  private answerPrompt(answer: EarlierRidesAnswer): void {
    if (this.#promptCount === null) return;
    this.#promptCount = null;
    this.writeSwitch(true, answer);
  }

  /** Close the switch-on prompt without an answer (scrim / Escape). */
  private closePrompt(): void {
    if (this.#promptCount === null) return;
    this.#promptCount = null;
    this.requestRender();
  }

  // ---- rendering ------------------------------------------------------------

  private renderBody(parts: SyncParts): void {
    const dto = this.#dto;
    const ready = dto !== null && this.#errorMessage === "";
    const loading = dto === null && this.#errorMessage === "";
    const error = this.#errorMessage !== "";

    if (!ready) this.#promptCount = null;
    parts.content.hidden = !ready;
    parts.loading.hidden = !loading;
    parts.errorView.hidden = !error;

    if (loading) {
      parts.loading.applyProps({
        title: t("screens.sync.loading.title"),
        body: t("screens.sync.loading.body"),
        actionLabel: ""
      });
    }
    if (error) {
      parts.errorView.applyProps({
        title: t("screens.sync.error.title"),
        body: this.#errorMessage,
        actionLabel: t("screens.sync.error.retry"),
        actionName: SYNC_ACTIONS.retry
      });
    }
    if (ready && dto !== null) {
      this.renderReady(parts, dto);
    } else {
      parts.queue.replaceChildren();
    }

    parts.actionError.hidden = this.#actionError === null;
    parts.actionError.textContent = this.#actionError ?? "";

    this.renderPrompt(parts);
  }

  private renderReady(parts: SyncParts, dto: SyncStatusDto): void {
    // The wide header subtitle carries the aggregate line; the phone body
    // prints it under the header.
    parts.stateLine.hidden = this.#wide;
    parts.stateLine.textContent = aggregateStateLine(dto);

    parts.destinationName.textContent = destinationLabel(dto.destination);
    parts.destinationState.textContent = stateWordLabel(dto.state);
    parts.destinationState.setAttribute("data-state", dto.state);
    const synced = destinationSyncedText(dto);
    parts.destinationSynced.hidden = synced === "";
    parts.destinationSynced.textContent = synced;

    parts.toggle.applyProps({
      label: t("screens.sync.switch.rideUpload"),
      checked: rideUploadEnabled(dto),
      action: SYNC_ACTIONS.toggle
    });

    const rows = Array.isArray(dto.queue) ? dto.queue : [];
    parts.queue.replaceChildren(...rows.map((row) => this.createQueueRow(row)));
    parts.queueEmpty.hidden = rows.length > 0;
    parts.queueEmpty.textContent = rows.length > 0 ? "" : t("screens.sync.queue.empty");
  }

  private createQueueRow(row: SyncQueueRowDto): QueueRow {
    const el = document.createElement("sb-queue-row") as QueueRow;
    el.classList.add("sb-screen-sync__row");
    el.setAttribute("data-ride-id", row.rideId);
    el.applyProps({
      label: queueRowLabel(row),
      meta: queueRowMeta(row),
      state: row.state
    });
    return el;
  }

  private renderPrompt(parts: SyncParts): void {
    const count = this.#promptCount;
    if (count === null) return;
    parts.question.applyProps({
      title: promptTitle(count),
      body: t("screens.sync.prompt.body"),
      confirmLabel: t("screens.sync.prompt.upload"),
      confirmName: SYNC_ACTIONS.promptUpload,
      dismissLabel: t("screens.sync.prompt.keepLocal"),
      dismissName: SYNC_ACTIONS.promptKeepLocal,
      cancelName: SYNC_ACTIONS.promptDismiss
    });
  }

  /** Attach the layout's children, plus the open question dialog. */
  private compose(parts: SyncParts): void {
    const prompt = this.#promptCount !== null;
    const arrangement = `${this.#wide ? "wide" : "compact"}:${prompt ? "q" : ""}`;
    if (arrangement === this.#arrangement) return;
    this.#arrangement = arrangement;
    const children: HTMLElement[] = this.#wide ? [parts.body] : [parts.header, parts.body];
    if (prompt) children.push(parts.question);
    this.replaceChildren(...children);
  }

  private ensureParts(): SyncParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-sync__header");

    const body = document.createElement("div");
    body.className = "sb-screen-sync__body";

    const content = document.createElement("div");
    content.className = "sb-screen-sync__content";
    content.hidden = true;

    const stateLine = document.createElement("p");
    stateLine.className = "sb-screen-sync__state-line";

    const destination = document.createElement("div");
    destination.className = "sb-screen-sync__destination";
    const destinationName = document.createElement("span");
    destinationName.className = "sb-screen-sync__destination-name";
    const destinationState = document.createElement("span");
    destinationState.className = "sb-screen-sync__destination-state";
    const destinationSynced = document.createElement("span");
    destinationSynced.className = "sb-screen-sync__destination-synced";
    destination.append(destinationName, destinationState, destinationSynced);

    const toggle = document.createElement("sb-toggle-row") as ToggleRow;
    toggle.classList.add("sb-screen-sync__toggle");

    const queueLabel = document.createElement("sb-section-label") as SectionLabel;
    queueLabel.classList.add("sb-screen-sync__queue-label");
    queueLabel.applyProps({ label: t("screens.sync.queue.label") });

    const queue = document.createElement("div");
    queue.className = "sb-screen-sync__queue";

    const queueEmpty = document.createElement("p");
    queueEmpty.className = "sb-screen-sync__queue-empty";
    queueEmpty.hidden = true;

    const actionError = document.createElement("p");
    actionError.className = "sb-screen-sync__action-error";
    actionError.setAttribute("role", "alert");
    actionError.hidden = true;

    content.append(stateLine, destination, toggle, queueLabel, queue, queueEmpty, actionError);

    const loading = document.createElement("sb-empty-state") as EmptyState;
    loading.classList.add("sb-screen-sync__loading");
    loading.hidden = true;

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-sync__error");
    errorView.hidden = true;

    body.append(content, loading, errorView);

    const question = document.createElement("sb-question-dialog") as QuestionDialog;
    question.classList.add("sb-screen-sync__prompt");

    this.#parts = {
      header,
      body,
      content,
      stateLine,
      destination,
      destinationName,
      destinationState,
      destinationSynced,
      toggle,
      queueLabel,
      queue,
      queueEmpty,
      actionError,
      loading,
      errorView,
      question
    };
    return this.#parts;
  }

  // ---- events ----------------------------------------------------------------

  private readonly onAction = (event: Event): void => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;
    switch (name) {
      case SYNC_ACTIONS.syncNow:
        this.runSyncNow();
        break;
      case SYNC_ACTIONS.retry:
        this.load();
        break;
      case SYNC_ACTIONS.toggle: {
        const checked = (detail as { checked?: unknown }).checked;
        this.requestToggle(checked === true);
        break;
      }
      case SYNC_ACTIONS.promptUpload:
        this.answerPrompt("upload");
        break;
      case SYNC_ACTIONS.promptKeepLocal:
        this.answerPrompt("keepLocal");
        break;
      case SYNC_ACTIONS.promptDismiss:
        this.closePrompt();
        break;
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  };
}

if (!customElements.get("sb-screen-sync")) {
  customElements.define("sb-screen-sync", ScreenSync);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenSync | null = null;

/** Render the sync route into the shell's screen host and read `sync_status()`. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-sync") as ScreenSync;
  screen.className = "sb-screen sb-screen-sync";
  screen.setAttribute("data-route", ctx.route);
  screen.wide = ctx.wide === true;
  screen.setHeader = ctx.setHeader ?? null;
  screen.setHeaderAction = ctx.setHeaderAction ?? null;
  active = screen;
  root.replaceChildren(screen);
  screen.begin();
}

/** The Sync surface is fully DTO-driven through its own reads; no poll DTO. */
export function update(_dto: unknown): void {
  // No DTO-backed state beyond the screen's own wrapper answers.
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  active.setHeader = null;
  active.setHeaderAction?.("", "");
  active.setHeaderAction = null;
  active.remove();
  active = null;
}
