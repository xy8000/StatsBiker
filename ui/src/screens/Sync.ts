// <sb-screen-sync> — L10 Sync (wide) / 12 Sync (compact) (UI-37, v0.4
// implementation plan order 20; SYNC-07, SYNC-16, SYNC-02, SYNC-06; Q49 = a,
// Q50 = c, Q51 = a).
//
// Built from the written record (Penpot is out of the infrastructure since
// 2026-12-20): `docs/penpot/dsn-07-sync.md` (the 2026-12-12 titles and
// headers, the 2026-12-15 five-row queue) and the card's scope:
//
//   - header: title `Sync` — or the connection's catalogue name on a scoped
//     page (issue 657: the Settings SYNC rows open the same shared screen
//     with a `provider` route context, and only that provider's section is
//     drawn; a direct mount without one keeps the unscoped page). Compact:
//     the contract ScreenHeaderPhone with the
//     back control and the `⟳` action slot (glyph = accessible name `Sync
//     now`); wide: the LaptopShell header — `Sync` with the aggregate state
//     line as its subtitle (`setHeader`), no header action. The wide primary
//     `Sync now` sits in the LaptopShell footer (`setFooterAction`, ISSUE-249;
//     Operator finding V17-1, 2026-12-25), disabled while the screen is busy.
//     All of them call `sync_now()` and re-read `sync_status()`;
//   - the aggregate state line (`1 conflict · 3 waiting`, or the state word
//     when nothing waits): the phone body line, the wide header subtitle;
//   - one section per provider (issue 455; Operator findings 1-4): the
//     `Destinations` overline over three
//     `section.sb-screen-sync__provider[data-destination]` blocks —
//     Intervals.icu, Strava, Garmin Connect. Every section owns its destination
//     row (name, state word with its tone bubble and spinner, `synced HH:MM` /
//     the newest upload's identity / `Pull-only · JSON, FIT`), its own
//     credential line and its own `Disconnect`; nothing of one provider sits
//     outside its section and a provider the status does not carry is not
//     drawn. The state bubble carries the Devices pattern's tone (`data-tone`:
//     success green when synced, warning while queued/conflicting, danger when
//     failed — Operator finding V17-4, 2026-12-25);
//   - Intervals.icu's own options: ONE switch row — `Ride upload` (Q49 = a:
//     the core, the contract and the store keep all four rows; the screen
//     renders the `rideUpload` row only) as the contract ToggleRow with the
//     non-contract switch control (ui/src/lib/switch.ts). Switching off keeps
//     the queued rows and stops the attempts (Q51 = a). Switching on asks once
//     `Upload the N earlier rides?` with `Upload` / `Keep local` (Q50 = c)
//     through the one reusable question dialog (ui/src/lib/questionDialog.ts)
//     when `sync_earlier_count()` > 0; the switch is written only after the
//     answer — a scrim tap or Escape leaves it off — and `Upload` queues the
//     earlier rides through `enqueue_earlier_rides("upload")`;
//   - `QUEUE` overline + one contract QueueRow per `SyncQueueRowDto` (label =
//     `workoutName` or `—`, meta = `<date> · HTTP 429 · next attempt HH:MM ·
//     N attempts` from the DTO's fields, chip = the state word in the five
//     drawn states); the quiet empty line when the queue is empty. The
//     conflict row's sheet and its open action are UI-40's;
//   - the credential surface, one line per provider (UI-38, SYNC-09, Q41 = a;
//     per provider since issue 455): `API key` (Intervals.icu), `OAuth access
//     token` (Strava, entered by hand — no browser OAuth, Operator decision
//     2026-12-27) and `Personal API key` (Garmin Connect), each with the
//     masked / empty / `HTTP 401 · Paused · ••••` word and its own action
//     (`Save key` / `Replace key`, `Save token` / `Replace token`) opening the
//     `<sb-credential-dialog>` (ui/src/lib/credentialDialog.ts) scoped to that
//     provider: the empty state (`No key saved`, purpose line, one masked
//     password field, `Save key`), the saved state (`••••`, `Replace key`,
//     `Turn sync off` on Intervals.icu only) and the rejected state (`HTTP
//     401 · Paused`, `••••`, `Replace key` — `DSN-07 · Credential rejected`).
//     No character of a stored key is rendered anywhere (Operator finding
//     V17-2, 2026-12-25). `Save key` calls `set_credential { destination,
//     apiKey }`, closes the dialog and the screen then attempts the connection
//     by itself through `probe_credential { destination }` (Operator finding
//     V17-3, 2026-12-25): a 200 keeps the synced state, a 401/403 shows the
//     rejected state, a network or other failure shows the failed state with
//     the redacted reason — in THAT provider's row only. While the attempt, an
//     upload or `Sync now` runs a spinner sits beside that row's state word. A
//     keystore-unavailable refusal (the core's `secret store unavailable`,
//     Q41 = a) renders the catalogue line and keeps `none` with the field for
//     the retry; `Turn sync off` calls `set_sync_switch("rideUpload", false)`;
//   - the `Field mapping · Strava · 3 of 4` entry row inside Strava's section
//     (UI-48, SYNC-12; `DSN-07 · Field mapping — Strava — phone`), printed from
//     the status's `fieldMapping` record (`enabledCount` of `fieldCount`,
//     core-computed) and hidden when the status carries no mapping. Pressing it
//     opens the `<sb-field-mapping-sheet>` (ui/src/lib/fieldMappingSheet.ts):
//     the `STRAVA · FIELDS SENT` overline, the four toggle rows in the DSN-07
//     order (Name `Ride title`, Description `Ride notes`, Privacy `Private`,
//     Sport type `Ride`) and the count line. A switch calls
//     `set_field_mapping { destination, field, enabled }` with the row's field
//     word and the asked-for value; the core's answer is the stored mapping
//     after commit — the screen takes it into its status, so the rows, the
//     count line and the `3 of 4` count of the entry row follow. A refusal
//     stays in the sheet; a second press while the write runs is ignored;
//   - the `ATHLETE VALUES` block inside Intervals.icu's section (UI-49,
//     SYNC-15, NFR-45): the overline `Athlete values`, the three-way contract
//     control (`Off` / `Download` / `Two-way`, `cmp / segmented-3`, active =
//     the DTO's `direction`, `Download` the default when enabled — the
//     requirement governs over the frame's `Two-way` active, plan §6 item 1)
//     and the athlete record line (`FTP 250 W · Local · 09:12`, or `FTP 200 W
//     · Default`). A press writes the direction (`set_athlete_value_direction {
//     direction }`) and moves the destination's `metadata` switch with it
//     (`set_sync_switch "metadata"`): the control is the one SYNC-15 setting,
//     and D-V4-8's switch is the gate of the path — with the switch off the
//     control would be inert (Q49 = a keeps the four toggle rows off the
//     screen). Switching it on then runs one athlete-value read
//     (`sync_athlete_values {}`) so a remote value arrives as a proposal;
//     switching to `Off` stops both directions and deletes nothing. A proposal
//     on the table shows the entry row `Intervals.icu proposes FTP 270 W ·
//     Review ›` which opens the `<sb-athlete-value-dialog>`
//     (ui/src/lib/athleteValueDialog.ts): the value, its source and timestamp,
//     the conflict statement (both values with their timestamps, the newer
//     word and `The local value stays until you accept`), `Accept`
//     (`accept_athlete_value_proposal {}` — an ordinary confirmed FTP write
//     through WKT-16's path) and `Decline` (`decline_athlete_value_proposal
//     {}` — the stored value untouched). A refused answer stays in the dialog;
//   - the `Garmin Connect` section and its queue row (UI-49, SYNC-10; issue
//     455): the pull-only destination of the status's `garminImport` record —
//     its personal API key line, its state word with the tone bubble and the
//     fixed identity line `Pull-only · JSON, FIT`, no upload switch — and,
//     once the destination is configured or a run is recorded, its queue row
//     (`Garmin Connect`, the last import run's counts and instant). The
//     master's `Importing` chip and its `12 of 40 · cancel?` progress have no
//     bearer (BE-83's import is one-shot; RC-11 carries no progress or cancel
//     type — plan §6 item 17);
//   - `Disconnect` per provider (UI-41, SYNC-16, Q42 = a; issue 455): the one
//     global bottom footer is gone. Every provider's section carries its own
//     `Disconnect · N rides unsynced` (or plain `Disconnect`) from THAT
//     destination's queue count, drawn only while the provider holds a
//     credential. Pressing it opens the `<sb-disconnect-sheet>`
//     (ui/src/lib/disconnectSheet.ts) scoped to it — title `Disconnect
//     <provider>?`, that provider's counts and its own footnote — and
//     `Disconnect` calls `disconnect { destination }` (that provider's key is
//     deleted, its credential record cleared, its four switches off; every
//     other provider, the queue rows and every ride stay). `Keep connected`
//     sends nothing; the screen renders the answered status.
//
// Reads: `sync_status()` on mount; `sync_now()` + `sync_status()` on `Sync
// now`; `set_sync_switch()` (+ `sync_earlier_count()` /
// `enqueue_earlier_rides()`) on the switch; `set_credential(destination, …)`
// then `probe_credential(destination)` on `Save key` / `Save token`;
// `set_field_mapping()` on a Field mapping switch; `set_sync_switch("metadata")`
// + `set_athlete_value_direction()` (+ `sync_athlete_values()`) on the ATHLETE
// VALUES control; `accept_athlete_value_proposal()` /
// `decline_athlete_value_proposal()` on the proposal dialog;
// `disconnect(destination)` on the Disconnect sheet's confirm.
// Loading and error are the contract EmptyState; Retry re-reads. Late answers
// are dropped by a generation token.
//
// Recorded conflicts (PR body + README): the card's acceptance names "all
// four switch rows" and the 2026-12-04/12-12 masters draw four; Q49 = a
// (2026-12-22, binding) makes the screen show `Ride upload` only. The masters
// print `synced 4 min ago`; the DTO carries no clock, so the screen prints
// `synced HH:MM` (24-hour, the operator convention). Neither `12 Sync` nor
// `L10 Sync` draws a credential entry; the trigger line is added under the
// destination (UI-38) and moved into each provider's section by issue 455.
// The DTO carries no HTTP status on the credential record, so the rejected
// state prints the master's `HTTP 401`. The 12 Sync master draws one global
// `action-disconnect` footer; issue 455 replaces it with one Disconnect per
// provider section.
//
// Every colour, type step, radius and spacing resolves from the token layer;
// no colour literal, no new token.

import "./Sync.css";
import { EmptyState } from "../components/EmptyState";
import { QueueRow } from "../components/QueueRow";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { SegmentedControlThree } from "../components/SegmentedControlThree";
import { ToggleRow } from "../components/ToggleRow";
import { t } from "../copy/strings";
import {
  acceptAthleteValueProposal,
  declineAthleteValueProposal,
  disconnect,
  enqueueEarlierRides,
  probeCredential,
  repairRide,
  resolveConflict,
  setAthleteValueDirection,
  setCredential,
  setFieldMapping,
  setSyncSwitch,
  syncAthleteValues,
  syncConflict,
  syncEarlierCount,
  syncNow,
  syncStatus,
  toErrorDto,
  type AthleteValuesDto,
  type ConflictChoice,
  type EarlierRidesAnswer,
  type ErrorDto,
  type FieldMappingDto,
  type GarminImportDto,
  type SyncConflictDto,
  type SyncDestinationRowDto,
  type SyncLinkDto,
  type SyncProbeDto,
  type SyncQueueRowDto,
  type SyncStatusDto
} from "../ipc";
import {
  ATHLETE_VALUE_ACTIONS,
  AthleteValueDialog
} from "../lib/athleteValueDialog";
import { CONFLICT_ACTIONS, ConflictSheet } from "../lib/conflictSheet";
import { CREDENTIAL_ACTIONS, CredentialDialog } from "../lib/credentialDialog";
import { SbElement } from "../lib/element";
import {
  DISCONNECT_ACTIONS,
  DisconnectSheet,
  countOrZero
} from "../lib/disconnectSheet";
import {
  FIELD_MAPPING_ACTIONS,
  FieldMappingSheet
} from "../lib/fieldMappingSheet";
import { formatClockTime } from "../lib/format";
import { createSpinner } from "../lib/spinner";
import { QuestionDialog } from "../lib/questionDialog";
import {
  athleteDirectionIndex,
  athleteDirectionWord,
  athleteRecordText,
  credentialLineLabel,
  credentialRecordOf,
  credentialReplaceLabel,
  credentialSaveLabel,
  credentialStateOf,
  credentialSummaryText,
  destinationIdentityText,
  destinationLabel,
  fieldMappingEntryLabel,
  garminQueueRowMeta,
  garminQueueRowVisible,
  isSyncProvider,
  proposalEntryLabel,
  providerOf,
  stateWordLabel,
  SYNC_PROVIDERS,
  type AthleteDirectionWord,
  type SyncProvider
} from "../lib/syncWords";
import {
  UPLOAD_FAILED_ACTIONS,
  UploadFailedSheet
} from "../lib/uploadFailedSheet";
import { formatHistoryWhen } from "./History";
import type { ScreenContext } from "./screen";

/** The sb-action names the Sync screen answers (and emits to the shell). */
export const SYNC_ACTIONS = {
  /** `Sync now` — the compact header `⟳` and the wide shell footer primary. */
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
  promptDismiss: "promptDismiss",
  /** The credential trigger line on the screen — opens the credential surface. */
  credential: "syncCredential",
  /** A `conflict` queue row — reads `sync_conflict` and opens its sheet (UI-40). */
  openConflict: "openConflict",
  /** A `failed` queue row — opens the upload-failed retry-and-repair sheet. */
  openFailed: "openFailed",
  /** The wide `Audit log ›` link (UI-39) — routes to the audit log view. */
  auditLog: "syncAuditLog",
  /** The `Disconnect` button (UI-41) — opens the Disconnect sheet. */
  disconnect: "syncDisconnect",
  /** The `Field mapping · Strava · 3 of 4` entry row (UI-48) — opens its sheet. */
  fieldMapping: "syncFieldMapping",
  /** The ATHLETE VALUES three-way control (UI-49) — `{ index }` carries the segment. */
  athleteDirection: "syncAthleteDirection",
  /** The proposal entry row (UI-49) — opens the proposal dialog. */
  proposal: "syncProposal",
  /** `Connect on this device` (SYNC-16, CLU-23) — opens the key entry as a link takeover. */
  connectHere: "syncConnectHere"
} as const;

/**
 * The shared destination, state and credential words live in
 * `ui/src/lib/syncWords.ts` (UI-39: the audit log and the summary's upload
 * facts print the same words; issue 344: the Settings Sync card prints the same
 * credential line). Re-exported here so the screen's own module stays the one
 * import for its callers and tests.
 */
export {
  credentialLineLabel,
  credentialRecordOf,
  credentialStateOf,
  credentialSummaryText,
  destinationIdentityText,
  destinationLabel,
  fieldMappingEntryLabel,
  providerOf,
  stateWordLabel
};

/** The one destination the Field mapping sheet is drawn for (UI-48, DSN-07). */
export const FIELD_MAPPING_DESTINATION = "strava";

/** The request the ATHLETE VALUES control writes as a segment (UI-49). */
export function athleteActionWord(index: unknown): AthleteDirectionWord {
  return athleteDirectionWord(index);
}

/** The status's athlete-value read (UI-49, SYNC-15), or null when it carries none. */
export function athleteValuesOf(dto: SyncStatusDto): AthleteValuesDto | null {
  return dto.athleteValues ?? null;
}

/** The direction word of the ATHLETE VALUES control from the DTO (`off` without one). */
export function athleteDirectionOf(dto: SyncStatusDto): string {
  return dto.athleteValues?.direction ?? "off";
}

/** The segment index the ATHLETE VALUES control shows active (0 = off, 1 = download, 2 = twoWay). */
export function athleteSelectedIndex(dto: SyncStatusDto): 0 | 1 | 2 {
  return athleteDirectionIndex(athleteDirectionOf(dto));
}

/** The proposal entry row's label; "" when nothing is on the table. */
export function athleteProposalLabel(dto: SyncStatusDto): string {
  return proposalEntryLabel(dto.athleteValues ?? null);
}

/** The status's Garmin Connect record (UI-49, SYNC-10), or null when it carries none. */
export function garminImportOf(dto: SyncStatusDto): GarminImportDto | null {
  return dto.garminImport ?? null;
}

/** The Garmin queue row's meta line (the last import run's counts and instant). */
export function garminQueueMeta(dto: SyncStatusDto): string {
  return garminQueueRowMeta(dto.garminImport ?? null);
}

/** The destination rows of the status: every row the DTO carries, in order. */
export function destinationRows(dto: SyncStatusDto): SyncDestinationRowDto[] {
  return Array.isArray(dto.destinations) ? dto.destinations : [];
}

/** One destination's row of the list, or null when the DTO carries none. */
export function destinationRow(dto: SyncStatusDto, destination: string): SyncDestinationRowDto | null {
  return destinationRows(dto).find((row) => row.destination === destination) ?? null;
}

/**
 * The cluster link state of the Intervals.icu row (SYNC-16, CLU-23; operator
 * decisions 2026-12-29): the DTO carries it on every destination row, `null`
 * when the status does not carry the Intervals.icu row at all.
 */
export function intervalsLinkOf(dto: SyncStatusDto): SyncLinkDto | null {
  return destinationRow(dto, "intervals")?.link ?? null;
}

/** The owner device a link record names, or "" while the link is unowned. */
export function linkOwnerName(link: SyncLinkDto | null): string {
  return typeof link?.ownerDeviceName === "string" ? link.ownerDeviceName : "";
}

/**
 * True while a paired peer owns the Intervals.icu link: this device reads the
 * link read-only (no key here, no requests from here).
 */
export function linkedThroughCluster(link: SyncLinkDto | null): boolean {
  return link?.connectedThroughCluster === true && linkOwnerName(link) !== "";
}

/** The read-only link line of a non-owner: `Connected through cluster · <Device name>`. */
export function linkLineText(link: SyncLinkDto | null): string {
  if (!linkedThroughCluster(link)) return "";
  return `${t("screens.sync.link.throughCluster")}${t("screens.sync.line.separator")}${linkOwnerName(link)}`;
}

/** The inline hint under the disabled link controls of a non-owner device. */
export function linkHintText(link: SyncLinkDto | null): string {
  if (!linkedThroughCluster(link)) return "";
  return `${t("screens.sync.link.hintLead")} ${linkOwnerName(link)}. ${t("screens.sync.link.hintTail")}`;
}

/** True when the Intervals.icu row offers `Connect on this device` (takeover). */
export function linkTakeoverOffered(link: SyncLinkDto | null): boolean {
  return linkedThroughCluster(link) && link?.canConnectHere === true;
}

/**
 * The `Field mapping · Strava · 3 of 4` entry row's label (UI-48, SYNC-12):
 * the entry word, `Strava` and the count the core computed. "" when the status
 * carries no mapping — the row is hidden then.
 */
export function fieldMappingLabel(dto: SyncStatusDto): string {
  const mapping = dto.fieldMapping ?? null;
  if (mapping === null) return "";
  const enabled = Number.isFinite(mapping.enabledCount) ? Math.max(0, Math.round(mapping.enabledCount)) : 0;
  const total = Number.isFinite(mapping.fieldCount) ? Math.max(0, Math.round(mapping.fieldCount)) : 0;
  return fieldMappingEntryLabel(mapping.destination ?? FIELD_MAPPING_DESTINATION, enabled, total);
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

/**
 * The `Disconnect` button's label (UI-41, DSN-07 decision 5; issue 455 per
 * provider): `Disconnect · 2 rides unsynced` from THAT destination's queued
 * count, plain `Disconnect` when nothing waits — the label carries the count
 * so the sheet is never the first warning. The destination's own section
 * draws it; Intervals.icu is the default so the helper keeps its UI-41 shape.
 */
export function disconnectLabel(dto: SyncStatusDto, destination: string = "intervals"): string {
  const queued = destinationCounts(dto, destination).queued;
  const label = t("screens.sync.disconnect.label");
  if (queued === 0) return label;
  const word =
    queued === 1
      ? t("screens.sync.disconnect.unsyncedOne")
      : t("screens.sync.disconnect.unsyncedOther");
  return `${label}${t("screens.sync.line.separator")}${queued} ${word}`;
}

/**
 * One provider's queue counts for its own Disconnect sheet (issue 455):
 * Intervals.icu's are the status's aggregate `queuedCount` / `conflictCount`
 * (the core counts its queue); Strava's come from its destination row
 * (`queuedCount`) and its own conflict rows; Garmin Connect is pull-only and
 * carries only the queue rows that name it. The screen adds no arithmetic
 * beyond counting the DTO's rows.
 */
export function destinationCounts(
  dto: SyncStatusDto,
  destination: string
): { queued: number; conflicts: number } {
  if (providerOf(destination) === "intervals") {
    return { queued: countOrZero(dto.queuedCount), conflicts: countOrZero(dto.conflictCount) };
  }
  const rows = Array.isArray(dto.queue) ? dto.queue : [];
  const mine = rows.filter((row) => row.destination === destination);
  const conflicts = mine.filter((row) => row.state === "conflict").length;
  if (destination === "strava") {
    const row = destinationRow(dto, "strava");
    const queued = row === null ? mine.length : countOrZero(row.queuedCount);
    return { queued, conflicts };
  }
  return { queued: mine.length, conflicts };
}

/** The credential trigger line's action label: `Save key`/`Save token` or `Replace …`. */
export function credentialActionLabel(dto: SyncStatusDto, destination: string = "intervals"): string {
  return credentialStateOf(dto, destination) === "none"
    ? credentialSaveLabel(destination)
    : credentialReplaceLabel(destination);
}

/**
 * The tone of a destination state word — the Devices pattern's bubble tones
 * (Operator finding V17-4, 2026-12-25): `synced` is the success tone (green),
 * `queued` and `conflict` the waiting tone (warning), `failed` the danger tone.
 * `uploading` and `notConfigured` carry no tone (the upload state keeps its
 * brand-toned dot and the spinner marks the work).
 */
export type SyncStateTone = "success" | "warning" | "danger";

export function syncStateTone(state: string): SyncStateTone | "" {
  if (state === "synced") return "success";
  if (state === "queued" || state === "conflict") return "warning";
  if (state === "failed") return "danger";
  return "";
}

/** The probe outcome word the screen understands (`accepted`, `rejected`, `failed`). */
export type SyncProbeOutcome = "accepted" | "rejected" | "failed";

/** Normalise a probe outcome word; an unknown word reads `failed`. */
export function normaliseProbeOutcome(word: unknown): SyncProbeOutcome {
  return word === "accepted" || word === "rejected" ? word : "failed";
}

/**
 * The destination state word the screen shows: a failed or rejected connection
 * attempt (Operator finding V17-3) shows the existing `failed` state, else the
 * status DTO's own word — the screen adds no state of its own.
 */
export function displayedState(dto: SyncStatusDto, probeOutcome: SyncProbeOutcome | null): string {
  if (probeOutcome === "failed" || probeOutcome === "rejected") return "failed";
  return dto.state;
}

/** One provider's state word from the status DTO (issue 455): Intervals.icu is
 * the status's own word, Strava its destination row's, Garmin Connect its
 * import record's. "" when the status carries no such destination. */
export function destinationStateOf(dto: SyncStatusDto, destination: string): string {
  if (destination === "strava") return destinationRow(dto, "strava")?.state ?? "";
  if (destination === "garmin") return dto.garminImport?.state ?? "";
  return dto.state;
}

/** The connection attempt of one provider: its outcome word and redacted reason. */
export interface SyncProbeState {
  readonly destination: SyncProvider;
  readonly outcome: SyncProbeOutcome;
  readonly error: string;
}

/**
 * The state word one provider's row shows: an attempt on THAT destination that
 * ended `rejected` or `failed` shows the existing `failed` state (Operator
 * finding V17-3, per provider since issue 455); an attempt on another
 * destination leaves this row's word alone. Otherwise the DTO's own word for
 * the destination — the screen invents nothing.
 */
export function displayedDestinationState(
  dto: SyncStatusDto,
  destination: string,
  probe: SyncProbeState | null
): string {
  if (
    probe !== null &&
    probe.destination === destination &&
    (probe.outcome === "failed" || probe.outcome === "rejected")
  ) {
    return "failed";
  }
  return destinationStateOf(dto, destination);
}

/** True while a background task runs: the connection attempt, an upload, `Sync now` or a write. */
export function screenBusy(
  dto: SyncStatusDto,
  flags: { busy: boolean; probing: boolean; credentialSaving: boolean }
): boolean {
  return flags.busy || flags.probing || flags.credentialSaving || dto.state === "uploading";
}

/**
 * True when the core refused `set_credential` for want of an OS keystore
 * (Q41 = a: `PortError::SecretUnavailable`, rendered `secret store
 * unavailable`). The screen states the catalogue refusal line for it and
 * keeps the field for the retry; any other refusal prints the core's message.
 */
export function isKeystoreUnavailable(error: ErrorDto): boolean {
  return error.message.toLowerCase().includes("secret store unavailable");
}

/** Which of the sync screen's overlays are open on a live DTO. */
interface SyncOverlays {
  readonly prompt: boolean;
  readonly credential: boolean;
  readonly conflict: boolean;
  readonly failed: boolean;
  readonly disconnect: boolean;
  readonly fieldMapping: boolean;
  readonly proposal: boolean;
}

/** One arrangement marker: the letter while the overlay is open, else empty. */
function syncArrangementMarker(open: boolean, letter: string): string {
  return open ? letter : "";
}

/** The memo key of one composition: the width plus every open overlay's letter. */
function syncArrangementKey(wide: boolean, open: SyncOverlays): string {
  const width = wide ? "wide" : "compact";
  return [
    width,
    syncArrangementMarker(open.prompt, "q"),
    syncArrangementMarker(open.credential, "c"),
    syncArrangementMarker(open.conflict, "x"),
    syncArrangementMarker(open.failed, "u"),
    syncArrangementMarker(open.disconnect, "d"),
    syncArrangementMarker(open.fieldMapping, "f"),
    syncArrangementMarker(open.proposal, "p")
  ].join(":");
}

/** The open overlay dialogs in composition order. */
function syncOverlayChildren(parts: SyncParts, open: SyncOverlays): HTMLElement[] {
  const slots: Array<[boolean, HTMLElement]> = [
    [open.prompt, parts.question],
    [open.credential, parts.credentialDialog],
    [open.conflict, parts.conflictSheet],
    [open.failed, parts.failedSheet],
    [open.disconnect, parts.disconnectSheet],
    [open.fieldMapping, parts.fieldMappingSheet],
    [open.proposal, parts.athleteDialog]
  ];
  const children: HTMLElement[] = [];
  for (const [isOpen, child] of slots) {
    if (isOpen) children.push(child);
  }
  return children;
}

/**
 * One provider's section (issue 455): its destination row (state word, tone
 * bubble, spinner and identity line), its own credential line
 * (`API key` / `OAuth access token` / `Personal API key` with the
 * `Save …`/`Replace …` action) and its own `Disconnect`. The provider's
 * options (ATHLETE VALUES and the upload switch, the Field mapping entry)
 * hang inside this section — nothing of one provider sits outside it.
 */
interface ProviderParts {
  readonly section: HTMLElement;
  readonly row: HTMLDivElement;
  readonly name: HTMLSpanElement;
  readonly spinner: HTMLSpanElement;
  readonly state: HTMLSpanElement;
  readonly identity: HTMLSpanElement;
  readonly link: HTMLParagraphElement;
  readonly credential: HTMLDivElement;
  readonly credentialLabel: HTMLSpanElement;
  readonly credentialValue: HTMLSpanElement;
  readonly credentialAction: HTMLButtonElement;
  readonly linkHint: HTMLParagraphElement;
  readonly connectHere: HTMLButtonElement;
  readonly disconnect: HTMLButtonElement;
}

interface SyncParts {
  readonly header: ScreenHeaderPhone;
  readonly body: HTMLDivElement;
  readonly content: HTMLDivElement;
  readonly stateLine: HTMLParagraphElement;
  readonly destinationsLabel: SectionLabel;
  readonly destinations: HTMLDivElement;
  readonly providers: Readonly<Record<SyncProvider, ProviderParts>>;
  readonly fieldMappingEntry: HTMLButtonElement;
  readonly athlete: HTMLDivElement;
  readonly athleteLabel: SectionLabel;
  readonly athleteControl: SegmentedControlThree;
  readonly athleteRecord: HTMLParagraphElement;
  readonly proposalEntry: HTMLButtonElement;
  readonly toggle: ToggleRow;
  readonly queueLabel: SectionLabel;
  readonly queue: HTMLDivElement;
  readonly queueEmpty: HTMLParagraphElement;
  readonly auditLink: HTMLButtonElement;
  readonly actionError: HTMLParagraphElement;
  readonly loading: EmptyState;
  readonly errorView: EmptyState;
  readonly question: QuestionDialog;
  readonly credentialDialog: CredentialDialog;
  readonly conflictSheet: ConflictSheet;
  readonly failedSheet: UploadFailedSheet;
  readonly disconnectSheet: DisconnectSheet;
  readonly fieldMappingSheet: FieldMappingSheet;
  readonly athleteDialog: AthleteValueDialog;
}

export class ScreenSync extends SbElement {
  static readonly observedAttributes = ["wide"];
  static override readonly booleanAttributes = ["wide"];

  #wide = false;
  #provider: SyncProvider | null = null;
  #parts: SyncParts | null = null;
  #dto: SyncStatusDto | null = null;
  #errorMessage = "";
  #actionError: string | null = null;
  #promptCount: number | null = null;
  #credentialOpen = false;
  #credentialDestination: SyncProvider = "intervals";
  #credentialEntry = false;
  #credentialTakeover = false;
  #credentialSaving = false;
  #credentialRefusal = "";
  #probing = false;
  #probeDestination: SyncProvider | null = null;
  #probeOutcome: SyncProbeOutcome | null = null;
  #probeError = "";
  #conflictRideId: string | null = null;
  #conflictDto: SyncConflictDto | null = null;
  #failedRideId: string | null = null;
  #sheetBusy = false;
  #sheetFailure = "";
  #disconnectOpen = false;
  #disconnectDestination: SyncProvider = "intervals";
  #disconnectBusy = false;
  #disconnectFailure = "";
  #fieldMappingOpen = false;
  #fieldMappingBusy = false;
  #fieldMappingFailure = "";
  #fieldMappingToken = 0;
  #athleteBusy = false;
  #athleteToken = 0;
  #proposalOpen = false;
  #proposalBusy = false;
  #proposalFailure = "";
  #sheetToken = 0;
  #arrangement = "";
  #busy = false;
  #generation = 0;
  #loadToken = 0;
  #toggleToken = 0;

  /** The wide shell header writer (mount passes ScreenContext.setHeader). */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  /**
   * The wide shell footer writer (mount passes ScreenContext.setFooterAction):
   * the LaptopShell footer carries the one `Sync now` primary at the bottom
   * right (ISSUE-249; Operator finding V17-1). An empty label hides the bar.
   */
  public setFooterAction:
    | ((label: string, actionName: string, disabled?: boolean) => void)
    | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  disconnectedCallback(): void {
    // Leaving the route drops every answer still on its way.
    this.#generation += 1;
    this.#toggleToken += 1;
    this.#sheetToken += 1;
    this.#athleteToken += 1;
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

  /**
   * The Sync connection the page is scoped to (issue 657): set from the route's
   * provider context (a Settings SYNC row's action). Null on a direct `sync`
   * mount — the unscoped page draws every connection in `SYNC_PROVIDERS`
   * order, the behaviour before issue 657.
   */
  get provider(): SyncProvider | null {
    return this.#provider;
  }

  set provider(value: string | null) {
    const next = isSyncProvider(value) ? value : null;
    if (next === this.#provider) return;
    this.#provider = next;
    if (next === null) this.removeAttribute("provider");
    else this.reflectString("provider", next);
    this.requestRender();
  }

  /** The page's title: the connection's catalogue name when scoped, else `Sync`. */
  private pageTitle(): string {
    return this.#provider === null ? t("screens.sync.title") : destinationLabel(this.#provider);
  }

  /**
   * The page's state line (the wide header subtitle, the phone's line under the
   * header): the aggregate line on the unscoped page, the open connection's own
   * state word on a scoped page (issue 657).
   */
  private stateLineText(dto: SyncStatusDto): string {
    const provider = this.#provider;
    if (provider === null) return aggregateStateLine(this.shownStatus(dto));
    return stateWordLabel(displayedDestinationState(dto, provider, this.probeState(provider)));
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

  /** True while the credential surface is attached. */
  get credentialOpen(): boolean {
    return this.#credentialOpen;
  }

  /** True while the credential surface shows the key entry form. */
  get credentialEntry(): boolean {
    return this.#credentialEntry;
  }

  /** The credential surface's refusal / error line, or "". */
  get credentialRefusal(): string {
    return this.#credentialRefusal;
  }

  /** True while the connection attempt after a saved key runs (Operator finding V17-3). */
  get probing(): boolean {
    return this.#probing;
  }

  /** The provider whose credential surface is open (`intervals` until one opens). */
  get credentialDestination(): SyncProvider {
    return this.#credentialDestination;
  }

  /** The provider the running connection attempt probes, or null. */
  get probeDestination(): SyncProvider | null {
    return this.#probeDestination;
  }

  /** The provider the open Disconnect sheet is scoped to (`intervals` by default). */
  get disconnectDestination(): SyncProvider {
    return this.#disconnectDestination;
  }

  /** The connection attempt's outcome word, or null before one ran. */
  get probeOutcome(): SyncProbeOutcome | null {
    return this.#probeOutcome;
  }

  /** The connection failure's redacted reason, or "". */
  get probeError(): string {
    return this.#probeError;
  }

  /** True while the conflict sheet is attached (after its `sync_conflict` answer). */
  get conflictOpen(): boolean {
    return this.#conflictDto !== null && this.#conflictRideId !== null;
  }

  /** The conflict record the open sheet shows, or null. */
  get conflictDto(): SyncConflictDto | null {
    return this.#conflictDto;
  }

  /** True while the upload-failed retry-and-repair sheet is attached. */
  get failedOpen(): boolean {
    return this.#failedRideId !== null;
  }

  /** The ride id the failed sheet repairs, or null while it is closed. */
  get failedRideId(): string | null {
    return this.#failedRideId;
  }

  /** True while the Disconnect sheet is attached. */
  get disconnectOpen(): boolean {
    return this.#disconnectOpen;
  }

  /** True while the `disconnect` command runs (the confirm is guarded). */
  get disconnectBusy(): boolean {
    return this.#disconnectBusy;
  }

  /** True while the Field mapping sheet is attached (UI-48). */
  get fieldMappingOpen(): boolean {
    return this.#fieldMappingOpen;
  }

  /** True while `set_field_mapping` runs (a second press is ignored). */
  get fieldMappingBusy(): boolean {
    return this.#fieldMappingBusy;
  }

  /** The Field mapping sheet's refusal line, or "". */
  get fieldMappingFailure(): string {
    return this.#fieldMappingFailure;
  }

  /** True while a direction write / athlete-value run runs (UI-49). */
  get athleteBusy(): boolean {
    return this.#athleteBusy;
  }

  /** True while the proposal dialog is attached (UI-49). */
  get proposalOpen(): boolean {
    return this.#proposalOpen;
  }

  /** True while `accept_athlete_value_proposal` / `decline_…` runs. */
  get proposalBusy(): boolean {
    return this.#proposalBusy;
  }

  /** The proposal dialog's refusal line, or "". */
  get proposalFailure(): string {
    return this.#proposalFailure;
  }

  /** Start the surface: clear the state and read `sync_status()`. */
  begin(): void {
    this.#generation += 1;
    this.#toggleToken += 1;
    this.#sheetToken += 1;
    this.#fieldMappingToken += 1;
    this.#dto = null;
    this.#errorMessage = "";
    this.#actionError = null;
    this.#promptCount = null;
    this.#credentialOpen = false;
    this.#credentialDestination = "intervals";
    this.#credentialEntry = false;
    this.#credentialTakeover = false;
    this.#credentialSaving = false;
    this.#credentialRefusal = "";
    this.#probing = false;
    this.#probeDestination = null;
    this.#probeOutcome = null;
    this.#probeError = "";
    this.#conflictRideId = null;
    this.#conflictDto = null;
    this.#failedRideId = null;
    this.#sheetBusy = false;
    this.#sheetFailure = "";
    this.#disconnectOpen = false;
    this.#disconnectDestination = "intervals";
    this.#disconnectBusy = false;
    this.#disconnectFailure = "";
    this.#fieldMappingOpen = false;
    this.#fieldMappingBusy = false;
    this.#fieldMappingFailure = "";
    this.#athleteBusy = false;
    this.#athleteToken += 1;
    this.#proposalOpen = false;
    this.#proposalBusy = false;
    this.#proposalFailure = "";
    this.#busy = false;
    this.requestRender();
    this.load();
  }

  protected render(): void {
    this.classList.add("sb-screen-sync");
    this.dataset.layout = this.#wide ? "wide" : "compact";
    const parts = this.ensureParts();
    const title = this.pageTitle();
    if (this.#wide) {
      // The LaptopShell owns the header and the rail; the phone header is
      // simply not attached in the wide composition. `Sync now` is the shell
      // footer primary (V17-1), never a header action, and is disabled while
      // the screen is busy.
      this.setHeader?.(title, this.#dto === null ? "" : this.stateLineText(this.#dto));
      this.setFooterAction?.(
        t("screens.sync.syncNow"),
        SYNC_ACTIONS.syncNow,
        this.#busy
      );
    } else {
      this.setFooterAction?.("", "", false);
      parts.header.applyProps({
        title,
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
        this.clearProbe();
        this.applyDto(dto);
      },
      (error: unknown) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.clearProbe();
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

  /** The status the screen draws: a failed/rejected probe of the Intervals.icu
   * destination shows `failed` (V17-3); every provider's own row reads its own
   * attempt through `displayedDestinationState` (issue 455). */
  private shownStatus(dto: SyncStatusDto): SyncStatusDto {
    const outcome = this.#probeDestination === "intervals" ? this.#probeOutcome : null;
    const state = displayedState(dto, outcome);
    return state === dto.state ? dto : { ...dto, state };
  }

  /** Clear the connection attempt's answer (before a fresh read or command). */
  private clearProbe(): void {
    this.#probing = false;
    this.#probeDestination = null;
    this.#probeOutcome = null;
    this.#probeError = "";
  }

  /** The connection attempt one provider's row currently carries, or null. */
  private probeState(destination: SyncProvider): SyncProbeState | null {
    if (this.#probeDestination !== destination) return null;
    const outcome = this.#probeOutcome;
    if (outcome === null) return null;
    return { destination, outcome, error: this.#probeError };
  }

  /** `Sync now`: `sync_now()` then re-read `sync_status()` (the card's flow). */
  private runSyncNow(): void {
    if (this.#busy) return;
    const generation = this.#generation;
    this.#busy = true;
    this.#actionError = null;
    this.clearProbe();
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
    this.clearProbe();
    if (!next) {
      void this.writeSwitch(false, null);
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
        void this.writeSwitch(true, null);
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
  private async writeSwitch(enabled: boolean, answer: EarlierRidesAnswer | null): Promise<void> {
    const generation = this.#generation;
    this.#busy = true;
    this.clearProbe();
    this.requestRender();
    try {
      const switches = await setSyncSwitch("rideUpload", enabled);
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
      const status = await enqueueEarlierRides(answer);
      if (generation !== this.#generation || !this.isConnected) return;
      this.#busy = false;
      this.applyDto(status);
    } catch (error: unknown) {
      if (generation !== this.#generation || !this.isConnected) return;
      this.#busy = false;
      this.#actionError = toErrorDto(error).message;
      this.requestRender();
    }
  }

  /** Apply the switch-on prompt's answer: write the switch on, then upload. */
  private answerPrompt(answer: EarlierRidesAnswer): void {
    if (this.#promptCount === null) return;
    this.#promptCount = null;
    void this.writeSwitch(true, answer);
  }

  /** Close the switch-on prompt without an answer (scrim / Escape). */
  private closePrompt(): void {
    if (this.#promptCount === null) return;
    this.#promptCount = null;
    this.requestRender();
  }

  // ---- credential surface (UI-38, SYNC-09, Q41 = a; per provider #455) -------

  /** Open one provider's credential surface in the state its record names. */
  private openCredential(destination: SyncProvider, takeover = false): void {
    if (this.#dto === null || this.#busy) return;
    this.#credentialDestination = destination;
    this.#credentialOpen = true;
    this.#credentialTakeover = takeover;
    this.#credentialEntry = takeover || credentialStateOf(this.#dto, destination) === "none";
    this.#credentialSaving = false;
    this.#credentialRefusal = "";
    this.requestRender();
  }

  /**
   * `Connect on this device` (SYNC-16, CLU-23): a non-owner device takes the
   * Intervals.icu link over by entering the key here — `set_credential` is both
   * connect and takeover; the key never travels between devices.
   */
  private openTakeover(): void {
    if (this.#dto === null || this.#busy) return;
    if (!linkTakeoverOffered(intervalsLinkOf(this.#dto))) return;
    this.openCredential("intervals", true);
  }

  /** Detach the credential surface (close control, scrim, Escape). */
  private closeCredential(): void {
    if (!this.#credentialOpen) return;
    this.#credentialOpen = false;
    this.#credentialEntry = false;
    this.#credentialTakeover = false;
    this.#credentialSaving = false;
    this.#credentialRefusal = "";
    this.#parts?.credentialDialog.clearKey();
    this.requestRender();
  }

  /** `Replace key` in the saved / rejected state: show the masked entry form. */
  private startReplaceKey(): void {
    if (this.#dto === null || this.#credentialSaving) return;
    this.#credentialEntry = true;
    this.#credentialRefusal = "";
    this.requestRender();
  }

  /** The empty-field refusal word of one provider (`Enter the API key` / `… access token`). */
  private requiredKeyText(destination: SyncProvider): string {
    if (destination === "strava") return t("screens.sync.credential.strava.required");
    if (destination === "garmin") return t("screens.sync.credential.garmin.required");
    return t("screens.sync.credential.required");
  }

  /**
   * `Save key`: read the typed key from the dialog, drop it from the DOM at
   * once and call `set_credential { destination, apiKey }` for the provider
   * whose surface is open. The answer's status re-renders the saved (or
   * rejected) record — the mask `••••` from the state word, no character of
   * the key (V17-2). A keystore refusal (Q41 = a) states the catalogue line
   * and keeps the entry form with `none`; any other refusal prints the core's
   * own message.
   */
  private saveCredential(): void {
    if (this.#dto === null || this.#credentialSaving || !this.#credentialOpen) return;
    const destination = this.#credentialDestination;
    // The surface is only open after render, so its parts (and dialog) exist.
    const dialog = (this.#parts as SyncParts).credentialDialog;
    const apiKey = dialog.keyValue;
    if (apiKey.trim() === "") {
      this.#credentialRefusal = this.requiredKeyText(destination);
      this.requestRender();
      return;
    }
    dialog.clearKey();
    const generation = this.#generation;
    this.#credentialSaving = true;
    this.#credentialRefusal = "";
    this.clearProbe();
    this.requestRender();
    setCredential(destination, apiKey).then(
      (status) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#credentialSaving = false;
        this.#credentialEntry = false;
        this.#credentialRefusal = "";
        // The dialog closes on the saved key so the screen shows the
        // connection attempt it starts next (Operator finding V17-3).
        this.#credentialOpen = false;
        this.applyDto(status);
        this.startProbe(generation, destination);
      },
      (error: unknown) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#credentialSaving = false;
        const refusal = toErrorDto(error);
        this.#credentialRefusal = isKeystoreUnavailable(refusal)
          ? t("screens.sync.credential.noKeystore")
          : refusal.message;
        this.requestRender();
      }
    );
  }

  /**
   * The connection attempt after a key was saved (Operator finding V17-3; per
   * provider since issue 455): `probe_credential { destination }` with the
   * stored key — no ride uploaded. While it runs that provider's row shows the
   * spinner; an accepted key keeps the status (read after the probe), a
   * 401/403 carries the rejected status (`HTTP 401`, `Paused`,
   * `Replace key`), a network or other failure shows the existing failed state
   * with its redacted reason in that destination's row.
   */
  private startProbe(generation: number, destination: SyncProvider): void {
    this.#probing = true;
    this.#probeDestination = destination;
    this.#probeOutcome = null;
    this.#probeError = "";
    this.requestRender();
    probeCredential(destination).then(
      (probe: SyncProbeDto) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#probing = false;
        const outcome = normaliseProbeOutcome(probe?.outcome);
        this.#probeDestination = destination;
        this.#probeOutcome = outcome;
        this.#probeError =
          outcome === "failed" && typeof probe?.errorText === "string" ? probe.errorText : "";
        const status = probe?.status ?? this.#dto;
        if (status !== null && status !== undefined) this.applyDto(status);
        else this.requestRender();
      },
      (error: unknown) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#probing = false;
        this.#probeDestination = destination;
        this.#probeOutcome = "failed";
        this.#probeError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  /** `Turn sync off` (Q51 = a): `set_sync_switch("rideUpload", false)`, then close. */
  private turnSyncOff(): void {
    if (this.#dto === null || this.#busy) return;
    this.closeCredential();
    void this.writeSwitch(false, null);
  }

  // ---- the conflict sheet and the upload-failed sheet (UI-40, SYNC-05/06/08) --

  /**
   * A `conflict` queue row: read `sync_conflict(rideId)` and open the sheet on
   * the answer. A ride with no conflict record is the core's refusal and lands
   * on the screen's action-error line (the sheet opens only on a record).
   */
  private openConflict(rideId: string): void {
    if (this.#dto === null || this.#sheetBusy || rideId === "") return;
    this.#actionError = null;
    this.#sheetFailure = "";
    const generation = this.#generation;
    const token = ++this.#sheetToken;
    this.#sheetBusy = true;
    syncConflict(rideId).then(
      (dto) => {
        if (generation !== this.#generation || token !== this.#sheetToken || !this.isConnected) {
          return;
        }
        this.#sheetBusy = false;
        this.#failedRideId = null;
        this.#conflictRideId = rideId;
        this.#conflictDto = dto;
        this.requestRender();
      },
      (error: unknown) => {
        if (generation !== this.#generation || token !== this.#sheetToken || !this.isConnected) {
          return;
        }
        this.#sheetBusy = false;
        this.#actionError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  /** Detach the conflict sheet without a choice (close / scrim / Escape). */
  private closeConflict(): void {
    if (this.#sheetBusy || this.#conflictRideId === null) return;
    this.#sheetToken += 1;
    this.#conflictRideId = null;
    this.#conflictDto = null;
    this.#sheetFailure = "";
    this.#parts?.conflictSheet.clear();
    this.requestRender();
  }

  /**
   * `Keep local` / `Keep remote` / `Detach`: `resolve_conflict(rideId, choice)`
   * with the contract literal; the sheet closes on the core's answer and the
   * answered status re-renders the screen. A refusal stays in the sheet.
   */
  private chooseConflict(choice: ConflictChoice): void {
    const rideId = this.#conflictRideId;
    if (rideId === null || this.#sheetBusy) return;
    const generation = this.#generation;
    const token = this.#sheetToken;
    this.#sheetBusy = true;
    this.#sheetFailure = "";
    this.requestRender();
    resolveConflict(rideId, choice).then(
      (status) => {
        if (generation !== this.#generation || token !== this.#sheetToken || !this.isConnected) {
          return;
        }
        this.#sheetBusy = false;
        this.#conflictRideId = null;
        this.#conflictDto = null;
        this.#sheetFailure = "";
        this.#parts?.conflictSheet.clear();
        this.applyDto(status);
      },
      (error: unknown) => {
        if (generation !== this.#generation || token !== this.#sheetToken || !this.isConnected) {
          return;
        }
        this.#sheetBusy = false;
        this.#sheetFailure = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  /**
   * A `failed` queue row: open the retry-and-repair sheet for that ride and
   * the status's `queuedCount` (no read — the row is in the status already).
   */
  private openFailed(rideId: string): void {
    const dto = this.#dto;
    if (dto === null || this.#sheetBusy || rideId === "") return;
    const rows = Array.isArray(dto.queue) ? dto.queue : [];
    const row = rows.find((candidate) => candidate.rideId === rideId);
    if (row === undefined) return;
    this.#actionError = null;
    this.#sheetFailure = "";
    this.#conflictRideId = null;
    this.#conflictDto = null;
    this.#failedRideId = rideId;
    this.requestRender();
  }

  /** Detach the upload-failed sheet without a command (close / scrim / Escape). */
  private closeFailed(): void {
    if (this.#sheetBusy || this.#failedRideId === null) return;
    this.#failedRideId = null;
    this.#sheetFailure = "";
    this.#parts?.failedSheet.clear();
    this.requestRender();
  }

  /** `Retry now`: `sync_now()`; closes the sheet on the answered status. */
  private retryFailed(): void {
    if (this.#failedRideId === null || this.#sheetBusy) return;
    const generation = this.#generation;
    const token = this.#sheetToken;
    this.#sheetBusy = true;
    this.#sheetFailure = "";
    this.requestRender();
    syncNow().then(
      (status) => {
        if (generation !== this.#generation || token !== this.#sheetToken || !this.isConnected) {
          return;
        }
        this.#sheetBusy = false;
        this.#failedRideId = null;
        this.#sheetFailure = "";
        this.#parts?.failedSheet.clear();
        this.applyDto(status);
      },
      (error: unknown) => {
        if (generation !== this.#generation || token !== this.#sheetToken || !this.isConnected) {
          return;
        }
        this.#sheetBusy = false;
        this.#sheetFailure = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  /** `Repair`: `repair_ride(rideId)`; closes the sheet on the answered status. */
  private repairFailed(): void {
    const rideId = this.#failedRideId;
    if (rideId === null || this.#sheetBusy) return;
    const generation = this.#generation;
    const token = this.#sheetToken;
    this.#sheetBusy = true;
    this.#sheetFailure = "";
    this.requestRender();
    repairRide(rideId).then(
      (status) => {
        if (generation !== this.#generation || token !== this.#sheetToken || !this.isConnected) {
          return;
        }
        this.#sheetBusy = false;
        this.#failedRideId = null;
        this.#sheetFailure = "";
        this.#parts?.failedSheet.clear();
        this.applyDto(status);
      },
      (error: unknown) => {
        if (generation !== this.#generation || token !== this.#sheetToken || !this.isConnected) {
          return;
        }
        this.#sheetBusy = false;
        this.#sheetFailure = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  // ---- the Disconnect sheet (UI-41, SYNC-16, Q42 = a; per provider #455) ----

  /** Open the Disconnect sheet scoped to one provider and its own counts. */
  private openDisconnect(destination: SyncProvider): void {
    if (this.#dto === null || this.#disconnectBusy) return;
    this.#disconnectDestination = destination;
    this.#disconnectOpen = true;
    this.#disconnectFailure = "";
    this.requestRender();
  }

  /** `Keep connected` (and close / scrim / Escape): nothing is sent or written. */
  private closeDisconnect(): void {
    if (this.#disconnectBusy || !this.#disconnectOpen) return;
    this.#disconnectOpen = false;
    this.#disconnectFailure = "";
    this.#parts?.disconnectSheet.clear();
    this.requestRender();
  }

  /**
   * `Disconnect`: call `disconnect { destination }` for the provider the sheet
   * names (Q42 = a — that provider's key is deleted, its credential record
   * cleared, its four switches off; every other provider, the queue rows and
   * every ride stay). The sheet closes on the core's answer and the screen
   * renders the answered status; a refusal stays in the open sheet.
   */
  private confirmDisconnect(): void {
    if (!this.#disconnectOpen || this.#disconnectBusy || this.#dto === null) return;
    const generation = this.#generation;
    const destination = this.#disconnectDestination;
    this.#disconnectBusy = true;
    this.#disconnectFailure = "";
    this.requestRender();
    disconnect(destination).then(
      (status) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#disconnectBusy = false;
        this.#disconnectOpen = false;
        this.#disconnectFailure = "";
        this.#parts?.disconnectSheet.clear();
        this.applyDto(status);
      },
      (error: unknown) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#disconnectBusy = false;
        this.#disconnectFailure = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  // ---- the Field mapping sheet (UI-48, SYNC-12; DSN-07) --------------------

  /**
   * Open the Field mapping sheet on the status's mapping record (UI-48): the
   * `Field mapping · Strava · 3 of 4` entry row's press. Nothing is read and
   * nothing is written — the sheet is fed the record the status already
   * carries; a status without a mapping opens nothing.
   */
  private openFieldMapping(): void {
    const mapping = this.#dto?.fieldMapping ?? null;
    if (this.#dto === null || mapping === null || this.#fieldMappingBusy) return;
    this.#fieldMappingOpen = true;
    this.#fieldMappingFailure = "";
    this.requestRender();
  }

  /** Close the sheet without a write (close control, scrim, Escape). */
  private closeFieldMapping(): void {
    if (this.#fieldMappingBusy || !this.#fieldMappingOpen) return;
    this.#fieldMappingToken += 1;
    this.#fieldMappingOpen = false;
    this.#fieldMappingFailure = "";
    this.#parts?.fieldMappingSheet.clear();
    this.requestRender();
  }

  /**
   * One field's switch: `set_field_mapping { destination, field, enabled }`
   * (UI-48, SYNC-12; BE-81) with the field word the row carries and the value
   * the press asks for. The core answers the stored mapping after commit; the
   * screen takes it into its status, so the sheet's rows, the `3 of 4` count
   * of the entry row and the count line follow. A refusal stays in the open
   * sheet; a second press while the write runs is ignored.
   */
  private toggleFieldMapping(field: string, enabled: boolean): void {
    const dto = this.#dto;
    const mapping = dto?.fieldMapping ?? null;
    if (dto === null || mapping === null || field === "" || this.#fieldMappingBusy) return;
    const destination = mapping.destination ?? FIELD_MAPPING_DESTINATION;
    const generation = this.#generation;
    const token = ++this.#fieldMappingToken;
    this.#fieldMappingBusy = true;
    this.#fieldMappingFailure = "";
    this.requestRender();
    setFieldMapping(destination, field, enabled).then(
      (answer: FieldMappingDto) => {
        if (generation !== this.#generation || token !== this.#fieldMappingToken || !this.isConnected) {
          return;
        }
        this.#fieldMappingBusy = false;
        this.#fieldMappingFailure = "";
        const current = this.#dto;
        if (current !== null) {
          this.#dto = { ...current, fieldMapping: answer };
          this.#parts?.fieldMappingSheet.setMapping(answer);
          this.requestRender();
        }
      },
      (error: unknown) => {
        if (generation !== this.#generation || token !== this.#fieldMappingToken || !this.isConnected) {
          return;
        }
        this.#fieldMappingBusy = false;
        this.#fieldMappingFailure = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  // ---- the ATHLETE VALUES control and the proposal dialog (UI-49) ----------

  /**
   * A press on the ATHLETE VALUES control (UI-49, SYNC-15): the segment's
   * direction word. Nothing is sent for the already-active segment. The
   * control is the one SYNC-15 setting, so the destination's `metadata`
   * switch (D-V4-8's gate, SYNC-16 `metadata sync`) moves with it:
   * `set_sync_switch("metadata", direction !== "off")`, then
   * `set_athlete_value_direction { direction }` (whose answer is the read
   * after the write). A direction that reads (`download`, `twoWay`) then runs
   * one athlete-value read (`sync_athlete_values {}`) so a remote value
   * arrives as a proposal; `off` makes zero requests and deletes nothing.
   * A second press while the chain runs is ignored.
   */
  private async requestDirection(word: AthleteDirectionWord): Promise<void> {
    const dto = this.#dto;
    if (dto === null || this.#athleteBusy || this.#proposalBusy) return;
    const current = dto.athleteValues?.direction ?? "off";
    if (word === current) return;
    const generation = this.#generation;
    const token = ++this.#athleteToken;
    this.#athleteBusy = true;
    this.#actionError = null;
    this.clearProbe();
    this.requestRender();
    const opening = word !== "off";
    const stale = (): boolean =>
      generation !== this.#generation || token !== this.#athleteToken || !this.isConnected;
    const fail = (error: unknown): void => {
      if (stale()) return;
      this.#athleteBusy = false;
      this.#actionError = toErrorDto(error).message;
      this.requestRender();
    };
    try {
      const switches = await setSyncSwitch("metadata", opening);
      if (stale()) return;
      const currentDto = this.#dto;
      if (currentDto !== null) this.#dto = { ...currentDto, switches };
      const answer = await setAthleteValueDirection(word);
      if (stale()) return;
      const answered = this.#dto;
      if (answered !== null) {
        this.#dto = { ...answered, athleteValues: answer };
      }
      if (!opening) {
        this.#athleteBusy = false;
        this.requestRender();
        return;
      }
      const run = await syncAthleteValues();
      if (stale()) return;
      this.#athleteBusy = false;
      this.applyAthleteRun(run);
    } catch (error: unknown) {
      fail(error);
    }
  }

  /** Apply one athlete-value read answer to the status and re-render. */
  private applyAthleteValues(answer: AthleteValuesDto): void {
    const current = this.#dto;
    if (current !== null) {
      this.#dto = { ...current, athleteValues: answer };
    }
    this.requestRender();
  }

  /**
   * Apply one athlete-value run answer: its state read becomes the screen's
   * athlete-value record; a failed or refused run states its redacted reason
   * on the action-error line. An outcome that proposed a value needs no line
   * — the proposal entry row appears.
   */
  private applyAthleteRun(run: { outcome?: unknown; errorText?: unknown; values?: unknown }): void {
    const values = (run?.values ?? null) as AthleteValuesDto | null;
    if (values !== null && typeof values === "object") {
      this.applyAthleteValues(values);
    } else {
      this.requestRender();
    }
    const outcome = typeof run?.outcome === "string" ? run.outcome : "";
    const reason = typeof run?.errorText === "string" ? run.errorText : "";
    if ((outcome === "failed" || outcome === "authRejected") && reason !== "") {
      this.#actionError = reason;
      this.requestRender();
    }
  }

  /** Open the proposal dialog on the proposal the status carries (UI-49). */
  private openProposal(): void {
    const proposal = this.#dto?.athleteValues?.proposal ?? null;
    if (this.#dto === null || proposal === null || this.#proposalBusy) return;
    this.#proposalOpen = true;
    this.#proposalFailure = "";
    this.requestRender();
  }

  /** Close the proposal dialog without an answer (close control, scrim, Escape). */
  private closeProposal(): void {
    if (this.#proposalBusy || !this.#proposalOpen) return;
    this.#athleteToken += 1;
    this.#proposalOpen = false;
    this.#proposalFailure = "";
    this.#parts?.athleteDialog.clear();
    this.requestRender();
  }

  /**
   * The proposal dialog's two answers (UI-49, SYNC-15, NFR-45): `Accept` is
   * `accept_athlete_value_proposal {}` — an ordinary confirmed FTP write
   * through WKT-16's path (the stored value changes, the next segment boundary
   * picks it up) — and `Decline` is `decline_athlete_value_proposal {}` —
   * the stored value is untouched and the same remote value is not offered
   * again. The core answers the athlete-value state after the write; the
   * dialog closes on it and the screen re-renders that record. A refusal
   * stays in the open dialog.
   */
  private answerProposal(kind: "accept" | "decline"): void {
    if (this.#dto === null || !this.#proposalOpen || this.#proposalBusy) return;
    const generation = this.#generation;
    const token = ++this.#athleteToken;
    this.#proposalBusy = true;
    this.#proposalFailure = "";
    this.requestRender();
    const command =
      kind === "accept" ? acceptAthleteValueProposal : declineAthleteValueProposal;
    command().then(
      (answer: AthleteValuesDto) => {
        if (
          generation !== this.#generation ||
          token !== this.#athleteToken ||
          !this.isConnected
        ) {
          return;
        }
        this.#proposalBusy = false;
        this.#proposalOpen = false;
        this.#proposalFailure = "";
        this.#parts?.athleteDialog.clear();
        this.applyAthleteValues(answer);
      },
      (error: unknown) => {
        if (
          generation !== this.#generation ||
          token !== this.#athleteToken ||
          !this.isConnected
        ) {
          return;
        }
        this.#proposalBusy = false;
        this.#proposalFailure = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  // ---- rendering ------------------------------------------------------------

  private renderBody(parts: SyncParts): void {
    const dto = this.#dto;
    const ready = dto !== null && this.#errorMessage === "";
    const loading = dto === null && this.#errorMessage === "";
    const error = this.#errorMessage !== "";

    if (!ready) {
      this.#promptCount = null;
      this.#credentialOpen = false;
      this.#credentialEntry = false;
      this.#credentialSaving = false;
      this.#credentialRefusal = "";
      this.clearProbe();
      this.#conflictRideId = null;
      this.#conflictDto = null;
      this.#failedRideId = null;
      this.#sheetBusy = false;
      this.#sheetFailure = "";
      this.#disconnectOpen = false;
      this.#disconnectBusy = false;
      this.#disconnectFailure = "";
      this.#fieldMappingOpen = false;
      this.#fieldMappingBusy = false;
      this.#fieldMappingFailure = "";
      this.#athleteBusy = false;
      this.#proposalOpen = false;
      this.#proposalBusy = false;
      this.#proposalFailure = "";
    }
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

    let errorLine = "";
    if (this.#actionError !== null) errorLine = this.#actionError;
    else if (this.#probeOutcome === "failed") errorLine = this.#probeError;
    parts.actionError.hidden = errorLine === "";
    parts.actionError.textContent = errorLine;

    this.renderPrompt(parts);
    this.renderCredential(parts);
    this.renderSheets(parts);
    this.renderDisconnect(parts);
    this.renderFieldMapping(parts);
    this.renderProposal(parts);
  }

  private renderReady(parts: SyncParts, dto: SyncStatusDto): void {
    // The wide header subtitle carries the state line; the phone body
    // prints it under the header. A scoped page (issue 657) carries its own
    // connection's word and hides the DESTINATIONS overline that names the
    // list of all three.
    parts.stateLine.hidden = this.#wide;
    parts.stateLine.textContent = this.stateLineText(dto);
    parts.destinationsLabel.hidden = this.#provider !== null;

    for (const destination of SYNC_PROVIDERS) {
      this.renderProvider(parts.providers[destination], dto, destination);
    }

    this.renderAthleteValues(parts, dto);

    parts.toggle.applyProps({
      label: t("screens.sync.switch.rideUpload"),
      checked: rideUploadEnabled(dto),
      action: SYNC_ACTIONS.toggle
    });

    const mappingLabel = fieldMappingLabel(dto);
    parts.fieldMappingEntry.hidden = mappingLabel === "";
    parts.fieldMappingEntry.textContent = mappingLabel;

    const scope = this.#provider;
    const rows = (Array.isArray(dto.queue) ? dto.queue : []).filter(
      (row) => scope === null || row.destination === scope
    );
    const queueRows: QueueRow[] = rows.map((row) => this.createQueueRow(row));
    const garmin = dto.garminImport ?? null;
    if (
      garmin !== null &&
      garminQueueRowVisible(garmin) &&
      (scope === null || scope === "garmin")
    ) {
      queueRows.push(this.createGarminQueueRow(garmin));
    }
    parts.queue.replaceChildren(...queueRows);
    parts.queueEmpty.hidden = queueRows.length > 0;
    parts.queueEmpty.textContent =
      queueRows.length > 0 ? "" : t("screens.sync.queue.empty");
    // The `Audit log ›` link is the laptop's entry (DSN-07: the phone column
    // has no audit entry; UI-39). The phone keeps the link hidden.
    parts.auditLink.hidden = !this.#wide;
    parts.auditLink.textContent = t("screens.sync.auditLink");
  }

  private createQueueRow(row: SyncQueueRowDto): QueueRow {
    const el = document.createElement("sb-queue-row") as QueueRow;
    el.classList.add("sb-screen-sync__row");
    el.dataset.rideId = row.rideId;
    let action = "";
    if (row.state === "conflict") action = SYNC_ACTIONS.openConflict;
    else if (row.state === "failed") action = SYNC_ACTIONS.openFailed;
    const meta = queueRowMeta(row);
    const shownMeta =
      action === ""
        ? meta
        : [meta, t("screens.sync.queueOpen")].filter((part) => part !== "").join(
            t("screens.sync.queue.separator")
          );
    el.applyProps({
      label: queueRowLabel(row),
      meta: shownMeta,
      state: row.state,
      action
    });
    return el;
  }

  private createGarminQueueRow(garmin: GarminImportDto): QueueRow {
    const el = document.createElement("sb-queue-row") as QueueRow;
    el.classList.add("sb-screen-sync__row", "sb-screen-sync__garmin-row");
    el.applyProps({
      label: destinationLabel("garmin"),
      meta: garminQueueRowMeta(garmin),
      state: garmin.state,
      action: ""
    });
    return el;
  }

  /**
   * The `ATHLETE VALUES` block (UI-49, SYNC-15): the overline, the three-way
   * control with the DTO's direction active (`Download` is the default when
   * the path is enabled — the requirement governs over the frame's `Two-way`
   * active, plan §6 item 1), the athlete record line (`FTP 250 W · Local ·
   * 09:12` / `FTP 200 W · Default`) and the proposal entry row
   * (`Intervals.icu proposes FTP 270 W · Review ›`, hidden when nothing is on
   * the table). The whole block is hidden when the status carries no
   * `athleteValues` record.
   */
  private renderAthleteValues(parts: SyncParts, dto: SyncStatusDto): void {
    const values = dto.athleteValues ?? null;
    parts.athlete.hidden = values === null;
    if (values === null) {
      parts.athleteRecord.textContent = "";
      parts.proposalEntry.hidden = true;
      parts.proposalEntry.textContent = "";
      return;
    }
    parts.athleteLabel.applyProps({ label: t("screens.sync.athleteValues.label") });
    parts.athleteControl.applyProps({
      selected: athleteDirectionIndex(values.direction),
      firstLabel: t("screens.sync.athleteValues.off"),
      secondLabel: t("screens.sync.athleteValues.download"),
      thirdLabel: t("screens.sync.athleteValues.twoWay"),
      action: SYNC_ACTIONS.athleteDirection,
      label: t("screens.sync.athleteValues.label")
    });
    parts.athleteRecord.textContent = athleteRecordText(values);
    const entry = proposalEntryLabel(values);
    parts.proposalEntry.hidden = entry === "";
    parts.proposalEntry.textContent = entry;
  }

  /** Feed the open proposal dialog the athlete-value record and its guard. */
  private renderProposal(parts: SyncParts): void {
    const dto = this.#dto;
    if (!this.#proposalOpen || dto === null) return;
    parts.athleteDialog.applyProps({
      busy: this.#proposalBusy,
      failure: this.#proposalFailure
    });
    parts.athleteDialog.setValues(dto.athleteValues ?? null);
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

  /** Feed the credential surface from the provider's record and the screen's mode. */
  private renderCredential(parts: SyncParts): void {
    const dto = this.#dto;
    if (!this.#credentialOpen || dto === null) return;
    const destination = this.#credentialDestination;
    parts.credentialDialog.applyProps({
      destination,
      state: credentialStateOf(dto, destination),
      entry: this.#credentialEntry,
      saving: this.#credentialSaving,
      refusal: this.#credentialRefusal,
      takeover: this.#credentialTakeover,
      ownerName: this.#credentialTakeover
        ? linkOwnerName(intervalsLinkOf(dto))
        : ""
    });
  }

  /** Feed the open conflict / upload-failed sheet from the screen's state. */
  private renderSheets(parts: SyncParts): void {
    const dto = this.#dto;
    if (dto === null) return;
    if (this.conflictOpen && this.#conflictDto !== null) {
      parts.conflictSheet.applyProps({ busy: this.#sheetBusy, failure: this.#sheetFailure });
      parts.conflictSheet.setConflict(this.#conflictDto);
    }
    const rideId = this.#failedRideId;
    if (rideId !== null) {
      const rows = Array.isArray(dto.queue) ? dto.queue : [];
      const row = rows.find((candidate) => candidate.rideId === rideId);
      if (row === undefined) {
        // The refreshed status no longer carries the failed row: the sheet
        // has nothing to repair and closes (compose runs after this pass).
        this.#failedRideId = null;
        this.#sheetFailure = "";
        parts.failedSheet.clear();
      } else {
        parts.failedSheet.applyProps({ busy: this.#sheetBusy, failure: this.#sheetFailure });
        parts.failedSheet.setFailed(row, dto.queuedCount);
      }
    }
  }

  /** True when the status carries this provider at all (its section is drawn). */
  private providerVisible(dto: SyncStatusDto, destination: SyncProvider): boolean {
    if (destination === "intervals") return true;
    if (destination === "strava") return destinationRow(dto, "strava") !== null;
    return dto.garminImport !== null && dto.garminImport !== undefined;
  }

  /**
   * The identity line of one provider's row: Intervals.icu prints
   * `synced HH:MM` from `lastSyncedAtEpochMs`; Strava the identity of its
   * newest upload (`upload 2847193642 · ride 8f3c2a1b`, or `synced HH:MM`
   * before the first); Garmin Connect its fixed `Pull-only · JSON, FIT`. Only
   * called for a visible provider, so the Strava row exists then.
   */
  private providerIdentityText(dto: SyncStatusDto, destination: SyncProvider): string {
    if (destination === "intervals") return destinationSyncedText(dto);
    if (destination === "strava") {
      return destinationIdentityText(destinationRow(dto, "strava") as SyncDestinationRowDto);
    }
    return t("screens.sync.destinations.pullOnly");
  }

  /** True while background work belongs to this provider's row (spinner). */
  private providerBusy(dto: SyncStatusDto, destination: SyncProvider): boolean {
    const probing = this.#probing && this.#probeDestination === destination;
    const saving =
      this.#credentialSaving && this.#credentialOpen && this.#credentialDestination === destination;
    if (destination === "intervals") {
      return screenBusy(dto, { busy: this.#busy, probing, credentialSaving: saving });
    }
    const state = destinationStateOf(dto, destination);
    return probing || saving || state === "uploading";
  }

  /**
   * One provider's section (issue 455; Operator findings 1-4): the destination
   * row (name, state word with its tone bubble and spinner, the identity
   * line), the provider's own credential line (`API key` / `OAuth access
   * token` / `Personal API key` with its `Save …`/`Replace …` action) and its
   * own `Disconnect`, shown only while a credential is stored. A provider the
   * status does not carry is not drawn.
   */
  private renderProvider(parts: ProviderParts, dto: SyncStatusDto, destination: SyncProvider): void {
    // A scoped page (issue 657) draws only its own connection's section; the
    // other two stay hidden (not scroll-to), their options inside them.
    const visible =
      this.providerVisible(dto, destination) &&
      (this.#provider === null || this.#provider === destination);
    parts.section.hidden = !visible;
    parts.name.textContent = destinationLabel(
      destination === "intervals" ? dto.destination : destination
    );
    const state = displayedDestinationState(dto, destination, this.probeState(destination));
    parts.state.textContent = visible ? stateWordLabel(state) : "";
    if (visible) parts.state.dataset.state = state;
    else delete parts.state.dataset.state;
    // The Devices pattern's bubble tone (Operator finding V17-4): synced is
    // the success bubble, queued/conflict the waiting tone, failed the danger
    // tone; `uploading`/`notConfigured` keep the state dot with no tone. The
    // spinner beside the state marks running background work and steps the
    // dot aside.
    const tone = syncStateTone(state);
    if (tone === "" || !visible) delete parts.state.dataset.tone;
    else parts.state.dataset.tone = tone;
    parts.row.dataset.busy = visible && this.providerBusy(dto, destination) ? "true" : "false";
    const identity = visible ? this.providerIdentityText(dto, destination) : "";
    parts.identity.hidden = identity === "";
    parts.identity.textContent = identity;

    const credentialState = credentialStateOf(dto, destination);
    parts.credentialLabel.textContent = credentialLineLabel(destination);
    parts.credentialValue.textContent = visible ? credentialSummaryText(dto, destination) : "";
    parts.credentialValue.dataset.credentialState = credentialState;
    // The cluster link state (SYNC-16, CLU-23): a device that does not hold the
    // Intervals.icu key reads the link read-only — `Connected through cluster ·
    // <Device name>`, the key entry and Disconnect disabled with the inline
    // hint, and `Connect on this device` underneath to take the link over.
    const link = destination === "intervals" ? intervalsLinkOf(dto) : null;
    const through = visible && linkedThroughCluster(link);
    parts.link.hidden = !through;
    parts.link.textContent = through ? linkLineText(link) : "";
    parts.linkHint.hidden = !through;
    parts.linkHint.textContent = through ? linkHintText(link) : "";
    const takeoverPending =
      this.#credentialSaving &&
      this.#credentialTakeover &&
      this.#credentialDestination === destination;
    const offered = visible && linkTakeoverOffered(link);
    parts.connectHere.hidden = !offered;
    parts.connectHere.disabled = takeoverPending;
    const connectHereKey = takeoverPending
      ? "screens.sync.link.connecting"
      : "screens.sync.link.connectHere";
    parts.connectHere.textContent = offered ? t(connectHereKey) : "";
    parts.connectHere.dataset.linkState = takeoverPending ? "pending" : "idle";
    parts.credentialAction.hidden = !visible;
    parts.credentialAction.disabled = through;
    parts.credentialAction.textContent = visible ? credentialActionLabel(dto, destination) : "";
    parts.credentialAction.dataset.credentialState = credentialState;
    parts.disconnect.hidden = !visible || credentialState === "none";
    parts.disconnect.disabled = this.#disconnectBusy || through;
    parts.disconnect.textContent = visible ? disconnectLabel(dto, destination) : "";
    parts.disconnect.dataset.credentialState = credentialState;
  }

  /** Feed the open Field mapping sheet the status's mapping record. */
  private renderFieldMapping(parts: SyncParts): void {
    const dto = this.#dto;
    if (!this.#fieldMappingOpen || dto === null) return;
    parts.fieldMappingSheet.applyProps({
      busy: this.#fieldMappingBusy,
      failure: this.#fieldMappingFailure
    });
    parts.fieldMappingSheet.setMapping(dto.fieldMapping ?? null);
  }

  /** Feed the open Disconnect sheet its provider and that provider's two counts. */
  private renderDisconnect(parts: SyncParts): void {
    const dto = this.#dto;
    if (!this.#disconnectOpen || dto === null) return;
    const destination = this.#disconnectDestination;
    parts.disconnectSheet.setDestination(destination);
    parts.disconnectSheet.applyProps({
      busy: this.#disconnectBusy,
      failure: this.#disconnectFailure
    });
    const counts = destinationCounts(dto, destination);
    parts.disconnectSheet.setCounts(counts.queued, counts.conflicts);
  }

  /** Attach the layout's children, plus the open dialogs. */
  private compose(parts: SyncParts): void {
    const open = this.openOverlays();
    const arrangement = syncArrangementKey(this.#wide, open);
    if (arrangement === this.#arrangement) return;
    this.#arrangement = arrangement;
    this.replaceChildren(...this.composedChildren(parts, open));
  }

  /** Which of the sync screen's overlays are open on a live DTO. */
  private openOverlays(): SyncOverlays {
    const hasDto = this.#dto !== null;
    return {
      prompt: this.#promptCount !== null,
      credential: this.#credentialOpen && hasDto,
      conflict: this.conflictOpen && hasDto,
      failed: this.#failedRideId !== null && hasDto,
      disconnect: this.#disconnectOpen && hasDto,
      fieldMapping: this.#fieldMappingOpen && hasDto,
      proposal: this.#proposalOpen && hasDto
    };
  }

  /**
   * The phone composition is the header over the body; the Disconnect action
   * lives in each provider's own section (issue 455), so the screen carries no
   * global footer bar any more. The wide L10 composition attaches only the
   * body — the LaptopShell owns the header.
   */
  private composedChildren(parts: SyncParts, open: SyncOverlays): HTMLElement[] {
    const children: HTMLElement[] = this.#wide ? [parts.body] : [parts.header, parts.body];
    children.push(...syncOverlayChildren(parts, open));
    return children;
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

    // The three provider sections (#455; Operator findings 1-4): each is one
    // `section.sb-screen-sync__provider[data-destination]` holding its own
    // destination row, its own credential line and its own Disconnect; the
    // provider's options are appended into its section below.
    const makeProvider = (destination: SyncProvider): ProviderParts => {
      const section = document.createElement("section");
      section.className = "sb-screen-sync__provider";
      section.dataset.destination = destination;

      const row = document.createElement("div");
      row.className = "sb-screen-sync__destination";
      const name = document.createElement("span");
      name.className = "sb-screen-sync__destination-name";
      // The background-work spinner (Operator finding V17-4, the shared busy
      // ring of `ui/src/lib/spinner.ts`, issue 499): shown beside the state
      // word while the connection attempt, an upload or `Sync now` runs;
      // CSS-gated on the destination line's `data-busy`.
      const spinner = createSpinner("sb-screen-sync__spinner");
      const state = document.createElement("span");
      state.className = "sb-screen-sync__destination-state";
      const identity = document.createElement("span");
      identity.className = "sb-screen-sync__destination-synced";
      identity.hidden = true;
      row.append(name, spinner, state, identity);

      const credential = document.createElement("div");
      credential.className = "sb-screen-sync__credential";
      const credentialLabel = document.createElement("span");
      credentialLabel.className = "sb-screen-sync__credential-label";
      const credentialValue = document.createElement("span");
      credentialValue.className = "sb-screen-sync__credential-value";
      const credentialAction = document.createElement("button");
      credentialAction.type = "button";
      credentialAction.className = "sb-screen-sync__credential-action";
      credentialAction.addEventListener("click", this.onCredentialClick);
      credential.append(credentialLabel, credentialValue, credentialAction);

      // The provider's own Disconnect (issue 455; UI-41's sheet scoped to it):
      // drawn only while the provider holds a credential.
      const disconnect = document.createElement("button");
      disconnect.type = "button";
      disconnect.className = "sb-screen-sync__disconnect";
      disconnect.hidden = true;
      disconnect.addEventListener("click", this.onDisconnectClick);

      // The cluster link state of the Intervals.icu row (SYNC-16, CLU-23):
      // `Connected through cluster · <Device name>`, the inline hint under the
      // disabled key entry / Disconnect and the `Connect on this device`
      // takeover action. All three stay hidden on an owning or unowned link.
      const link = document.createElement("p");
      link.className = "sb-screen-sync__link";
      link.hidden = true;
      const linkHint = document.createElement("p");
      linkHint.className = "sb-screen-sync__link-hint";
      linkHint.hidden = true;
      const connectHere = document.createElement("button");
      connectHere.type = "button";
      connectHere.className = "sb-screen-sync__connect-here";
      connectHere.hidden = true;
      connectHere.addEventListener("click", this.onConnectHereClick);

      section.append(row, link, credential, linkHint, connectHere);
      return {
        section,
        row,
        name,
        spinner,
        state,
        identity,
        link,
        credential,
        credentialLabel,
        credentialValue,
        credentialAction,
        linkHint,
        connectHere,
        disconnect
      };
    };
    const intervals = makeProvider("intervals");
    const strava = makeProvider("strava");
    const garmin = makeProvider("garmin");
    strava.section.hidden = true;
    garmin.section.hidden = true;

    // The `DESTINATIONS` block of the screen (UI-48, DSN-07 2026-12-12; per
    // provider since #455): the overline and the three provider sections.
    const destinationsLabel = document.createElement("sb-section-label") as SectionLabel;
    destinationsLabel.classList.add("sb-screen-sync__destinations-label");
    destinationsLabel.applyProps({ label: t("screens.sync.destinations.label") });

    const destinations = document.createElement("div");
    destinations.className = "sb-screen-sync__destinations";
    destinations.append(intervals.section, strava.section, garmin.section);

    // The `Field mapping · Strava · 3 of 4` entry row (UI-48, SYNC-12): a
    // native button on the 44 px target floor, brand-toned text action like
    // the credential trigger's action; it opens the Field mapping sheet.
    const fieldMappingEntry = document.createElement("button");
    fieldMappingEntry.type = "button";
    fieldMappingEntry.className = "sb-screen-sync__field-mapping";
    fieldMappingEntry.hidden = true;
    fieldMappingEntry.addEventListener("click", this.onFieldMappingClick);

    // The `ATHLETE VALUES` block (UI-49, SYNC-15): the overline, the contract
    // three-way control (`Off` / `Download` / `Two-way`) and the athlete
    // record line; the proposal entry row opens the proposal dialog.
    const athlete = document.createElement("div");
    athlete.className = "sb-screen-sync__athlete";
    athlete.hidden = true;
    const athleteLabel = document.createElement("sb-section-label") as SectionLabel;
    athleteLabel.classList.add("sb-screen-sync__athlete-label");
    athleteLabel.applyProps({ label: t("screens.sync.athleteValues.label") });
    const athleteControl = document.createElement("sb-segmented-control-three") as SegmentedControlThree;
    athleteControl.classList.add("sb-screen-sync__athlete-values");
    const athleteRecord = document.createElement("p");
    athleteRecord.className = "sb-screen-sync__athlete-record";
    const proposalEntry = document.createElement("button");
    proposalEntry.type = "button";
    proposalEntry.className = "sb-screen-sync__proposal";
    proposalEntry.hidden = true;
    proposalEntry.addEventListener("click", this.onProposalClick);
    athlete.append(athleteLabel, athleteControl, athleteRecord, proposalEntry);

    const toggle = document.createElement("sb-toggle-row") as ToggleRow;
    toggle.classList.add("sb-screen-sync__toggle");

    // A provider's own options hang inside its own section (#455):
    // Intervals.icu keeps ATHLETE VALUES and the `Ride upload` switch, Strava
    // its Field mapping entry, Garmin Connect is pull-only and has neither —
    // then that provider's own Disconnect closes the section.
    intervals.section.append(athlete, toggle, intervals.disconnect);
    strava.section.append(fieldMappingEntry, strava.disconnect);
    garmin.section.append(garmin.disconnect);

    const queueLabel = document.createElement("sb-section-label") as SectionLabel;
    queueLabel.classList.add("sb-screen-sync__queue-label");
    queueLabel.applyProps({ label: t("screens.sync.queue.label") });

    const queue = document.createElement("div");
    queue.className = "sb-screen-sync__queue";

    const queueEmpty = document.createElement("p");
    queueEmpty.className = "sb-screen-sync__queue-empty";
    queueEmpty.hidden = true;

    // The wide `Audit log ›` text link (DSN-07 L10 Sync `audit-link`; UI-39):
    // a native button on the 44 px target floor, brand-toned, routing to the
    // audit log view with the whole log.
    const auditLink = document.createElement("button");
    auditLink.type = "button";
    auditLink.className = "sb-screen-sync__audit-link";
    auditLink.hidden = true;
    auditLink.addEventListener("click", this.onAuditLinkClick);

    const actionError = document.createElement("p");
    actionError.className = "sb-screen-sync__action-error";
    actionError.setAttribute("role", "alert");
    actionError.hidden = true;

    content.append(
      stateLine,
      destinationsLabel,
      destinations,
      queueLabel,
      queue,
      queueEmpty,
      auditLink,
      actionError
    );

    const loading = document.createElement("sb-empty-state") as EmptyState;
    loading.classList.add("sb-screen-sync__loading");
    loading.hidden = true;

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-sync__error");
    errorView.hidden = true;

    body.append(content, loading, errorView);

    const question = document.createElement("sb-question-dialog") as QuestionDialog;
    question.classList.add("sb-screen-sync__prompt");

    const credentialDialog = document.createElement("sb-credential-dialog") as CredentialDialog;
    credentialDialog.classList.add("sb-screen-sync__credential-dialog");

    const conflictSheet = document.createElement("sb-conflict-sheet") as ConflictSheet;
    conflictSheet.classList.add("sb-screen-sync__conflict-sheet");

    const failedSheet = document.createElement("sb-upload-failed-sheet") as UploadFailedSheet;
    failedSheet.classList.add("sb-screen-sync__failed-sheet");

    const disconnectSheet = document.createElement("sb-disconnect-sheet") as DisconnectSheet;
    disconnectSheet.classList.add("sb-screen-sync__disconnect-sheet");

    const fieldMappingSheet = document.createElement("sb-field-mapping-sheet") as FieldMappingSheet;
    fieldMappingSheet.classList.add("sb-screen-sync__field-mapping-sheet");

    const athleteDialog = document.createElement("sb-athlete-value-dialog") as AthleteValueDialog;
    athleteDialog.classList.add("sb-screen-sync__athlete-dialog");

    this.#parts = {
      header,
      body,
      content,
      stateLine,
      destinationsLabel,
      destinations,
      providers: { intervals, strava, garmin },
      fieldMappingEntry,
      athlete,
      athleteLabel,
      athleteControl,
      athleteRecord,
      proposalEntry,
      toggle,
      queueLabel,
      queue,
      queueEmpty,
      auditLink,
      actionError,
      loading,
      errorView,
      question,
      credentialDialog,
      conflictSheet,
      failedSheet,
      disconnectSheet,
      fieldMappingSheet,
      athleteDialog
    };
    return this.#parts;
  }

  // ---- events ----------------------------------------------------------------

  /** The credential trigger line's native button asks the screen to open that
   * provider's surface (the section's `data-destination` names it). */
  private readonly onCredentialClick = (event: Event): void => {
    this.emit("sb-action", {
      name: SYNC_ACTIONS.credential,
      destination: this.destinationOfEvent(event)
    });
  };

  /** The wide `Audit log ›` link asks the shell for the audit log view. */
  private readonly onAuditLinkClick = (): void => {
    this.emit("sb-action", { name: SYNC_ACTIONS.auditLog, route: "audit" });
  };

  /** A provider's `Disconnect` button asks for the sheet scoped to it. */
  private readonly onDisconnectClick = (event: Event): void => {
    this.emit("sb-action", {
      name: SYNC_ACTIONS.disconnect,
      destination: this.destinationOfEvent(event)
    });
  };

  /** `Connect on this device` (SYNC-16, CLU-23) asks to open the takeover key entry. */
  private readonly onConnectHereClick = (): void => {
    this.emit("sb-action", { name: SYNC_ACTIONS.connectHere, destination: "intervals" });
  };

  /** The provider of the section the click target sits in (`intervals` fallback). */
  private destinationOfEvent(event: Event): SyncProvider {
    const section = (event.currentTarget as Element).closest<HTMLElement>("[data-destination]");
    return providerOf(section?.dataset.destination ?? "");
  }

  /** The provider an `sb-action` detail names (`intervals` when it carries none). */
  private destinationOfDetail(detail: unknown): SyncProvider {
    return providerOf((detail as { destination?: unknown } | null)?.destination);
  }

  /** The `Field mapping · Strava · 3 of 4` entry row opens the mapping sheet. */
  private readonly onFieldMappingClick = (): void => {
    this.emit("sb-action", { name: SYNC_ACTIONS.fieldMapping });
  };

  /** The proposal entry row opens the proposal dialog (UI-49). */
  private readonly onProposalClick = (): void => {
    this.emit("sb-action", { name: SYNC_ACTIONS.proposal });
  };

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
      case SYNC_ACTIONS.credential:
        this.openCredential(this.destinationOfDetail(detail));
        break;
      case SYNC_ACTIONS.connectHere:
        this.openTakeover();
        break;
      case CREDENTIAL_ACTIONS.saveKey:
        this.saveCredential();
        break;
      case CREDENTIAL_ACTIONS.replaceKey:
        this.startReplaceKey();
        break;
      case CREDENTIAL_ACTIONS.turnSyncOff:
        this.turnSyncOff();
        break;
      case CREDENTIAL_ACTIONS.close:
        this.closeCredential();
        break;
      case SYNC_ACTIONS.openConflict:
        this.openConflict(this.rideIdOfEvent(event));
        break;
      case SYNC_ACTIONS.openFailed:
        this.openFailed(this.rideIdOfEvent(event));
        break;
      case CONFLICT_ACTIONS.keepLocal:
        this.chooseConflict("keepLocal");
        break;
      case CONFLICT_ACTIONS.keepRemote:
        this.chooseConflict("keepRemoteMetadata");
        break;
      case CONFLICT_ACTIONS.detach:
        this.chooseConflict("detach");
        break;
      case CONFLICT_ACTIONS.close:
        this.closeConflict();
        break;
      case UPLOAD_FAILED_ACTIONS.retryNow:
        this.retryFailed();
        break;
      case UPLOAD_FAILED_ACTIONS.repair:
        this.repairFailed();
        break;
      case UPLOAD_FAILED_ACTIONS.close:
        this.closeFailed();
        break;
      case SYNC_ACTIONS.disconnect:
        this.openDisconnect(this.destinationOfDetail(detail));
        break;
      case DISCONNECT_ACTIONS.confirm:
        this.confirmDisconnect();
        break;
      case DISCONNECT_ACTIONS.keepConnected:
      case DISCONNECT_ACTIONS.close:
        this.closeDisconnect();
        break;
      case SYNC_ACTIONS.fieldMapping:
        this.openFieldMapping();
        break;
      case FIELD_MAPPING_ACTIONS.toggle: {
        const checked = (detail as { checked?: unknown }).checked;
        this.toggleFieldMapping(this.fieldOfEvent(event), checked === true);
        break;
      }
      case FIELD_MAPPING_ACTIONS.close:
        this.closeFieldMapping();
        break;
      case SYNC_ACTIONS.athleteDirection: {
        const index = (detail as { index?: unknown }).index;
        void this.requestDirection(athleteDirectionWord(index));
        break;
      }
      case SYNC_ACTIONS.proposal:
        this.openProposal();
        break;
      case ATHLETE_VALUE_ACTIONS.accept:
        this.answerProposal("accept");
        break;
      case ATHLETE_VALUE_ACTIONS.decline:
        this.answerProposal("decline");
        break;
      case ATHLETE_VALUE_ACTIONS.close:
        this.closeProposal();
        break;
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  };

  /** The `data-ride-id` of the queue row that raised the event, or "". */
  private rideIdOfEvent(event: Event): string {
    const target = event.target as Element | null;
    if (target === null || typeof target.closest !== "function") return "";
    return target.closest<HTMLElement>("[data-ride-id]")?.dataset.rideId ?? "";
  }

  /** The `data-field` of the mapping row whose switch raised the event, or "". */
  private fieldOfEvent(event: Event): string {
    const target = event.target as Element | null;
    if (target === null || typeof target.closest !== "function") return "";
    return target.closest<HTMLElement>("[data-field]")?.dataset.field ?? "";
  }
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
  screen.dataset.route = ctx.route;
  screen.provider = ctx.provider ?? null;
  screen.wide = ctx.wide === true;
  screen.setHeader = ctx.setHeader ?? null;
  screen.setFooterAction = ctx.setFooterAction ?? null;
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
  active.setFooterAction?.("", "", false);
  active.setFooterAction = null;
  active.remove();
  active = null;
}
