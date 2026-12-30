// The sync destination / state / credential words shared by the Sync screen,
// the ride summary's upload facts, the audit log view and the Settings Sync
// card (UI-37, UI-38, UI-39, issue 344; RC-11, D-V4-2, D-V4-9). The DTO carries
// the contract's lower-case literal (`intervals`); the screen prints the
// catalogue's display word.

import { t, type StringKey } from "../copy/strings";
import type {
  AthleteValuesDto,
  GarminImportDto,
  SyncCredentialDto,
  SyncDestinationRowDto,
  SyncStatusDto
} from "../ipc";
import { normaliseCredentialWord, type CredentialWord } from "./credentialDialog";
import { formatClockTime } from "./format";

const DESTINATION_KEYS: Readonly<Record<string, StringKey>> = {
  intervals: "screens.sync.destination.intervals",
  strava: "screens.sync.destination.strava",
  garmin: "screens.sync.destination.garmin"
};

/** The three providers the Sync screen draws one section each for (issue 455). */
export type SyncProvider = "intervals" | "strava" | "garmin";

/** Every provider in the screen's order: Intervals.icu, Strava, Garmin Connect. */
export const SYNC_PROVIDERS: readonly SyncProvider[] = ["intervals", "strava", "garmin"];

/** Normalise a destination word to one of the three providers (`intervals` fallback). */
export function providerOf(word: unknown): SyncProvider {
  return word === "strava" || word === "garmin" ? word : "intervals";
}

/**
 * True when the word is one of the three provider words — the strict check the
 * shell uses for the Sync route's `provider` context (issue 657): an absent or
 * unknown word leaves the Sync page unscoped instead of falling back to the
 * first provider.
 */
export function isSyncProvider(word: unknown): word is SyncProvider {
  return word === "intervals" || word === "strava" || word === "garmin";
}

/** The three direction words of the ATHLETE VALUES control, in its drawn order. */
export const ATHLETE_VALUE_DIRECTIONS = ["off", "download", "twoWay"] as const;

/** One of the three direction words the control writes (SYNC-15). */
export type AthleteDirectionWord = (typeof ATHLETE_VALUE_DIRECTIONS)[number];

/** The segment index (`0..2`) of a direction word; an unknown word reads 0 (`off`). */
export function athleteDirectionIndex(word: string): 0 | 1 | 2 {
  const index = ATHLETE_VALUE_DIRECTIONS.indexOf(word as AthleteDirectionWord);
  if (index === 1) return 1;
  if (index === 2) return 2;
  return 0;
}

/** The direction word of a segment index (`0..2`); any other value reads `off`. */
export function athleteDirectionWord(index: unknown): AthleteDirectionWord {
  if (index === 1) return "download";
  if (index === 2) return "twoWay";
  return "off";
}

/** The direction word's catalogue label (`Off` / `Download` / `Two-way`). */
export function athleteDirectionLabel(word: string): string {
  if (word === "download") return t("screens.sync.athleteValues.download");
  if (word === "twoWay") return t("screens.sync.athleteValues.twoWay");
  return t("screens.sync.athleteValues.off");
}

/**
 * The source word of an athlete value (`default`, `local`, `intervals`): the
 * catalogue's `Default` / `Local`, or the destination's display name for
 * `intervals`. An unknown word prints as-is.
 */
export function athleteValueSourceLabel(source: string): string {
  if (source === "default") return t("screens.sync.athleteValues.sourceDefault");
  if (source === "local") return t("screens.sync.athleteValues.sourceLocal");
  if (source === "intervals") return destinationLabel("intervals");
  return source;
}

/** The watt figure the screens print: `270 W` from the core's whole watts. */
export function athleteWattText(valueW: number): string {
  const watts = Number.isFinite(valueW) ? Math.max(0, Math.round(valueW)) : 0;
  return `${watts} ${t("screens.sync.athleteValues.watt")}`;
}

/**
 * The athlete record line under the ATHLETE VALUES control (SYNC-15: "the
 * athlete record names the source and time of the value it holds"):
 * `FTP 250 W · Local · 09:12`, or `FTP 200 W · Default` while the 200 W
 * default stands. The parts come from the DTO; the screen does no arithmetic.
 */
export function athleteRecordText(values: AthleteValuesDto): string {
  const dot = t("screens.sync.line.separator");
  const parts: string[] = [
    `${t("screens.sync.athleteValues.ftp")} ${athleteWattText(values.localFtpW)}`
  ];
  const record = values.record ?? null;
  if (record === null) {
    parts.push(athleteValueSourceLabel("default"));
    return parts.join(dot);
  }
  parts.push(athleteValueSourceLabel(record.source));
  const clock = formatClockTime(record.atEpochMs);
  if (clock !== "") parts.push(clock);
  return parts.join(dot);
}

/**
 * The proposal entry row's label (UI-49, SYNC-15): the destination's display
 * name, the proposed FTP and `Review ›` —
 * `Intervals.icu proposes FTP 270 W · Review ›`. "" when no proposal is on
 * the table (the row is hidden then).
 */
export function proposalEntryLabel(values: AthleteValuesDto | null | undefined): string {
  const proposal = values?.proposal ?? null;
  if (values === null || values === undefined || proposal === null) return "";
  const who = destinationLabel(proposal.destination ?? values.destination ?? "intervals");
  const dot = t("screens.sync.line.separator");
  return [
    `${who} ${t("screens.sync.athleteValues.proposes")} ${athleteWattText(proposal.valueW)}`,
    t("screens.sync.athleteValues.review")
  ].join(dot);
}

/**
 * The Garmin Connect queue row's meta line (UI-49, SYNC-10): the last import
 * run's counts and its instant in the queue's label/meta language
 * (`2 imported · 1 duplicate · last import 09:30`). Each part only when the
 * DTO carries it; "" when the DTO carries nothing to print.
 */
export function garminQueueRowMeta(garmin: GarminImportDto | null | undefined): string {
  if (garmin === null || garmin === undefined) return "";
  const dot = t("screens.sync.queue.separator");
  const parts: string[] = [];
  const count = (value: unknown): number =>
    typeof value === "number" && Number.isFinite(value) ? Math.max(0, Math.round(value)) : 0;
  const imported = count(garmin.importedCount);
  if (imported > 0) {
    parts.push(`${imported} ${t("screens.sync.garmin.imported")}`);
  }
  const duplicates = count(garmin.duplicateCount);
  if (duplicates > 0) {
    const word =
      duplicates === 1
        ? t("screens.sync.garmin.duplicateOne")
        : t("screens.sync.garmin.duplicateOther");
    parts.push(`${duplicates} ${word}`);
  }
  const unreadable = count(garmin.unparsableCount);
  if (unreadable > 0) {
    parts.push(`${unreadable} ${t("screens.sync.garmin.unreadable")}`);
  }
  const failed = count(garmin.failedCount);
  if (failed > 0) {
    parts.push(`${failed} ${t("screens.sync.garmin.failed")}`);
  }
  const clock = formatClockTime(garmin.lastRunAtEpochMs ?? null);
  if (clock !== "") {
    parts.push(`${t("screens.sync.garmin.lastImport")} ${clock}`);
  }
  return parts.join(dot);
}

/**
 * Whether the Garmin Connect queue row is drawn: a configured destination
 * (credential saved or refused) or a recorded import run. A fresh store shows
 * the tile's `Not configured` word and no queue row.
 */
export function garminQueueRowVisible(garmin: GarminImportDto | null | undefined): boolean {
  if (garmin === null || garmin === undefined) return false;
  return garmin.state !== "notConfigured" || garmin.lastRunAtEpochMs !== null;
}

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
export function credentialStateOf(dto: SyncStatusDto, destination: string = "intervals"): CredentialWord {
  const record = credentialRecordOf(dto, destination) as { state?: unknown } | null | undefined;
  if (record === null || record === undefined || typeof record !== "object") return "none";
  return normaliseCredentialWord(record.state);
}

/**
 * One provider's credential record from the status DTO (issue 455): Intervals.icu
 * is the status's own `credential`, Strava's is its destination row's and
 * Garmin Connect's the import record's. `null` when the status carries none.
 * The record holds `saved` / `lastFour` / `state` only — never the key.
 */
export function credentialRecordOf(
  dto: SyncStatusDto,
  destination: string = "intervals"
): SyncCredentialDto | null {
  if (destination === "strava") {
    const rows = Array.isArray(dto.destinations) ? dto.destinations : [];
    return rows.find((row) => row.destination === "strava")?.credential ?? null;
  }
  if (destination === "garmin") return dto.garminImport?.credential ?? null;
  const record = dto.credential;
  return record === null || record === undefined ? null : record;
}

/**
 * The credential trigger line's value: `No key saved` in the empty state, the
 * bare mask `••••` when saved, and `HTTP 401 · Paused · ••••` in the rejected
 * state (the `DSN-07 · Credential rejected` words over the mask). No character
 * of the stored key is ever rendered (Operator finding V17-2, 2026-12-25): the
 * DTO's `lastFour` stays on the wire, the UI prints the mask word only. The
 * Settings Sync card prints the same words (issue 344).
 */
export function credentialSummaryText(dto: SyncStatusDto, destination: string = "intervals"): string {
  const state = credentialStateOf(dto, destination);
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

/** The credential line's label per provider (`API key` / `OAuth access token` / `Personal API key`). */
export function credentialLineLabel(destination: string): string {
  if (destination === "strava") return t("screens.sync.credential.strava.label");
  if (destination === "garmin") return t("screens.sync.credential.garmin.label");
  return t("screens.sync.credential.label");
}

/** The credential line's `Save…` action word per provider (`Save key` / `Save token`). */
export function credentialSaveLabel(destination: string): string {
  return destination === "strava"
    ? t("screens.sync.credential.strava.saveKey")
    : t("screens.sync.credential.saveKey");
}

/** The credential line's `Replace…` action word per provider (`Replace key` / `Replace token`). */
export function credentialReplaceLabel(destination: string): string {
  return destination === "strava"
    ? t("screens.sync.credential.strava.replaceKey")
    : t("screens.sync.credential.replaceKey");
}
