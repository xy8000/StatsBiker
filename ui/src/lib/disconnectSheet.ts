// <sb-disconnect-sheet> — the Disconnect sheet of the Sync screen (UI-41, v0.4
// implementation plan order 24; SYNC-16, Q42 = a, `DSN-07 · Disconnect —
// queue — phone`).
//
// Non-contract composition under `ui/src/lib/` (the conflict / upload-failed
// sheet pattern): the contract DialogShell (scrim + centred card) around the
// contract DialogForm (title, body line, body slot, the two-action row). The
// sheet is the card only — the calling screen attaches it while open and
// detaches it on any answer. It sends nothing and owns no state beyond the two
// counts it is fed (`setCounts(queuedCount, conflictCount)`):
//
//   - the fate-of-the-data body line, count-driven from `queuedCount`: `2
//     rides are not uploaded yet. They stay on this device as local only and
//     upload when the queue runs again. Nothing is deleted.` (the master's
//     body sentence and Q42 = a's wording — local only, nothing deleted,
//     uploads when the queue runs again);
//   - the three fact rows of the master (label left, value right, rules above
//     and below): `Rides still pending` from `queuedCount` (the queue rows the
//     core counts), `In conflict` from `conflictCount` and `Retry pending
//     automatically` / `on` (the queue's retry rule, SYNC-02 — the master's
//     third row);
//   - the footnote: reconnecting needs the API key again and the queued rides
//     upload when ride upload is back on (Q42 = a);
//   - `Keep connected` (primary, brand) and `Disconnect` (secondary, toned
//     danger by this sheet's stylesheet) — each an sb-action of its own:
//     `DISCONNECT_ACTIONS.keepConnected` / `DISCONNECT_ACTIONS.confirm`. The
//     screen maps `confirm` to the core's `disconnect` command;
//   - the close control, the scrim tap and Escape emit
//     `DISCONNECT_ACTIONS.close` — nothing is written.
//
// Props:
//   busy     disables the primary while `disconnect` runs (the screen guards
//            a second confirm press on its own busy flag);
//   failure  the refusal line under the footnote (`""` hides it).
//
// The master draws a second confirm (`dialog / Disconnect sync — phone`); the
// card makes the sheet's own `Disconnect` the confirm (the UI-40 Detach
// precedent) — recorded in the PR body and README.

import "./disconnectSheet.css";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { t } from "../copy/strings";
import { SbElement } from "./element";
import { destinationLabel, providerOf } from "./syncWords";

/** The sb-action names the Disconnect sheet emits (the screen answers them). */
export const DISCONNECT_ACTIONS = {
  /** `Keep connected` — the primary slot; nothing is sent. */
  keepConnected: "disconnectKeepConnected",
  /** `Disconnect` — the danger action; the screen calls `disconnect`. */
  confirm: "disconnectConfirm",
  /** Close control, scrim tap, Escape — nothing written. */
  close: "disconnectClose"
} as const;

/** A DTO count as a non-negative whole number; anything else reads zero. */
export function countOrZero(value: unknown): number {
  if (typeof value !== "number" || !Number.isFinite(value)) return 0;
  return Math.max(0, Math.round(value));
}

/**
 * The sheet's title, naming the provider it is scoped to (issue 455):
 * `Disconnect Intervals.icu?`, `Disconnect Strava?`, `Disconnect Garmin
 * Connect?`.
 */
export function disconnectTitle(destination: string): string {
  return `${t("screens.sync.disconnect.titlePrefix")} ${destinationLabel(providerOf(destination))}?`;
}

/**
 * The sheet's footnote of one provider (issue 455): what Disconnect removes —
 * only that provider's key/token and its switches; the queue and every ride
 * stay — and that reconnecting needs the key again.
 */
export function disconnectFootnote(destination: string): string {
  const word = providerOf(destination);
  if (word === "strava") return t("screens.sync.disconnect.footnote.strava");
  if (word === "garmin") return t("screens.sync.disconnect.footnote.garmin");
  return t("screens.sync.disconnect.footnote.intervals");
}

/**
 * The sheet's body line from `SyncStatusDto.queuedCount`: the three-sentence
 * fate-of-the-data copy of the master (singular / plural / nothing waiting).
 */
export function disconnectBodyText(queuedCount: unknown): string {
  const count = countOrZero(queuedCount);
  const dot = t("screens.sync.disconnect.nothingDeleted");
  if (count === 0) {
    return [
      t("screens.sync.disconnect.leadNone"),
      t("screens.sync.disconnect.fateNone"),
      dot
    ].join(" ");
  }
  const lead = `${count} ${
    count === 1
      ? t("screens.sync.disconnect.leadOne")
      : t("screens.sync.disconnect.leadOther")
  }`;
  const fate =
    count === 1
      ? t("screens.sync.disconnect.fateOne")
      : t("screens.sync.disconnect.fateOther");
  return [lead, fate, dot].join(" ");
}

interface DisconnectSheetParts {
  readonly shell: DialogShell;
  readonly form: DialogForm;
  readonly rows: HTMLDivElement;
  readonly pendingValue: HTMLSpanElement;
  readonly conflictValue: HTMLSpanElement;
  readonly retryValue: HTMLSpanElement;
  readonly footnote: HTMLParagraphElement;
  readonly failure: HTMLParagraphElement;
}

export class DisconnectSheet extends SbElement {
  static readonly observedAttributes = ["busy", "failure"];
  static override readonly booleanAttributes = ["busy"];

  #queuedCount = 0;
  #conflictCount = 0;
  #destination = "intervals";
  #busy = false;
  #failure = "";
  #parts: DisconnectSheetParts | null = null;

  /** Escape closes the sheet wherever the focus sits (the dialog pattern). */
  override connectedCallback(): void {
    super.connectedCallback();
    document.addEventListener("keydown", this.onKeydown);
  }

  disconnectedCallback(): void {
    document.removeEventListener("keydown", this.onKeydown);
  }

  /** The queued count shown (`SyncStatusDto.queuedCount`). */
  get queuedCount(): number {
    return this.#queuedCount;
  }

  /** The conflict count shown (`SyncStatusDto.conflictCount`). */
  get conflictCount(): number {
    return this.#conflictCount;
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

  /** Feed the sheet the two counts of `sync_status`. */
  setCounts(queuedCount: unknown, conflictCount: unknown): void {
    this.#queuedCount = countOrZero(queuedCount);
    this.#conflictCount = countOrZero(conflictCount);
    this.requestRender();
  }

  /** The provider the sheet is scoped to (`intervals` by default, issue 455). */
  get destination(): string {
    return this.#destination;
  }

  /** Scope the sheet to one provider: its title and footnote name it. */
  setDestination(destination: unknown): void {
    const next = providerOf(destination);
    if (next === this.#destination) return;
    this.#destination = next;
    this.requestRender();
  }

  /** Drop the shown counts (the screen calls it when the sheet closes). */
  clear(): void {
    this.#queuedCount = 0;
    this.#conflictCount = 0;
    this.#destination = "intervals";
    this.#failure = "";
    this.#busy = false;
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-disconnect-sheet");
    const parts = this.ensureParts();

    parts.shell.applyProps({ dismissName: DISCONNECT_ACTIONS.close });
    parts.form.applyProps({
      title: disconnectTitle(this.#destination),
      body: disconnectBodyText(this.#queuedCount),
      closable: true,
      closeLabel: t("screens.sync.disconnect.closeLabel"),
      closeName: DISCONNECT_ACTIONS.close,
      primaryLabel: t("screens.sync.disconnect.keepConnected"),
      primaryName: DISCONNECT_ACTIONS.keepConnected,
      primaryDisabled: this.#busy,
      secondaryLabel: t("screens.sync.disconnect.confirm"),
      secondaryName: DISCONNECT_ACTIONS.confirm
    });

    parts.pendingValue.textContent = String(this.#queuedCount);
    parts.conflictValue.textContent = String(this.#conflictCount);
    parts.retryValue.textContent = t("screens.sync.disconnect.rowOn");
    parts.footnote.textContent = disconnectFootnote(this.#destination);

    const showFailure = this.#failure !== "";
    parts.failure.hidden = !showFailure;
    parts.failure.textContent = showFailure ? this.#failure : "";
  }

  private ensureParts(): DisconnectSheetParts {
    if (this.#parts !== null) return this.#parts;

    const shell = document.createElement("sb-dialog-shell") as DialogShell;
    shell.classList.add("sb-disconnect-sheet__shell");
    const form = document.createElement("sb-dialog-form") as DialogForm;
    form.classList.add("sb-disconnect-sheet__form");
    shell.cardSlot.append(form);

    const rows = document.createElement("div");
    rows.className = "sb-disconnect-sheet__rows";

    const row = (
      labelKey:
        | "screens.sync.disconnect.pendingLabel"
        | "screens.sync.disconnect.conflictLabel"
        | "screens.sync.disconnect.retryLabel",
      valueClass: string
    ): { element: HTMLDivElement; value: HTMLSpanElement } => {
      const element = document.createElement("div");
      element.className = "sb-disconnect-sheet__row";
      const label = document.createElement("span");
      label.className = "sb-disconnect-sheet__row-label";
      label.textContent = t(labelKey);
      const value = document.createElement("span");
      value.className = valueClass;
      element.append(label, value);
      return { element, value };
    };

    const pending = row("screens.sync.disconnect.pendingLabel", "sb-disconnect-sheet__row-value");
    const conflict = row("screens.sync.disconnect.conflictLabel", "sb-disconnect-sheet__row-value");
    const retry = row("screens.sync.disconnect.retryLabel", "sb-disconnect-sheet__row-value");
    rows.append(pending.element, conflict.element, retry.element);

    const footnote = document.createElement("p");
    footnote.className = "sb-disconnect-sheet__footnote";

    const failure = document.createElement("p");
    failure.className = "sb-disconnect-sheet__failure";
    failure.setAttribute("role", "alert");
    failure.hidden = true;

    form.bodySlot.append(rows, footnote, failure);

    this.replaceChildren(shell);
    this.#parts = {
      shell,
      form,
      rows,
      pendingValue: pending.value,
      conflictValue: conflict.value,
      retryValue: retry.value,
      footnote,
      failure
    };
    return this.#parts;
  }

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    this.emit("sb-action", { name: DISCONNECT_ACTIONS.close });
  };
}

if (!customElements.get("sb-disconnect-sheet")) {
  customElements.define("sb-disconnect-sheet", DisconnectSheet);
}
