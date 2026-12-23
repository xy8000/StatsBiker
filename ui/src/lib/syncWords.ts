// The sync destination / state words shared by the Sync screen, the ride
// summary's upload facts and the audit log view (UI-37, UI-38, UI-39; RC-11,
// D-V4-2, D-V4-9). The DTO carries the contract's lower-case literal
// (`intervals`); the screen prints the catalogue's display word.

import { t, type StringKey } from "../copy/strings";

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
