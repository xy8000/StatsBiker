// The sync destination / state / credential words shared by the Sync screen,
// the ride summary's upload facts, the audit log view and the Settings Sync
// card (UI-37, UI-38, UI-39, issue 344; RC-11, D-V4-2, D-V4-9). The DTO carries
// the contract's lower-case literal (`intervals`); the screen prints the
// catalogue's display word.

import { t, type StringKey } from "../copy/strings";
import type { SyncStatusDto } from "../ipc";
import { normaliseCredentialWord, type CredentialWord } from "./credentialDialog";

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

/** The destination word as the screens print it (`intervals` → `Intervals.icu`); an unknown word prints as-is. */
export function destinationLabel(destination: string): string {
  const key = DESTINATION_KEYS[destination];
  return key === undefined ? destination : t(key);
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

/** The stored key's last four characters from the DTO, or "" when unknown. */
export function credentialLastFour(dto: SyncStatusDto): string {
  const record = dto.credential as { lastFour?: unknown } | null | undefined;
  if (record === null || record === undefined || typeof record !== "object") return "";
  return typeof record.lastFour === "string" ? record.lastFour : "";
}

/** `•••• 7f2a` from the last four characters; the bare mask when empty. */
export function maskedCredential(lastFour: string): string {
  const mask = t("screens.sync.credential.mask");
  return lastFour === "" ? mask : `${mask} ${lastFour}`;
}

/**
 * The credential trigger line's value: `No key saved` in the empty state,
 * the masked last four when saved, and `HTTP 401 · Paused · •••• 7f2a` in the
 * rejected state (the `DSN-07 · Credential rejected` words over the masked
 * key). The DTO carries no last four for `none`. The Settings Sync card
 * prints the same words (issue 344).
 */
export function credentialSummaryText(dto: SyncStatusDto): string {
  const state = credentialStateOf(dto);
  if (state === "none") return t("screens.sync.credential.empty");
  const masked = maskedCredential(credentialLastFour(dto));
  if (state === "rejected") {
    const dot = t("screens.sync.line.separator");
    return `${t("screens.sync.credential.rejectedHttp")}${dot}${t(
      "screens.sync.credential.rejectedPaused"
    )}${dot}${masked}`;
  }
  return masked;
}
