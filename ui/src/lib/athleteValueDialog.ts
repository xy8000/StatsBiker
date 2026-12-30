// <sb-athlete-value-dialog> — the athlete-value proposal dialog of the Sync
// screen (UI-49, v0.4 implementation plan order 50; SYNC-15, NFR-45; BE-84).
//
// Non-contract composition under `ui/src/lib/` (the credential-dialog /
// field-mapping-sheet pattern): the contract DialogShell (scrim + centred card)
// around the contract DialogForm (title, body slot, the Accept / Decline
// action row) and a body board the dialog fills from the `athleteValues`
// record. It is the card only — the calling screen attaches it while open and
// detaches it on any answer. It holds no state of its own beyond the record it
// is fed (`setValues(dto)`):
//
//   - the overline `INTERVALS.ICU · PROPOSED VALUE` (the proposal's destination
//     display name + `Proposed value`, uppercased by the stylesheet);
//   - the proposed value as the big figure (`270 W`, the core's whole watts);
//   - the meta line `Source Intervals.icu · fetched 09:30` (plus `updated
//     09:29` when the destination exposes its own `updated` instant);
//   - the conflict statement when the two values differ: both values with
//     their timestamps (`On this device` / `At Intervals.icu`), which one is
//     the newer one, and which one would win — the stored local value stays
//     until the athlete accepts (NFR-45: 0 silent overwrites);
//   - the accept note: `Accepting writes this value as your FTP. It applies
//     from the next segment boundary.` (WKT-16's confirmed write);
//   - `Accept` (primary) emits `ATHLETE_VALUE_ACTIONS.accept` — the screen
//     calls `accept_athlete_value_proposal {}`, an ordinary confirmed FTP
//     write; `Decline` (secondary) emits `ATHLETE_VALUE_ACTIONS.decline` — the
//     screen calls `decline_athlete_value_proposal {}` and the stored value is
//     untouched;
//   - the close control, the scrim tap and Escape emit
//     `ATHLETE_VALUE_ACTIONS.close` — nothing is written;
//   - the refusal line under the note (`""` hides it): a refused answer stays
//     in the open dialog.
//
// Props:
//   busy     the screen's command guard — while an answer runs a second press
//            is ignored and the actions carry `data-busy`;
//   failure  the refusal line (`""` hides it).
//
// Every colour, type step, radius and spacing resolves from the token layer;
// no colour literal, no new token.

import "./athleteValueDialog.css";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { SectionLabel } from "../components/SectionLabel";
import { t } from "../copy/strings";
import type { AthleteValueConflictDto, AthleteValuesDto } from "../ipc";
import { SbElement } from "./element";
import { formatClockTime } from "./format";
import {
  athleteValueSourceLabel,
  athleteWattText,
  destinationLabel
} from "./syncWords";

/** The sb-action names the proposal dialog emits (the screen answers them). */
export const ATHLETE_VALUE_ACTIONS = {
  /** `Accept` — the confirmed FTP write (`accept_athlete_value_proposal {}`). */
  accept: "athleteValueAccept",
  /** `Decline` — leaves the stored value untouched (`decline_athlete_value_proposal {}`). */
  decline: "athleteValueDecline",
  /** Close control, scrim tap, Escape — nothing written. */
  close: "athleteValueClose"
} as const;

/** The dialog's overline: `Intervals.icu · Proposed value` (uppercased by SectionLabel). */
export function proposalOverline(destination: string): string {
  const dot = t("screens.sync.line.separator");
  return `${destinationLabel(destination)}${dot}${t("screens.sync.athleteValues.dialog.overline")}`;
}

/**
 * The proposal's meta line: `Source Intervals.icu · fetched 09:30` — plus
 * `updated 09:29` when the destination exposes its own `updated` instant of
 * the value. Each part only when the DTO carries it.
 */
export function proposalMetaText(proposal: AthleteValuesDto["proposal"]): string {
  const p = proposal ?? null;
  if (p === null) return "";
  const dot = t("screens.sync.line.separator");
  const dialog = "screens.sync.athleteValues.dialog";
  const sourceLabel = t(`${dialog}.source`);
  const parts: string[] = [`${sourceLabel} ${athleteValueSourceLabel(p.source)}`];
  const fetched = formatClockTime(p.fetchedAtEpochMs);
  if (fetched !== "") parts.push(`${t(`${dialog}.fetched`)} ${fetched}`);
  const updated = formatClockTime(p.remoteUpdatedAtEpochMs ?? null);
  if (updated !== "") parts.push(`${t(`${dialog}.updated`)} ${updated}`);
  return parts.join(dot);
}

/** The local side of the conflict: `250 W · Local · 09:12` (or `200 W · Default`). */
export function conflictLocalText(conflict: AthleteValueConflictDto): string {
  const dot = t("screens.sync.line.separator");
  const parts: string[] = [
    athleteWattText(conflict.localFtpW),
    athleteValueSourceLabel(conflict.localSource)
  ];
  const clock = formatClockTime(conflict.localAtEpochMs ?? null);
  if (clock !== "") parts.push(clock);
  return parts.join(dot);
}

/** The remote side of the conflict: `270 W · updated 09:29` (no clock when undated). */
export function conflictRemoteText(conflict: AthleteValueConflictDto): string {
  const parts: string[] = [athleteWattText(conflict.remoteFtpW)];
  const clock = formatClockTime(conflict.remoteAtEpochMs ?? null);
  if (clock !== "") {
    parts.push(`${t("screens.sync.athleteValues.dialog.updated")} ${clock}`);
  }
  return parts.join(t("screens.sync.line.separator"));
}

/** Which timestamp is the later one, in the dialog's own words. */
export function conflictNewerText(newer: string): string {
  const dialog = "screens.sync.athleteValues.dialog";
  if (newer === "local") return t(`${dialog}.newerLocal`);
  if (newer === "remote") return t(`${dialog}.newerRemote`);
  if (newer === "same") return t(`${dialog}.newerSame`);
  return t(`${dialog}.newerUnknown`);
}

/** Which value would win — the stored local one until the athlete accepts (NFR-45). */
export function conflictWinnerText(winner: string): string {
  return winner === "remote"
    ? t("screens.sync.athleteValues.dialog.winnerRemote")
    : t("screens.sync.athleteValues.dialog.winnerLocal");
}

interface AthleteValueDialogParts {
  readonly shell: DialogShell;
  readonly form: DialogForm;
  readonly overline: SectionLabel;
  readonly value: HTMLParagraphElement;
  readonly meta: HTMLParagraphElement;
  readonly conflict: HTMLDivElement;
  readonly localLabel: HTMLSpanElement;
  readonly localValue: HTMLSpanElement;
  readonly remoteLabel: HTMLSpanElement;
  readonly remoteValue: HTMLSpanElement;
  readonly newer: HTMLParagraphElement;
  readonly winner: HTMLParagraphElement;
  readonly note: HTMLParagraphElement;
  readonly failure: HTMLParagraphElement;
}

export class AthleteValueDialog extends SbElement {
  static readonly observedAttributes = ["busy", "failure"];
  static override readonly booleanAttributes = ["busy"];

  #busy = false;
  #failure = "";
  #values: AthleteValuesDto | null = null;
  #parts: AthleteValueDialogParts | null = null;

  /** Escape closes the dialog wherever the focus sits (the dialog pattern). */
  override connectedCallback(): void {
    super.connectedCallback();
    document.addEventListener("keydown", this.onKeydown);
  }

  disconnectedCallback(): void {
    document.removeEventListener("keydown", this.onKeydown);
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

  /** The athlete-value record the dialog prints, or null before one arrived. */
  get values(): AthleteValuesDto | null {
    return this.#values;
  }

  /** Feed the dialog the athlete-value record the screen holds. */
  setValues(dto: AthleteValuesDto | null): void {
    this.#values = dto === null ? null : structuredClone(dto);
    this.requestRender();
  }

  /** Drop the shown record (the screen calls it when the dialog closes). */
  clear(): void {
    this.#values = null;
    this.#failure = "";
    this.#busy = false;
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-athlete-value-dialog");
    const parts = this.ensureParts();
    const values = this.#values;
    const proposal = values?.proposal ?? null;
    const conflict = values?.conflict ?? null;
    const dialog = "screens.sync.athleteValues.dialog";

    parts.shell.applyProps({ dismissName: ATHLETE_VALUE_ACTIONS.close });
    parts.form.applyProps({
      title: t(`${dialog}.title`),
      body: "",
      closable: true,
      closeLabel: t(`${dialog}.closeLabel`),
      closeName: ATHLETE_VALUE_ACTIONS.close,
      primaryLabel: t(`${dialog}.accept`),
      primaryName: ATHLETE_VALUE_ACTIONS.accept,
      secondaryLabel: t(`${dialog}.decline`),
      secondaryName: ATHLETE_VALUE_ACTIONS.decline,
      primaryDisabled: this.#busy
    });

    parts.overline.applyProps({
      label: proposalOverline(proposal?.destination ?? values?.destination ?? "")
    });

    parts.value.textContent = proposal === null ? "" : athleteWattText(proposal.valueW);
    parts.meta.textContent = proposal === null ? "" : proposalMetaText(proposal);

    const showConflict = proposal !== null && conflict !== null;
    parts.conflict.hidden = !showConflict;
    if (showConflict && conflict !== null) {
      parts.localLabel.textContent = t(`${dialog}.localSide`);
      parts.localValue.textContent = conflictLocalText(conflict);
      parts.remoteLabel.textContent = t(`${dialog}.remoteSide`);
      parts.remoteValue.textContent = conflictRemoteText(conflict);
      parts.newer.textContent = conflictNewerText(conflict.newer);
      parts.winner.textContent = conflictWinnerText(conflict.winner);
    } else {
      parts.localLabel.textContent = "";
      parts.localValue.textContent = "";
      parts.remoteLabel.textContent = "";
      parts.remoteValue.textContent = "";
      parts.newer.textContent = "";
      parts.winner.textContent = "";
    }

    const note = proposal === null ? "" : t(`${dialog}.acceptNote`);
    parts.note.hidden = note === "";
    parts.note.textContent = note;

    const showFailure = this.#failure !== "";
    parts.failure.hidden = !showFailure;
    parts.failure.textContent = showFailure ? this.#failure : "";
  }

  private ensureParts(): AthleteValueDialogParts {
    if (this.#parts !== null) return this.#parts;

    const shell = document.createElement("sb-dialog-shell") as DialogShell;
    shell.classList.add("sb-athlete-value-dialog__shell");
    const form = document.createElement("sb-dialog-form") as DialogForm;
    form.classList.add("sb-athlete-value-dialog__form");
    shell.cardSlot.append(form);

    const overline = document.createElement("sb-section-label") as SectionLabel;
    overline.classList.add("sb-athlete-value-dialog__overline");

    const value = document.createElement("p");
    value.className = "sb-athlete-value-dialog__value";

    const meta = document.createElement("p");
    meta.className = "sb-athlete-value-dialog__meta";

    const conflict = document.createElement("div");
    conflict.className = "sb-athlete-value-dialog__conflict";
    conflict.hidden = true;
    const localSide = document.createElement("div");
    localSide.className = "sb-athlete-value-dialog__side";
    const localLabel = document.createElement("span");
    localLabel.className = "sb-athlete-value-dialog__side-label";
    const localValue = document.createElement("span");
    localValue.className = "sb-athlete-value-dialog__side-value";
    localSide.append(localLabel, localValue);
    const remoteSide = document.createElement("div");
    remoteSide.className = "sb-athlete-value-dialog__side";
    const remoteLabel = document.createElement("span");
    remoteLabel.className = "sb-athlete-value-dialog__side-label";
    const remoteValue = document.createElement("span");
    remoteValue.className = "sb-athlete-value-dialog__side-value";
    remoteSide.append(remoteLabel, remoteValue);
    const newer = document.createElement("p");
    newer.className = "sb-athlete-value-dialog__statement";
    const winner = document.createElement("p");
    winner.className = "sb-athlete-value-dialog__statement";
    conflict.append(localSide, remoteSide, newer, winner);

    const note = document.createElement("p");
    note.className = "sb-athlete-value-dialog__note";
    note.hidden = true;

    const failure = document.createElement("p");
    failure.className = "sb-athlete-value-dialog__failure";
    failure.setAttribute("role", "alert");
    failure.hidden = true;

    form.bodySlot.append(overline, value, meta, conflict, note, failure);

    this.replaceChildren(shell);
    this.#parts = {
      shell,
      form,
      overline,
      value,
      meta,
      conflict,
      localLabel,
      localValue,
      remoteLabel,
      remoteValue,
      newer,
      winner,
      note,
      failure
    };
    return this.#parts;
  }

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    this.emit("sb-action", { name: ATHLETE_VALUE_ACTIONS.close });
  };
}

if (!customElements.get("sb-athlete-value-dialog")) {
  customElements.define("sb-athlete-value-dialog", AthleteValueDialog);
}
