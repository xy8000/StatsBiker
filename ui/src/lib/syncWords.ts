// The sync destination / state / credential words shared by the Sync screen,
// the ride summary's upload facts, the audit log view and the Settings Sync
// card (UI-37, UI-38, UI-39, issue 344; RC-11, D-V4-2, D-V4-9). The DTO carries
// the contract's lower-case literal (`intervals`); the screen prints the
// catalogue's display word.

import { t, type StringKey } from "../copy/strings";
import type { SyncDestinationRowDto, SyncStatusDto } from "../ipc";
import { normaliseCredentialWord, type CredentialWord } from "./credentialDialog";
import { formatClockTime } from "./format";

const DESTINATION_KEYS: Readonly<Record<string, StringKey>> = {
  intervals: "screens.sync.destination.intervals",
  strava: "screens.sync.destination.strava"
};

const FIELD_KEYS: Readonly<Record<string, StringKey>> = {
  name: "screens.sync.fieldMapping.field.name",
  description: "screens.sync.fieldMapping.field.description",
  privacy: "screens.sync.fieldMapping.field.privacy",
  sportType: "screens.sync.fieldMapping.field.sportType"
};

const STATE_KEYS: Readonly<Record<string, StringKey>> = {
  notConfigured: "screens.sync.state.notConfigured",
  queued: "screens.sync.state.queued",
  uploading: "screens.sync.state.uploading",
  synced: "screens.sync.state.synced",
  conflict: "screens.sync.state.conflict",
  failed: "screens.sync.state.failed"
};

/** The destination word as the screens print it (`intervals` → `Intervals.icu`); an unknown word prints as-is. */
export function destinationLabel(destination: string): string {
  const key = DESTINATION_KEYS[destination];
  return key === undefined ? destination : t(key);
}

/** The field word of the Field mapping sheet as it prints it (`sportType` → `Sport type`); an unknown word prints as-is. */
export function fieldMappingFieldLabel(field: string): string {
  const key = FIELD_KEYS[field];
  return key === undefined ? field : t(key);
}

/**
 * The identity line of one destination row (UI-48, SYNC-11/12; DSN-07
 * 2026-12-12 `DESTINATIONS`): the newest upload's identity when the
 * destination has one — `upload 2847193642 · ride 8f3c2a1b` on the Strava
 * tile — else `synced HH:MM` from the row's own upload instant, else "" (a
 * destination that has uploaded nothing yet prints no second line). Both
 * parts come from the DTO; the screen does no arithmetic.
 */
export function destinationIdentityText(row: SyncDestinationRowDto): string {
  const remote = typeof row.remoteId === "string" ? row.remoteId.trim() : "";
  const ride = typeof row.rideId === "string" ? row.rideId.trim() : "";
  if (remote !== "" && ride !== "") {
    return [
      `${t("screens.sync.destinations.upload")} ${remote}`,
      `${t("screens.sync.destinations.ride")} ${ride}`
    ].join(t("screens.sync.line.separator"));
  }
  const clock = formatClockTime(row.lastSyncedAtEpochMs ?? null);
  return clock === "" ? "" : `${t("screens.sync.line.synced")} ${clock}`;
}

/**
 * The `Field mapping · Strava · 3 of 4` entry row's label (UI-48, SYNC-12,
 * DSN-07): the entry word, the destination's display name and the count the
 * core computed (`enabledCount` of `fieldCount`).
 */
export function fieldMappingEntryLabel(destination: string, enabled: number, total: number): string {
  const dot = t("screens.sync.line.separator");
  return [
    t("screens.sync.fieldMapping.entry"),
    destinationLabel(destination),
    `${enabled} ${t("screens.sync.fieldMapping.of")} ${total}`
  ].join(dot);
}

/** The sheet's count line: `3 of 4 fields sent` from the mapping's two counts. */
export function fieldMappingCountText(enabled: number, total: number): string {
  return `${enabled} ${t("screens.sync.fieldMapping.of")} ${total} ${t(
    "screens.sync.fieldMapping.fieldsSent"
  )}`;
}

/** The destination state word as the Sync screen prints it; an unknown word prints as-is. */
export function stateWordLabel(word: string): string {
  const key = STATE_KEYS[word];
  return key === undefined ? word : t(key);
}

/** The credential record's state word of a status DTO (normalised). */
export function credentialStateOf(dto: SyncStatusDto): CredentialWord {
  const record = dto.credential as { state?: unknown } | null | undefined;
  if (record === null || record === undefined || typeof record !== "object") return "none";
  return normaliseCredentialWord(record.state);
}

/**
 * The credential trigger line's value: `No key saved` in the empty state, the
 * bare mask `••••` when saved, and `HTTP 401 · Paused · ••••` in the rejected
 * state (the `DSN-07 · Credential rejected` words over the mask). No character
 * of the stored key is ever rendered (Operator finding V17-2, 2026-12-25): the
 * DTO's `lastFour` stays on the wire, the UI prints the mask word only. The
 * Settings Sync card prints the same words (issue 344).
 */
export function credentialSummaryText(dto: SyncStatusDto): string {
  const state = credentialStateOf(dto);
  if (state === "none") return t("screens.sync.credential.empty");
  const mask = t("screens.sync.credential.mask");
  if (state === "rejected") {
    const dot = t("screens.sync.line.separator");
    return `${t("screens.sync.credential.rejectedHttp")}${dot}${t(
      "screens.sync.credential.rejectedPaused"
    )}${dot}${mask}`;
  }
  return mask;
}
