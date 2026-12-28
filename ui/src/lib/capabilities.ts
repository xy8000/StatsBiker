// The capability matrix words and the one capability truth (PLT-12, DSN-09,
// UI-45 / UI-46).
//
// One capability read answers every surface that states capabilities: the
// `diagnostics` command's `capabilities` list (`DiagnosticsDto.capabilities`,
// RC-12 / BE-78). The diagnostics screen (UI-45) prints the five rows
// (`ble`, `ant`, `backgroundRecording`, `notifications`, `localNetwork` —
// issue issue 494) with their catalogue state words; the pair surface (UI-33: `BLE` / `ANT+` Scan-sources rows) and
// the Settings `Devices` card (UI-35: `BLE available` / `BLE not available on
// this device`) derive their statement from the same rows through this module
// (UI-46) — no screen reads the bare `capabilities()` probe or
// `DevicesDto.capabilities` for a capability statement.
//
// The row and state words are the catalogue's; this module owns no copy.

import type { CapabilityRowDto } from "../ipc";
import { t, type StringKey } from "../copy/strings";

/** The five capability row words PLT-12 fixes (`CapabilityRowDto.row`). */
const CAPABILITY_LABEL_KEYS: Readonly<Record<string, StringKey>> = {
  ble: "screens.diagnostics.capability.label.ble",
  ant: "screens.diagnostics.capability.label.ant",
  backgroundRecording: "screens.diagnostics.capability.label.backgroundRecording",
  notifications: "screens.diagnostics.capability.label.notifications",
  localNetwork: "screens.diagnostics.capability.label.localNetwork"
};

const CAPABILITY_STATE_KEYS: Readonly<Record<string, StringKey>> = {
  available: "screens.diagnostics.capability.state.available",
  notOnThisDevice: "screens.diagnostics.capability.state.notOnThisDevice",
  allowed: "screens.diagnostics.capability.state.allowed",
  denied: "screens.diagnostics.capability.state.denied",
  notAsked: "screens.diagnostics.capability.state.notAsked"
};

/** The capability row's label (`ble` → `BLE`, `ant` → `ANT+`); an unknown word prints as-is. */
export function capabilityLabel(row: string): string {
  const word = typeof row === "string" ? row : "";
  const key = CAPABILITY_LABEL_KEYS[word];
  return key === undefined ? word : t(key);
}

/** The capability row's state word (`available` → `Available`); an unknown word prints as-is. */
export function capabilityStateWord(state: string): string {
  const word = typeof state === "string" ? state : "";
  const key = CAPABILITY_STATE_KEYS[word];
  return key === undefined ? word : t(key);
}

/**
 * The capability row's normalised state word: the trimmed DTO word or "" when
 * absent — the CSS keys its dot off `data-state`, an empty word takes the
 * neutral fallback.
 */
export function capabilityStateOf(row: CapabilityRowDto): string {
  const state =
    row === null || row === undefined ? undefined : (row as { state?: unknown }).state;
  return typeof state === "string" ? state.trim() : "";
}

/**
 * The capability row's printed state: the catalogue word or `Unknown` when the
 * DTO carries no state at all — a row never prints an empty word beside its dot.
 */
export function capabilityStateText(row: CapabilityRowDto): string {
  const state = capabilityStateOf(row);
  return state === "" ? t("screens.diagnostics.unknown") : capabilityStateWord(state);
}

/**
 * The normalised state word of one row of the capability matrix (`ble`,
 * `ant`, `backgroundRecording`, `notifications`, `localNetwork`), or "" when the list carries
 * no such row (a malformed DTO, a list without the row). The list is the
 * `DiagnosticsDto.capabilities` array — the one capability read.
 */
export function capabilityRowState(
  rows: readonly CapabilityRowDto[] | null | undefined,
  row: string
): string {
  const list = Array.isArray(rows) ? rows : [];
  const match = list.find(
    (entry) => entry !== null && entry !== undefined && entry.row === row
  );
  return match === undefined ? "" : capabilityStateOf(match);
}

/**
 * Whether the capability matrix says the capability is usable on this device:
 * `available` (hardware rows: BLE, ANT+) or `allowed` (permission rows:
 * background recording, notifications, local network). Every other state — `notOnThisDevice`,
 * `denied`, `notAsked`, an unknown word, a missing row — is not available.
 */
export function capabilityAvailable(
  rows: readonly CapabilityRowDto[] | null | undefined,
  row: string
): boolean {
  const state = capabilityRowState(rows, row);
  return state === "available" || state === "allowed";
}
