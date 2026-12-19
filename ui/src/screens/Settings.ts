// <sb-screen-settings> — Settings (plan §3 order 26, UI-30; Q28 = a,
// Q35 = b, ANA-12, DSN-08).
//
// The minimal v0.2 `settings` route on both compositions — ONLY the athlete
// block (no permissions, signals, sync, backup or restore rows: v0.4, Q28):
//
//   - `Athlete` (SectionLabel): the edit-in-place FTP control (the value is a
//     button; a click opens the numeric field, Enter / blur saves through
//     `save_settings` exactly like L02 does — one patch, the answer
//     re-renders `ftpW` / `ftpIsDefault` / `effectiveFtpW`, a failed save
//     falls back to the stored value), the boundary caption `Applies from the
//     next segment boundary` (DSN-08 decision 4), and the stored scale /
//     effective FTP and remembered control-mode read-outs;
//   - `Max heart rate`: no default (ANA-12) — `not set` while `maxHrBpm` is
//     null. A typed measured value (number field + `Save`) calls
//     `save_max_hr { bpm }`; `Estimate from age` (age field + action) calls
//     `estimate_max_hr { age }`, which stores `220 − age` as `estimated` and
//     labels it `estimated` with the ±10–12 bpm typical-deviation note. Both
//     answers are the rebuilt `AthleteSettingsDto`, so the screen re-renders
//     from the core and computes nothing (ADR-0006);
//   - `Heart-rate zones`: the five bands from `hrZones` — compact as the
//     contract `HrZoneRow` (`cmp / hr-zone-row`, neutral chip, `Z1` …
//     `Z5`, bpm range, percent range), wide as the L07 five-row table (ZONE /
//     % MAX HR / BPM). The bands come from the core; the palette is the
//     neutral HR-band palette only — never a power-zone colour (Q35 = b: the
//     same band definition as L11's HR-zone time block, UI-27). An empty
//     `hrZones` renders no row.
//
// UI-31 adds the `PRIVACY & DATA` retention block (DATA-09, Q29 = a,
// Q30 = a, NFR-15) inside the same minimal route, on both compositions:
//
//   - `Retention` (SectionLabel `Privacy & data`): the three policy rows
//     (`Keep raw forever · the default. Nothing is ever deleted.` / `12
//     months` / `6 months`) as a radiogroup; picking a row re-reads
//     `retention_preview { policy }`; the consequence line prints the count
//     only (`N rides older than 12 months` — never bytes); `Apply retention`
//     persists the selected policy through `save_retention_policy { policy }`
//     and re-renders the stored `RetentionStateDto` (writing a policy deletes
//     nothing, NFR-15); `Delete old rides…` is disabled while the preview
//     count is 0 (`keepForever`: `0 rides · nothing to delete`);
//   - the `Delete old rides…` confirmation is the contract `DialogShell` +
//     `DialogDanger`: `Delete N rides?` names the count, the body is the
//     2026-12-12 requirement wording `export in the ride detail first`,
//     `Cancel` closes without a call, the destructive confirm calls
//     `delete_expired_rides { policy, confirmed: true }` (the backend deletes
//     the store's own retention-eligible set with `DeletionReason::Retention`
//     — the UI never resolves ids) and then re-reads `retention_state`; no
//     export, zip or file exists in the dialog (Q29 = a).
//
// Wide (>= 1200 px) is the L07 block inside the LaptopShell: the athlete
// column is capped at the frame's 560 px, the zones table runs the 1152
// column; the shell header carries `Settings` (no subtitle in v0.2). Compact
// keeps the contract ScreenHeaderPhone (`Settings` + back — the shell resolves
// back to where settings was entered from).
//
// State lives in the module: `mount(root, ctx)` creates the element and reads
// `athlete_settings` + `retention_state` once; `update(dto)` accepts an
// AthleteSettingsDto the shell or a test delivers; `unmount()` drops the
// element and ignores a late answer.
//
// v0.1.3 redesign (operator report): the four settings blocks are cards of
// one shape (`.sb-screen-settings__card`: bg.surface, 1 px border.subtle,
// radius.md, space-4 padding, one SectionLabel each), the wide composition
// lays the cards out in a two-column grid under the full 1152 column, the FTP
// value is one edit-in-place control on both compositions (click the value,
// type a whole watt inside 150–300 W, Enter / blur saves, Escape cancels —
// the wide Stepper and the compact read-only PrefRow are gone), and the
// version line `StatsBiker Version <version>` closes the bottom of the screen
// (moved out of the app shell footer so the version appears once, where the
// 09 Settings frame draws it).

import "./Settings.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { DialogDanger } from "../components/DialogDanger";
import { DialogShell } from "../components/DialogShell";
import { EmptyState } from "../components/EmptyState";
import {
  HrZoneRow,
  hrBandBpmRange,
  hrBandPercentRange,
  hrBandTag
} from "../components/HrZoneRow";
import { PrefRow } from "../components/PrefRow";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { t } from "../copy/strings";
import {
  athleteSettings,
  deleteExpiredRides,
  estimateMaxHr,
  retentionPreview,
  retentionState,
  saveMaxHr,
  saveRetentionPolicy,
  saveSettings,
  toErrorDto,
  type AthleteSettingsDto,
  type ErrorDto,
  type HeartRateZoneDto,
  type RetentionPolicyDto,
  type RetentionPreviewDto,
  type RetentionStateDto
} from "../ipc";
import { SbElement } from "../lib/element";
import {
  formatHeartRate,
  formatMetricValue,
  formatPercent,
  formatWatts
} from "../lib/format";
import { APP_VERSION } from "../version.generated";
import type { ScreenContext } from "./screen";

/** The sb-action names the settings screen handles (and the shell may observe). */
export const SETTINGS_ACTIONS = {
  saveMaxHr: "saveMaxHr",
  estimateMaxHr: "estimateMaxHr",
  applyRetention: "applyRetention",
  deleteOld: "deleteOld",
  deleteConfirm: "deleteOldConfirm",
  deleteCancel: "deleteOldCancel",
  retry: "retry"
} as const;

/** The three DATA-09 retention policies in the drawn row order. */
export const RETENTION_POLICIES: readonly RetentionPolicyDto[] = [
  "keepForever",
  "months12",
  "months6"
];

/** The policy row label (`Keep raw forever` / `12 months` / `6 months`). */
export function retentionPolicyLabel(policy: RetentionPolicyDto): string {
  if (policy === "months12") return t("screens.settings.privacy.policy.months12");
  if (policy === "months6") return t("screens.settings.privacy.policy.months6");
  return t("screens.settings.privacy.policy.keepForever");
}

/**
 * The caption under a policy row: only `Keep raw forever` carries one
 * (`The default. Nothing is ever deleted.` — the drawn DSN-08 copy).
 */
export function retentionPolicyCaption(policy: RetentionPolicyDto): string {
  return policy === "keepForever"
    ? t("screens.settings.privacy.policy.keepForeverCaption")
    : "";
}

/** `N rides older than 12 months` / `1 ride older than 6 months` — count only. */
export function retentionConsequence(
  policy: RetentionPolicyDto,
  rideCount: number
): string {
  const count = Number.isFinite(rideCount) ? Math.max(0, Math.trunc(rideCount)) : 0;
  const ride =
    count === 1 ? t("screens.settings.privacy.ride.one") : t("screens.settings.privacy.ride.other");
  if (policy === "keepForever") {
    return `${count} ${ride}${t("screens.settings.privacy.join")}${t("screens.settings.privacy.nothingToDelete")}`;
  }
  const window =
    policy === "months6"
      ? t("screens.settings.privacy.olderThan6")
      : t("screens.settings.privacy.olderThan12");
  return `${count} ${ride} ${window}`;
}

/** `Delete N rides?` / `Delete 1 ride?` — the confirmation title. */
export function retentionDialogTitle(rideCount: number): string {
  const count = Math.max(0, Math.trunc(rideCount));
  if (count === 1) return t("screens.settings.privacy.delete.title.one");
  return `${t("screens.settings.privacy.delete.title.manyPrefix")}${count}${t("screens.settings.privacy.delete.title.manySuffix")}`;
}

/** `Delete N rides` / `Delete 1 ride` — the destructive confirm label. */
export function retentionDialogPrimary(rideCount: number): string {
  const count = Math.max(0, Math.trunc(rideCount));
  if (count === 1) return t("screens.settings.privacy.delete.primary.one");
  return `${t("screens.settings.privacy.delete.primary.manyPrefix")}${count}${t("screens.settings.privacy.delete.primary.manySuffix")}`;
}

/**
 * The FTP bounds of the wide stepper. RC-06's `AthleteSettingsDto` carries no
 * `ftpMinW` / `ftpMaxW` (the `PreRideDto` does); these are sb-domain's
 * `FTP_MIN_W` / `FTP_MAX_W` (BE-01), recorded as a follow-up card in the PR
 * body. The step is the style-guide §16 FTP step shared with the L02 check.
 */
export const FTP_MIN_W = 150;
export const FTP_MAX_W = 300;

/**
 * The FTP control's label: `FTP`, or `FTP · defaults to 200 W` while the FTP
 * in force is the 200 W default (WKT-16 — the same wording as the L02 check).
 */
export function ftpLabel(dto: Pick<AthleteSettingsDto, "ftpIsDefault" | "ftpW">): string {
  const label = t("screens.settings.athlete.ftp");
  if (!dto.ftpIsDefault) return label;
  return `${label} · ${t("screens.settings.athlete.defaultsTo")} ${formatWatts(dto.ftpW)}`;
}

/** The scale read-out: `100 % · effective FTP 225 W` (WKT-19, as L02 draws it). */
export function scaleValue(
  dto: Pick<AthleteSettingsDto, "startScalePercent" | "effectiveFtpW">
): string {
  return `${formatPercent(dto.startScalePercent)} · ${t("screens.settings.athlete.effectiveFtp")} ${formatWatts(dto.effectiveFtpW)}`;
}

/** The remembered control mode word (`ERG` / `SIM`); an unknown word prints as-is. */
export function controlModeWord(mode: string | null | undefined): string {
  const word = String(mode ?? "").trim().toLowerCase();
  if (word === "erg") return t("screens.settings.athlete.modeErg");
  if (word === "sim") return t("screens.settings.athlete.modeSim");
  return String(mode ?? "");
}

/** The stored max HR source word; "" when unset, an unknown word prints as-is. */
export function maxHrSourceWord(source: string | null | undefined): string {
  if (source === null || source === undefined || source === "") return "";
  if (source === "measured") return t("screens.settings.athlete.maxHr.source.measured");
  if (source === "estimated") return t("screens.settings.athlete.maxHr.source.estimated");
  return source;
}

function finiteBpm(value: number | null | undefined): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/**
 * The max HR read-out: `185 bpm` when set, `not set` while null (ANA-12: no
 * default max HR).
 */
export function maxHrValue(dto: Pick<AthleteSettingsDto, "maxHrBpm">): string {
  const bpm = finiteBpm(dto.maxHrBpm);
  return bpm === null ? t("screens.settings.athlete.maxHr.notSet") : formatHeartRate(bpm);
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

interface SettingsParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  sections: HTMLDivElement;
  footer: HTMLElement;
  athlete: HTMLElement;
  athleteLabel: SectionLabel;
  ftpSlot: HTMLDivElement;
  ftpLabel: HTMLSpanElement;
  ftpValue: HTMLButtonElement;
  ftpInput: HTMLInputElement;
  ftpBounds: HTMLSpanElement;
  ftpError: HTMLParagraphElement;
  boundary: HTMLParagraphElement;
  scaleRow: PrefRow;
  modeRow: PrefRow;
  saveError: HTMLParagraphElement;
  maxHr: HTMLElement;
  maxHrLabel: SectionLabel;
  maxHrValue: HTMLParagraphElement;
  maxHrNumber: HTMLSpanElement;
  maxHrUnit: HTMLSpanElement;
  maxHrSource: HTMLParagraphElement;
  maxHrNote: HTMLParagraphElement;
  measuredLabel: HTMLParagraphElement;
  measuredInput: HTMLInputElement;
  saveButton: ButtonSecondary;
  ageLabel: HTMLParagraphElement;
  ageLabelText: HTMLSpanElement;
  ageHint: HTMLSpanElement;
  ageInput: HTMLInputElement;
  estimateButton: ButtonSecondary;
  entryError: HTMLParagraphElement;
  zones: HTMLElement;
  zonesLabel: SectionLabel;
  zonesHost: HTMLDivElement;
  zonesEmpty: HTMLParagraphElement;
  privacy: HTMLElement;
  privacyLabel: SectionLabel;
  retentionTitle: HTMLParagraphElement;
  policyGroup: HTMLDivElement;
  policyRows: HTMLButtonElement[];
  policyLabels: HTMLSpanElement[];
  policyCaptions: HTMLSpanElement[];
  consequence: HTMLParagraphElement;
  retentionRule: HTMLParagraphElement;
  applyButton: ButtonPrimary;
  deleteButton: ButtonSecondary;
  retentionError: HTMLParagraphElement;
  deleteShell: DialogShell;
  deleteDialog: DialogDanger;
  deleteError: HTMLParagraphElement;
  errorView: EmptyState;
}

export class ScreenSettings extends SbElement {
  #dto: AthleteSettingsDto | null = null;
  #error: ErrorDto | null = null;
  #parts: SettingsParts | null = null;
  #appliedWide: boolean | null = null;
  #pendingFtp: number | null = null;
  #saveError: ErrorDto | null = null;
  #ftpEditing = false;
  #ftpError: string | null = null;
  #saveToken = 0;
  #entryError: string | null = null;
  #entryToken = 0;
  #retention: RetentionStateDto | null = null;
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

  /** Called when the error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

  /** The wide shell header writer (mount passes ScreenContext.setHeader). */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
    this.addEventListener("click", this.onClick);
  }

  /** The AthleteSettingsDto the screen renders, or null while the read is in flight. */
  get dto(): AthleteSettingsDto | null {
    return this.#dto;
  }

  set dto(value: AthleteSettingsDto | null) {
    this.#dto = value;
    if (value !== null) this.#error = null;
    // A fresh read supersedes a pending FTP edit and its in-flight save.
    this.#saveToken += 1;
    this.#pendingFtp = null;
    this.#saveError = null;
    this.#ftpEditing = false;
    this.#ftpError = null;
    this.#entryError = null;
    this.requestRender();
  }

  /** The stored retention state the privacy block renders, or null while unloaded. */
  get retention(): RetentionStateDto | null {
    return this.#retention;
  }

  set retention(value: RetentionStateDto | null) {
    this.#retention = value;
    if (value !== null) {
      this.#selectedPolicy = value.policy;
      this.#preview = value.preview;
      this.#retentionError = null;
      this.#previewToken += 1;
    }
    this.requestRender();
  }

  /** The policy row currently selected (pending until `Apply retention`). */
  get selectedPolicy(): RetentionPolicyDto {
    return this.#selectedPolicy;
  }

  /** The consequence preview of the selected policy, or null while it loads. */
  get preview(): RetentionPreviewDto | null {
    return this.#preview;
  }

  /** True while the `Delete N rides?` confirmation is open. */
  get deleteDialogOpen(): boolean {
    return this.#deleteOpen;
  }

  /** The inline error of the retention block, or null. */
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

  /** The unconfirmed FTP value shown while a save is in flight, or null. */
  get pendingFtp(): number | null {
    return this.#pendingFtp;
  }

  /** The failed FTP save, or null. */
  get saveError(): ErrorDto | null {
    return this.#saveError;
  }

  /** True while the FTP value is open for direct typing. */
  get ftpEditing(): boolean {
    return this.#ftpEditing;
  }

  /** The inline message of the last FTP entry, or null. */
  get ftpEntryError(): string | null {
    return this.#ftpError;
  }

  /** The inline message of the last max-HR entry, or null. */
  get entryError(): string | null {
    return this.#entryError;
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
      if (wide) this.setHeader?.(t("screens.settings.title"), "");
      return;
    }

    parts.errorView.hidden = true;
    const dto = this.#dto;
    if (wide) this.setHeader?.(t("screens.settings.title"), "");
    if (dto === null) {
      parts.body.hidden = true;
      return;
    }
    parts.body.hidden = false;
    this.renderDto(parts, dto);
  }

  private renderDto(parts: SettingsParts, dto: AthleteSettingsDto): void {
    const wide = this.wideMode;

    // ---- athlete: FTP control, boundary caption, scale and mode read-outs ---
    parts.header.applyProps({ title: t("screens.settings.title"), back: true });

    const wattUnit = t("components.stepper.unit");
    parts.ftpLabel.textContent = ftpLabel(dto);
    const shownFtp = this.#pendingFtp ?? dto.ftpW;
    parts.ftpValue.textContent = formatWatts(shownFtp);
    parts.ftpValue.setAttribute("aria-label", t("screens.settings.athlete.ftpEdit"));
    parts.ftpValue.hidden = this.#ftpEditing;
    const ftpInputWasHidden = parts.ftpInput.hidden;
    parts.ftpInput.hidden = !this.#ftpEditing;
    if (this.#ftpEditing && ftpInputWasHidden) parts.ftpInput.value = String(shownFtp);
    parts.ftpBounds.textContent = `${FTP_MIN_W} – ${FTP_MAX_W} ${wattUnit}`;
    parts.ftpError.hidden = this.#ftpError === null;
    parts.ftpError.textContent = this.#ftpError ?? "";

    parts.boundary.textContent = t("screens.settings.athlete.boundary");
    parts.scaleRow.applyProps({
      label: t("screens.settings.athlete.scale"),
      value: scaleValue(dto)
    });
    parts.modeRow.applyProps({
      label: t("screens.settings.athlete.controlMode"),
      value: controlModeWord(dto.controlMode)
    });
    parts.saveError.hidden = this.#saveError === null;
    parts.saveError.textContent =
      this.#saveError === null
        ? ""
        : `${t("screens.settings.athlete.saveFailed")} (${this.#saveError.message})`;

    // ---- max heart rate (no default: `not set` until entered) ---------------
    const bpm = finiteBpm(dto.maxHrBpm);
    parts.maxHrLabel.applyProps({ label: t("screens.settings.athlete.maxHr.label") });
    parts.maxHrValue.setAttribute("data-state", bpm === null ? "unset" : "set");
    parts.maxHrNumber.textContent =
      bpm === null ? t("screens.settings.athlete.maxHr.notSet") : formatMetricValue(bpm);
    parts.maxHrUnit.textContent = bpm === null ? "" : ` ${t("screens.settings.athlete.maxHr.unit")}`;
    parts.maxHrUnit.hidden = bpm === null;

    const source = maxHrSourceWord(dto.maxHrSource);
    parts.maxHrSource.textContent = source;
    parts.maxHrSource.hidden = source === "";
    const estimated = dto.maxHrSource === "estimated";
    parts.maxHrNote.textContent = estimated ? t("screens.settings.athlete.maxHr.estimateNote") : "";
    parts.maxHrNote.hidden = !estimated;

    parts.measuredLabel.textContent = t("screens.settings.athlete.maxHr.measuredLabel");
    parts.measuredInput.setAttribute(
      "aria-label",
      t("screens.settings.athlete.maxHr.measuredAria")
    );
    const measuredText = bpm === null ? "" : String(bpm);
    if (parts.measuredInput.value !== measuredText) parts.measuredInput.value = measuredText;
    parts.saveButton.applyProps({
      label: t("common.save"),
      action: SETTINGS_ACTIONS.saveMaxHr
    });

    parts.ageLabelText.textContent = t("screens.settings.athlete.maxHr.ageLabel");
    parts.ageHint.textContent = ` · ${t("screens.settings.athlete.maxHr.ageHint")}`;
    parts.ageInput.setAttribute("aria-label", t("screens.settings.athlete.maxHr.ageAria"));
    parts.estimateButton.applyProps({
      label: t("screens.settings.athlete.maxHr.estimate"),
      action: SETTINGS_ACTIONS.estimateMaxHr
    });

    parts.entryError.hidden = this.#entryError === null;
    parts.entryError.textContent = this.#entryError ?? "";

    // ---- the five heart-rate bands (neutral palette only) -------------------
    parts.zonesLabel.applyProps({ label: t("screens.settings.athlete.zones.section") });
    const zones = Array.isArray(dto.hrZones) ? dto.hrZones : [];
    this.renderZones(parts, zones, wide);

    // ---- privacy & data: retention (UI-31) -----------------------------------
    this.renderRetention(parts);
  }

  /**
   * The PRIVACY & DATA retention block (UI-31): the three policy rows, the
   * consequence line of the selected policy, the rule line, `Apply retention`,
   * `Delete old rides…` and the confirmation dialog.
   */
  private renderRetention(parts: SettingsParts): void {
    const retention = this.#retention;
    parts.privacy.hidden = retention === null;
    if (retention === null) {
      this.renderDeleteDialog(parts);
      return;
    }
    parts.privacyLabel.applyProps({ label: t("screens.settings.privacy.section") });
    parts.retentionTitle.textContent = t("screens.settings.privacy.retention");
    parts.policyGroup.setAttribute("aria-label", t("screens.settings.privacy.policyGroup"));
    parts.retentionRule.textContent = t("screens.settings.privacy.rule");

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

    parts.applyButton.applyProps({
      label: t("screens.settings.privacy.apply"),
      action: SETTINGS_ACTIONS.applyRetention,
      disabled: locked
    });
    const deleteDisabled =
      preview === null || preview.rideCount <= 0 || this.#deleteBusy || this.#applyBusy;
    parts.deleteButton.applyProps({
      label: t("screens.settings.privacy.deleteAction"),
      action: SETTINGS_ACTIONS.deleteOld,
      disabled: deleteDisabled
    });

    parts.retentionError.hidden = this.#retentionError === null;
    parts.retentionError.textContent = this.#retentionError ?? "";

    this.renderDeleteDialog(parts);
  }

  private renderDeleteDialog(parts: SettingsParts): void {
    if (!this.#deleteOpen || this.#retention === null) {
      if (parts.deleteShell.parentElement === this) parts.deleteShell.remove();
      return;
    }
    parts.deleteDialog.applyProps({
      title: retentionDialogTitle(this.#deleteCount),
      body: t("screens.settings.privacy.delete.body"),
      primaryLabel: retentionDialogPrimary(this.#deleteCount),
      primaryName: SETTINGS_ACTIONS.deleteConfirm,
      secondaryLabel: t("screens.settings.privacy.delete.secondary"),
      secondaryName: SETTINGS_ACTIONS.deleteCancel
    });
    parts.deleteError.hidden = this.#deleteError === null;
    parts.deleteError.textContent = this.#deleteError ?? "";
    if (parts.deleteShell.parentElement !== this) this.append(parts.deleteShell);
  }

  private renderZones(
    parts: SettingsParts,
    zones: readonly HeartRateZoneDto[],
    wide: boolean
  ): void {
    parts.zonesEmpty.textContent =
      zones.length === 0 ? t("screens.settings.athlete.zones.empty") : "";
    parts.zonesEmpty.hidden = zones.length > 0;

    const signature = `${wide ? "wide" : "compact"}:${zones
      .map(
        (zone) =>
          `${zone.index}:${zone.lowPercent}:${zone.highPercent}:${zone.lowBpm}:${zone.highBpm}`
      )
      .join("|")}`;
    if (parts.zonesHost.getAttribute("data-signature") === signature) return;
    parts.zonesHost.setAttribute("data-signature", signature);

    if (zones.length === 0) {
      parts.zonesHost.replaceChildren();
      return;
    }
    parts.zonesHost.replaceChildren(
      wide ? this.createZoneTable(zones) : this.createZoneList(zones)
    );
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

  private createZoneTable(zones: readonly HeartRateZoneDto[]): HTMLTableElement {
    const table = document.createElement("table");
    table.className = "sb-screen-settings__zone-table";
    table.setAttribute("aria-label", t("screens.settings.athlete.zones.section"));

    const head = document.createElement("thead");
    const headRow = document.createElement("tr");
    const columns: Array<{ key: string; label: string }> = [
      { key: "zone", label: t("screens.settings.athlete.zones.columnZone") },
      { key: "percent", label: t("screens.settings.athlete.zones.columnPercent") },
      { key: "bpm", label: t("screens.settings.athlete.zones.columnBpm") }
    ];
    for (const column of columns) {
      const cell = document.createElement("th");
      cell.scope = "col";
      cell.setAttribute("data-column", column.key);
      cell.textContent = column.label;
      headRow.append(cell);
    }
    head.append(headRow);

    const body = document.createElement("tbody");
    for (const zone of zones) {
      const row = document.createElement("tr");
      row.className = "sb-screen-settings__zone-row";
      row.setAttribute("data-zone-index", String(zone.index));

      const zoneCell = document.createElement("th");
      zoneCell.scope = "row";
      zoneCell.setAttribute("data-column", "zone");
      zoneCell.textContent = hrBandTag(zone.index);

      const percentCell = document.createElement("td");
      percentCell.setAttribute("data-column", "percent");
      percentCell.textContent = hrBandPercentRange(zone.lowPercent, zone.highPercent);

      const bpmCell = document.createElement("td");
      bpmCell.setAttribute("data-column", "bpm");
      bpmCell.textContent = hrBandBpmRange(zone.lowBpm, zone.highBpm);

      row.append(zoneCell, percentCell, bpmCell);
      body.append(row);
    }

    table.append(head, body);
    return table;
  }

  /** Put the compact header or the wide L07 block under the host. */
  private applyLayout(parts: SettingsParts): void {
    const wide = this.wideMode;
    if (this.#appliedWide === wide) return;
    if (wide) this.replaceChildren(parts.body, parts.errorView);
    else this.replaceChildren(parts.header, parts.body, parts.errorView);
    this.#appliedWide = wide;
  }

  private ensureParts(): SettingsParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-settings__header");
    header.applyProps({ title: t("screens.settings.title"), back: true });

    const body = document.createElement("div");
    body.className = "sb-screen-settings__body";
    const sections = document.createElement("div");
    sections.className = "sb-screen-settings__sections";

    // ---- athlete block ------------------------------------------------------
    const athlete = document.createElement("section");
    athlete.className = "sb-screen-settings__card sb-screen-settings__athlete";

    const athleteLabel = document.createElement("sb-section-label") as SectionLabel;
    athleteLabel.applyProps({ label: t("screens.settings.athlete.section") });

    const ftpSlot = document.createElement("div");
    ftpSlot.className = "sb-screen-settings__ftp";

    const ftpLabel = document.createElement("span");
    ftpLabel.className = "sb-screen-settings__ftp-label";

    const ftpControl = document.createElement("div");
    ftpControl.className = "sb-screen-settings__ftp-control";

    const ftpValue = document.createElement("button");
    ftpValue.type = "button";
    ftpValue.className = "sb-screen-settings__ftp-value";

    const ftpInput = document.createElement("input");
    ftpInput.className = "sb-screen-settings__ftp-input";
    ftpInput.type = "number";
    ftpInput.inputMode = "numeric";
    ftpInput.min = String(FTP_MIN_W);
    ftpInput.max = String(FTP_MAX_W);
    ftpInput.step = "1";
    ftpInput.autocomplete = "off";
    ftpInput.hidden = true;
    ftpInput.setAttribute("aria-label", t("screens.settings.athlete.ftpAria"));
    ftpInput.addEventListener("keydown", this.onFtpKey);
    ftpInput.addEventListener("blur", this.onFtpBlur);

    const ftpBounds = document.createElement("span");
    ftpBounds.className = "sb-screen-settings__ftp-bounds";

    ftpControl.append(ftpValue, ftpInput, ftpBounds);

    const ftpError = document.createElement("p");
    ftpError.className = "sb-screen-settings__ftp-error";
    ftpError.setAttribute("role", "alert");
    ftpError.hidden = true;

    ftpSlot.append(ftpLabel, ftpControl, ftpError);

    const boundary = document.createElement("p");
    boundary.className = "sb-screen-settings__boundary";

    const scaleRow = document.createElement("sb-pref-row") as PrefRow;
    scaleRow.classList.add("sb-screen-settings__scale");
    const modeRow = document.createElement("sb-pref-row") as PrefRow;
    modeRow.classList.add("sb-screen-settings__mode");

    const saveError = document.createElement("p");
    saveError.className = "sb-screen-settings__save-error";
    saveError.setAttribute("role", "alert");
    saveError.hidden = true;

    athlete.append(athleteLabel, ftpSlot, boundary, scaleRow, modeRow, saveError);

    // ---- max heart rate ------------------------------------------------------
    const maxHr = document.createElement("section");
    maxHr.className = "sb-screen-settings__card sb-screen-settings__max-hr";

    const maxHrLabel = document.createElement("sb-section-label") as SectionLabel;
    maxHrLabel.applyProps({ label: t("screens.settings.athlete.maxHr.label") });

    const maxHrValue = document.createElement("p");
    maxHrValue.className = "sb-screen-settings__maxhr-value";
    const maxHrNumber = document.createElement("span");
    maxHrNumber.className = "sb-screen-settings__maxhr-number";
    const maxHrUnit = document.createElement("span");
    maxHrUnit.className = "sb-screen-settings__maxhr-unit";
    maxHrValue.append(maxHrNumber, maxHrUnit);

    const maxHrSource = document.createElement("p");
    maxHrSource.className = "sb-screen-settings__maxhr-source";
    maxHrSource.hidden = true;

    const maxHrNote = document.createElement("p");
    maxHrNote.className = "sb-screen-settings__maxhr-note";
    maxHrNote.hidden = true;

    const measuredEntry = document.createElement("div");
    measuredEntry.className = "sb-screen-settings__entry";
    const measuredLabel = document.createElement("p");
    measuredLabel.className = "sb-screen-settings__entry-label";
    const measuredRow = document.createElement("div");
    measuredRow.className = "sb-screen-settings__entry-row";
    const measuredInput = document.createElement("input");
    measuredInput.className = "sb-screen-settings__input";
    measuredInput.type = "number";
    measuredInput.inputMode = "numeric";
    measuredInput.min = "1";
    measuredInput.max = "255";
    measuredInput.step = "1";
    measuredInput.autocomplete = "off";
    const saveButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    saveButton.classList.add("sb-screen-settings__entry-action");
    measuredRow.append(measuredInput, saveButton);
    measuredEntry.append(measuredLabel, measuredRow);
    measuredInput.addEventListener("keydown", this.onMeasuredKey);

    const estimateEntry = document.createElement("div");
    estimateEntry.className = "sb-screen-settings__entry";
    const ageLabel = document.createElement("p");
    ageLabel.className = "sb-screen-settings__entry-label";
    const ageLabelText = document.createElement("span");
    ageLabelText.className = "sb-screen-settings__entry-label-text";
    const ageHint = document.createElement("span");
    ageHint.className = "sb-screen-settings__entry-hint";
    const estimateRow = document.createElement("div");
    estimateRow.className = "sb-screen-settings__entry-row";
    const ageInput = document.createElement("input");
    ageInput.className = "sb-screen-settings__input";
    ageInput.type = "number";
    ageInput.inputMode = "numeric";
    ageInput.step = "1";
    ageInput.autocomplete = "off";
    const estimateButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    estimateButton.classList.add("sb-screen-settings__entry-action");
    estimateRow.append(ageInput, estimateButton);
    ageLabel.append(ageLabelText, ageHint);
    estimateEntry.append(ageLabel, estimateRow);
    ageInput.addEventListener("keydown", this.onAgeKey);

    const entryError = document.createElement("p");
    entryError.className = "sb-screen-settings__entry-error";
    entryError.setAttribute("role", "alert");
    entryError.hidden = true;

    maxHr.append(
      maxHrLabel,
      maxHrValue,
      maxHrSource,
      maxHrNote,
      measuredEntry,
      estimateEntry,
      entryError
    );

    // ---- heart-rate zones ----------------------------------------------------
    const zones = document.createElement("section");
    zones.className = "sb-screen-settings__card sb-screen-settings__zones";

    const zonesLabel = document.createElement("sb-section-label") as SectionLabel;
    zonesLabel.applyProps({ label: t("screens.settings.athlete.zones.section") });

    const zonesHost = document.createElement("div");
    zonesHost.className = "sb-screen-settings__zones-host";

    const zonesEmpty = document.createElement("p");
    zonesEmpty.className = "sb-screen-settings__zones-empty";
    zonesEmpty.hidden = true;

    zones.append(zonesLabel, zonesHost, zonesEmpty);

    // ---- privacy & data: retention (UI-31) -----------------------------------
    const privacy = document.createElement("section");
    privacy.className = "sb-screen-settings__card sb-screen-settings__privacy";

    const privacyLabel = document.createElement("sb-section-label") as SectionLabel;
    privacyLabel.applyProps({ label: t("screens.settings.privacy.section") });

    const retentionTitle = document.createElement("p");
    retentionTitle.className = "sb-screen-settings__retention-title";

    const policyGroup = document.createElement("div");
    policyGroup.className = "sb-screen-settings__policy-group";
    policyGroup.setAttribute("role", "radiogroup");
    policyGroup.setAttribute("aria-label", t("screens.settings.privacy.policyGroup"));

    const policyRows: HTMLButtonElement[] = [];
    const policyLabels: HTMLSpanElement[] = [];
    const policyCaptions: HTMLSpanElement[] = [];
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
      policyLabels.push(label);
      policyCaptions.push(caption);
    }

    const consequence = document.createElement("p");
    consequence.className = "sb-screen-settings__consequence";
    consequence.hidden = true;

    const retentionRule = document.createElement("p");
    retentionRule.className = "sb-screen-settings__retention-rule";

    const retentionActions = document.createElement("div");
    retentionActions.className = "sb-screen-settings__retention-actions";

    const applyButton = document.createElement("sb-button-primary") as ButtonPrimary;
    applyButton.classList.add("sb-screen-settings__retention-action");
    const deleteButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    deleteButton.classList.add("sb-screen-settings__retention-action");
    deleteButton.classList.add("sb-screen-settings__delete-old");
    retentionActions.append(applyButton, deleteButton);

    const retentionError = document.createElement("p");
    retentionError.className = "sb-screen-settings__retention-error";
    retentionError.setAttribute("role", "alert");
    retentionError.hidden = true;

    privacy.append(
      privacyLabel,
      retentionTitle,
      policyGroup,
      consequence,
      retentionRule,
      retentionActions,
      retentionError
    );

    // The delete confirmation: contract DialogShell (scrim) + DialogDanger.
    const deleteShell = document.createElement("sb-dialog-shell") as DialogShell;
    deleteShell.classList.add("sb-screen-settings__delete-shell");
    deleteShell.dismissName = SETTINGS_ACTIONS.deleteCancel;
    const deleteDialog = document.createElement("sb-dialog-danger") as DialogDanger;
    const deleteError = document.createElement("p");
    deleteError.className = "sb-screen-settings__delete-error";
    deleteError.setAttribute("role", "alert");
    deleteError.hidden = true;
    deleteShell.cardSlot.append(deleteDialog, deleteError);

    const footer = document.createElement("footer");
    footer.className = "sb-screen-settings__footer";
    const appName = document.createElement("span");
    appName.className = "sb-screen-settings__app-name";
    appName.textContent = t("app.name");
    const version = document.createElement("span");
    version.className = "sb-screen-settings__version";
    version.textContent = `${t("app.footer.version")} ${APP_VERSION}`;
    footer.append(appName, document.createTextNode(" "), version);

    sections.append(athlete, maxHr, zones, privacy);
    body.append(sections, footer);

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-settings__error");
    errorView.hidden = true;

    this.replaceChildren(header, body, errorView);
    this.#parts = {
      header,
      body,
      sections,
      footer,
      athlete,
      athleteLabel,
      ftpSlot,
      ftpLabel,
      ftpValue,
      ftpInput,
      ftpBounds,
      ftpError,
      boundary,
      scaleRow,
      modeRow,
      saveError,
      maxHr,
      maxHrLabel,
      maxHrValue,
      maxHrNumber,
      maxHrUnit,
      maxHrSource,
      maxHrNote,
      measuredLabel,
      measuredInput,
      saveButton,
      ageLabel,
      ageLabelText,
      ageHint,
      ageInput,
      estimateButton,
      entryError,
      zones,
      zonesLabel,
      zonesHost,
      zonesEmpty,
      privacy,
      privacyLabel,
      retentionTitle,
      policyGroup,
      policyRows,
      policyLabels,
      policyCaptions,
      consequence,
      retentionRule,
      applyButton,
      deleteButton,
      retentionError,
      deleteShell,
      deleteDialog,
      deleteError,
      errorView
    };
    return this.#parts;
  }

  /**
   * Send one settings patch (the FTP stepper) and re-render from the answer.
   * The latest request wins; `save_settings` answers the rebuilt `PreRideDto`,
   * whose FTP / scale fields are the ones the athlete block shows.
   */
  private saveFtp(ftpW: number): void {
    const token = ++this.#saveToken;
    saveSettings({ ftpW }).then(
      (preRide) => {
        if (token !== this.#saveToken || !this.isConnected) return;
        const dto = this.#dto;
        if (dto === null) return;
        this.#dto = {
          ...dto,
          ftpW: preRide.ftpW,
          ftpIsDefault: preRide.ftpIsDefault,
          startScalePercent: preRide.startScalePercent,
          effectiveFtpW: preRide.effectiveFtpW
        };
        this.#pendingFtp = null;
        this.#saveError = null;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#saveToken || !this.isConnected) return;
        // The edit did not persist: fall back to the stored value on screen.
        this.#pendingFtp = null;
        this.#saveError = toErrorDto(error);
        this.requestRender();
      }
    );
  }

  /** Open the FTP value for direct typing (edit-in-place). */
  private beginFtpEdit(): void {
    if (this.#dto === null) return;
    this.#ftpEditing = true;
    this.#ftpError = null;
    this.requestRender();
    queueMicrotask(() => {
      const input = this.#parts?.ftpInput;
      if (input === undefined || input.hidden) return;
      input.focus();
      input.select();
    });
  }

  /** Escape or a fresh read closes the editor without a command. */
  private cancelFtpEdit(): void {
    if (!this.#ftpEditing) return;
    this.#ftpEditing = false;
    this.#ftpError = null;
    this.requestRender();
  }

  /**
   * Enter / blur commits the typed FTP: a whole watt inside the bounds goes
   * through `save_settings { ftpW }`; anything else stays open with the inline
   * message and sends nothing (the max-HR entries' rule).
   */
  private commitFtpEdit(): void {
    if (!this.#ftpEditing) return;
    const dto = this.#dto;
    const input = this.#parts?.ftpInput;
    if (dto === null || input === undefined) return;
    const ftpW = parseFtpW(input.value);
    if (ftpW === null) {
      this.#ftpError = t("screens.settings.athlete.ftpInvalid");
      this.requestRender();
      return;
    }
    this.#ftpEditing = false;
    this.#ftpError = null;
    if (ftpW === (this.#pendingFtp ?? dto.ftpW)) {
      this.requestRender();
      return;
    }
    this.#pendingFtp = ftpW;
    this.#saveError = null;
    this.requestRender();
    this.saveFtp(ftpW);
  }

  private readonly onFtpKey = (event: KeyboardEvent): void => {
    if (event.key === "Enter") {
      event.preventDefault();
      this.commitFtpEdit();
    } else if (event.key === "Escape") {
      event.preventDefault();
      this.cancelFtpEdit();
    }
  };

  private readonly onFtpBlur = (): void => {
    this.commitFtpEdit();
  };

  /** The typed measured max HR: `save_max_hr { bpm }` and re-render its answer. */
  private saveMeasured(): void {
    const dto = this.#dto;
    const input = this.#parts?.measuredInput;
    if (dto === null || input === undefined) return;
    const bpm = wholeNumber(input.value);
    if (bpm === null) {
      this.#entryError = t("screens.settings.athlete.maxHr.invalidBpm");
      this.requestRender();
      return;
    }
    const token = ++this.#entryToken;
    saveMaxHr(bpm).then(
      (next) => {
        if (token !== this.#entryToken || !this.isConnected) return;
        this.#dto = next;
        this.#entryError = null;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#entryToken || !this.isConnected) return;
        this.#entryError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  /** The age estimate: `estimate_max_hr { age }` (220 − age, stored estimated). */
  private estimateFromAge(): void {
    const dto = this.#dto;
    const input = this.#parts?.ageInput;
    if (dto === null || input === undefined) return;
    const age = wholeNumber(input.value);
    if (age === null) {
      this.#entryError = t("screens.settings.athlete.maxHr.invalidAge");
      this.requestRender();
      return;
    }
    const token = ++this.#entryToken;
    estimateMaxHr(age).then(
      (next) => {
        if (token !== this.#entryToken || !this.isConnected) return;
        this.#dto = next;
        this.#entryError = null;
        input.value = "";
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#entryToken || !this.isConnected) return;
        this.#entryError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  private readonly onMeasuredKey = (event: KeyboardEvent): void => {
    if (event.key !== "Enter") return;
    event.preventDefault();
    this.saveMeasured();
  };

  // ---- retention (UI-31) ----------------------------------------------------

  /** Pick one of the three policy rows: re-read the preview unless it is the stored policy. */
  private selectPolicy(policy: RetentionPolicyDto): void {
    if (this.#applyBusy || this.#deleteBusy) return;
    if (policy === this.#selectedPolicy) return;
    this.#selectedPolicy = policy;
    this.#retentionError = null;
    const retention = this.#retention;
    if (retention !== null && policy === retention.policy) {
      this.#preview = retention.preview;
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
        this.#retentionError = `${t("screens.settings.privacy.previewFailed")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  /** `Apply retention`: persist the selected policy (writing deletes nothing, NFR-15). */
  private applyRetention(): void {
    if (this.#applyBusy || this.#deleteBusy || this.#retention === null) return;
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
        this.#selectedPolicy = next.policy;
        this.#preview = next.preview;
        this.#retentionError = null;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#applyToken || !this.isConnected) return;
        this.#applyBusy = false;
        this.#retentionError = `${t("screens.settings.privacy.saveFailed")} (${toErrorDto(error).message})`;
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
  }

  /**
   * The destructive confirm: delete the store's own eligible set for the
   * selected policy through `delete_expired_rides { policy, confirmed: true }`
   * — the backend runs the eligibility query and writes one `retention`
   * tombstone per ride, so the UI sends no ride ids and no date arithmetic
   * (ADR-0006) — then re-read `retention_state`. A failure keeps the dialog
   * open with the core's message; NFR-15: nothing is deleted without this
   * confirmation.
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
        this.#deleteError = `${t("screens.settings.privacy.deleteFailed")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  /** Re-read the stored retention state after the confirmation deleted rides. */
  private refreshRetention(token: number): void {
    retentionState().then(
      (next) => {
        if (token !== this.#deleteToken || !this.isConnected) return;
        this.#retention = next;
        this.#selectedPolicy = next.policy;
        this.#preview = next.preview;
        this.#retentionError = null;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#deleteToken || !this.isConnected) return;
        this.#retentionError = `${t("screens.settings.privacy.previewFailed")} (${toErrorDto(error).message})`;
        this.requestRender();
      }
    );
  }

  /** Clicking the FTP value opens the editor; a policy row selects it. */
  private readonly onClick = (event: Event): void => {
    const target = event.target as Element | null;
    if (target === null || typeof target.closest !== "function") return;
    if (target.closest(".sb-screen-settings__ftp-value") !== null) {
      this.beginFtpEdit();
      return;
    }
    const row = target.closest<HTMLElement>(".sb-screen-settings__policy-row");
    if (row === null) return;
    const policy = row.getAttribute("data-policy");
    if (policy !== "keepForever" && policy !== "months12" && policy !== "months6") return;
    this.selectPolicy(policy);
  };

  private readonly onAgeKey = (event: KeyboardEvent): void => {
    if (event.key !== "Enter") return;
    event.preventDefault();
    this.estimateFromAge();
  };

  private readonly onAction = (event: Event): void => {
    // Our own re-emits bubble back to the host; ignore them so the screen
    // never answers itself.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;

    switch (name) {
      case SETTINGS_ACTIONS.saveMaxHr:
        this.saveMeasured();
        break;
      case SETTINGS_ACTIONS.estimateMaxHr:
        this.estimateFromAge();
        break;
      case SETTINGS_ACTIONS.applyRetention:
        this.applyRetention();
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
      case SETTINGS_ACTIONS.retry:
        this.retry?.();
        break;
      default:
        // `back` and unknown actions travel to the shell untouched.
        break;
    }
  };
}

if (!customElements.get("sb-screen-settings")) {
  customElements.define("sb-screen-settings", ScreenSettings);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenSettings | null = null;
let loadToken = 0;

function load(screen: ScreenSettings): void {
  const token = ++loadToken;
  Promise.all([athleteSettings(), retentionState()]).then(
    ([dto, retention]) => {
      if (token !== loadToken || active !== screen) return;
      screen.retention = retention;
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
  active.retry = null;
  active.setHeader = null;
  active.remove();
  active = null;
}
