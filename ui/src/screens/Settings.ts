// <sb-screen-settings> — Settings (plan §3 order 26, UI-30; Q28 = a,
// Q35 = b, ANA-12, DSN-08).
//
// The minimal v0.2 `settings` route on both compositions — ONLY the athlete
// block (no permissions, signals, sync, backup or restore rows: v0.4, Q28):
//
//   - `Athlete` (SectionLabel): the FTP control, the boundary caption
//     `Applies from the next segment boundary` (DSN-08 decision 4), and the
//     stored scale / effective FTP and remembered control-mode read-outs.
//     Compact draws the FTP as the read-only `PrefRow` (the laptop check L02
//     is the one edit surface, PLT-15 / UI-19); wide draws the contract
//     `Stepper` and writes through `save_settings` exactly like L02 does
//     (one step = one patch, the answer re-renders `ftpW` / `ftpIsDefault` /
//     `effectiveFtpW`, a failed save falls back to the stored value);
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
// Wide (>= 1200 px) is the L07 block inside the LaptopShell: the athlete
// column is capped at the frame's 560 px, the zones table runs the 1152
// column; the shell header carries `Settings` (no subtitle in v0.2). Compact
// keeps the contract ScreenHeaderPhone (`Settings` + back — the shell resolves
// back to where settings was entered from).
//
// State lives in the module: `mount(root, ctx)` creates the element and reads
// `athlete_settings` once; `update(dto)` accepts an AthleteSettingsDto the
// shell or a test delivers; `unmount()` drops the element and ignores a late
// answer.

import "./Settings.css";
import { ButtonSecondary } from "../components/ButtonSecondary";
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
import { Stepper } from "../components/Stepper";
import { t } from "../copy/strings";
import {
  athleteSettings,
  estimateMaxHr,
  saveMaxHr,
  saveSettings,
  toErrorDto,
  type AthleteSettingsDto,
  type ErrorDto,
  type HeartRateZoneDto
} from "../ipc";
import { SbElement } from "../lib/element";
import {
  formatHeartRate,
  formatMetricValue,
  formatPercent,
  formatWatts
} from "../lib/format";
import { FTP_STEP_W } from "./PreRideCheck";
import type { ScreenContext } from "./screen";

/** The sb-action names the settings screen handles (and the shell may observe). */
export const SETTINGS_ACTIONS = {
  ftpDecrease: "ftpDecrease",
  ftpIncrease: "ftpIncrease",
  saveMaxHr: "saveMaxHr",
  estimateMaxHr: "estimateMaxHr",
  retry: "retry"
} as const;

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

function clampValue(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

/** A whole-number entry (digits only) from a text/number field, else null. */
function wholeNumber(value: string): number | null {
  const text = value.trim();
  if (!/^\d+$/.test(text)) return null;
  const parsed = Number(text);
  return Number.isFinite(parsed) ? parsed : null;
}

interface SettingsParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  athlete: HTMLElement;
  athleteLabel: SectionLabel;
  ftpSlot: HTMLDivElement;
  ftpRow: PrefRow;
  ftpStepper: Stepper;
  boundary: HTMLParagraphElement;
  scaleRow: PrefRow;
  modeRow: PrefRow;
  saveError: HTMLParagraphElement;
  maxHr: HTMLElement;
  maxHrLabel: HTMLParagraphElement;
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
  errorView: EmptyState;
}

export class ScreenSettings extends SbElement {
  #dto: AthleteSettingsDto | null = null;
  #error: ErrorDto | null = null;
  #parts: SettingsParts | null = null;
  #appliedWide: boolean | null = null;
  #pendingFtp: number | null = null;
  #saveError: ErrorDto | null = null;
  #saveToken = 0;
  #entryError: string | null = null;
  #entryToken = 0;

  /** Called when the error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

  /** The wide shell header writer (mount passes ScreenContext.setHeader). */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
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
    this.#entryError = null;
    this.requestRender();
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
    parts.ftpRow.applyProps({ label: ftpLabel(dto), value: formatWatts(dto.ftpW) });
    parts.ftpStepper.applyProps({
      label: ftpLabel(dto),
      value: this.#pendingFtp ?? dto.ftpW,
      unit: wattUnit,
      bounds: `${FTP_MIN_W} – ${FTP_MAX_W} ${wattUnit}`,
      min: FTP_MIN_W,
      max: FTP_MAX_W,
      step: FTP_STEP_W,
      decreaseName: SETTINGS_ACTIONS.ftpDecrease,
      increaseName: SETTINGS_ACTIONS.ftpIncrease
    });
    const ftpControl: HTMLElement = wide ? parts.ftpStepper : parts.ftpRow;
    if (parts.ftpSlot.firstElementChild !== ftpControl) parts.ftpSlot.replaceChildren(ftpControl);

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
    parts.maxHrLabel.textContent = t("screens.settings.athlete.maxHr.label");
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

    // ---- athlete block ------------------------------------------------------
    const athlete = document.createElement("section");
    athlete.className = "sb-screen-settings__athlete";

    const athleteLabel = document.createElement("sb-section-label") as SectionLabel;
    athleteLabel.applyProps({ label: t("screens.settings.athlete.section") });

    const ftpSlot = document.createElement("div");
    ftpSlot.className = "sb-screen-settings__ftp";

    const ftpRow = document.createElement("sb-pref-row") as PrefRow;
    ftpRow.classList.add("sb-screen-settings__ftp-row");

    const ftpStepper = document.createElement("sb-stepper") as Stepper;
    ftpStepper.classList.add("sb-screen-settings__ftp-stepper");
    ftpSlot.append(ftpRow);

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
    maxHr.className = "sb-screen-settings__max-hr";

    const maxHrLabel = document.createElement("p");
    maxHrLabel.className = "sb-screen-settings__maxhr-label";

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
    zones.className = "sb-screen-settings__zones";

    const zonesLabel = document.createElement("sb-section-label") as SectionLabel;
    zonesLabel.applyProps({ label: t("screens.settings.athlete.zones.section") });

    const zonesHost = document.createElement("div");
    zonesHost.className = "sb-screen-settings__zones-host";

    const zonesEmpty = document.createElement("p");
    zonesEmpty.className = "sb-screen-settings__zones-empty";
    zonesEmpty.hidden = true;

    zones.append(zonesLabel, zonesHost, zonesEmpty);

    body.append(athlete, maxHr, zones);

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-settings__error");
    errorView.hidden = true;

    this.replaceChildren(header, body, errorView);
    this.#parts = {
      header,
      body,
      athlete,
      athleteLabel,
      ftpSlot,
      ftpRow,
      ftpStepper,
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

  private changeFtp(delta: number): void {
    const dto = this.#dto;
    if (dto === null || !this.wideMode) return;
    const current = this.#pendingFtp ?? dto.ftpW;
    const next = clampValue(current + delta, FTP_MIN_W, FTP_MAX_W);
    if (next === current) return;
    this.#pendingFtp = next;
    this.#saveError = null;
    this.requestRender();
    this.saveFtp(next);
  }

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
    const delta = (detail as { delta?: unknown }).delta;

    switch (name) {
      case SETTINGS_ACTIONS.ftpDecrease:
        this.changeFtp(typeof delta === "number" && Number.isFinite(delta) ? delta : -FTP_STEP_W);
        break;
      case SETTINGS_ACTIONS.ftpIncrease:
        this.changeFtp(typeof delta === "number" && Number.isFinite(delta) ? delta : FTP_STEP_W);
        break;
      case SETTINGS_ACTIONS.saveMaxHr:
        this.saveMeasured();
        break;
      case SETTINGS_ACTIONS.estimateMaxHr:
        this.estimateFromAge();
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
  athleteSettings().then(
    (dto) => {
      if (token !== loadToken || active !== screen) return;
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
