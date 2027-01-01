// <sb-screen-settings> — Settings (plan §3 order 26, UI-30, Q28 = a,
// Q35 = b, ANA-12, DSN-08, DATA-09, Q29 = a, Q30 = a, NFR-15).
//
// Issue 497 (UI/UX pass over the Settings screens, DSN-08 decision 1): the hub
// is one page in five labelled sections, each one `<sb-section-label>` (12/600
// uppercase, an `h2`) over its items; the screen's title is the `h1`.
//
//   ATHLETE — the five value/display cards (`<sb-settings-card>`): Athlete
//     name, FTP, Max heart rate, Power zones, Heart-rate zones. A card holds a
//     value that is edited in a dialog (title `h3` 15/600, value the
//     metric-medium step); no inline edit.
//   DEVICES — two pref rows: Paired devices (`3 paired · BLE available` /
//     `BLE not available on this device`; hides until its read answers; opens
//     `pair` compact / `devices` wide) and Cluster (always present, `data-state`
//     pending / failed / ready, values `Checking…` / `Could not read` / the
//     answered count + head word; opens `cluster`). The per-ride connection log
//     is not a Settings entry: it is one row under Diagnostics only (#411).
//   SYNC — one pref row per destination (Intervals.icu, Strava, Garmin
//     Connect; `SYNC_PROVIDERS` order) in the Sync screen's own credential
//     words (`credentialSummaryText`), each opening `sync`; the section
//     footnote carries DSN-08 decision 8 (`nothing is uploaded until you
//     connect`).
//   PRIVACY & DATA — two pref rows: Retention (`retentionPolicyLabel`; opens
//     the Retention dialog) and Backup & restore (value-less; opens the
//     Backup & restore dialog holding the three actions, issue 677).
//   APP — the Diagnostics (`diagnostics` route) and Setup (`setup` route) rows.
//
// A row is the phone's `<sb-pref-row-phone>` (358 x 48, label 15/600 + value
// 13/400 + chevron) or the laptop's `<sb-pref-row-wide>` (1152 x 56, meta and
// chevron hidden by the master); the row itself is the control and emits the
// same `sb-action` name the card button emitted before (SETTINGS_ACTIONS). The
// layout switch (`data-layout`) rebuilds the rows on the other master. Issue
// 759: the `Cluster` row is always present with its read state (`data-state`
// pending / failed / ready, values `Checking…` / `Could not read` / the count
// + head word); `Paired devices` keeps hide-until-answered and the DEVICES
// section is never hidden. A failed `cluster_state` poll flips the Cluster row
// to failed and the next good tick restores the answered value;
// `retention_state` / `sync_status` keep their last values on a failed poll
// (`sync_status` still stands with an empty value when it never answered). No
// tolerant read is the screen error state. The version line closes the page
// (unchanged).
//
// Dialogs: Athlete name, FTP (the shared four-button stepper), Max heart rate
// (Measured / Estimate from age), Retention (`Delete old rides…`
// DialogDanger inside) and Backup & restore (`Back up now` / `Restore…` open
// the backup flow, `Restore starter workouts` runs in place). Esc and Cancel
// close the topmost dialog without saving; Tab stays inside it; Esc/Cancel
// returns focus to the card button or the row that opened it.
//
// State lives in the module: `mount(root, ctx)` creates the element and reads
// `athlete_settings`, `retention_state`, `devices_state` and `diagnostics`
// once (plus the tolerant
// `sync_status` / `cluster_state`); `update(dto)` accepts an
// AthleteSettingsDto the shell or a test delivers; `unmount()` drops the
// element and ignores a late answer.

import "./Settings.css";
import "./BackupFlow";
import { DialogShell } from "../components/DialogShell";
import { HrZoneRow } from "../components/HrZoneRow";
import { t } from "../copy/strings";
import { SbElement } from "../lib/element";
import { formatMetricValue } from "../lib/format";
import { PrefRowBase } from "../lib/prefRow";
import {
  SYNC_PROVIDERS,
  credentialStateOf,
  credentialSummaryText,
  providerOf,
  type SyncProvider
} from "../lib/syncWords";
import type { ScreenContext } from "./screen";
import {
  athleteSettings,
  clusterState,
  deleteExpiredRides,
  devicesState,
  diagnostics,
  estimateMaxHr,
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
  type DevicesDto,
  type ErrorDto,
  type HeartRateZoneDto,
  type PowerZoneDto,
  type RetentionPolicyDto,
  type RetentionPreviewDto,
  type RetentionStateDto,
  type StarterRestoreDto,
  type SyncStatusDto
} from "../ipc";
import {
  attach,
  createSettingsParts,
  createSettingsRowSet,
  detach,
  FOCUSABLE_SELECTOR,
  type SettingsParts
} from "./settings/parts";
import {
  FTP_MAX_W,
  FTP_MIN_W,
  athleteNameValid,
  finiteBpm,
  parseFtpW,
  wholeNumber
} from "./settings/validation";
import {
  RETENTION_POLICIES,
  retentionConsequence,
  retentionDialogBody,
  retentionDialogPrimary,
  retentionDialogTitle,
  retentionPolicyLabel
} from "./settings/retention";
import {
  athleteNameCaption,
  athleteNameValue,
  clusterRowValue,
  devicesCardValue,
  ftpCaption,
  maxHrCaption,
  maxHrValue,
  powerZoneName,
  starterRestoreText,
  sweetSpotText
} from "./settings/cards";
import {
  BACKUP_FLOW_CLOSE_ACTION,
  BACKUP_FLOW_TAG,
  SETTINGS_ACTIONS,
  type BackupFlowMode,
  type MaxHrMode,
  type SettingsDialog
} from "./settings/actions";

// The moved helpers keep their place on this module's public surface: other
// screens and the tests import them from `./Settings`. The concern modules
// live beside the screen in `screens/settings/`.
export {
  ATHLETE_NAME_MAX_CHARS,
  FTP_MAX_W,
  FTP_MIN_W,
  FTP_STEP_W,
  athleteNameValid,
  parseFtpW
} from "./settings/validation";
export {
  RETENTION_POLICIES,
  retentionConsequence,
  retentionDialogBody,
  retentionDialogPrimary,
  retentionDialogTitle,
  retentionPolicyCaption,
  retentionPolicyLabel
} from "./settings/retention";
export {
  athleteNameCaption,
  athleteNameValue,
  clusterCardValue,
  clusterRowValue,
  devicesCardValue,
  ftpCaption,
  maxHrCaption,
  maxHrValue,
  powerZoneName,
  starterRestoreText,
  sweetSpotText
} from "./settings/cards";
export {
  BACKUP_FLOW_CLOSE_ACTION,
  BACKUP_FLOW_TAG,
  SETTINGS_ACTIONS
} from "./settings/actions";
export type { BackupFlowMode, MaxHrMode, SettingsDialog } from "./settings/actions";


/**
 * Poll cadence for the Settings screen while mounted (issue 692): the core
 * owns the values, the screen re-reads the existing reads and renders the
 * DTOs; the slow reads (`retention_state`, `sync_status`) run every 10th tick.
 */
export const SETTINGS_POLL_MS = 100;
const SETTINGS_SLOW_POLL_TICKS = 10;

/** Structural equality for DTOs read from the same command serialiser. */
function sameJson(left: unknown, right: unknown): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}

export class ScreenSettings extends SbElement {
  #dto: AthleteSettingsDto | null = null;
  #error: ErrorDto | null = null;
  #parts: SettingsParts | null = null;
  #appliedWide: boolean | null = null;
  #openDialog: SettingsDialog | null = null;
  #pendingDto: AthleteSettingsDto | null = null;
  #pendingRetention: RetentionStateDto | null = null;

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

  // UI-35: the Devices row
  #devices: DevicesDto | null = null;
  /** UI-46: the capability rows of the one capability read (`diagnostics()`). */
  #capabilityRows: CapabilityRowDto[] | null = null;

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
    this.#pendingDto = null;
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
    // UI-42: a fresh read supersedes an in-flight starter restore too; the
    // counts of the last answer stay visible.
    this.#starterToken += 1;
    this.#starterBusy = false;
    this.requestRender();
  }

  /**
   * Apply a polled read (issue 692) without disturbing an open dialog or an
   * in-flight save: unchanged values are a no-op; a changed value while the
   * screen is busy is kept pending and applied when the dialog closes.
   */
  applyRefreshed(dto: AthleteSettingsDto | null, retention: RetentionStateDto | null): void {
    const nextDto = dto !== null && !sameJson(this.#dto, dto) ? dto : null;
    const nextRetention =
      retention !== null && !sameJson(this.#retention, retention) ? retention : null;
    if (nextDto === null && nextRetention === null) return;
    if (!this.isIdle()) {
      if (nextDto !== null) this.#pendingDto = nextDto;
      if (nextRetention !== null) this.#pendingRetention = nextRetention;
      return;
    }
    this.#pendingDto = null;
    this.#pendingRetention = null;
    if (nextDto !== null) this.dto = nextDto;
    if (nextRetention !== null) this.retention = nextRetention;
  }

  /** True when no dialog, confirmation or save is in flight. */
  private isIdle(): boolean {
    return (
      this.#openDialog === null &&
      !this.#deleteOpen &&
      !this.#athleteBusy &&
      !this.#ftpBusy &&
      !this.#maxHrBusy &&
      !this.#applyBusy &&
      !this.#deleteBusy &&
      !this.#starterBusy
    );
  }

  /** Apply a pending polled value once every dialog and save has finished. */
  private flushPendingRefresh(): void {
    if (!this.isIdle()) return;
    const dto = this.#pendingDto;
    const retention = this.#pendingRetention;
    this.#pendingDto = null;
    this.#pendingRetention = null;
    if (dto !== null) this.dto = dto;
    if (retention !== null) this.retention = retention;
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

  /** True when the `cluster_state()` read failed: the Cluster row shows `Could not read` and carries `data-state="failed"`. */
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

  /** The stored retention state the privacy card and dialog render. */
  get retention(): RetentionStateDto | null {
    return this.#retention;
  }

  set retention(value: RetentionStateDto | null) {
    this.#retention = value;
    this.#pendingRetention = null;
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
    return this.dataset.layout === "wide";
  }

  protected render(): void {
    this.classList.add("sb-screen-settings");
    const wide = this.wideMode;
    this.dataset.layout = wide ? "wide" : "compact";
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

    // ---- ATHLETE: the five value/display cards of one template --------------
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

    // ---- DEVICES, SYNC, PRIVACY & DATA (rows), APP --------------------------
    this.renderDevicesRows(parts);
    this.renderSyncRows(parts);
    this.renderRetentionRow(parts);
    parts.backupRow.hidden = false;
    this.renderDialogs(parts);
    this.markRowDividers(parts);
  }

  /**
   * The DEVICES section (issue 497, issue 759): the `Paired devices` and
   * `Cluster` rows. `Paired devices` hides until its own read answers; the
   * `Cluster` row is always present with its read state (`data-state`
   * pending / failed / ready, value `clusterRowValue`) so the section never
   * disappears. The values are `devicesCardValue` / `clusterRowValue`.
   * (issue 411: no Connection log row — that entry lives under Diagnostics.)
   */
  private renderDevicesRows(parts: SettingsParts): void {
    const devices = this.#devices;
    parts.pairedRow.hidden = devices === null;
    parts.pairedRow.applyProps({
      value: devices === null ? "" : devicesCardValue(devices, this.#capabilityRows)
    });

    const info = this.#clusterInfo;
    const failed = this.#clusterReadFailed;
    parts.clusterRow.hidden = false;
    parts.clusterRow.dataset.state = failed ? "failed" : info === null ? "pending" : "ready";
    parts.clusterRow.applyProps({ value: clusterRowValue(info, failed) });
  }

  /**
   * The SYNC section (issue 497): one row per destination in `SYNC_PROVIDERS`
   * order (Intervals.icu, Strava, Garmin Connect) carrying the Sync screen's
   * own credential summary (`credentialSummaryText`) and its per-destination
   * `data-credential-state`. The rows and the section stay hidden until
   * `sync_status` answered — or failed: then they stand with an empty value so
   * the Sync entry is never lost.
   */
  private renderSyncRows(parts: SettingsParts): void {
    const status = this.#syncStatus;
    const shown = status !== null || this.#syncReadFailed;
    parts.syncSection.hidden = !shown;
    parts.syncNote.hidden = !shown;
    SYNC_PROVIDERS.forEach((destination, index) => {
      const row = parts.syncRows[index] as PrefRowBase;
      row.hidden = !shown;
      row.applyProps({ value: status === null ? "" : credentialSummaryText(status, destination) });
      if (status === null) delete row.dataset.credentialState;
      else row.dataset.credentialState = credentialStateOf(status, destination);
    });
  }

  /** The `Retention` row of PRIVACY & DATA: `Keep raw forever` / `12 months` / `6 months`. */
  private renderRetentionRow(parts: SettingsParts): void {
    const retention = this.#retention;
    parts.retentionRow.hidden = retention === null;
    parts.retentionRow.applyProps({
      value: retention === null ? "" : retentionPolicyLabel(retention.policy)
    });
  }

  /** The last visible row of every row group carries no bottom divider. */
  private markRowDividers(parts: SettingsParts): void {
    for (const host of [parts.devicesRows, parts.syncRowsHost, parts.privacyRows, parts.appRows]) {
      let last: HTMLElement | null = null;
      for (const child of [...host.children]) {
        const row = child as HTMLElement;
        delete row.dataset.last;
        if (!row.hidden) last = row;
      }
      if (last !== null) last.dataset.last = "";
    }
  }

  /**
   * The Backup & restore row of PRIVACY & DATA (issue 677, DATA-10, WKT-25 —
   * the operator's Feature-Creep decision of 2026-12-24): it carries no value
   * (no DTO holds a backup fact) and opens the Backup & restore dialog. No
   * OUTBOUND switch row, no second Sync entry, no storage facts and no
   * schema/version row exist on this screen: the one `Ride upload` switch
   * lives on the Sync screen and the Sync rows above are the only Sync entry.
   */
  private renderBackupDialog(parts: SettingsParts): void {
    if (this.#openDialog !== "backup") {
      detach(this, parts.backupShell);
      return;
    }
    parts.backupForm.applyProps({
      title: t("screens.settings.backupDialog.title"),
      body: "",
      closable: false,
      primaryLabel: t("screens.settings.backupDialog.backupNow"),
      primaryName: SETTINGS_ACTIONS.backupNow,
      primaryDisabled: this.#starterBusy,
      secondaryLabel: t("screens.settings.backupDialog.close"),
      secondaryName: SETTINGS_ACTIONS.backupClose
    });
    parts.backupCaption.textContent = t("screens.settings.backupDialog.replica");
    parts.backupRestoreButton.applyProps({
      label: t("screens.settings.backupDialog.restore"),
      action: SETTINGS_ACTIONS.restoreBackup,
      disabled: this.#starterBusy
    });
    parts.backupRestoreStartersButton.applyProps({
      label: t("screens.settings.backupDialog.restoreStarters"),
      action: SETTINGS_ACTIONS.restoreStarters,
      disabled: this.#starterBusy
    });
    const answer = this.#starterRestore;
    const status = answer === null ? "" : starterRestoreText(answer);
    parts.starterStatus.textContent = status;
    parts.starterStatus.hidden = status === "";
    parts.starterStatus.dataset.added = String(answer !== null && Array.isArray(answer.added) ? answer.added.length : 0);
    parts.starterStatus.dataset.kept = String(answer !== null && Array.isArray(answer.kept) ? answer.kept.length : 0);
    parts.starterError.textContent = this.#starterError ?? "";
    parts.starterError.hidden = this.#starterError === null;
    attach(this, parts.backupShell);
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
    if (parts.powerList.dataset.signature !== signature) {
      parts.powerList.dataset.signature = signature;
      parts.powerList.replaceChildren(...zones.map((zone) => this.createPowerRow(zone)));
    }

    const text = band === null ? "" : sweetSpotText(band);
    parts.sweetSpot.hidden = text === "";
    parts.sweetSpotText.textContent = text;
  }

  private createPowerRow(zone: PowerZoneDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-settings__power-row";
    item.dataset.zone = zone.zone;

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
    if (parts.zonesHost.dataset.signature === signature) return;
    parts.zonesHost.dataset.signature = signature;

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
    this.renderBackupDialog(parts);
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
      row.dataset.selected = selected ? "true" : "false";
      row.disabled = locked;
    }

    const preview = this.#preview;
    parts.consequence.textContent =
      preview === null ? "" : retentionConsequence(this.#selectedPolicy, preview.rideCount);
    parts.consequence.hidden = preview === null;
    parts.consequence.dataset.policy = this.#selectedPolicy;
    parts.consequence.dataset.count = String(preview?.rideCount ?? 0);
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
      body: retentionDialogBody(this.#selectedPolicy, this.#deleteCount),
      primaryLabel: retentionDialogPrimary(this.#deleteCount),
      primaryName: SETTINGS_ACTIONS.deleteConfirm,
      secondaryLabel: t("screens.settings.retentionDialog.delete.secondary"),
      secondaryName: SETTINGS_ACTIONS.deleteCancel
    });
    parts.deleteError.hidden = this.#deleteError === null;
    parts.deleteError.textContent = this.#deleteError ?? "";
    attach(this, parts.deleteShell);
  }

  /** Put the compact header or the wide L07 block under the host. */
  private applyLayout(parts: SettingsParts): void {
    const wide = this.wideMode;
    if (this.#appliedWide === wide) return;
    // issue 497: the rows are rebuilt on the other master (phone <-> wide).
    if (this.#appliedWide !== null) {
      Object.assign(
        parts,
        createSettingsRowSet(wide, parts.devicesRows, parts.syncRowsHost, parts.privacyRows, parts.appRows)
      );
    }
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

  /** The `Backup & restore` row opens its dialog (issue 677); a fresh open clears the last answer. */
  private openBackupDialog(): void {
    if (this.#dto === null) return;
    this.#openDialog = "backup";
    this.#starterToken += 1;
    this.#starterBusy = false;
    this.#starterRestore = null;
    this.#starterError = null;
    this.requestRender();
    this.focusDialog("backup");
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
   * A SYNC row's action (issue 344, issue 657): one route in both widths — the
   * shared Sync screen (`sync`, UI-36; the shell lights the Settings rail item
   * and remembers Settings as the sync origin) scoped to the row's connection.
   * The action carries the row's provider word (`intervals`, `strava`,
   * `garmin`), which the shell stores as the route's provider context, so the
   * Sync screen draws only that connection. The rows are hidden until the
   * section's read answered or failed, so a click before that (or without the
   * Settings DTO) is ignored.
   */
  private openSyncSurface(destination: SyncProvider): void {
    if (this.#dto === null) return;
    if (this.#syncStatus === null && !this.#syncReadFailed) return;
    this.emit("sb-action", {
      name: SETTINGS_ACTIONS.openSync,
      route: "sync",
      provider: destination
    });
  }

  /** The connection word of the SYNC row an action bubbled from (`intervals` when none names one). */
  private syncDestinationOf(event: Event): SyncProvider {
    const target = event.target as Element | null;
    const row =
      target !== null && typeof target.closest === "function"
        ? target.closest<HTMLElement>(".sb-screen-settings__sync-row[data-destination]")
        : null;
    return providerOf(row?.dataset.destination);
  }

  /**
   * The Cluster card's action (Cluster-Sync-MVP; issue 759): one route in both
   * widths — the cluster screen (`cluster`; the shell lights the Settings rail
   * item and remembers Settings as the cluster origin). The row is always
   * present, so a tap always routes: the Cluster screen shows its own error
   * state and Retry when the read is broken.
   */
  private openClusterSurface(): void {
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

  /** `Back up now` / `Restore…`: close the hub dialog, then mount the flow. */
  private openBackupFromDialog(mode: BackupFlowMode): void {
    if (this.#openDialog !== "backup" || this.#starterBusy) return;
    this.closeDialog("backup");
    this.openBackupFlow(mode);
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
    this.ensureParts().backupRow.focus();
    if (restored) this.retry?.();
  }

  /**
   * `Restore starter workouts` (WKT-25, BE-74, D-V4-14): calls
   * `restore_starter_workouts` once and shows the `added` / `kept` counts
   * (`2 added · 3 kept`). A refusal shows the one-line reason; nothing is
   * deleted or overwritten by the core.
   */
  private runRestoreStarters(): void {
    if (this.#dto === null || this.#starterBusy || this.#openDialog !== "backup") return;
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
        this.#starterError = `${t("screens.settings.backupDialog.restoreStartersFailed")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  /** Close one dialog without saving; focus returns to its card's action button. */
  private closeDialog(kind: SettingsDialog): void {
    if (this.#openDialog !== kind) return;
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
    } else if (kind === "retention") {
      this.#deleteOpen = false;
      this.#deleteError = null;
      this.#retentionError = null;
      this.#applyBusy = false;
      this.#previewToken += 1;
      this.#selectedPolicy = this.#storedPolicy;
      this.#preview = this.#storedPreview;
    } else {
      // Backup & restore: a close drops a late answer and the last counts.
      this.#starterToken += 1;
      this.#starterBusy = false;
      this.#starterRestore = null;
      this.#starterError = null;
    }
    this.requestRender();
    this.restoreFocus(kind);
    this.flushPendingRefresh();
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
    if (this.#openDialog === "retention") return parts.retentionShell;
    if (this.#openDialog === "backup") return parts.backupShell;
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
      } else if (kind === "retention") {
        const row =
          parts.policyRows.find((candidate) => candidate.getAttribute("aria-checked") === "true") ??
          parts.deleteButton;
        row.focus();
      } else {
        parts.backupNowButton.focus();
      }
    });
  }

  private restoreFocus(kind: SettingsDialog): void {
    const parts = this.ensureParts();
    if (kind === "retention") {
      parts.retentionRow.focus();
      return;
    }
    if (kind === "backup") {
      parts.backupRow.focus();
      return;
    }
    let card = parts.maxHrCard;
    if (kind === "athleteName") card = parts.athleteCard;
    else if (kind === "ftp") card = parts.ftpCard;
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
    const last = focusable.at(-1);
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
        this.flushPendingRefresh();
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
    if (this.#dto === null || this.#ftpBusy) return;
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
      (answer) => {
        if (token !== this.#ftpToken || !this.isConnected) return;
        this.#ftpBusy = false;
        // The answer is the rebuilt athlete settings read (issue 461): the
        // same read model `athlete_settings` answers, so the FTP card, the
        // effective FTP and the power zones' watt ranges re-render from it.
        this.#dto = answer.settings;
        this.#openDialog = null;
        this.requestRender();
        this.restoreFocus("ftp");
        this.flushPendingRefresh();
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
        this.flushPendingRefresh();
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
        if (close) {
          this.restoreFocus("maxHr");
          this.flushPendingRefresh();
        }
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
        this.flushPendingRefresh();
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
    this.flushPendingRefresh();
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

  /** A retention policy row selects its policy. */
  private readonly onClick = (event: Event): void => {
    const target = event.target as Element | null;
    if (target === null || typeof target.closest !== "function") return;
    const row = target.closest<HTMLElement>(".sb-screen-settings__policy-row");
    if (row === null) return;
    const policy = row.dataset.policy;
    if (policy !== "keepForever" && policy !== "months12" && policy !== "months6") return;
    this.selectPolicy(policy);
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
      case SETTINGS_ACTIONS.openBackup:
        this.openBackupDialog();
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
      case SETTINGS_ACTIONS.openSync:
        this.openSyncSurface(this.syncDestinationOf(event));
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
        this.openBackupFromDialog("backup");
        break;
      case SETTINGS_ACTIONS.restoreBackup:
        this.openBackupFromDialog("restore");
        break;
      case SETTINGS_ACTIONS.restoreStarters:
        this.runRestoreStarters();
        break;
      case SETTINGS_ACTIONS.backupClose:
        this.closeDialog("backup");
        break;
      case BACKUP_FLOW_CLOSE_ACTION:
        this.closeBackupFlow((detail as { restored?: unknown }).restored === true);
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
    this.#parts = createSettingsParts(this, this.wideMode, {
      onAthleteNameInput: this.onAthleteNameInput,
      onFtpInput: this.onFtpInput,
      onBpmInput: this.onBpmInput,
      onAgeInput: this.onAgeInput
    });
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
let pollTimer: ReturnType<typeof setInterval> | null = null;
let pollToken = 0;
let pollInFlight = false;
let pollTicks = 0;

/**
 * One Settings refresh tick (issue 692): re-reads the existing reads while the
 * screen is mounted — `athlete_settings` and `cluster_state` every tick,
 * `retention_state` and `sync_status` every tenth tick (the keystore read and
 * the retention preview are too costly at 10 Hz). One refresh is in flight at
 * a time; a hidden window skips the tick. A failed `cluster_state` poll flips
 * the Cluster row to its failed state (issue 759) and the next good tick
 * restores the answered value; `retention_state` / `sync_status` keep their
 * best-effort stance (the last values stay) and the screen error state is
 * untouched.
 */
function pollTick(screen: ScreenSettings): void {
  if (pollInFlight || document.hidden) return;
  pollTicks += 1;
  const slow = pollTicks % SETTINGS_SLOW_POLL_TICKS === 0;
  const token = pollToken;
  pollInFlight = true;
  const dto = athleteSettings().catch(() => null);
  const cluster = clusterState().then(
    (info) => ({ ok: true as const, info }),
    () => ({ ok: false as const })
  );
  const retention = slow ? retentionState().catch(() => null) : Promise.resolve(null);
  const sync = slow ? syncStatus().catch(() => null) : Promise.resolve(null);
  void Promise.all([dto, cluster, retention, sync]).then(
    ([dtoNext, clusterNext, retentionNext, syncNext]) => {
      if (token !== pollToken) return;
      pollInFlight = false;
      if (clusterNext.ok) {
        if (!sameJson(screen.clusterInfo, clusterNext.info)) screen.clusterInfo = clusterNext.info;
      } else if (!screen.clusterReadFailed) {
        screen.clusterReadFailed = true;
      }
      if (syncNext !== null && !sameJson(screen.syncStatus, syncNext)) {
        screen.syncStatus = syncNext;
      }
      screen.applyRefreshed(dtoNext, retentionNext);
    }
  );
}

/** Start the mounted poll (the first read is `load()`; the first tick waits one interval). */
function startPolling(screen: ScreenSettings): void {
  stopPolling();
  pollTimer = setInterval(() => pollTick(screen), SETTINGS_POLL_MS);
}

/** Stop the mounted poll and drop any answer still on its way. */
function stopPolling(): void {
  if (pollTimer !== null) {
    clearInterval(pollTimer);
    pollTimer = null;
  }
  pollToken += 1;
  pollInFlight = false;
  pollTicks = 0;
}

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
 * Read `cluster_state()` for the Cluster card (Cluster-Sync-MVP; issue 759):
 * its own request and its own token, outside `load()`'s `Promise.all` — a
 * shell or a failing command never costs the Cluster entry. The row is always
 * present: pending reads `Checking…`, a failure clears the info and leaves the
 * failed state (`Could not read`), and a late answer after unmount or a fresh
 * load is dropped.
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
  Promise.all([athleteSettings(), retentionState(), devicesState(), diagnostics()]).then(
    ([dto, retention, devices, diagnosticsDto]) => {
      if (token !== loadToken || active !== screen) return;
      screen.retention = retention;
      screen.devices = devices;
      screen.capabilities = Array.isArray(diagnosticsDto.capabilities)
        ? diagnosticsDto.capabilities
        : [];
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
  screen.dataset.route = ctx.route;
  screen.dataset.layout = wide ? "wide" : "compact";
  screen.setHeader = wide ? (ctx.setHeader ?? null) : null;
  screen.retry = () => load(screen);
  active = screen;
  root.replaceChildren(screen);
  load(screen);
  startPolling(screen);
}

/** Accept an AthleteSettingsDto the shell or a test delivers. */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as AthleteSettingsDto;
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  stopPolling();
  loadToken += 1;
  syncToken += 1;
  clusterToken += 1;
  active.retry = null;
  active.setHeader = null;
  active.remove();
  active = null;
}
