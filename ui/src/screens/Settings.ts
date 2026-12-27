// <sb-screen-settings> — Settings (plan §3 order 26, UI-30, Q28 = a,
// Q35 = b, ANA-12, DSN-08, DATA-09, Q29 = a, Q30 = a, NFR-15).
//
// v0.1.6 read-only redesign (operator report 2026-12-20: the tiles were not
// the same height, the inline setting was not intuitive, "Settings
// visualisiert erstmal nur"): the screen now renders four read-only cards of
// ONE template (<sb-settings-card>) in a grid whose rows stretch to one
// height (wide: 2 columns under the full 1152 raster, compact: 1 column) and
// every change happens in its own dialog (DialogShell + DialogForm):
//
//   - FTP card: the stored value (`200 W`), the caption `defaults to 200 W`
//     while ftpIsDefault / `applies from the next segment boundary` otherwise
//     (DSN-08 decision 4), one `Edit` action -> the FTP dialog;
//   - Max heart rate card: `184 bpm` or `Not set` (no default, ANA-12), the
//     caption `measured` / `estimated ±10–12 bpm`, one `Edit` action -> the
//     Max-HR dialog. Same form and height as the FTP card;
//   - the zones row (operator report 2026-12-20): two cards of equal height
//     side by side on the laptop — left `Power zones`, right `Heart-rate
//     zones` (compact: stacked) — each with its bands one under another. The
//     power card lists the seven fixed ANA-11 zones (`powerZones`: word, name,
//     `% FTP` range and watt range at the stored FTP) and the named Sweet Spot
//     band (`sweetSpot`) as an "of which" line in zone.ss with the dashed key
//     — never an eighth zone; the power palette lives here only. The
//     heart-rate card keeps the five neutral bands (Z1..Z5, bpm, % max HR) as
//     contract HrZoneRow rows — display only; without a max HR `Set max heart
//     rate first`;
//   - Privacy & data card: `Retention · Keep raw forever` (or 12 / 6 months)
//     with the caption `Nothing is deleted automatically.` and one `Change…`
//     action -> the Retention dialog (the destructive `Delete old rides…`
//     lives inside that dialog only).
//   - Devices card (UI-35, BLE plan order 13, PLT-12 / DEV-05): value from
//     `devices_state()` — `N paired · BLE available`, or the capability line
//     `BLE not available on this device` — caption `remembered devices
//     reconnect at app start`, one action: compact `Pair device` -> `pair`,
//     wide `Manage…` -> the L08 `devices` screen. Since UI-46 the BLE
//     statement reads the one capability read (`diagnostics().capabilities`,
//     RC-12 / BE-78), never the `devices_state` DTO's `capabilities` copy.
//   - Connection log card (UI-35, DEV-10 / PLT-10): value from
//     `connection_log_preview("json")` — `<N> entries · last ride <date>` or
//     `No ride logged yet` — caption `written where you choose · nothing is
//     uploaded`, one `Export…` action -> the Connection log dialog: `Export
//     JSON` / `Export text` -> `pick_export_destination(suggestedFileName)`
//     then `export_connection_log(rideId, format, path)`; a cancelled save
//     dialog (`null`) writes nothing and is not an error; success shows file
//     name, size, entry count, full path and `Done`; failure shows the one-line
//     reason with `Retry` / `Cancel`. No Share, no Show in folder, no progress
//     percentage.
//   - Sync card (issue 344; issue 456 per destination; DSN-08 decision 1's SYNC
//     section): the one entry into the Sync screen (`sync` route, UI-36) in
//     both widths. Value from `sync_status()` — one line per destination in the
//     Sync screen's own words (`syncCardLine`: `Intervals.icu · No key saved` /
//     `Intervals.icu · ••••` / `Intervals.icu · HTTP 401 · Paused · ••••`, then
//     the same for `Strava` and `Garmin Connect`; no character of a key,
//     Operator finding V17-2); caption `nothing is
//     uploaded until you connect` (DSN-08 decision 8); action `Connect…` while
//     no destination has a credential (`state === none` for all three),
//     `Manage…` otherwise, emitting `{ name: "openSync",
//     route: "sync" }` in both widths. `muted` and `data-credential-state` are
//     the aggregate of the three credentials (rejected > saved > none). The
//     read is tolerant: it runs outside
//     the `Promise.all` of `load()` (its own token), a failure leaves the
//     value row hidden while card and action stand, and a pending read keeps
//     the card hidden (a shell without `sync_status` never loses Settings).
//
//   - Setup card (UI-47, §8.11 "reachable again from settings"): one entry
//     into the `setup` route in both widths (`Open…`, no value row) — the
//     first-run permission rows this platform raises and the athlete block.
//
// The Scale read-out line and the control-mode row of the v0.1.3 athlete
// block are gone: the start scale is always 100 % and the cards carry only
// the values above.
//
// Dialogs (DialogShell scrim + DialogForm card, the pattern of the existing
// `Delete old rides?` confirmation with DialogDanger):
//
//   - FTP (`FTP`): the shared four-button FTP stepper (`<sb-ftp-stepper>`,
//     `ui/src/lib/ftpStepper.ts` — the same component the wide pre-ride check
//     mounts; operator report 2026-12-20) in its editable mode: the number
//     field plus −5 / −1 / +1 / +5, full card width, clamped to the sb-domain
//     bounds 150–400 W (not displayed), unit W, hint caption `applies from the
//     next segment boundary`; Cancel / Save; an invalid entry shows the inline
//     message and sends nothing; Save calls `save_settings { patch: { ftpW } }`
//     and the answer re-renders the card and the power-zone watt ranges.
//   - Max heart rate (`Max heart rate`): a SegmentedControl switches between
//     `Measured` (bpm field + Save -> `save_max_hr { request: { bpm } }`) and
//     `Estimate from age` (age field + `Estimate` -> `estimate_max_hr
//     { request: { age } }`, the answer shows `220 − age` with the ±10–12 bpm
//     note; Save persists the estimate and closes).
//   - Retention (`Retention`): the radiogroup Keep raw forever / 12 months /
//     6 months, the consequence line of `retention_preview { policy }`, the
//     rule line, `Delete old rides…` (disabled at 0 rides) and Cancel /
//     `Apply` -> `save_retention_policy { policy }`. `Delete old rides…`
//     opens the existing DialogDanger confirmation (`Delete N rides?`,
//     requirement line `export in the ride detail first`, Cancel / `Delete N
//     rides` -> `delete_expired_rides { policy, confirmed: true }`, NFR-15).
//
// Esc and Cancel close the topmost dialog without saving; Tab stays inside
// the open dialog (focus trap) and Esc/Cancel returns focus to the card's
// action button. The shell passes focus to the first dialog control on open.
//
// State lives in the module: `mount(root, ctx)` creates the element and reads
// `athlete_settings` + `retention_state` once; `update(dto)` accepts an
// AthleteSettingsDto the shell or a test delivers; `unmount()` drops the
// element and ignores a late answer.

import "./Settings.css";
// UI-44: the backup and restore flow element the `Backup & restore` card
// mounts (`<sb-backup-flow mode="backup|restore">`) — registered by its module.
import "./BackupFlow";
import "../components/ButtonSecondary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { DialogDanger } from "../components/DialogDanger";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { EmptyState } from "../components/EmptyState";
import { HrZoneRow } from "../components/HrZoneRow";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SegmentedControl } from "../components/SegmentedControl";
import { SettingsCard } from "./SettingsCard";
import { t } from "../copy/strings";
import { FtpStepper } from "../lib/ftpStepper";
import {
  athleteSettings,
  clusterState,
  connectionLogPreview,
  deleteExpiredRides,
  devicesState,
  diagnostics,
  estimateMaxHr,
  exportConnectionLog,
  pickExportDestination,
  restoreStarterWorkouts,
  retentionPreview,
  retentionState,
  saveAthleteName,
  saveMaxHr,
  saveRetentionPolicy,
  saveSettings,
  syncStatus,
  toErrorDto,
  type AthleteSettingsDto,
  type CapabilityRowDto,
  type ClusterStateDto,
  type ConnectionLogExportDto,
  type ConnectionLogFormat,
  type ConnectionLogPreviewDto,
  type DevicesDto,
  type ErrorDto,
  type HeartRateZoneDto,
  type PowerBandDto,
  type PowerZoneDto,
  type RetentionPolicyDto,
  type RetentionPreviewDto,
  type RetentionStateDto,
  type StarterRestoreDto,
  type SyncStatusDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { capabilityAvailable } from "../lib/capabilities";
import { formatMetricValue, formatWatts, formatZoneLabel } from "../lib/format";
import type { CredentialWord } from "../lib/credentialDialog";
import {
  SYNC_PROVIDERS,
  credentialStateOf,
  credentialSummaryText,
  destinationLabel,
  type SyncProvider
} from "../lib/syncWords";
import { APP_VERSION } from "../version.generated";
import type { ScreenContext } from "./screen";

/** The sb-action names the settings screen handles (and the shell may observe). */
export const SETTINGS_ACTIONS = {
  editAthleteName: "editAthleteName",
  editFtp: "editFtp",
  editMaxHr: "editMaxHr",
  editRetention: "editRetention",
  athleteNameSave: "athleteNameSave",
  athleteNameCancel: "athleteNameCancel",
  // Re-emitted to the shell after a successful save so the wide navigation
  // rail can show (or drop) the athlete line without re-reading the store.
  athleteNameChanged: "athleteNameChanged",
  ftpSave: "ftpSave",
  ftpCancel: "ftpCancel",
  // The shared FtpStepper's step actions (the Settings FTP dialog's draft).
  ftpDecrease: "ftpDecrease",
  ftpIncrease: "ftpIncrease",
  maxHrMode: "maxHrMode",
  maxHrEstimate: "maxHrEstimate",
  maxHrSave: "maxHrSave",
  maxHrCancel: "maxHrCancel",
  retentionApply: "retentionApply",
  retentionCancel: "retentionCancel",
  deleteOld: "deleteOld",
  deleteConfirm: "deleteOldConfirm",
  deleteCancel: "deleteOldCancel",
  retry: "retry",
  // UI-35: the Devices card (routed to `pair` compact / `devices` wide) and
  // the Connection log card's export dialog.
  openDevices: "openDevices",
  openConnectionLog: "openConnectionLog",
  // UI-45: the Diagnostics card's action — the one entry into the
  // diagnostics screen (`diagnostics` route, DSN-09 acceptance).
  openDiagnostics: "openDiagnostics",
  // UI-47: the Setup card's action — the one entry into the setup screen
  // (`setup` route, §8.11 "reachable again from settings").
  openSetup: "openSetup",
  connDone: "connectionLogDone",
  connRetry: "connectionLogRetry",
  connCancel: "connectionLogCancel",
  // issue 344: the Sync card — the one entry into the Sync screen (`sync` route).
  openSync: "openSync",
  // Cluster-Sync-MVP: the Cluster card — the one entry into the cluster screen
  // (`cluster` route) in both widths (DSN-10 entry, plan §4.3).
  openCluster: "openCluster",
  // UI-42 (DSN-08, DATA-10, WKT-25): the `Backup & restore` card — the two
  // flow entries (UI-44) and the `Restore starter workouts` action (BE-74).
  backupNow: "backupNow",
  restoreBackup: "restoreBackup",
  restoreStarters: "restoreStarters"
} as const;

/**
 * The backup/restore flow element (UI-44, the export flow's pattern): the
 * Settings screen appends `<sb-backup-flow mode="backup|restore">` when
 * `Back up now` / `Restore…` is pressed and drops it when the flow emits
 * `sb-action { name: "backupFlowClose" }` (the flow may also remove itself).
 * UI-44 defines the element; this screen supplies only the mode and the slot.
 */
export const BACKUP_FLOW_TAG = "sb-backup-flow";
export const BACKUP_FLOW_CLOSE_ACTION = "backupFlowClose";
export type BackupFlowMode = "backup" | "restore";

/** The five dialogs the Settings screen can open. */
export type SettingsDialog = "athleteName" | "ftp" | "maxHr" | "retention" | "connectionLog";

/** The three states of the Connection log export dialog (UI-35). */
export type ConnectionLogExportState = "choice" | "written" | "failed";

/**
 * The zero value of the written state: a fresh dialog carries the same shape
 * as the answer, so render() never has to branch on a null result.
 */
const EMPTY_EXPORT_RESULT: ConnectionLogExportDto = {
  format: "json",
  fileName: "",
  byteCount: 0,
  entryCount: 0,
  place: ""
};

/**
 * The longest athlete name the dialog accepts, in characters: sb-domain's
 * `ATHLETE_NAME_MAX_CHARS` (the core refuses anything longer; the input's
 * maxlength keeps typing inside the same limit).
 */
export const ATHLETE_NAME_MAX_CHARS = 40;

/** The two modes of the Max-HR dialog (SegmentedControl segments). */
export type MaxHrMode = "measured" | "estimate";

/** The three DATA-09 retention policies in the drawn row order. */
export const RETENTION_POLICIES: readonly RetentionPolicyDto[] = [
  "keepForever",
  "months12",
  "months6"
];

/** The policy row label (`Keep raw forever` / `12 months` / `6 months`). */
export function retentionPolicyLabel(policy: RetentionPolicyDto): string {
  if (policy === "months12") return t("screens.settings.retentionDialog.policy.months12");
  if (policy === "months6") return t("screens.settings.retentionDialog.policy.months6");
  return t("screens.settings.retentionDialog.policy.keepForever");
}

/**
 * The caption under a policy row: only `Keep raw forever` carries one
 * (`The default. Nothing is ever deleted.` — the drawn DSN-08 copy).
 */
export function retentionPolicyCaption(policy: RetentionPolicyDto): string {
  return policy === "keepForever"
    ? t("screens.settings.retentionDialog.policy.keepForeverCaption")
    : "";
}

/** `N rides older than 12 months` / `1 ride older than 6 months` — count only. */
export function retentionConsequence(
  policy: RetentionPolicyDto,
  rideCount: number
): string {
  const count = Number.isFinite(rideCount) ? Math.max(0, Math.trunc(rideCount)) : 0;
  const ride =
    count === 1
      ? t("screens.settings.retentionDialog.ride.one")
      : t("screens.settings.retentionDialog.ride.other");
  if (policy === "keepForever") {
    return `${count} ${ride}${t("screens.settings.retentionDialog.join")}${t("screens.settings.retentionDialog.nothingToDelete")}`;
  }
  const window =
    policy === "months6"
      ? t("screens.settings.retentionDialog.olderThan6")
      : t("screens.settings.retentionDialog.olderThan12");
  return `${count} ${ride} ${window}`;
}

/** `Delete N rides?` / `Delete 1 ride?` — the confirmation title. */
export function retentionDialogTitle(rideCount: number): string {
  const count = Math.max(0, Math.trunc(rideCount));
  if (count === 1) return t("screens.settings.retentionDialog.delete.title.one");
  return `${t("screens.settings.retentionDialog.delete.title.manyPrefix")}${count}${t("screens.settings.retentionDialog.delete.title.manySuffix")}`;
}

/** `Delete N rides` / `Delete 1 ride` — the destructive confirm label. */
export function retentionDialogPrimary(rideCount: number): string {
  const count = Math.max(0, Math.trunc(rideCount));
  if (count === 1) return t("screens.settings.retentionDialog.delete.primary.one");
  return `${t("screens.settings.retentionDialog.delete.primary.manyPrefix")}${count}${t("screens.settings.retentionDialog.delete.primary.manySuffix")}`;
}

// ---- UI-35: Devices card and Connection log card ---------------------------

/**
 * The Devices card value (UI-35, PLT-12, DEV-05; UI-46): `N paired · BLE
 * available` while the capability matrix says the `ble` row is available,
 * else the capability line `BLE not available on this device`. N is the
 * registry row count of `devices_state()`; the BLE statement comes from the
 * `capabilities` rows of the one capability read (`diagnostics()`), never
 * from the `devices_state` DTO — the UI derives nothing else from either.
 */
export function devicesCardValue(
  dto: Pick<DevicesDto, "devices">,
  capabilities: readonly CapabilityRowDto[] | null | undefined
): string {
  if (!capabilityAvailable(capabilities, "ble")) {
    return t("screens.settings.cards.devices.bleUnavailable");
  }
  const devices = Array.isArray(dto.devices) ? dto.devices : [];
  return `${devices.length} ${t("screens.settings.cards.devices.paired")}${t("screens.settings.cards.devices.join")}${t("screens.settings.cards.devices.bleAvailable")}`;
}

/** `14 entries` / `1 entry` — the count phrase of the Connection log card. */
export function connectionLogEntries(count: number): string {
  const safe = Number.isFinite(count) && count > 0 ? Math.trunc(count) : 0;
  return `${safe} ${safe === 1 ? t("screens.settings.cards.connectionLog.entry.one") : t("screens.settings.cards.connectionLog.entry.other")}`;
}

/**
 * The last ride's date stamp of a preview. `ConnectionLogPreviewDto` carries
 * no date field (RC-09): the core computes the suggested file name from the
 * ride's local start stamp (`YYYY-MM-DD_HHMM_connection-log.<ext>`, A-BLE-6),
 * so the UI reads the date prefix of that name instead of formatting a date
 * itself. A name without the stamp yields "" (the card then prints the count
 * alone).
 */
export function connectionLogDate(preview: Pick<ConnectionLogPreviewDto, "suggestedFileName">): string {
  const name = typeof preview.suggestedFileName === "string" ? preview.suggestedFileName : "";
  const match = /^(\d{4}-\d{2}-\d{2})_/.exec(name);
  return match === null ? "" : match[1]!.trim();
}

/**
 * The Connection log card value: `<N> entries · last ride <date>` for a
 * preview carrying a ride, `No ride logged yet` for the null-ride shape
 * (DSN-09 item 6).
 */
export function connectionLogValue(preview: ConnectionLogPreviewDto): string {
  if (preview.rideId === null) return t("screens.settings.cards.connectionLog.empty");
  const entries = connectionLogEntries(preview.entryCount);
  const date = connectionLogDate(preview);
  if (date === "") return entries;
  return `${entries}${t("screens.settings.cards.connectionLog.join")}${t("screens.settings.cards.connectionLog.lastRide")} ${date}`;
}

// ---- issue 344 / 456: the Sync card ---------------------------------------------

/**
 * One destination's line in the Sync card's value area (issue 456): the
 * destination word joined to the Sync screen's own credential line
 * (`Intervals.icu · No key saved`, `Strava · ••••`, `Garmin Connect · HTTP 401
 * · Paused · ••••`; never a key character). The words are reused, never
 * copied: `destinationLabel` and `credentialSummaryText(dto, destination)`
 * from `lib/syncWords.ts` are the ones the Sync screen prints, and a
 * destination without a credential record reads as `none` (`No key saved`).
 */
export function syncCardLine(dto: SyncStatusDto, destination: SyncProvider): string {
  return `${destinationLabel(destination)}${t(
    "screens.settings.cards.sync.join"
  )}${credentialSummaryText(dto, destination)}`;
}

/**
 * The Sync card's value lines: one per destination, in the Sync screen's order
 * — Intervals.icu, Strava, Garmin Connect (issue 456). Every destination is
 * read from `sync_status`'s per-destination credential record (Intervals.icu
 * the status's own `credential`, Strava its destination row, Garmin Connect
 * its import record).
 */
export function syncCardLines(dto: SyncStatusDto): string[] {
  return SYNC_PROVIDERS.map((destination) => syncCardLine(dto, destination));
}

/**
 * The Sync card's aggregated credential state (issue 456): `rejected` when any
 * destination is rejected, else `saved` when any destination has a stored
 * credential, else `none`. Goes on the value row as `data-credential-state`.
 */
export function syncCardCredentialState(dto: SyncStatusDto): CredentialWord {
  const states = SYNC_PROVIDERS.map((destination) => credentialStateOf(dto, destination));
  if (states.includes("rejected")) return "rejected";
  return states.includes("saved") ? "saved" : "none";
}

/** True when no destination has a stored credential yet: the row reads muted and the action `Connect…`. */
export function syncCardMuted(dto: SyncStatusDto): boolean {
  return syncCardCredentialState(dto) === "none";
}

/** The Sync card's one action label: `Connect…` while no destination has a credential, `Manage…` otherwise. */
export function syncCardActionLabel(dto: SyncStatusDto): string {
  return syncCardCredentialState(dto) === "none"
    ? t("screens.settings.cards.sync.connect")
    : t("screens.settings.cards.sync.manage");
}

/**
 * The Cluster card value (Cluster-Sync-MVP, DSN-10 entry): `No paired devices`
 * while the trust list is empty, else `N paired · M connected` from
 * `cluster_state()` — the paired row count and how many of them report a live
 * link. Every number comes from the DTO (ADR-0006).
 */
export function clusterCardValue(dto: Pick<ClusterStateDto, "paired">): string {
  const paired = Array.isArray(dto.paired) ? dto.paired : [];
  if (paired.length === 0) return t("screens.settings.cards.cluster.noPaired");
  const connected = paired.filter((peer) => peer.connected === true).length;
  return `${paired.length} ${t("screens.settings.cards.cluster.paired")}${t(
    "screens.settings.cards.cluster.join"
  )}${connected} ${t("screens.settings.cards.cluster.connected")}`;
}

// ---- UI-42: the Backup & restore card (DATA-10, WKT-25) -------------------

/**
 * The counts line after `Restore starter workouts` (WKT-25, BE-74):
 * `2 added · 3 kept`. The DTO's `added` / `kept` are the starter template
 * ids; the card shows their lengths.
 */
export function starterRestoreText(answer: Pick<StarterRestoreDto, "added" | "kept">): string {
  const added = Array.isArray(answer.added) ? answer.added.length : 0;
  const kept = Array.isArray(answer.kept) ? answer.kept.length : 0;
  return `${added} ${t("screens.settings.cards.backup.added")}${t("screens.settings.cards.backup.join")}${kept} ${t("screens.settings.cards.backup.kept")}`;
}

/**
 * True when the preview carries the ride id and the core's suggested file
 * name the export needs: `pick_export_destination(suggestedFileName)` comes
 * first, `export_connection_log(rideId, format, path)` only with the chosen
 * path. The null-ride shape and a missing name keep both export actions
 * disabled.
 */
export function canExportConnectionLog(
  preview: ConnectionLogPreviewDto | null
): preview is ConnectionLogPreviewDto & { rideId: string; suggestedFileName: string } {
  return (
    preview !== null &&
    typeof preview.rideId === "string" &&
    preview.rideId !== "" &&
    typeof preview.suggestedFileName === "string" &&
    preview.suggestedFileName !== ""
  );
}

/** Whole kilobytes (`2 KB`), the same rule as ExportFlow's file size line. */
export function formatConnectionLogSize(byteCount: number): string {
  const safe = Number.isFinite(byteCount) && byteCount > 0 ? byteCount : 0;
  return `${Math.max(1, Math.round(safe / 1024))} ${t("screens.settings.connectionLogDialog.sizeUnit")}`;
}

/** The written state's meta line: `2 KB · 14 entries` (size and entry count). */
export function connectionLogWrittenMeta(
  result: Pick<ConnectionLogExportDto, "byteCount" | "entryCount">
): string {
  return `${formatConnectionLogSize(result.byteCount)}${t("screens.settings.cards.connectionLog.join")}${connectionLogEntries(result.entryCount)}`;
}

/**
 * The FTP bounds: RC-06's `AthleteSettingsDto` carries no `ftpMinW` /
 * `ftpMaxW` (the `PreRideDto` does); these are sb-domain's `FTP_MIN_W` /
 * `FTP_MAX_W` (BE-01; 150 / 400 W since the operator decision 2026-12-20, not
 * displayed anywhere). The 5 W step is the style-guide §16 FTP step shared
 * with the L02 check.
 */
export const FTP_MIN_W = 150;
export const FTP_MAX_W = 400;
export const FTP_STEP_W = 5;

/** The FTP card's caption: `defaults to 200 W` while ftpIsDefault, else the boundary line. */
export function ftpCaption(dto: Pick<AthleteSettingsDto, "ftpIsDefault" | "ftpW">): string {
  if (!dto.ftpIsDefault) return t("screens.settings.cards.ftp.boundary");
  return `${t("screens.settings.cards.ftp.defaultsTo")} ${formatWatts(dto.ftpW)}`;
}

function finiteBpm(value: number | null | undefined): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/** The Max-HR card value: the whole bpm, or `Not set` while the field is null. */
export function maxHrValue(dto: Pick<AthleteSettingsDto, "maxHrBpm">): string {
  const bpm = finiteBpm(dto.maxHrBpm);
  return bpm === null
    ? t("screens.settings.cards.maxHr.notSet")
    : formatMetricValue(bpm);
}

/** The Athlete-name card value: the stored name, or `Not set` when it is empty. */
export function athleteNameValue(dto: Pick<AthleteSettingsDto, "athleteName">): string {
  const name = typeof dto.athleteName === "string" ? dto.athleteName.trim() : "";
  return name === "" ? t("screens.settings.cards.athleteName.notSet") : name;
}

/** The Athlete-name card caption: where the name shows, else "". */
export function athleteNameCaption(dto: Pick<AthleteSettingsDto, "athleteName">): string {
  const name = typeof dto.athleteName === "string" ? dto.athleteName.trim() : "";
  return name === "" ? "" : t("screens.settings.cards.athleteName.caption");
}

/**
 * The typed athlete name as the dialog sends it: the raw value is passed to
 * the core, which trims it; the UI only refuses what the input's maxlength
 * already keeps out (more than 40 characters, a control character) so the
 * inline message appears instead of a round trip.
 */
export function athleteNameValid(raw: string): boolean {
  const trimmed = raw.trim();
  if (trimmed.length > ATHLETE_NAME_MAX_CHARS) return false;
  return !/[\u0000-\u001f\u007f]/.test(trimmed);
}

/** The Max-HR card caption: `measured` / `estimated ±10–12 bpm`, else "". */
export function maxHrCaption(
  dto: Pick<AthleteSettingsDto, "maxHrBpm" | "maxHrSource">
): string {
  if (finiteBpm(dto.maxHrBpm) === null) return "";
  if (dto.maxHrSource === "measured") {
    return t("screens.settings.cards.maxHr.captionMeasured");
  }
  if (dto.maxHrSource === "estimated") {
    return t("screens.settings.cards.maxHr.captionEstimated");
  }
  return dto.maxHrSource ?? "";
}

/** `Retention · Keep raw forever` (or 12 / 6 months) — the privacy card value. */
export function retentionCardValue(policy: RetentionPolicyDto): string {
  return `${t("screens.settings.cards.privacy.retention")}${t("screens.settings.cards.privacy.join")}${retentionPolicyLabel(policy)}`;
}

/** A whole-number entry (digits only) from a text/number field, else null. */
function wholeNumber(value: string): number | null {
  const text = value.trim();
  if (!/^\d+$/.test(text)) return null;
  const parsed = Number(text);
  return Number.isFinite(parsed) ? parsed : null;
}

/**
 * The typed FTP value: a whole watt inside the sb-domain bounds
 * (`FTP_MIN_W` … `FTP_MAX_W`), else null (inline error, no command).
 */
export function parseFtpW(value: string): number | null {
  const ftpW = wholeNumber(value);
  if (ftpW === null || ftpW < FTP_MIN_W || ftpW > FTP_MAX_W) return null;
  return ftpW;
}

/** One power zone's row title: `Z1 Active recovery` (word + name from the DTO). */
export function powerZoneName(zone: Pick<PowerZoneDto, "zone" | "name">): string {
  const word = formatZoneLabel(zone.zone);
  const name = typeof zone.name === "string" ? zone.name.trim() : "";
  if (word === "") return name;
  return name === "" ? word : `${word} ${name}`;
}

/** The Sweet Spot band line: `Sweet Spot · 88–94 % · 198–212 W`. */
export function sweetSpotText(
  band: Pick<PowerBandDto, "name" | "percentRange" | "wattRange">
): string {
  const join = t("screens.settings.cards.powerZones.join");
  const parts = [band.name, band.percentRange, band.wattRange]
    .map((part) => (typeof part === "string" ? part.trim() : ""))
    .filter((part) => part !== "");
  return parts.join(join);
}

/** Every focusable control the Tab trap cycles through inside an open dialog. */
const FOCUSABLE_SELECTOR =
  'button:not([disabled]), input:not([disabled]), [role="radio"]:not([disabled]), [tabindex]:not([tabindex="-1"]), a[href], select, textarea';

interface SettingsParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  sections: HTMLDivElement;
  footer: HTMLElement;
  athleteCard: SettingsCard;
  ftpCard: SettingsCard;
  maxHrCard: SettingsCard;
  powerZonesCard: SettingsCard;
  powerList: HTMLUListElement;
  sweetSpot: HTMLParagraphElement;
  sweetSpotText: HTMLSpanElement;
  zonesCard: SettingsCard;
  privacyCard: SettingsCard;
  devicesCard: SettingsCard;
  connectionLogCard: SettingsCard;
  syncCard: SettingsCard;
  clusterCard: SettingsCard;
  backupCard: SettingsCard;
  diagnosticsCard: SettingsCard;
  setupCard: SettingsCard;
  backupNowButton: ButtonSecondary;
  restoreBackupButton: ButtonSecondary;
  restoreStartersButton: ButtonSecondary;
  starterStatus: HTMLParagraphElement;
  starterError: HTMLParagraphElement;
  zonesHost: HTMLDivElement;
  zonesEmpty: HTMLParagraphElement;
  errorView: EmptyState;
  // Athlete-name dialog
  athleteShell: DialogShell;
  athleteForm: DialogForm;
  athleteInput: HTMLInputElement;
  athleteHint: HTMLParagraphElement;
  athleteError: HTMLParagraphElement;
  // FTP dialog
  ftpShell: DialogShell;
  ftpForm: DialogForm;
  ftpStepper: FtpStepper;
  ftpHint: HTMLParagraphElement;
  ftpError: HTMLParagraphElement;
  // Max-HR dialog
  maxHrShell: DialogShell;
  maxHrForm: DialogForm;
  maxHrModeControl: SegmentedControl;
  maxHrMeasured: HTMLDivElement;
  bpmLabel: HTMLParagraphElement;
  bpmInput: HTMLInputElement;
  bpmUnit: HTMLSpanElement;
  maxHrEstimate: HTMLDivElement;
  ageLabel: HTMLParagraphElement;
  ageLabelText: HTMLSpanElement;
  ageInput: HTMLInputElement;
  ageHint: HTMLSpanElement;
  estimateButton: ButtonSecondary;
  estimateNote: HTMLParagraphElement;
  estimateResult: HTMLParagraphElement;
  maxHrError: HTMLParagraphElement;
  // Retention dialog
  retentionShell: DialogShell;
  retentionForm: DialogForm;
  policyGroup: HTMLDivElement;
  policyRows: HTMLButtonElement[];
  consequence: HTMLParagraphElement;
  retentionRule: HTMLParagraphElement;
  deleteButton: ButtonSecondary;
  retentionError: HTMLParagraphElement;
  // Delete confirmation (inside the retention dialog)
  deleteShell: DialogShell;
  deleteDialog: DialogDanger;
  deleteError: HTMLParagraphElement;
  // Connection log export dialog (UI-35)
  connShell: DialogShell;
  connForm: DialogForm;
  exportOptions: HTMLDivElement;
  exportJsonRow: HTMLButtonElement;
  exportTextRow: HTMLButtonElement;
  exportResult: HTMLDivElement;
  exportFile: HTMLParagraphElement;
  exportMeta: HTMLParagraphElement;
  exportPlace: HTMLParagraphElement;
  exportError: HTMLParagraphElement;
}

function attach(host: HTMLElement, node: HTMLElement): void {
  if (node.parentElement !== host) host.append(node);
}

function detach(host: HTMLElement, node: HTMLElement): void {
  if (node.parentElement === host) node.remove();
}

export class ScreenSettings extends SbElement {
  #dto: AthleteSettingsDto | null = null;
  #error: ErrorDto | null = null;
  #parts: SettingsParts | null = null;
  #appliedWide: boolean | null = null;
  #openDialog: SettingsDialog | null = null;

  // Athlete-name dialog state
  #athleteDraft = "";
  #athleteError: string | null = null;
  #athleteBusy = false;
  #athleteToken = 0;

  // FTP dialog state
  #ftpDraft = "";
  #ftpError: string | null = null;
  #ftpBusy = false;
  #ftpToken = 0;

  // Max-HR dialog state
  #maxHrMode: MaxHrMode = "measured";
  #bpmDraft = "";
  #ageDraft = "";
  #estimatedAge: number | null = null;
  #estimatedBpm: number | null = null;
  #maxHrError: string | null = null;
  #maxHrBusy = false;
  #maxHrToken = 0;

  // Retention state
  #retention: RetentionStateDto | null = null;
  #storedPolicy: RetentionPolicyDto = "keepForever";
  #storedPreview: RetentionPreviewDto | null = null;
  #selectedPolicy: RetentionPolicyDto = "keepForever";
  #preview: RetentionPreviewDto | null = null;
  #retentionError: string | null = null;
  #previewToken = 0;
  #applyBusy = false;
  #applyToken = 0;
  #deleteOpen = false;
  #deleteCount = 0;
  #deleteError: string | null = null;
  #deleteBusy = false;
  #deleteToken = 0;

  // UI-35: Devices card + Connection log card
  #devices: DevicesDto | null = null;
  /** UI-46: the capability rows of the one capability read (`diagnostics()`). */
  #capabilityRows: CapabilityRowDto[] | null = null;
  #connectionLog: ConnectionLogPreviewDto | null = null;
  #exportState: ConnectionLogExportState = "choice";
  #exportFormat: ConnectionLogFormat = "json";
  #exportResult: ConnectionLogExportDto = EMPTY_EXPORT_RESULT;
  #exportError = "";
  #exportBusy = false;
  #exportToken = 0;

  // issue 344: the Sync card (its own tolerant read outside load()'s Promise.all)
  #syncStatus: SyncStatusDto | null = null;
  #syncReadFailed = false;

  // Cluster-Sync-MVP: the Cluster card (its own tolerant read outside
  // load()'s Promise.all, like the Sync card — a failed read keeps the card
  // and its Manage… entry standing).
  #clusterInfo: ClusterStateDto | null = null;
  #clusterReadFailed = false;

  // UI-42: the `Restore starter workouts` answer / error (WKT-25) and the
  // mounted backup/restore flow element (UI-44).
  #starterRestore: StarterRestoreDto | null = null;
  #starterError: string | null = null;
  #starterBusy = false;
  #starterToken = 0;
  #backupFlow: HTMLElement | null = null;
  #backupFlowMode: BackupFlowMode | null = null;

  /** Called when the error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

  /** The wide shell header writer (mount passes ScreenContext.setHeader). */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
    this.addEventListener("click", this.onClick);
    this.addEventListener("keydown", this.onKeydown);
  }

  /** The AthleteSettingsDto the screen renders, or null while the read is in flight. */
  get dto(): AthleteSettingsDto | null {
    return this.#dto;
  }

  set dto(value: AthleteSettingsDto | null) {
    this.#dto = value;
    if (value !== null) this.#error = null;
    // A fresh read supersedes every open dialog and its in-flight save.
    this.#openDialog = null;
    this.#deleteOpen = false;
    this.#athleteToken += 1;
    this.#athleteBusy = false;
    this.#athleteError = null;
    this.#ftpToken += 1;
    this.#ftpBusy = false;
    this.#ftpError = null;
    this.#maxHrToken += 1;
    this.#maxHrBusy = false;
    this.#maxHrError = null;
    // UI-35: a fresh read supersedes an open connection-log export too.
    this.#exportToken += 1;
    this.#exportBusy = false;
    this.#exportError = "";
    this.#exportResult = EMPTY_EXPORT_RESULT;
    this.#exportState = "choice";
    // UI-42: a fresh read supersedes an in-flight starter restore too; the
    // counts of the last answer stay visible.
    this.#starterToken += 1;
    this.#starterBusy = false;
    this.requestRender();
  }

  /** The devices read (`devices_state()`) the Devices card renders, or null. */
  get devices(): DevicesDto | null {
    return this.#devices;
  }

  set devices(value: DevicesDto | null) {
    this.#devices = value;
    this.requestRender();
  }

  /** UI-46: the capability rows of `diagnostics()` the Devices card states BLE from. */
  get capabilities(): readonly CapabilityRowDto[] | null {
    return this.#capabilityRows;
  }

  set capabilities(value: readonly CapabilityRowDto[] | null) {
    this.#capabilityRows = value === null ? null : [...value];
    this.requestRender();
  }

  /** The connection-log preview (`connection_log_preview("json")`), or null. */
  get connectionLog(): ConnectionLogPreviewDto | null {
    return this.#connectionLog;
  }

  set connectionLog(value: ConnectionLogPreviewDto | null) {
    this.#connectionLog = value;
    this.requestRender();
  }

  /** The sync status read (`sync_status()`) the Sync card renders, or null. */
  get syncStatus(): SyncStatusDto | null {
    return this.#syncStatus;
  }

  set syncStatus(value: SyncStatusDto | null) {
    this.#syncStatus = value;
    if (value !== null) this.#syncReadFailed = false;
    this.requestRender();
  }

  /** True when the `sync_status()` read failed: the card stands with an empty value row. */
  get syncReadFailed(): boolean {
    return this.#syncReadFailed;
  }

  set syncReadFailed(value: boolean) {
    this.#syncReadFailed = value;
    if (value) this.#syncStatus = null;
    this.requestRender();
  }

  /** The cluster read (`cluster_state()`) the Cluster card renders, or null. */
  get clusterInfo(): ClusterStateDto | null {
    return this.#clusterInfo;
  }

  set clusterInfo(value: ClusterStateDto | null) {
    this.#clusterInfo = value;
    if (value !== null) this.#clusterReadFailed = false;
    this.requestRender();
  }

  /** True when the `cluster_state()` read failed: the card stands with an empty value row. */
  get clusterReadFailed(): boolean {
    return this.#clusterReadFailed;
  }

  set clusterReadFailed(value: boolean) {
    this.#clusterReadFailed = value;
    if (value) this.#clusterInfo = null;
    this.requestRender();
  }

  /** The last `Restore starter workouts` answer (WKT-25), or null. */
  get starterRestore(): StarterRestoreDto | null {
    return this.#starterRestore;
  }

  /** The inline error of the last `Restore starter workouts` call, or null. */
  get starterError(): string | null {
    return this.#starterError;
  }

  /** The mode of the mounted backup/restore flow element (UI-44), or null. */
  get backupFlowMode(): BackupFlowMode | null {
    return this.#backupFlowMode;
  }

  /** The state of the Connection log export dialog. */
  get exportState(): ConnectionLogExportState {
    return this.#exportState;
  }

  /** The exported format of the last export run (`json` until one ran). */
  get exportFormat(): ConnectionLogFormat {
    return this.#exportFormat;
  }

  /** The written answer of the export dialog, or null outside the written state. */
  get exportResult(): ConnectionLogExportDto | null {
    return this.#exportState === "written" ? this.#exportResult : null;
  }

  /** The one-line reason of a failed export, or null. */
  get exportError(): string | null {
    return this.#exportError === "" ? null : this.#exportError;
  }

  /** True while the save dialog or the write is in flight. */
  get exportBusy(): boolean {
    return this.#exportBusy;
  }

  /** The stored retention state the privacy card and dialog render. */
  get retention(): RetentionStateDto | null {
    return this.#retention;
  }

  set retention(value: RetentionStateDto | null) {
    this.#retention = value;
    if (value !== null) {
      this.#storedPolicy = value.policy;
      this.#storedPreview = value.preview;
      this.#selectedPolicy = value.policy;
      this.#preview = value.preview;
      this.#retentionError = null;
      this.#previewToken += 1;
    }
    this.requestRender();
  }

  /** The dialog currently open, or null. */
  get openDialog(): SettingsDialog | null {
    return this.#openDialog;
  }

  /** The inline error of the Athlete-name dialog, or null. */
  get athleteNameError(): string | null {
    return this.#athleteError;
  }

  /** The inline error of the FTP dialog, or null. */
  get ftpError(): string | null {
    return this.#ftpError;
  }

  /** The inline error of the Max-HR dialog, or null. */
  get maxHrError(): string | null {
    return this.#maxHrError;
  }

  /** The mode of the Max-HR dialog (`measured` | `estimate`). */
  get maxHrMode(): MaxHrMode {
    return this.#maxHrMode;
  }

  /** The policy row currently selected in the retention dialog. */
  get selectedPolicy(): RetentionPolicyDto {
    return this.#selectedPolicy;
  }

  /** The consequence preview of the selected retention policy, or null. */
  get preview(): RetentionPreviewDto | null {
    return this.#preview;
  }

  /** True while the `Delete N rides?` confirmation is open. */
  get deleteDialogOpen(): boolean {
    return this.#deleteOpen;
  }

  /** The inline error of the retention dialog, or null. */
  get retentionError(): string | null {
    return this.#retentionError;
  }

  /** The inline error of the delete confirmation, or null. */
  get deleteError(): string | null {
    return this.#deleteError;
  }

  /** The failed athlete settings read, or null. */
  get error(): ErrorDto | null {
    return this.#error;
  }

  set error(value: ErrorDto | null) {
    this.#error = value;
    this.requestRender();
  }

  /** True when the wide (laptop) composition is in force. */
  get wideMode(): boolean {
    return this.getAttribute("data-layout") === "wide";
  }

  protected render(): void {
    this.classList.add("sb-screen-settings");
    const wide = this.wideMode;
    this.setAttribute("data-layout", wide ? "wide" : "compact");
    const parts = this.ensureParts();
    this.applyLayout(parts);

    if (this.#error !== null) {
      parts.body.hidden = true;
      parts.errorView.hidden = false;
      parts.errorView.applyProps({
        title: t("app.error.title"),
        body: `${t("app.error.body")} (${this.#error.message})`,
        actionLabel: t("app.error.retry"),
        actionName: SETTINGS_ACTIONS.retry
      });
      this.renderDialogs(parts);
      if (wide) this.setHeader?.(t("screens.settings.title"), "");
      return;
    }

    parts.errorView.hidden = true;
    const dto = this.#dto;
    if (wide) this.setHeader?.(t("screens.settings.title"), "");
    if (dto === null) {
      parts.body.hidden = true;
      this.renderDialogs(parts);
      return;
    }
    parts.body.hidden = false;
    this.renderDto(parts, dto);
  }

  private renderDto(parts: SettingsParts, dto: AthleteSettingsDto): void {
    parts.header.applyProps({ title: t("screens.settings.title"), back: true });

    // ---- the read-only cards of one template -------------------------------
    parts.athleteCard.applyProps({
      label: t("screens.settings.cards.athleteName.label"),
      value: athleteNameValue(dto),
      unit: "",
      caption: athleteNameCaption(dto),
      muted: athleteNameValue(dto) === t("screens.settings.cards.athleteName.notSet"),
      actionLabel: t("screens.settings.cards.athleteName.edit"),
      actionName: SETTINGS_ACTIONS.editAthleteName
    });

    parts.ftpCard.applyProps({
      label: t("screens.settings.cards.ftp.label"),
      value: formatMetricValue(dto.ftpW),
      unit: t("screens.settings.cards.ftp.unit"),
      caption: ftpCaption(dto),
      muted: false,
      actionLabel: t("screens.settings.cards.ftp.edit"),
      actionName: SETTINGS_ACTIONS.editFtp
    });

    const bpm = finiteBpm(dto.maxHrBpm);
    parts.maxHrCard.applyProps({
      label: t("screens.settings.cards.maxHr.label"),
      value: maxHrValue(dto),
      unit: bpm === null ? "" : t("screens.settings.cards.maxHr.unit"),
      caption: maxHrCaption(dto),
      muted: bpm === null,
      actionLabel: t("screens.settings.cards.maxHr.edit"),
      actionName: SETTINGS_ACTIONS.editMaxHr
    });

    parts.powerZonesCard.applyProps({ label: t("screens.settings.cards.powerZones.label") });
    this.renderPowerZones(parts, dto);

    parts.zonesCard.applyProps({ label: t("screens.settings.cards.zones.label") });
    const zones = Array.isArray(dto.hrZones) ? dto.hrZones : [];
    this.renderZones(parts, zones);

    this.renderDevicesCard(parts);
    this.renderConnectionLogCard(parts);
    this.renderSyncCard(parts);
    this.renderRetentionCard(parts);
    this.renderClusterCard(parts);
    this.renderBackupCard(parts);
    this.renderDiagnosticsCard(parts);
    this.renderSetupCard(parts);
    this.renderDialogs(parts);
  }

  /**
   * The Setup card (UI-47, §8.11 "reachable again from settings"): the one
   * entry into the `setup` route in both widths — the permission rows this
   * platform raises and the two athlete values. No value row; the content
   * lives on the setup screen. The action emits
   * `{ name: openSetup, route: "setup" }`.
   */
  private renderSetupCard(parts: SettingsParts): void {
    parts.setupCard.applyProps({
      label: t("screens.settings.cards.setup.label"),
      value: "",
      unit: "",
      caption: t("screens.settings.cards.setup.caption"),
      muted: false,
      actionLabel: t("screens.settings.cards.setup.action"),
      actionName: SETTINGS_ACTIONS.openSetup
    });
  }

  /**
   * The Diagnostics card (UI-45, DSN-09 acceptance "a tester opens
   * diagnostics from settings"): the one entry into the `diagnostics` route
   * in both widths. No value row — the facts live on the diagnostics screen;
   * the action emits `{ name: openDiagnostics, route: "diagnostics" }`.
   */
  private renderDiagnosticsCard(parts: SettingsParts): void {
    parts.diagnosticsCard.applyProps({
      label: t("screens.settings.cards.diagnostics.label"),
      value: "",
      unit: "",
      caption: t("screens.settings.cards.diagnostics.caption"),
      muted: false,
      actionLabel: t("screens.settings.cards.diagnostics.action"),
      actionName: SETTINGS_ACTIONS.openDiagnostics
    });
  }

  /**
   * The Backup & restore card (UI-42, DATA-10, WKT-25 — the operator's
   * Feature-Creep decision of 2026-12-24): `Back up now` and `Restore…` mount
   * the backup / restore flow (`<sb-backup-flow mode="backup|restore">`,
   * UI-44) and `Restore starter workouts` calls `restore_starter_workouts`
   * (BE-74), showing the `added` / `kept` counts. No OUTBOUND switch row, no
   * second Sync entry, no storage facts and no schema/version row exist on
   * this screen: the one `Ride upload` switch lives on the Sync screen and the
   * Sync card above is the only Sync entry.
   */
  private renderBackupCard(parts: SettingsParts): void {
    parts.backupCard.applyProps({
      label: t("screens.settings.cards.backup.label"),
      value: "",
      unit: "",
      caption: t("screens.settings.cards.backup.caption"),
      muted: false,
      actionLabel: "",
      actionName: ""
    });
    parts.backupNowButton.applyProps({
      label: t("screens.settings.cards.backup.backupNow"),
      action: SETTINGS_ACTIONS.backupNow,
      disabled: false
    });
    parts.restoreBackupButton.applyProps({
      label: t("screens.settings.cards.backup.restore"),
      action: SETTINGS_ACTIONS.restoreBackup,
      disabled: false
    });
    parts.restoreStartersButton.applyProps({
      label: t("screens.settings.cards.backup.restoreStarters"),
      action: SETTINGS_ACTIONS.restoreStarters,
      disabled: this.#starterBusy
    });
    const answer = this.#starterRestore;
    const status = answer === null ? "" : starterRestoreText(answer);
    parts.starterStatus.textContent = status;
    parts.starterStatus.hidden = status === "";
    parts.starterStatus.setAttribute(
      "data-added",
      String(answer !== null && Array.isArray(answer.added) ? answer.added.length : 0)
    );
    parts.starterStatus.setAttribute(
      "data-kept",
      String(answer !== null && Array.isArray(answer.kept) ? answer.kept.length : 0)
    );
    parts.starterError.textContent = this.#starterError ?? "";
    parts.starterError.hidden = this.#starterError === null;
  }

  /**
   * The Devices card (UI-35, PLT-12, DEV-05): value from `devices_state()`,
   * action opens the pairing surface — compact `pair` (the only BLE surface at
   * the phone widths, S1), wide `devices` (L08, UI-34).
   */
  private renderDevicesCard(parts: SettingsParts): void {
    const devices = this.#devices;
    parts.devicesCard.hidden = devices === null;
    if (devices === null) return;
    const ble = capabilityAvailable(this.#capabilityRows, "ble");
    parts.devicesCard.applyProps({
      label: t("screens.settings.cards.devices.label"),
      value: devicesCardValue(devices, this.#capabilityRows),
      unit: "",
      caption: t("screens.settings.cards.devices.caption"),
      muted: !ble,
      actionLabel: this.wideMode
        ? t("screens.settings.cards.devices.manage")
        : t("screens.settings.cards.devices.pair"),
      actionName: SETTINGS_ACTIONS.openDevices
    });
  }

  /**
   * The Connection log card (UI-35, DEV-10, PLT-10): value from
   * `connection_log_preview("json")` — `<N> entries · last ride <date>` or
   * `No ride logged yet`; the action opens the export dialog.
   */
  private renderConnectionLogCard(parts: SettingsParts): void {
    const preview = this.#connectionLog;
    parts.connectionLogCard.hidden = preview === null;
    if (preview === null) return;
    parts.connectionLogCard.applyProps({
      label: t("screens.settings.cards.connectionLog.label"),
      value: connectionLogValue(preview),
      unit: "",
      caption: t("screens.settings.cards.connectionLog.caption"),
      muted: preview.rideId === null,
      actionLabel: t("screens.settings.cards.connectionLog.action"),
      actionName: SETTINGS_ACTIONS.openConnectionLog
    });
  }

  /**
   * The Sync card (issue 344; issue 456 per destination; DSN-08 decision 1's
   * SYNC section): the one entry into the Sync screen in both widths, with one
   * value line per destination — Intervals.icu, Strava, Garmin Connect — each
   * carrying its own state and key summary from `sync_status`. The card stays
   * hidden until its own read answered — or failed: then it stands with an
   * empty value row and the `Manage…` action, so a shell without a usable
   * `sync_status` never costs the athlete Settings or the Sync entry.
   */
  private renderSyncCard(parts: SettingsParts): void {
    const status = this.#syncStatus;
    const failed = this.#syncReadFailed;
    parts.syncCard.hidden = status === null && !failed;
    if (status === null && !failed) return;
    parts.syncCard.applyProps({
      label: t("screens.settings.cards.sync.label"),
      value: "",
      lines:
        status === null
          ? []
          : SYNC_PROVIDERS.map((destination) => ({
              destination,
              text: syncCardLine(status, destination)
            })),
      unit: "",
      caption: t("screens.settings.cards.sync.caption"),
      muted: status !== null && syncCardMuted(status),
      credentialState: status === null ? "" : syncCardCredentialState(status),
      actionLabel:
        status === null
          ? t("screens.settings.cards.sync.manage")
          : syncCardActionLabel(status),
      actionName: SETTINGS_ACTIONS.openSync
    });
  }

  /**
   * The Cluster card (Cluster-Sync-MVP, DSN-10 entry, plan §4.3): the one
   * entry into the cluster screen in both widths — `Manage…` -> `{ name:
   * "openCluster", route: "cluster" }`. Value from `cluster_state()` (`N
   * paired · M connected` or `No paired devices`), caption `Devices on this
   * WLAN`. The read is tolerant like the Sync card: it stays hidden until its
   * own read answered — or failed: then the card stands with an empty value
   * row and the `Manage…` action, so the entry is never lost.
   */
  private renderClusterCard(parts: SettingsParts): void {
    const info = this.#clusterInfo;
    const failed = this.#clusterReadFailed;
    parts.clusterCard.hidden = info === null && !failed;
    if (info === null && !failed) return;
    parts.clusterCard.applyProps({
      label: t("screens.settings.cards.cluster.label"),
      value: info === null ? "" : clusterCardValue(info),
      unit: "",
      caption: t("screens.settings.cards.cluster.caption"),
      muted: info !== null && info.paired.length === 0,
      actionLabel: t("screens.settings.cards.cluster.action"),
      actionName: SETTINGS_ACTIONS.openCluster
    });
  }

  /** The Privacy & data card: `Retention · <policy>` + `Change…`. */
  private renderRetentionCard(parts: SettingsParts): void {
    const retention = this.#retention;
    parts.privacyCard.hidden = retention === null;
    if (retention === null) return;
    parts.privacyCard.applyProps({
      label: t("screens.settings.cards.privacy.label"),
      value: retentionCardValue(retention.policy),
      unit: "",
      caption: t("screens.settings.retentionDialog.rule"),
      muted: false,
      actionLabel: t("screens.settings.cards.privacy.action"),
      actionName: SETTINGS_ACTIONS.editRetention
    });
  }

  /**
   * The Power zones card (operator report 2026-12-20): the seven fixed ANA-11
   * zones one under another — zone-coloured chip, `Z1 Active recovery`, the
   * `% FTP` range and the watt range from the DTO — and the named Sweet Spot
   * band as its "of which" line in zone.ss with the dashed key. Every number
   * arrives pre-formatted from the core; the screen prints it (ADR-0006).
   */
  private renderPowerZones(parts: SettingsParts, dto: AthleteSettingsDto): void {
    const zones: readonly PowerZoneDto[] = Array.isArray(dto.powerZones) ? dto.powerZones : [];
    const band = typeof dto.sweetSpot === "object" && dto.sweetSpot !== null ? dto.sweetSpot : null;

    const signature = `${zones
      .map((zone) => `${zone.zone}:${zone.name}:${zone.percentRange}:${zone.wattRange}`)
      .join("|")}|${band === null ? "" : `${band.name}:${band.percentRange}:${band.wattRange}`}`;
    if (parts.powerList.getAttribute("data-signature") !== signature) {
      parts.powerList.setAttribute("data-signature", signature);
      parts.powerList.replaceChildren(...zones.map((zone) => this.createPowerRow(zone)));
    }

    const text = band === null ? "" : sweetSpotText(band);
    parts.sweetSpot.hidden = text === "";
    parts.sweetSpotText.textContent = text;
  }

  private createPowerRow(zone: PowerZoneDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-settings__power-row";
    item.setAttribute("data-zone", zone.zone);

    const chip = document.createElement("span");
    chip.className = "sb-screen-settings__power-chip";
    chip.setAttribute("aria-hidden", "true");

    const name = document.createElement("span");
    name.className = "sb-screen-settings__power-name";
    name.textContent = powerZoneName(zone);

    const percent = document.createElement("span");
    percent.className = "sb-screen-settings__power-pct";
    percent.textContent = zone.percentRange;

    const watts = document.createElement("span");
    watts.className = "sb-screen-settings__power-watts";
    watts.textContent = zone.wattRange;

    item.append(chip, name, percent, watts);
    return item;
  }

  /**
   * The Heart-rate zones card: the five neutral bands one under another on
   * both compositions (contract HrZoneRow rows; Q35 = b — no zone colour).
   * Without a max HR the card prints `Set max heart rate first`.
   */
  private renderZones(parts: SettingsParts, zones: readonly HeartRateZoneDto[]): void {
    parts.zonesEmpty.textContent =
      zones.length === 0 ? t("screens.settings.cards.zones.empty") : "";
    parts.zonesEmpty.hidden = zones.length > 0;

    const signature = zones
      .map(
        (zone) =>
          `${zone.index}:${zone.lowPercent}:${zone.highPercent}:${zone.lowBpm}:${zone.highBpm}`
      )
      .join("|");
    if (parts.zonesHost.getAttribute("data-signature") === signature) return;
    parts.zonesHost.setAttribute("data-signature", signature);

    if (zones.length === 0) {
      parts.zonesHost.replaceChildren();
      return;
    }
    parts.zonesHost.replaceChildren(this.createZoneList(zones));
  }

  private createZoneList(zones: readonly HeartRateZoneDto[]): HTMLUListElement {
    const list = document.createElement("ul");
    list.className = "sb-screen-settings__zone-list";
    for (const zone of zones) {
      const item = document.createElement("li");
      item.className = "sb-screen-settings__zone-item";
      const row = document.createElement("sb-hr-zone-row") as HrZoneRow;
      row.applyProps({
        index: zone.index,
        lowPercent: zone.lowPercent,
        highPercent: zone.highPercent,
        lowBpm: zone.lowBpm,
        highBpm: zone.highBpm
      });
      item.append(row);
      list.append(item);
    }
    return list;
  }

  // ---- dialogs --------------------------------------------------------------

  private renderDialogs(parts: SettingsParts): void {
    this.renderAthleteNameDialog(parts);
    this.renderFtpDialog(parts);
    this.renderMaxHrDialog(parts);
    this.renderRetentionDialog(parts);
    this.renderDeleteDialog(parts);
    this.renderConnectionLogDialog(parts);
  }

  private renderAthleteNameDialog(parts: SettingsParts): void {
    if (this.#openDialog !== "athleteName") {
      detach(this, parts.athleteShell);
      return;
    }
    parts.athleteForm.applyProps({
      title: t("screens.settings.athleteNameDialog.title"),
      body: "",
      closable: false,
      primaryLabel: t("common.save"),
      primaryName: SETTINGS_ACTIONS.athleteNameSave,
      primaryDisabled: this.#athleteBusy,
      secondaryLabel: t("common.cancel"),
      secondaryName: SETTINGS_ACTIONS.athleteNameCancel
    });
    if (parts.athleteInput.value !== this.#athleteDraft) {
      parts.athleteInput.value = this.#athleteDraft;
    }
    parts.athleteHint.textContent = t("screens.settings.athleteNameDialog.hint");
    parts.athleteError.hidden = this.#athleteError === null;
    parts.athleteError.textContent = this.#athleteError ?? "";
    attach(this, parts.athleteShell);
  }

  private renderFtpDialog(parts: SettingsParts): void {
    if (this.#openDialog !== "ftp") {
      detach(this, parts.ftpShell);
      return;
    }
    parts.ftpForm.applyProps({
      title: t("screens.settings.ftpDialog.title"),
      body: "",
      closable: false,
      primaryLabel: t("common.save"),
      primaryName: SETTINGS_ACTIONS.ftpSave,
      primaryDisabled: this.#ftpBusy,
      secondaryLabel: t("common.cancel"),
      secondaryName: SETTINGS_ACTIONS.ftpCancel
    });
    parts.ftpStepper.applyProps({
      value: this.#ftpDraft,
      min: FTP_MIN_W,
      max: FTP_MAX_W,
      label: "",
      editable: true,
      decreaseName: SETTINGS_ACTIONS.ftpDecrease,
      increaseName: SETTINGS_ACTIONS.ftpIncrease
    });
    parts.ftpHint.textContent = t("screens.settings.ftpDialog.hint");
    this.syncFtpControls(parts);
    attach(this, parts.ftpShell);
  }

  private syncFtpControls(parts: SettingsParts): void {
    // The stepper derives its per-button disabled state from the draft and
    // the bounds; the dialog only prints the inline message.
    parts.ftpError.hidden = this.#ftpError === null;
    parts.ftpError.textContent = this.#ftpError ?? "";
  }

  private renderMaxHrDialog(parts: SettingsParts): void {
    if (this.#openDialog !== "maxHr") {
      detach(this, parts.maxHrShell);
      return;
    }
    parts.maxHrForm.applyProps({
      title: t("screens.settings.maxHrDialog.title"),
      body: "",
      closable: false,
      primaryLabel: t("common.save"),
      primaryName: SETTINGS_ACTIONS.maxHrSave,
      primaryDisabled: this.#maxHrBusy,
      secondaryLabel: t("common.cancel"),
      secondaryName: SETTINGS_ACTIONS.maxHrCancel
    });
    parts.maxHrModeControl.applyProps({
      mode: this.#maxHrMode === "estimate" ? "sim" : "erg",
      ergLabel: t("screens.settings.maxHrDialog.measured"),
      simLabel: t("screens.settings.maxHrDialog.estimateMode"),
      action: SETTINGS_ACTIONS.maxHrMode,
      label: t("screens.settings.maxHrDialog.modeLabel")
    });
    parts.maxHrMeasured.hidden = this.#maxHrMode !== "measured";
    parts.maxHrEstimate.hidden = this.#maxHrMode !== "estimate";
    if (parts.bpmInput.value !== this.#bpmDraft) parts.bpmInput.value = this.#bpmDraft;
    if (parts.ageInput.value !== this.#ageDraft) parts.ageInput.value = this.#ageDraft;
    parts.bpmLabel.textContent = t("screens.settings.maxHrDialog.bpmLabel");
    parts.bpmUnit.textContent = t("screens.settings.maxHrDialog.unit");
    parts.ageLabelText.textContent = t("screens.settings.maxHrDialog.ageLabel");
    parts.ageHint.textContent = ` · ${t("screens.settings.maxHrDialog.ageHint")}`;
    parts.estimateButton.applyProps({
      label: t("screens.settings.maxHrDialog.estimate"),
      action: SETTINGS_ACTIONS.maxHrEstimate,
      disabled: this.#maxHrBusy
    });
    parts.estimateNote.textContent = t("screens.settings.maxHrDialog.estimateNote");
    const result =
      this.#estimatedAge !== null && this.#estimatedBpm !== null
        ? `${formatMetricValue(this.#estimatedBpm)} ${t("screens.settings.maxHrDialog.unit")}${t("screens.settings.maxHrDialog.join")}${t("screens.settings.cards.maxHr.captionEstimated")}`
        : "";
    parts.estimateResult.textContent = result;
    parts.estimateResult.hidden = result === "";
    parts.maxHrError.hidden = this.#maxHrError === null;
    parts.maxHrError.textContent = this.#maxHrError ?? "";
    attach(this, parts.maxHrShell);
  }

  private renderRetentionDialog(parts: SettingsParts): void {
    if (this.#openDialog !== "retention") {
      detach(this, parts.retentionShell);
      return;
    }
    parts.retentionForm.applyProps({
      title: t("screens.settings.retentionDialog.title"),
      body: "",
      closable: false,
      primaryLabel: t("screens.settings.retentionDialog.apply"),
      primaryName: SETTINGS_ACTIONS.retentionApply,
      primaryDisabled: this.#applyBusy,
      secondaryLabel: t("common.cancel"),
      secondaryName: SETTINGS_ACTIONS.retentionCancel
    });

    const locked = this.#applyBusy || this.#deleteBusy;
    for (let index = 0; index < parts.policyRows.length; index += 1) {
      const row = parts.policyRows[index];
      const policy = RETENTION_POLICIES[index];
      if (row === undefined || policy === undefined) continue;
      const selected = policy === this.#selectedPolicy;
      row.setAttribute("aria-checked", selected ? "true" : "false");
      row.setAttribute("data-selected", selected ? "true" : "false");
      row.disabled = locked;
    }

    const preview = this.#preview;
    parts.consequence.textContent =
      preview === null ? "" : retentionConsequence(this.#selectedPolicy, preview.rideCount);
    parts.consequence.hidden = preview === null;
    parts.consequence.setAttribute("data-policy", this.#selectedPolicy);
    parts.consequence.setAttribute("data-count", String(preview?.rideCount ?? 0));
    parts.retentionRule.textContent = t("screens.settings.retentionDialog.rule");

    const deleteDisabled =
      preview === null ||
      preview.rideCount <= 0 ||
      this.#deleteBusy ||
      this.#applyBusy;
    parts.deleteButton.applyProps({
      label: t("screens.settings.retentionDialog.deleteAction"),
      action: SETTINGS_ACTIONS.deleteOld,
      disabled: deleteDisabled
    });

    parts.retentionError.hidden = this.#retentionError === null;
    parts.retentionError.textContent = this.#retentionError ?? "";
    attach(this, parts.retentionShell);
  }

  private renderDeleteDialog(parts: SettingsParts): void {
    if (!this.#deleteOpen || this.#openDialog !== "retention") {
      detach(this, parts.deleteShell);
      return;
    }
    parts.deleteDialog.applyProps({
      title: retentionDialogTitle(this.#deleteCount),
      body: t("screens.settings.retentionDialog.delete.body"),
      primaryLabel: retentionDialogPrimary(this.#deleteCount),
      primaryName: SETTINGS_ACTIONS.deleteConfirm,
      secondaryLabel: t("screens.settings.retentionDialog.delete.secondary"),
      secondaryName: SETTINGS_ACTIONS.deleteCancel
    });
    parts.deleteError.hidden = this.#deleteError === null;
    parts.deleteError.textContent = this.#deleteError ?? "";
    attach(this, parts.deleteShell);
  }

  /**
   * The Connection log export dialog (UI-35): the choice state with the two
   * export actions `Export JSON` / `Export text` (disabled while no ride is
   * logged or while the save dialog / write is in flight), the written state
   * (file name, size, entry count, full path and `Done`) and the failed state
   * (the one-line reason with `Retry` / `Cancel`). No Share, no Show in
   * folder, no progress percentage (Q32 = c).
   */
  private renderConnectionLogDialog(parts: SettingsParts): void {
    if (this.#openDialog !== "connectionLog") {
      detach(this, parts.connShell);
      return;
    }
    const preview = this.#connectionLog;
    const state = this.#exportState;
    const choice = state === "choice";
    const written = state === "written";
    const failed = state === "failed";
    const result = this.#exportResult;

    parts.connForm.applyProps({
      title: t("screens.settings.connectionLogDialog.title"),
      body: choice
        ? preview === null
          ? t("screens.settings.cards.connectionLog.empty")
          : connectionLogValue(preview)
        : "",
      closable: false,
      primaryLabel: written
        ? t("screens.settings.connectionLogDialog.done")
        : failed
          ? t("screens.settings.connectionLogDialog.retry")
          : "",
      primaryName: written ? SETTINGS_ACTIONS.connDone : SETTINGS_ACTIONS.connRetry,
      primaryDisabled: this.#exportBusy,
      secondaryLabel: choice || failed ? t("common.cancel") : "",
      secondaryName: SETTINGS_ACTIONS.connCancel
    });

    const locked = this.#exportBusy || !canExportConnectionLog(preview);
    parts.exportJsonRow.disabled = locked;
    parts.exportTextRow.disabled = locked;
    parts.exportOptions.hidden = !choice;
    parts.exportResult.hidden = !written;
    parts.exportFile.textContent = result.fileName;
    parts.exportMeta.textContent = connectionLogWrittenMeta(result);
    parts.exportPlace.textContent = result.place;
    parts.exportError.hidden = !failed;
    parts.exportError.textContent = this.#exportError;
    attach(this, parts.connShell);
  }

  /** Put the compact header or the wide L07 block under the host. */
  private applyLayout(parts: SettingsParts): void {
    const wide = this.wideMode;
    if (this.#appliedWide === wide) return;
    if (wide) this.replaceChildren(parts.body, parts.errorView);
    else this.replaceChildren(parts.header, parts.body, parts.errorView);
    // UI-42: the mounted backup/restore flow lives on the host beside the
    // layout children; a wide <-> compact switch must not drop it.
    if (this.#backupFlow !== null) this.append(this.#backupFlow);
    this.#appliedWide = wide;
  }

  // ---- dialog open / close / focus ------------------------------------------

  private openFtpDialog(): void {
    const dto = this.#dto;
    if (dto === null) return;
    this.#openDialog = "ftp";
    this.#ftpDraft = String(dto.ftpW);
    this.#ftpError = null;
    this.#ftpBusy = false;
    this.#ftpToken += 1;
    this.requestRender();
    this.focusDialog("ftp");
  }

  private openAthleteNameDialog(): void {
    const dto = this.#dto;
    if (dto === null) return;
    // Already open or a save is in flight: a second open request is a no-op.
    if (this.#openDialog === "athleteName" || this.#athleteBusy) return;
    this.#openDialog = "athleteName";
    this.#athleteDraft = typeof dto.athleteName === "string" ? dto.athleteName : "";
    this.#athleteError = null;
    this.#athleteBusy = false;
    this.#athleteToken += 1;
    this.requestRender();
    this.focusDialog("athleteName");
  }

  private openMaxHrDialog(): void {
    const dto = this.#dto;
    if (dto === null) return;
    this.#openDialog = "maxHr";
    this.#maxHrMode = dto.maxHrSource === "estimated" ? "estimate" : "measured";
    this.#bpmDraft = finiteBpm(dto.maxHrBpm) === null ? "" : String(dto.maxHrBpm);
    this.#ageDraft = "";
    this.#estimatedAge = null;
    this.#estimatedBpm = null;
    this.#maxHrError = null;
    this.#maxHrBusy = false;
    this.#maxHrToken += 1;
    this.requestRender();
    this.focusDialog("maxHr");
  }

  private openRetentionDialog(): void {
    const retention = this.#retention;
    if (retention === null) return;
    this.#openDialog = "retention";
    this.#selectedPolicy = retention.policy;
    this.#preview = retention.preview;
    this.#retentionError = null;
    this.#applyBusy = false;
    this.#deleteOpen = false;
    this.#deleteError = null;
    this.#previewToken += 1;
    this.requestRender();
    this.focusDialog("retention");
  }

  /**
   * The Devices card's action (UI-35): compact opens the Pair device surface
   * (`pair`, the only BLE surface at phone widths — S1), wide opens the L08
   * Devices screen (`devices`). The route travels in the sb-action detail;
   * the shell owns the navigation (and remembers settings as the pair origin).
   */
  private openDevicesSurface(): void {
    if (this.#dto === null || this.#devices === null) return;
    const route = this.wideMode ? "devices" : "pair";
    this.emit("sb-action", { name: SETTINGS_ACTIONS.openDevices, route });
  }

  /**
   * The Sync card's action (issue 344): one route in both widths — the Sync screen
   * (`sync`, UI-36; the shell lights the Settings rail item and remembers
   * Settings as the sync origin). The card is hidden until its read answered
   * or failed, so a click before that (or without the Settings DTO) is
   * ignored.
   */
  private openSyncSurface(): void {
    if (this.#dto === null) return;
    if (this.#syncStatus === null && !this.#syncReadFailed) return;
    this.emit("sb-action", { name: SETTINGS_ACTIONS.openSync, route: "sync" });
  }

  /**
   * The Cluster card's action (Cluster-Sync-MVP): one route in both widths —
   * the cluster screen (`cluster`; the shell lights the Settings rail item and
   * remembers Settings as the cluster origin). The card is hidden until its
   * read answered or failed, so a click before that (or without the Settings
   * DTO) is ignored.
   */
  private openClusterSurface(): void {
    if (this.#dto === null) return;
    if (this.#clusterInfo === null && !this.#clusterReadFailed) return;
    this.emit("sb-action", { name: SETTINGS_ACTIONS.openCluster, route: "cluster" });
  }

  /**
   * The Diagnostics card's action (UI-45): one route in both widths — the
   * diagnostics screen (`diagnostics`; the shell lights the Settings rail
   * item and remembers Settings as the diagnostics origin). Ignored while the
   * Settings read has not answered (the card is not drawn then).
   */
  private openDiagnosticsSurface(): void {
    if (this.#dto === null) return;
    this.emit("sb-action", { name: SETTINGS_ACTIONS.openDiagnostics, route: "diagnostics" });
  }

  /**
   * The Setup card's action (UI-47): one route in both widths — the setup
   * screen (`setup`; the shell remembers Settings as the setup origin, so
   * `Continue` and the back chevron return here). Ignored while the Settings
   * read has not answered (the card is not drawn then).
   */
  private openSetupSurface(): void {
    if (this.#dto === null) return;
    this.emit("sb-action", { name: SETTINGS_ACTIONS.openSetup, route: "setup" });
  }

  /**
   * `Back up now` / `Restore…` (UI-42 -> UI-44): mount one
   * `<sb-backup-flow mode="backup|restore">` element on the screen host. The
   * flow owns its dialog / sheet, its reads (`backup_store`,
   * `restore_backup`, the OS dialogs — all through `ipc.ts`) and its close:
   * it emits `sb-action { name: "backupFlowClose" }` (and may remove itself).
   * A second press replaces the mounted flow.
   */
  private openBackupFlow(mode: BackupFlowMode): void {
    if (this.#dto === null) return;
    this.removeBackupFlow();
    const flow = document.createElement(BACKUP_FLOW_TAG);
    flow.classList.add("sb-screen-settings__backup-flow");
    flow.setAttribute("mode", mode);
    this.append(flow);
    this.#backupFlow = flow;
    this.#backupFlowMode = mode;
    this.requestRender();
  }

  /** Drop the mounted flow element (without restoring focus). */
  private removeBackupFlow(): void {
    if (this.#backupFlow === null) return;
    if (this.#backupFlow.parentElement === this) this.#backupFlow.remove();
    this.#backupFlow = null;
    this.#backupFlowMode = null;
  }

  /**
   * The flow closed (`backupFlowClose`): drop it and restore focus to its
   * entry. A successful restore (`restored: true` on the close action) replaced
   * the store, so the screen re-reads its data — the restored settings, rides
   * and devices show without leaving the screen.
   */
  private closeBackupFlow(restored: boolean): void {
    if (this.#backupFlow === null) return;
    this.removeBackupFlow();
    this.requestRender();
    this.ensureParts().backupNowButton.focus();
    if (restored) this.retry?.();
  }

  /**
   * `Restore starter workouts` (WKT-25, BE-74, D-V4-14): calls
   * `restore_starter_workouts` once and shows the `added` / `kept` counts
   * (`2 added · 3 kept`). A refusal shows the one-line reason; nothing is
   * deleted or overwritten by the core.
   */
  private runRestoreStarters(): void {
    if (this.#dto === null || this.#starterBusy) return;
    const token = ++this.#starterToken;
    this.#starterBusy = true;
    this.#starterError = null;
    this.requestRender();
    restoreStarterWorkouts().then(
      (answer) => {
        if (token !== this.#starterToken || !this.isConnected) return;
        this.#starterBusy = false;
        this.#starterRestore = answer;
        this.#starterError = null;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#starterToken || !this.isConnected) return;
        this.#starterBusy = false;
        this.#starterRestore = null;
        this.#starterError = `${t("screens.settings.cards.backup.restoreStartersFailed")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  /** The Connection log card's action: open the export dialog on the choice state. */
  private openConnectionLogDialog(): void {
    if (this.#dto === null || this.#connectionLog === null) return;
    this.#openDialog = "connectionLog";
    this.#exportState = "choice";
    this.#exportFormat = "json";
    this.#exportResult = EMPTY_EXPORT_RESULT;
    this.#exportError = "";
    this.#exportBusy = false;
    this.#exportToken += 1;
    this.requestRender();
    this.focusDialog("connectionLog");
  }

  /**
   * Run one connection-log export (UI-35, DEV-10, Q32 = c): the native save
   * dialog opens with the preview's `suggestedFileName` first; only a returned
   * path calls `export_connection_log(rideId, format, path)`. A cancelled save
   * dialog (`null`) writes nothing, returns to the choice state and is not an
   * error. There is no progress percentage and no Cancel while it runs.
   */
  private async runConnectionLogExport(format: ConnectionLogFormat): Promise<void> {
    if (this.#openDialog !== "connectionLog" || this.#exportBusy) return;
    const preview = this.#connectionLog;
    if (!canExportConnectionLog(preview)) return;
    const rideId = preview.rideId;
    const suggested = preview.suggestedFileName;
    const token = ++this.#exportToken;
    this.#exportFormat = format;
    this.#exportBusy = true;
    this.#exportError = "";
    this.#exportResult = EMPTY_EXPORT_RESULT;
    this.#exportState = "choice";
    this.requestRender();
    try {
      const path = await pickExportDestination(suggested);
      if (token !== this.#exportToken || !this.isConnected) return;
      if (path === null) {
        this.#exportBusy = false;
        this.#exportState = "choice";
        this.requestRender();
        return;
      }
      const result = await exportConnectionLog(rideId, format, path);
      if (token !== this.#exportToken || !this.isConnected) return;
      this.#exportBusy = false;
      this.#exportResult = result;
      this.#exportState = "written";
      this.requestRender();
    } catch (error: unknown) {
      if (token !== this.#exportToken || !this.isConnected) return;
      this.#exportBusy = false;
      this.#exportResult = EMPTY_EXPORT_RESULT;
      this.#exportError = toErrorDto(error).message;
      this.#exportState = "failed";
      this.requestRender();
    }
  }

  /** Close one dialog without saving; focus returns to its card's action button. */
  private closeDialog(kind: SettingsDialog): void {
    if (this.#openDialog !== kind) return;
    // No Cancel while the synchronous write / save dialog is in flight.
    if (kind === "connectionLog" && this.#exportBusy) return;
    this.#openDialog = null;
    if (kind === "athleteName") {
      this.#athleteError = null;
      this.#athleteBusy = false;
      this.#athleteToken += 1;
    } else if (kind === "ftp") {
      this.#ftpError = null;
      this.#ftpBusy = false;
      this.#ftpToken += 1;
    } else if (kind === "maxHr") {
      this.#maxHrError = null;
      this.#maxHrBusy = false;
      this.#maxHrToken += 1;
      this.#estimatedAge = null;
      this.#estimatedBpm = null;
    } else if (kind === "connectionLog") {
      this.#exportError = "";
      this.#exportResult = EMPTY_EXPORT_RESULT;
      this.#exportState = "choice";
      this.#exportBusy = false;
      this.#exportToken += 1;
    } else {
      this.#deleteOpen = false;
      this.#deleteError = null;
      this.#retentionError = null;
      this.#applyBusy = false;
      this.#previewToken += 1;
      this.#selectedPolicy = this.#storedPolicy;
      this.#preview = this.#storedPreview;
    }
    this.requestRender();
    this.restoreFocus(kind);
  }

  /** Esc closes the topmost dialog without saving. */
  private closeTop(): void {
    if (this.#deleteOpen) this.cancelDeleteOld();
    else if (this.#openDialog !== null) this.closeDialog(this.#openDialog);
  }

  private topShell(parts: SettingsParts): DialogShell | null {
    if (this.#deleteOpen && this.#openDialog === "retention") return parts.deleteShell;
    if (this.#openDialog === "athleteName") return parts.athleteShell;
    if (this.#openDialog === "ftp") return parts.ftpShell;
    if (this.#openDialog === "maxHr") return parts.maxHrShell;
    if (this.#openDialog === "connectionLog") return parts.connShell;
    if (this.#openDialog === "retention") return parts.retentionShell;
    return null;
  }

  private focusDialog(kind: SettingsDialog): void {
    queueMicrotask(() => {
      if (!this.isConnected) return;
      const parts = this.ensureParts();
      if (kind === "athleteName") parts.athleteInput.focus();
      else if (kind === "ftp") parts.ftpStepper.focusInput();
      else if (kind === "maxHr") {
        if (this.#maxHrMode === "estimate") parts.ageInput.focus();
        else parts.bpmInput.focus();
      } else if (kind === "connectionLog") {
        parts.exportJsonRow.focus();
      } else {
        const row =
          parts.policyRows.find((candidate) => candidate.getAttribute("aria-checked") === "true") ??
          parts.deleteButton;
        row.focus();
      }
    });
  }

  private restoreFocus(kind: SettingsDialog): void {
    const parts = this.ensureParts();
    const card =
      kind === "athleteName"
        ? parts.athleteCard
        : kind === "ftp"
          ? parts.ftpCard
          : kind === "maxHr"
            ? parts.maxHrCard
            : kind === "connectionLog"
              ? parts.connectionLogCard
              : parts.privacyCard;
    card.actionButton.focus();
  }

  private readonly onKeydown = (event: KeyboardEvent): void => {
    const parts = this.ensureParts();
    const shell = this.topShell(parts);
    if (shell === null) return;
    if (event.key === "Escape") {
      event.preventDefault();
      this.closeTop();
      return;
    }
    if (event.key !== "Tab") return;
    const card = shell.cardSlot;
    const focusable = [...card.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)].filter(
      (element) =>
        !element.hidden &&
        element.closest("[hidden]") === null &&
        !(element as HTMLButtonElement).disabled
    );
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (first === undefined || last === undefined) return;
    const active = document.activeElement;
    const inside = active !== null && card.contains(active);
    if (event.shiftKey) {
      if (!inside || active === first) {
        event.preventDefault();
        last.focus();
      }
    } else if (!inside || active === last) {
      event.preventDefault();
      first.focus();
    }
  };

  // ---- Athlete-name save ------------------------------------------------------

  private saveAthleteNameDialog(): void {
    if (this.#athleteBusy) return;
    const raw = this.#athleteDraft;
    if (!athleteNameValid(raw)) {
      this.#athleteError = t("screens.settings.athleteNameDialog.invalid");
      this.requestRender();
      return;
    }
    const token = ++this.#athleteToken;
    this.#athleteBusy = true;
    this.#athleteError = null;
    this.requestRender();
    saveAthleteName(raw).then(
      (next) => {
        if (token !== this.#athleteToken || !this.isConnected) return;
        this.#athleteBusy = false;
        this.#dto = next;
        this.#openDialog = null;
        this.requestRender();
        this.restoreFocus("athleteName");
        // Tell the shell so the wide navigation rail shows (or drops) the
        // athlete line at once — the name is not re-read from the store.
        this.emit("sb-action", {
          name: SETTINGS_ACTIONS.athleteNameChanged,
          athleteName: next.athleteName
        });
      },
      (error: unknown) => {
        if (token !== this.#athleteToken || !this.isConnected) return;
        this.#athleteBusy = false;
        this.#athleteError = `${t("screens.settings.athleteNameDialog.saveFailed")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  // ---- FTP save -------------------------------------------------------------

  private stepFtp(delta: number): void {
    if (this.#ftpBusy || this.#openDialog !== "ftp") return;
    const current = wholeNumber(this.#ftpDraft);
    if (current === null) return;
    const next = Math.min(FTP_MAX_W, Math.max(FTP_MIN_W, current + delta));
    if (next === current) return;
    this.#ftpDraft = String(next);
    this.#ftpError = null;
    this.requestRender();
  }

  private saveFtp(): void {
    const dto = this.#dto;
    if (dto === null || this.#ftpBusy) return;
    const ftpW = parseFtpW(this.#ftpDraft);
    if (ftpW === null) {
      this.#ftpError = t("screens.settings.ftpDialog.invalid");
      this.requestRender();
      return;
    }
    const token = ++this.#ftpToken;
    this.#ftpBusy = true;
    this.#ftpError = null;
    this.requestRender();
    saveSettings({ ftpW }).then(
      (preRide) => {
        if (token !== this.#ftpToken || !this.isConnected) return;
        this.#ftpBusy = false;
        // The answer is the rebuilt PreRideDto: its FTP / scale fields feed
        // the FTP card (`answer re-renders the card`).
        this.#dto = {
          ...dto,
          ftpW: preRide.ftpW,
          ftpIsDefault: preRide.ftpIsDefault,
          startScalePercent: preRide.startScalePercent,
          effectiveFtpW: preRide.effectiveFtpW
        };
        this.#openDialog = null;
        this.requestRender();
        this.restoreFocus("ftp");
      },
      (error: unknown) => {
        if (token !== this.#ftpToken || !this.isConnected) return;
        this.#ftpBusy = false;
        this.#ftpError = `${t("screens.settings.ftpDialog.saveFailed")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  // ---- Max-HR save / estimate ------------------------------------------------

  private setMaxHrMode(mode: MaxHrMode): void {
    if (this.#openDialog !== "maxHr" || this.#maxHrMode === mode) return;
    this.#maxHrMode = mode;
    this.#maxHrError = null;
    this.requestRender();
  }

  private estimateFromAge(): void {
    if (this.#maxHrBusy) return;
    const age = wholeNumber(this.#ageDraft);
    if (age === null) {
      this.#maxHrError = t("screens.settings.maxHrDialog.invalidAge");
      this.requestRender();
      return;
    }
    this.runEstimate(age, false);
  }

  private saveMaxHrDialog(): void {
    if (this.#maxHrBusy) return;
    if (this.#maxHrMode === "estimate") {
      const age = wholeNumber(this.#ageDraft);
      if (age === null) {
        this.#maxHrError = t("screens.settings.maxHrDialog.invalidAge");
        this.requestRender();
        return;
      }
      this.runEstimate(age, true);
      return;
    }
    const bpm = wholeNumber(this.#bpmDraft);
    if (bpm === null) {
      this.#maxHrError = t("screens.settings.maxHrDialog.invalidBpm");
      this.requestRender();
      return;
    }
    this.runMeasured(bpm);
  }

  private runMeasured(bpm: number): void {
    const token = ++this.#maxHrToken;
    this.#maxHrBusy = true;
    this.#maxHrError = null;
    this.requestRender();
    saveMaxHr(bpm).then(
      (next) => {
        if (token !== this.#maxHrToken || !this.isConnected) return;
        this.#maxHrBusy = false;
        this.#dto = next;
        this.#openDialog = null;
        this.requestRender();
        this.restoreFocus("maxHr");
      },
      (error: unknown) => {
        if (token !== this.#maxHrToken || !this.isConnected) return;
        this.#maxHrBusy = false;
        this.#maxHrError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  private runEstimate(age: number, close: boolean): void {
    const token = ++this.#maxHrToken;
    this.#maxHrBusy = true;
    this.#maxHrError = null;
    this.requestRender();
    estimateMaxHr(age).then(
      (next) => {
        if (token !== this.#maxHrToken || !this.isConnected) return;
        this.#maxHrBusy = false;
        this.#dto = next;
        this.#estimatedAge = age;
        const bpm = finiteBpm(next.maxHrBpm);
        this.#estimatedBpm = bpm;
        this.#bpmDraft = bpm === null ? "" : String(bpm);
        if (close) this.#openDialog = null;
        this.requestRender();
        if (close) this.restoreFocus("maxHr");
      },
      (error: unknown) => {
        if (token !== this.#maxHrToken || !this.isConnected) return;
        this.#maxHrBusy = false;
        this.#maxHrError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  // ---- retention --------------------------------------------------------------

  /** Pick one retention policy: re-read the consequence count unless stored. */
  private selectPolicy(policy: RetentionPolicyDto): void {
    if (this.#openDialog !== "retention" || this.#applyBusy || this.#deleteBusy) return;
    if (policy === this.#selectedPolicy) return;
    this.#selectedPolicy = policy;
    this.#retentionError = null;
    if (policy === this.#storedPolicy) {
      this.#preview = this.#storedPreview;
      this.#previewToken += 1;
      this.requestRender();
      return;
    }
    this.#preview = null;
    const token = ++this.#previewToken;
    this.requestRender();
    retentionPreview(policy).then(
      (preview) => {
        if (token !== this.#previewToken || !this.isConnected) return;
        if (this.#selectedPolicy !== policy) return;
        this.#preview = preview;
        this.#retentionError = null;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#previewToken || !this.isConnected) return;
        this.#retentionError = `${t("screens.settings.retentionDialog.previewFailed")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  /** `Apply`: persist the selected policy (writing a policy deletes nothing). */
  private applyRetention(): void {
    if (this.#openDialog !== "retention" || this.#applyBusy || this.#deleteBusy) return;
    const policy = this.#selectedPolicy;
    const token = ++this.#applyToken;
    this.#applyBusy = true;
    this.#retentionError = null;
    this.requestRender();
    saveRetentionPolicy(policy).then(
      (next) => {
        if (token !== this.#applyToken || !this.isConnected) return;
        this.#applyBusy = false;
        this.#retention = next;
        this.#storedPolicy = next.policy;
        this.#storedPreview = next.preview;
        this.#selectedPolicy = next.policy;
        this.#preview = next.preview;
        this.#retentionError = null;
        this.#openDialog = null;
        this.requestRender();
        this.restoreFocus("retention");
      },
      (error: unknown) => {
        if (token !== this.#applyToken || !this.isConnected) return;
        this.#applyBusy = false;
        this.#retentionError = `${t("screens.settings.retentionDialog.saveFailed")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  /** `Delete old rides…`: open the confirmation for the counted eligible rides. */
  private openDeleteDialog(): void {
    const preview = this.#preview;
    if (preview === null || preview.rideCount <= 0 || this.#deleteBusy) return;
    this.#deleteOpen = true;
    this.#deleteCount = preview.rideCount;
    this.#deleteError = null;
    this.requestRender();
  }

  private cancelDeleteOld(): void {
    if (this.#deleteBusy || !this.#deleteOpen) return;
    this.#deleteOpen = false;
    this.#deleteError = null;
    this.requestRender();
    this.ensureParts().deleteButton.focus();
  }

  /**
   * The destructive confirm: `delete_expired_rides { policy, confirmed: true }`
   * deletes the store's own eligible set (no ride ids, no date arithmetic in
   * the UI) and then re-reads `retention_state`. A refusal keeps the dialog
   * open with the core's message; nothing is deleted without this confirmation.
   */
  private confirmDeleteOld(): void {
    if (!this.#deleteOpen || this.#deleteBusy) return;
    const policy = this.#selectedPolicy;
    const token = ++this.#deleteToken;
    this.#deleteBusy = true;
    this.#deleteError = null;
    this.requestRender();
    deleteExpiredRides(policy, true).then(
      () => {
        if (token !== this.#deleteToken || !this.isConnected) return;
        this.#deleteBusy = false;
        this.#deleteOpen = false;
        this.requestRender();
        this.refreshRetention(token);
      },
      (error: unknown) => {
        if (token !== this.#deleteToken || !this.isConnected) return;
        this.#deleteBusy = false;
        this.#deleteError = `${t("screens.settings.retentionDialog.deleteFailed")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  private refreshRetention(token: number): void {
    retentionState().then(
      (next) => {
        if (token !== this.#deleteToken || !this.isConnected) return;
        this.#retention = next;
        this.#storedPolicy = next.policy;
        this.#storedPreview = next.preview;
        this.#selectedPolicy = next.policy;
        this.#preview = next.preview;
        this.#retentionError = null;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#deleteToken || !this.isConnected) return;
        this.#retentionError = `${t("screens.settings.retentionDialog.previewFailed")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  // ---- DOM events -------------------------------------------------------------

  /** A retention policy row selects its policy; an export option runs its export. */
  private readonly onClick = (event: Event): void => {
    const target = event.target as Element | null;
    if (target === null || typeof target.closest !== "function") return;
    const row = target.closest<HTMLElement>(".sb-screen-settings__policy-row");
    if (row !== null) {
      const policy = row.getAttribute("data-policy");
      if (policy !== "keepForever" && policy !== "months12" && policy !== "months6") return;
      this.selectPolicy(policy);
      return;
    }
    const option = target.closest<HTMLElement>(".sb-screen-settings__export-option");
    if (option === null) return;
    const format = option.getAttribute("data-format");
    if (format !== "json" && format !== "text") return;
    void this.runConnectionLogExport(format);
  };

  private readonly onAthleteNameInput = (): void => {
    const parts = this.ensureParts();
    this.#athleteDraft = parts.athleteInput.value;
    this.#athleteError = null;
    parts.athleteError.hidden = true;
    parts.athleteError.textContent = "";
  };

  private readonly onFtpInput = (event: Event): void => {
    const target = event.target as HTMLInputElement | null;
    if (target === null || typeof target.value !== "string") return;
    const parts = this.ensureParts();
    this.#ftpDraft = target.value;
    this.#ftpError = null;
    this.syncFtpControls(parts);
  };

  private readonly onBpmInput = (): void => {
    this.#bpmDraft = this.ensureParts().bpmInput.value;
    this.#maxHrError = null;
    const parts = this.ensureParts();
    parts.maxHrError.hidden = true;
    parts.maxHrError.textContent = "";
  };

  private readonly onAgeInput = (): void => {
    this.#ageDraft = this.ensureParts().ageInput.value;
    this.#maxHrError = null;
    const parts = this.ensureParts();
    parts.maxHrError.hidden = true;
    parts.maxHrError.textContent = "";
  };

  private readonly onAction = (event: Event): void => {
    // Our own re-emits bubble back to the host; ignore them so the screen
    // never answers itself.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;

    switch (name) {
      case SETTINGS_ACTIONS.editAthleteName:
        this.openAthleteNameDialog();
        break;
      case SETTINGS_ACTIONS.editFtp:
        this.openFtpDialog();
        break;
      case SETTINGS_ACTIONS.editMaxHr:
        this.openMaxHrDialog();
        break;
      case SETTINGS_ACTIONS.editRetention:
        this.openRetentionDialog();
        break;
      case SETTINGS_ACTIONS.athleteNameSave:
        this.saveAthleteNameDialog();
        break;
      case SETTINGS_ACTIONS.athleteNameCancel:
        this.closeDialog("athleteName");
        break;
      case SETTINGS_ACTIONS.ftpSave:
        this.saveFtp();
        break;
      case SETTINGS_ACTIONS.ftpCancel:
        this.closeDialog("ftp");
        break;
      case SETTINGS_ACTIONS.ftpDecrease:
      case SETTINGS_ACTIONS.ftpIncrease: {
        const delta = (detail as { delta?: unknown }).delta;
        if (typeof delta !== "number" || !Number.isFinite(delta)) break;
        this.stepFtp(delta);
        break;
      }
      case SETTINGS_ACTIONS.maxHrMode: {
        const mode = (detail as { mode?: unknown }).mode === "sim" ? "estimate" : "measured";
        this.setMaxHrMode(mode);
        break;
      }
      case SETTINGS_ACTIONS.maxHrEstimate:
        this.estimateFromAge();
        break;
      case SETTINGS_ACTIONS.maxHrSave:
        this.saveMaxHrDialog();
        break;
      case SETTINGS_ACTIONS.maxHrCancel:
        this.closeDialog("maxHr");
        break;
      case SETTINGS_ACTIONS.retentionApply:
        this.applyRetention();
        break;
      case SETTINGS_ACTIONS.retentionCancel:
        this.closeDialog("retention");
        break;
      case SETTINGS_ACTIONS.deleteOld:
        this.openDeleteDialog();
        break;
      case SETTINGS_ACTIONS.deleteConfirm:
        this.confirmDeleteOld();
        break;
      case SETTINGS_ACTIONS.deleteCancel:
        this.cancelDeleteOld();
        break;
      case SETTINGS_ACTIONS.openDevices:
        this.openDevicesSurface();
        break;
      case SETTINGS_ACTIONS.openConnectionLog:
        this.openConnectionLogDialog();
        break;
      case SETTINGS_ACTIONS.openSync:
        this.openSyncSurface();
        break;
      case SETTINGS_ACTIONS.openCluster:
        this.openClusterSurface();
        break;
      case SETTINGS_ACTIONS.openDiagnostics:
        this.openDiagnosticsSurface();
        break;
      case SETTINGS_ACTIONS.openSetup:
        this.openSetupSurface();
        break;
      case SETTINGS_ACTIONS.backupNow:
        this.openBackupFlow("backup");
        break;
      case SETTINGS_ACTIONS.restoreBackup:
        this.openBackupFlow("restore");
        break;
      case SETTINGS_ACTIONS.restoreStarters:
        this.runRestoreStarters();
        break;
      case BACKUP_FLOW_CLOSE_ACTION:
        this.closeBackupFlow((detail as { restored?: unknown }).restored === true);
        break;
      case SETTINGS_ACTIONS.connDone:
      case SETTINGS_ACTIONS.connCancel:
        this.closeDialog("connectionLog");
        break;
      case SETTINGS_ACTIONS.connRetry:
        void this.runConnectionLogExport(this.#exportFormat);
        break;
      case SETTINGS_ACTIONS.retry:
        this.retry?.();
        break;
      default:
        // `back` and unknown actions travel to the shell untouched.
        break;
    }
  };

  private ensureParts(): SettingsParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-settings__header");
    header.applyProps({ title: t("screens.settings.title"), back: true });

    const body = document.createElement("div");
    body.className = "sb-screen-settings__body";
    const sections = document.createElement("div");
    sections.className = "sb-screen-settings__sections";

    // ---- the five cards of one template --------------------------------------
    const athleteCard = document.createElement("sb-settings-card") as SettingsCard;
    athleteCard.classList.add("sb-screen-settings__athlete-name");
    const ftpCard = document.createElement("sb-settings-card") as SettingsCard;
    ftpCard.classList.add("sb-screen-settings__ftp");
    const maxHrCard = document.createElement("sb-settings-card") as SettingsCard;
    maxHrCard.classList.add("sb-screen-settings__max-hr");
    const powerZonesCard = document.createElement("sb-settings-card") as SettingsCard;
    powerZonesCard.classList.add("sb-screen-settings__power-zones");
    const zonesCard = document.createElement("sb-settings-card") as SettingsCard;
    zonesCard.classList.add("sb-screen-settings__zones");
    const privacyCard = document.createElement("sb-settings-card") as SettingsCard;
    privacyCard.classList.add("sb-screen-settings__privacy");
    const devicesCard = document.createElement("sb-settings-card") as SettingsCard;
    devicesCard.classList.add("sb-screen-settings__devices");
    devicesCard.hidden = true;
    const connectionLogCard = document.createElement("sb-settings-card") as SettingsCard;
    connectionLogCard.classList.add("sb-screen-settings__connection-log");
    connectionLogCard.hidden = true;
    const syncCard = document.createElement("sb-settings-card") as SettingsCard;
    syncCard.classList.add("sb-screen-settings__sync");
    syncCard.hidden = true;
    // Cluster-Sync-MVP: the Cluster card — the one entry into the cluster
    // screen (`cluster` route) in both widths.
    const clusterCard = document.createElement("sb-settings-card") as SettingsCard;
    clusterCard.classList.add("sb-screen-settings__cluster");
    clusterCard.hidden = true;
    // UI-42: the Backup & restore card — one template, three actions in its
    // body slot (Back up now, Restore…, Restore starter workouts).
    const backupCard = document.createElement("sb-settings-card") as SettingsCard;
    backupCard.classList.add("sb-screen-settings__backup");
    const backupActions = document.createElement("div");
    backupActions.className = "sb-screen-settings__backup-actions";
    const backupNowButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    backupNowButton.classList.add("sb-screen-settings__backup-action");
    const restoreBackupButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    restoreBackupButton.classList.add("sb-screen-settings__backup-action");
    const restoreStartersButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    restoreStartersButton.classList.add("sb-screen-settings__backup-action");
    backupActions.append(backupNowButton, restoreBackupButton, restoreStartersButton);
    const starterStatus = document.createElement("p");
    starterStatus.className = "sb-screen-settings__starter-status";
    starterStatus.hidden = true;
    const starterError = document.createElement("p");
    starterError.className = "sb-screen-settings__starter-error";
    starterError.setAttribute("role", "alert");
    starterError.hidden = true;
    backupCard.bodySlot.append(backupActions, starterStatus, starterError);

    // UI-45: the Diagnostics card — the one entry into the diagnostics screen
    // (no value row; the facts live on that screen).
    const diagnosticsCard = document.createElement("sb-settings-card") as SettingsCard;
    diagnosticsCard.classList.add("sb-screen-settings__diagnostics");

    // UI-47: the Setup card — the one entry into the setup screen (no value
    // row; the rows and the athlete block live on that screen).
    const setupCard = document.createElement("sb-settings-card") as SettingsCard;
    setupCard.classList.add("sb-screen-settings__setup");

    const powerList = document.createElement("ul");
    powerList.className = "sb-screen-settings__power-list";
    const sweetSpot = document.createElement("p");
    sweetSpot.className = "sb-screen-settings__sweet-spot";
    sweetSpot.setAttribute("data-band", "ss");
    sweetSpot.hidden = true;
    const sweetSpotKey = document.createElement("span");
    sweetSpotKey.className = "sb-screen-settings__sweet-spot-key";
    sweetSpotKey.setAttribute("aria-hidden", "true");
    const sweetSpotTextEl = document.createElement("span");
    sweetSpotTextEl.className = "sb-screen-settings__sweet-spot-text";
    sweetSpot.append(sweetSpotKey, sweetSpotTextEl);
    powerZonesCard.bodySlot.append(powerList, sweetSpot);

    const zonesHost = document.createElement("div");
    zonesHost.className = "sb-screen-settings__zones-host";
    const zonesEmpty = document.createElement("p");
    zonesEmpty.className = "sb-screen-settings__zones-empty";
    zonesEmpty.hidden = true;
    zonesCard.bodySlot.append(zonesEmpty, zonesHost);

    sections.append(
      athleteCard,
      ftpCard,
      maxHrCard,
      powerZonesCard,
      zonesCard,
      devicesCard,
      connectionLogCard,
      syncCard,
      privacyCard,
      clusterCard,
      backupCard,
      diagnosticsCard,
      setupCard
    );

    const footer = document.createElement("footer");
    footer.className = "sb-screen-settings__footer";
    const appName = document.createElement("span");
    appName.className = "sb-screen-settings__app-name";
    appName.textContent = t("app.name");
    const version = document.createElement("span");
    version.className = "sb-screen-settings__version";
    version.textContent = `${t("app.footer.version")} ${APP_VERSION}`;
    footer.append(appName, document.createTextNode(" "), version);

    body.append(sections, footer);

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-settings__error");
    errorView.hidden = true;

    // ---- Athlete-name dialog --------------------------------------------------
    const athleteShell = document.createElement("sb-dialog-shell") as DialogShell;
    athleteShell.classList.add(
      "sb-screen-settings__dialog-shell",
      "sb-screen-settings__athlete-name-shell"
    );
    athleteShell.dismissName = SETTINGS_ACTIONS.athleteNameCancel;
    const athleteForm = document.createElement("sb-dialog-form") as DialogForm;
    athleteForm.classList.add("sb-screen-settings__dialog-form");
    athleteShell.cardSlot.append(athleteForm);

    const athleteFields = document.createElement("div");
    athleteFields.className = "sb-screen-settings__fields";
    const athleteLabel = document.createElement("p");
    athleteLabel.className = "sb-screen-settings__field-label";
    athleteLabel.textContent = t("screens.settings.athleteNameDialog.fieldLabel");
    const athleteRow = document.createElement("div");
    athleteRow.className = "sb-screen-settings__stepper-row";
    const athleteInput = document.createElement("input");
    athleteInput.className = "sb-screen-settings__input";
    athleteInput.type = "text";
    athleteInput.maxLength = ATHLETE_NAME_MAX_CHARS;
    athleteInput.autocomplete = "off";
    athleteInput.setAttribute("aria-label", t("screens.settings.athleteNameDialog.aria"));
    athleteInput.addEventListener("input", this.onAthleteNameInput);
    athleteRow.append(athleteInput);

    const athleteHint = document.createElement("p");
    athleteHint.className = "sb-screen-settings__hint";
    const athleteError = document.createElement("p");
    athleteError.className = "sb-screen-settings__error-text";
    athleteError.setAttribute("role", "alert");
    athleteError.hidden = true;

    athleteFields.append(athleteLabel, athleteRow, athleteHint, athleteError);
    athleteForm.bodySlot.append(athleteFields);

    // ---- FTP dialog -----------------------------------------------------------
    const ftpShell = document.createElement("sb-dialog-shell") as DialogShell;
    ftpShell.classList.add("sb-screen-settings__dialog-shell", "sb-screen-settings__ftp-shell");
    ftpShell.dismissName = SETTINGS_ACTIONS.ftpCancel;
    const ftpForm = document.createElement("sb-dialog-form") as DialogForm;
    ftpForm.classList.add("sb-screen-settings__dialog-form");
    ftpShell.cardSlot.append(ftpForm);

    const ftpFields = document.createElement("div");
    ftpFields.className = "sb-screen-settings__fields";

    // The shared stepper (ui/src/lib/ftpStepper.ts) in editable mode: the
    // number field plus −5 / −1 / +1 / +5 across the full card width.
    const ftpStepper = document.createElement("sb-ftp-stepper") as FtpStepper;
    ftpStepper.editable = true;
    ftpStepper.addEventListener("input", this.onFtpInput);

    const ftpHint = document.createElement("p");
    ftpHint.className = "sb-screen-settings__hint";

    const ftpError = document.createElement("p");
    ftpError.className = "sb-screen-settings__error-text";
    ftpError.setAttribute("role", "alert");
    ftpError.hidden = true;

    ftpFields.append(ftpStepper, ftpHint, ftpError);
    ftpForm.bodySlot.append(ftpFields);

    // ---- Max-HR dialog --------------------------------------------------------
    const maxHrShell = document.createElement("sb-dialog-shell") as DialogShell;
    maxHrShell.classList.add("sb-screen-settings__dialog-shell", "sb-screen-settings__max-hr-shell");
    maxHrShell.dismissName = SETTINGS_ACTIONS.maxHrCancel;
    const maxHrForm = document.createElement("sb-dialog-form") as DialogForm;
    maxHrForm.classList.add("sb-screen-settings__dialog-form");
    maxHrShell.cardSlot.append(maxHrForm);

    const maxHrFields = document.createElement("div");
    maxHrFields.className = "sb-screen-settings__fields";

    const maxHrModeWrap = document.createElement("div");
    maxHrModeWrap.className = "sb-screen-settings__dialog-mode";
    const maxHrModeControl = document.createElement("sb-segmented-control") as SegmentedControl;
    maxHrModeWrap.append(maxHrModeControl);

    const maxHrMeasured = document.createElement("div");
    maxHrMeasured.className = "sb-screen-settings__fields sb-screen-settings__measured";
    const bpmLabel = document.createElement("p");
    bpmLabel.className = "sb-screen-settings__field-label";
    const bpmRow = document.createElement("div");
    bpmRow.className = "sb-screen-settings__stepper-row";
    const bpmInput = document.createElement("input");
    bpmInput.className = "sb-screen-settings__input";
    bpmInput.type = "number";
    bpmInput.inputMode = "numeric";
    bpmInput.min = "1";
    bpmInput.max = "255";
    bpmInput.step = "1";
    bpmInput.autocomplete = "off";
    bpmInput.setAttribute("aria-label", t("screens.settings.maxHrDialog.bpmAria"));
    bpmInput.addEventListener("input", this.onBpmInput);
    const bpmUnit = document.createElement("span");
    bpmUnit.className = "sb-screen-settings__unit";
    bpmRow.append(bpmInput, bpmUnit);
    maxHrMeasured.append(bpmLabel, bpmRow);

    const maxHrEstimate = document.createElement("div");
    maxHrEstimate.className = "sb-screen-settings__fields sb-screen-settings__estimate";
    const ageLabel = document.createElement("p");
    ageLabel.className = "sb-screen-settings__field-label";
    const ageLabelText = document.createElement("span");
    ageLabelText.className = "sb-screen-settings__field-label-text";
    const ageHint = document.createElement("span");
    ageHint.className = "sb-screen-settings__field-hint";
    ageLabel.append(ageLabelText, ageHint);
    const ageRow = document.createElement("div");
    ageRow.className = "sb-screen-settings__stepper-row";
    const ageInput = document.createElement("input");
    ageInput.className = "sb-screen-settings__input";
    ageInput.type = "number";
    ageInput.inputMode = "numeric";
    ageInput.step = "1";
    ageInput.autocomplete = "off";
    ageInput.setAttribute("aria-label", t("screens.settings.maxHrDialog.ageAria"));
    ageInput.addEventListener("input", this.onAgeInput);
    const estimateButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    estimateButton.classList.add("sb-screen-settings__estimate");
    ageRow.append(ageInput, estimateButton);

    const estimateNote = document.createElement("p");
    estimateNote.className = "sb-screen-settings__hint";
    const estimateResult = document.createElement("p");
    estimateResult.className = "sb-screen-settings__result";
    estimateResult.hidden = true;
    maxHrEstimate.append(ageLabel, ageRow, estimateNote, estimateResult);

    const maxHrError = document.createElement("p");
    maxHrError.className = "sb-screen-settings__error-text";
    maxHrError.setAttribute("role", "alert");
    maxHrError.hidden = true;

    maxHrFields.append(maxHrModeWrap, maxHrMeasured, maxHrEstimate, maxHrError);
    maxHrForm.bodySlot.append(maxHrFields);

    // ---- Retention dialog ------------------------------------------------------
    const retentionShell = document.createElement("sb-dialog-shell") as DialogShell;
    retentionShell.classList.add(
      "sb-screen-settings__dialog-shell",
      "sb-screen-settings__retention-shell"
    );
    retentionShell.dismissName = SETTINGS_ACTIONS.retentionCancel;
    const retentionForm = document.createElement("sb-dialog-form") as DialogForm;
    retentionForm.classList.add("sb-screen-settings__dialog-form");
    retentionShell.cardSlot.append(retentionForm);

    const retentionFields = document.createElement("div");
    retentionFields.className = "sb-screen-settings__fields";

    const policyGroup = document.createElement("div");
    policyGroup.className = "sb-screen-settings__policy-group";
    policyGroup.setAttribute("role", "radiogroup");
    policyGroup.setAttribute("aria-label", t("screens.settings.retentionDialog.policyGroup"));

    const policyRows: HTMLButtonElement[] = [];
    for (const policy of RETENTION_POLICIES) {
      const row = document.createElement("button");
      row.type = "button";
      row.className = "sb-screen-settings__policy-row";
      row.setAttribute("role", "radio");
      row.setAttribute("aria-checked", "false");
      row.setAttribute("data-policy", policy);
      row.setAttribute("data-selected", "false");
      const label = document.createElement("span");
      label.className = "sb-screen-settings__policy-label";
      label.textContent = retentionPolicyLabel(policy);
      const captionText = retentionPolicyCaption(policy);
      const caption = document.createElement("span");
      caption.className = "sb-screen-settings__policy-caption";
      caption.textContent = captionText;
      caption.hidden = captionText === "";
      row.append(label, caption);
      policyGroup.append(row);
      policyRows.push(row);
    }

    const consequence = document.createElement("p");
    consequence.className = "sb-screen-settings__consequence";
    consequence.hidden = true;

    const retentionRule = document.createElement("p");
    retentionRule.className = "sb-screen-settings__hint";

    const retentionActions = document.createElement("div");
    retentionActions.className = "sb-screen-settings__retention-actions";
    const deleteButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    deleteButton.classList.add("sb-screen-settings__delete-old");
    retentionActions.append(deleteButton);

    const retentionError = document.createElement("p");
    retentionError.className = "sb-screen-settings__error-text";
    retentionError.setAttribute("role", "alert");
    retentionError.hidden = true;

    retentionFields.append(
      policyGroup,
      consequence,
      retentionRule,
      retentionActions,
      retentionError
    );
    retentionForm.bodySlot.append(retentionFields);

    // ---- Delete confirmation (DialogDanger inside its own DialogShell) --------
    const deleteShell = document.createElement("sb-dialog-shell") as DialogShell;
    deleteShell.classList.add("sb-screen-settings__delete-shell");
    deleteShell.dismissName = SETTINGS_ACTIONS.deleteCancel;
    const deleteDialog = document.createElement("sb-dialog-danger") as DialogDanger;
    const deleteError = document.createElement("p");
    deleteError.className = "sb-screen-settings__delete-error";
    deleteError.setAttribute("role", "alert");
    deleteError.hidden = true;
    deleteShell.cardSlot.append(deleteDialog, deleteError);

    // ---- Connection log export dialog (DialogShell + DialogForm) --------------
    const connShell = document.createElement("sb-dialog-shell") as DialogShell;
    connShell.classList.add(
      "sb-screen-settings__dialog-shell",
      "sb-screen-settings__connection-log-shell"
    );
    connShell.dismissName = SETTINGS_ACTIONS.connCancel;
    const connForm = document.createElement("sb-dialog-form") as DialogForm;
    connForm.classList.add("sb-screen-settings__dialog-form");
    connShell.cardSlot.append(connForm);

    const exportOptions = document.createElement("div");
    exportOptions.className = "sb-screen-settings__export-options";

    const exportJsonRow = document.createElement("button");
    exportJsonRow.type = "button";
    exportJsonRow.className = "sb-screen-settings__export-option";
    exportJsonRow.setAttribute("data-format", "json");
    const exportJsonLabel = document.createElement("span");
    exportJsonLabel.className = "sb-screen-settings__export-option-label";
    exportJsonLabel.textContent = t("screens.settings.connectionLogDialog.json");
    const exportJsonCaption = document.createElement("span");
    exportJsonCaption.className = "sb-screen-settings__export-option-caption";
    exportJsonCaption.textContent = t("screens.settings.connectionLogDialog.jsonCaption");
    exportJsonRow.append(exportJsonLabel, exportJsonCaption);

    const exportTextRow = document.createElement("button");
    exportTextRow.type = "button";
    exportTextRow.className = "sb-screen-settings__export-option";
    exportTextRow.setAttribute("data-format", "text");
    const exportTextLabel = document.createElement("span");
    exportTextLabel.className = "sb-screen-settings__export-option-label";
    exportTextLabel.textContent = t("screens.settings.connectionLogDialog.text");
    const exportTextCaption = document.createElement("span");
    exportTextCaption.className = "sb-screen-settings__export-option-caption";
    exportTextCaption.textContent = t("screens.settings.connectionLogDialog.textCaption");
    exportTextRow.append(exportTextLabel, exportTextCaption);

    exportOptions.append(exportJsonRow, exportTextRow);

    const exportResult = document.createElement("div");
    exportResult.className = "sb-screen-settings__export-result";
    exportResult.hidden = true;
    const exportFile = document.createElement("p");
    exportFile.className = "sb-screen-settings__export-file";
    const exportMeta = document.createElement("p");
    exportMeta.className = "sb-screen-settings__hint";
    const exportPlace = document.createElement("p");
    exportPlace.className = "sb-screen-settings__export-place";
    exportResult.append(exportFile, exportMeta, exportPlace);

    const exportError = document.createElement("p");
    exportError.className = "sb-screen-settings__error-text";
    exportError.setAttribute("role", "alert");
    exportError.hidden = true;

    connForm.bodySlot.append(exportOptions, exportResult, exportError);

    this.replaceChildren(header, body, errorView);
    this.#parts = {
      header,
      body,
      sections,
      footer,
      athleteCard,
      ftpCard,
      maxHrCard,
      powerZonesCard,
      powerList,
      sweetSpot,
      sweetSpotText: sweetSpotTextEl,
      zonesCard,
      privacyCard,
      devicesCard,
      connectionLogCard,
      syncCard,
      clusterCard,
      backupCard,
      diagnosticsCard,
      setupCard,
      backupNowButton,
      restoreBackupButton,
      restoreStartersButton,
      starterStatus,
      starterError,
      zonesHost,
      zonesEmpty,
      errorView,
      athleteShell,
      athleteForm,
      athleteInput,
      athleteHint,
      athleteError,
      ftpShell,
      ftpForm,
      ftpStepper,
      ftpHint,
      ftpError,
      maxHrShell,
      maxHrForm,
      maxHrModeControl,
      maxHrMeasured,
      bpmLabel,
      bpmInput,
      bpmUnit,
      maxHrEstimate,
      ageLabel,
      ageLabelText,
      ageInput,
      ageHint,
      estimateButton,
      estimateNote,
      estimateResult,
      maxHrError,
      retentionShell,
      retentionForm,
      policyGroup,
      policyRows,
      consequence,
      retentionRule,
      deleteButton,
      retentionError,
      deleteShell,
      deleteDialog,
      deleteError,
      connShell,
      connForm,
      exportOptions,
      exportJsonRow,
      exportTextRow,
      exportResult,
      exportFile,
      exportMeta,
      exportPlace,
      exportError
    };
    return this.#parts;
  }
}

if (!customElements.get("sb-screen-settings")) {
  customElements.define("sb-screen-settings", ScreenSettings);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenSettings | null = null;
let loadToken = 0;
let syncToken = 0;
let clusterToken = 0;

/**
 * Read `sync_status()` for the Sync card (issue 344): its own request and its own
 * token, outside `load()`'s `Promise.all`. A failure is not the Settings
 * error state — the card then stands with an empty value row (the same stance
 * as the rail foot's device read, issue 334), and a late answer after unmount or a
 * fresh load is dropped.
 */
function readSyncStatus(screen: ScreenSettings): void {
  const token = ++syncToken;
  syncStatus().then(
    (status) => {
      if (token !== syncToken || active !== screen) return;
      screen.syncStatus = status;
    },
    () => {
      if (token !== syncToken || active !== screen) return;
      screen.syncReadFailed = true;
    }
  );
}

/**
 * Read `cluster_state()` for the Cluster card (Cluster-Sync-MVP): its own
 * request and its own token, outside `load()`'s `Promise.all` — a shell or a
 * failing command never costs the Cluster entry: a failure leaves the card
 * standing with an empty value row and the `Manage…` action, and a late
 * answer after unmount or a fresh load is dropped.
 */
function readClusterInfo(screen: ScreenSettings): void {
  const token = ++clusterToken;
  clusterState().then(
    (info) => {
      if (token !== clusterToken || active !== screen) return;
      screen.clusterInfo = info;
    },
    () => {
      if (token !== clusterToken || active !== screen) return;
      screen.clusterReadFailed = true;
    }
  );
}

function load(screen: ScreenSettings): void {
  const token = ++loadToken;
  screen.syncStatus = null;
  screen.syncReadFailed = false;
  readSyncStatus(screen);
  screen.clusterInfo = null;
  screen.clusterReadFailed = false;
  readClusterInfo(screen);
  Promise.all([
    athleteSettings(),
    retentionState(),
    devicesState(),
    connectionLogPreview("json"),
    diagnostics()
  ]).then(
    ([dto, retention, devices, connectionLog, diagnosticsDto]) => {
      if (token !== loadToken || active !== screen) return;
      screen.retention = retention;
      screen.devices = devices;
      screen.capabilities = Array.isArray(diagnosticsDto.capabilities)
        ? diagnosticsDto.capabilities
        : [];
      screen.connectionLog = connectionLog;
      screen.dto = dto;
    },
    (error: unknown) => {
      if (token !== loadToken || active !== screen) return;
      screen.error = toErrorDto(error);
    }
  );
}

/** Render the compact or the wide L07 Settings block and read the athlete values. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const wide = ctx.wide === true;
  const screen = document.createElement("sb-screen-settings") as ScreenSettings;
  screen.className = "sb-screen sb-screen-settings";
  screen.setAttribute("data-route", ctx.route);
  screen.setAttribute("data-layout", wide ? "wide" : "compact");
  screen.setHeader = wide ? (ctx.setHeader ?? null) : null;
  screen.retry = () => load(screen);
  active = screen;
  root.replaceChildren(screen);
  load(screen);
}

/** Accept an AthleteSettingsDto the shell or a test delivers. */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as AthleteSettingsDto;
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  loadToken += 1;
  syncToken += 1;
  clusterToken += 1;
  active.retry = null;
  active.setHeader = null;
  active.remove();
  active = null;
}
