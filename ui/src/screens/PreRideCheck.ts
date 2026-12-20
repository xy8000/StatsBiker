// <sb-screen-pre-ride-check> — 03 Pre-ride check (plan §3 order 14, UI-10)
// and its wide L02 composition (order 23, UI-19; PLT-15 tap 3 "GO", WKT-16,
// WKT-17, WKT-19, WKT-07, DEV-05, DEV-11, NFR-31).
//
// Compact/medium composition (UI-10):
//   - the contract ScreenHeaderPhone (`Ready to ride` + back — the shell's
//     route table follows `back` to `choose`); no action slot, no Settings link;
//   - the plan summary: the workout name, and the duration with the WKT-07
//     wording `Duration · from the repeat count`, the block count, the work in
//     kJ (no load figure — Q18 = a) and, when the plan has a repeat group, its
//     repeat count;
//   - the read-only value row (`PrefRow`): `FTP` — with the `defaults to
//     200 W` label while `ftpIsDefault` (WKT-16). There is NO `SCALE` row
//     (operator rule 2026-12-20: every new ride starts at 100 % of the base
//     FTP, so the pre-ride check shows no start scale), NO `MAX HR` row in
//     v0.1 (Q19 = a; it arrives with ANA-12 in v0.4) and no `−`/`+` control on
//     this phone composition (PLT-15: the laptop L02 steppers are UI-19);
//   - the control-mode block: the contract `SegmentedControl` (ERG | SIM) with
//     the carried mode shown and a one-tap override (WKT-17). The segment is
//     stateless and emits `sb-action { name: "mode", mode }`; the screen keeps
//     the override, re-renders the control and re-emits `sb-action { name:
//     "mode", mode, controlMode }` with NO route — the toggle never navigates.
//     The override travels on GO (`controlMode` in the go action detail):
//     WKT-17 writes the control mode a workout started in, at Start, so there
//     is no pre-start command to call (recorded in ui/README.md);
//   - the devices block: one contract `DeviceRow` per device line of the DTO
//     (name, role as the meta line, the DEV-05 state word, tone: ready green,
//     lost/closed red, anything else amber) and, for every metric
//     `missingMetrics` names, the §8.6 "not connected — 1 more step" sentence
//     (`3 + 1`: the line names the missing metric and GO still starts);
//   - `GO` (ButtonPrimary, tap 3): one tap emits ONE routed `sb-action`
//     `{ name: "go", route: "workout", workoutId, controlMode }`; GO stays
//     enabled with a missing metric (NFR-31).
//
// Wide L02 composition (UI-19, `data-layout="wide"` when `ScreenContext.wide`):
//   - the same DTO, the same actions and the same plan/devices/mode blocks
//     (moved into the wide columns, never duplicated); the ScreenHeaderPhone is
//     not attached — the LaptopShell header carries `Ready to ride` and the
//     `2 sensors ready · ERG` subtitle, reported through `setHeader`;
//   - the check column (640): the FTP control — four labelled step buttons
//     (−5 / −1 / +1 / +5 W, native buttons with an `aria-label`, 44 px targets,
//     disabled at the `ftpMinW` / `ftpMaxW` bounds, one `save_settings` per
//     click) around the FTP value slot, replacing the contract `Stepper`
//     (operator report 2026-12-20: ±5 W alone was too coarse) — followed by
//     the effective FTP line and the MODE block; there is NO SCALE control
//     (every new ride starts at 100 %, operator rule 2026-12-20) and no
//     `MAX HR` row in v0.1 (Q19 = a);
//   - the plan panel and the devices block sit beside the check (488); the
//     plan summary stays read-only (WKT-07), the devices keep the DeviceRow
//     lines and the §8.6 sentences;
//   - the steppers write through the settings command (`save_settings`,
//     PLT-15: the laptop check is the one edit surface, one stored value behind
//     both clients): a step immediately emits the new value as a patch and the
//     re-rendered `effectiveFtpW` / `ftpIsDefault` come from the command's
//     answer — the screen computes no domain figure (ADR-0006). A step is the
//     WKT-16 confirmation; an explicit cancel (`sb-action { name: "cancel" }`
//     or `cancelEdits()`, e.g. when leaving with a save still in flight)
//     discards the pending edit and ignores its late answer without writing
//     anything to the store. L02 has no cancel control (PLT-15 allows only GO,
//     the mode control and the steppers), so cancel arrives as an action, not
//     as a button (recorded in the PR body and ui/README.md).
//
// State lives in the module: `mount(root, ctx)` creates the element, fills it
// from `preRideCheck()` and keeps the one read per mount; `update(dto)`
// accepts a PreRideDto the shell or a test delivers; `unmount()` drops the
// element and ignores a late answer. The screen never computes a domain figure
// (ADR-0006) — it formats the DTO and composes contract components only.

import "./PreRideCheck.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { DeviceRow, type DeviceTone } from "../components/DeviceRow";
import { EmptyState } from "../components/EmptyState";
import { PrefRow } from "../components/PrefRow";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { SegmentedControl, normaliseMode, type ControlMode } from "../components/SegmentedControl";
import { t, type StringKey } from "../copy/strings";
import {
  preRideCheck,
  saveSettings,
  toErrorDto,
  type DeviceLineDto,
  type ErrorDto,
  type PreRideDto,
  type SaveSettingsDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { formatDuration, formatKj, formatWatts } from "../lib/format";
import type { ScreenContext } from "./screen";

/** The sb-action names the pre-ride screen handles (and the shell may observe). */
export const PRE_RIDE_ACTIONS = {
  go: "go",
  mode: "mode",
  retry: "retry",
  ftpDecrease: "ftpDecrease",
  ftpIncrease: "ftpIncrease",
  cancel: "cancel"
} as const;

/**
 * The four FTP step deltas of the wide check, left to right around the value
 * (operator report 2026-12-20: −5 / −1 / +1 / +5 beside the value, so the
 * athlete can move fast or fine; the bounds `ftpMinW`/`ftpMaxW` arrive on the
 * `PreRideDto`).
 */
export const FTP_STEPS = [-5, -1, 1, 5] as const;

/** The visible glyph of one FTP step button: `−5`, `−1`, `+1`, `+5`. */
export function ftpStepGlyph(delta: number): string {
  const sign = delta < 0 ? t("components.stepper.glyphMinus") : t("components.stepper.glyphPlus");
  return `${sign}${Math.abs(delta)}`;
}

/** The accessible name of one FTP step button: `Decrease FTP by 5 W`. */
export function ftpStepLabel(delta: number): string {
  const verb = t(delta < 0 ? "components.stepper.decrease" : "components.stepper.increase");
  return `${verb} ${t("screens.preRideCheck.ftp")} by ${Math.abs(delta)} ${t("components.stepper.unit")}`;
}

const MISSING_KEYS: Readonly<Record<string, StringKey>> = {
  control: "screens.preRideCheck.missing.control",
  power: "screens.preRideCheck.missing.power",
  cadence: "screens.preRideCheck.missing.cadence",
  heartRate: "screens.preRideCheck.missing.heartRate"
};

const ROLE_KEYS: Readonly<Record<string, StringKey>> = {
  control: "screens.preRideCheck.deviceRole.control",
  power: "screens.preRideCheck.deviceRole.power",
  cadence: "screens.preRideCheck.deviceRole.cadence",
  heartRate: "screens.preRideCheck.deviceRole.heartRate",
  speed: "screens.preRideCheck.deviceRole.speed"
};

const STATE_KEYS: Readonly<Record<string, StringKey>> = {
  idle: "screens.preRideCheck.deviceState.idle",
  scanning: "screens.preRideCheck.deviceState.scanning",
  connecting: "screens.preRideCheck.deviceState.connecting",
  ready: "screens.preRideCheck.deviceState.ready",
  degraded: "screens.preRideCheck.deviceState.degraded",
  reconnecting: "screens.preRideCheck.deviceState.reconnecting",
  lost: "screens.preRideCheck.deviceState.lost",
  closed: "screens.preRideCheck.deviceState.closed"
};

/** The catalogue label of a DEV-04 role word; an unknown word prints as-is. */
export function deviceRoleLabel(role: string): string {
  const key = ROLE_KEYS[role];
  return key === undefined ? role : t(key);
}

/** The catalogue label of a DEV-05 state word; an unknown word prints as-is. */
export function deviceStateLabel(state: string): string {
  const key = STATE_KEYS[state];
  return key === undefined ? state : t(key);
}

/**
 * The tone of a device line: a ready device is the master's success state, a
 * lost or closed one is danger, any other not-ready state (idle, scanning,
 * connecting, degraded, reconnecting) is the warning mark — the same rule the
 * home status line applies, with the word always travelling beside the colour
 * (style-guide §20 rule 3).
 */
export function deviceTone(device: DeviceLineDto): DeviceTone {
  if (device.ready) return "success";
  if (device.state === "lost" || device.state === "closed") return "danger";
  return "warning";
}

/** The §8.6 sentence of a missing metric; an unknown word prints as-is. */
export function missingMetricLabel(metric: string): string {
  const key = MISSING_KEYS[metric];
  return key === undefined ? metric : t(key);
}

/**
 * The FTP value row's label: `FTP`, or `FTP · defaults to 200 W` while the
 * FTP in force is the 200 W default (WKT-16 — the label states the default
 * wherever a `% FTP` target is shown). The wide FTP stepper reuses it as its
 * label.
 */
export function ftpRowLabel(dto: Pick<PreRideDto, "ftpIsDefault" | "ftpW">): string {
  const label = t("screens.preRideCheck.ftp");
  if (!dto.ftpIsDefault) return label;
  return `${label} · ${t("screens.preRideCheck.defaultsTo")} ${formatWatts(dto.ftpW)}`;
}

/** The bounds line of the wide FTP control (`150 – 300 W`). */
export function rangeLine(min: number, max: number, unit: string): string {
  return `${min} – ${max} ${unit}`;
}

/** The effective FTP line of the wide check (WKT-19: the recomputed value). */
export function effectiveFtpLine(dto: Pick<PreRideDto, "effectiveFtpW">): string {
  return `${t("screens.preRideCheck.effectiveFtp")} ${formatWatts(dto.effectiveFtpW)}`;
}

/**
 * The wide LaptopShell header subtitle (L02: `4 sensors ready · ERG`): the
 * ready device count and the control mode in force, both from the DTO.
 */
export function preRideSubtitle(
  dto: Pick<PreRideDto, "devices">,
  mode: ControlMode
): string {
  const ready = dto.devices.filter((device) => device.ready).length;
  const word =
    ready === 1
      ? t("screens.preRideCheck.sensorReadyOne")
      : t("screens.preRideCheck.sensorReadyOther");
  const modeLabel =
    mode === "sim" ? t("components.segmentedControl.sim") : t("components.segmentedControl.erg");
  return `${ready} ${word} · ${modeLabel}`;
}

/** One cell of the plan summary block. */
export interface SummaryCell {
  readonly key: "duration" | "blocks" | "work" | "repeats";
  readonly label: string;
  readonly value: string;
}

/**
 * The plan summary cells beside the workout name: the derived duration
 * (WKT-07), the block count, the work in kJ (no load figure, Q18 = a) and,
 * only when the plan has a repeat group, its repeat count.
 */
export function summaryCells(dto: PreRideDto): SummaryCell[] {
  const cells: SummaryCell[] = [
    {
      key: "duration",
      label: t("screens.preRideCheck.plan.duration"),
      value: formatDuration(dto.plan.totalDurationS * 1000)
    },
    {
      key: "blocks",
      label: t("screens.preRideCheck.plan.blocks"),
      value: String(dto.plan.blocks.length)
    },
    {
      key: "work",
      label: t("screens.preRideCheck.plan.work"),
      value: formatKj(dto.plan.totalWorkKj)
    }
  ];
  const repeat = dto.repeat;
  if (repeat !== null && repeat !== undefined) {
    cells.push({
      key: "repeats",
      label: t("screens.preRideCheck.plan.repeats"),
      value: String(repeat.count)
    });
  }
  return cells;
}

interface PreRideParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  plan: HTMLElement;
  planName: HTMLHeadingElement;
  stats: HTMLUListElement;
  values: HTMLDivElement;
  ftpRow: PrefRow;
  mode: HTMLElement;
  control: SegmentedControl;
  devices: HTMLElement;
  deviceList: HTMLUListElement;
  missing: HTMLDivElement;
  footer: HTMLDivElement;
  go: ButtonPrimary;
  errorView: EmptyState;
}

interface FtpStepButton {
  readonly delta: number;
  readonly button: HTMLButtonElement;
}

interface WideParts {
  layout: HTMLDivElement;
  grid: HTMLDivElement;
  check: HTMLElement;
  side: HTMLDivElement;
  ftpControl: HTMLDivElement;
  ftpLabel: HTMLParagraphElement;
  ftpControls: HTMLDivElement;
  ftpValueSlot: HTMLSpanElement;
  ftpValue: HTMLSpanElement;
  ftpUnit: HTMLSpanElement;
  ftpButtons: FtpStepButton[];
  ftpBounds: HTMLParagraphElement;
  effective: HTMLParagraphElement;
  saveError: HTMLParagraphElement;
  actions: HTMLDivElement;
}

function clampValue(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export class ScreenPreRideCheck extends SbElement {
  static observedAttributes = ["wide"];
  static override booleanAttributes = ["wide"];

  #dto: PreRideDto | null = null;
  #error: ErrorDto | null = null;
  #modeOverride: ControlMode | null = null;
  #parts: PreRideParts | null = null;
  #wide = false;
  #appliedWide: boolean | null = null;
  #wideParts: WideParts | null = null;
  #pendingFtp: number | null = null;
  #saveToken = 0;
  #saveError: ErrorDto | null = null;

  /** Called when the error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

  /**
   * Report the wide shell header copy (title, subtitle) when the DTO is on
   * screen (set by mount from ScreenContext.setHeader; null in compact).
   */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  /** True when the screen draws its wide L02 composition (UI-19). */
  get wide(): boolean {
    return this.#wide;
  }

  set wide(value: boolean) {
    const next = Boolean(value);
    if (next === this.#wide) return;
    this.#wide = next;
    this.reflectBoolean("wide", next);
    this.requestRender();
  }

  /** The PreRideDto the screen renders, or null while the read is in flight. */
  get dto(): PreRideDto | null {
    return this.#dto;
  }

  set dto(value: PreRideDto | null) {
    this.#dto = value;
    if (value !== null) this.#error = null;
    this.#modeOverride = null;
    // A fresh read supersedes any pending edit and its in-flight save.
    this.#saveToken += 1;
    this.#pendingFtp = null;
    this.#saveError = null;
    this.requestRender();
  }

  /** The failed pre-ride read, or null. */
  get error(): ErrorDto | null {
    return this.#error;
  }

  set error(value: ErrorDto | null) {
    this.#error = value;
    this.requestRender();
  }

  /** The failed settings save of the wide steppers, or null. */
  get saveError(): ErrorDto | null {
    return this.#saveError;
  }

  /** The unconfirmed FTP value shown while a save is in flight, or null. */
  get pendingFtp(): number | null {
    return this.#pendingFtp;
  }

  /**
   * The control mode in force: the one-tap override of this visit, else the
   * mode the DTO carries (WKT-17: the mode a workout started in, carried
   * visibly on the pre-start screen).
   */
  get controlMode(): ControlMode {
    if (this.#modeOverride !== null) return this.#modeOverride;
    return normaliseMode(this.#dto?.controlMode);
  }

  /**
   * Discard the pending edit of the wide FTP control without writing anything
   * to the store (WKT-16: only an explicit cancel before confirmation discards
   * the edit; the stored value stays untouched). A save already in flight is
   * ignored when it answers.
   */
  cancelEdits(): void {
    const changed = this.#pendingFtp !== null || this.#saveError !== null;
    this.#saveToken += 1;
    this.#pendingFtp = null;
    this.#saveError = null;
    if (changed) this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-screen-pre-ride-check");
    this.setAttribute("data-layout", this.#wide ? "wide" : "compact");
    const parts = this.ensureParts();
    this.applyLayout(parts);

    if (this.#error !== null) {
      parts.body.hidden = true;
      parts.footer.hidden = true;
      if (this.#wide) this.ensureWideParts().layout.hidden = true;
      parts.errorView.hidden = false;
      parts.errorView.applyProps({
        title: t("app.error.title"),
        body: `${t("app.error.body")} (${this.#error.message})`,
        actionLabel: t("app.error.retry"),
        actionName: PRE_RIDE_ACTIONS.retry
      });
      return;
    }

    parts.errorView.hidden = true;
    const dto = this.#dto;
    if (dto === null) {
      parts.body.hidden = true;
      parts.footer.hidden = true;
      if (this.#wide) this.ensureWideParts().layout.hidden = true;
      return;
    }
    if (this.#wide) {
      parts.body.hidden = true;
      parts.footer.hidden = false;
      this.ensureWideParts().layout.hidden = false;
    } else {
      parts.body.hidden = false;
      parts.footer.hidden = false;
    }
    this.renderDto(parts, dto);
  }

  private renderDto(parts: PreRideParts, dto: PreRideDto): void {
    parts.planName.textContent = dto.name;
    parts.stats.replaceChildren(...summaryCells(dto).map((cell) => this.createStat(cell)));

    parts.ftpRow.applyProps({
      label: ftpRowLabel(dto),
      value: formatWatts(dto.ftpW)
    });

    parts.control.applyProps({ mode: this.controlMode, action: PRE_RIDE_ACTIONS.mode });

    parts.deviceList.replaceChildren(
      ...dto.devices.map((device) => this.createDeviceLine(device))
    );
    parts.missing.replaceChildren(
      ...dto.missingMetrics.map((metric) => this.createMissingLine(metric))
    );
    parts.missing.hidden = dto.missingMetrics.length === 0;

    if (this.#wide) this.renderWide(dto);
  }

  /** Fill the wide L02 FTP control, the effective FTP line and the shell header. */
  private renderWide(dto: PreRideDto): void {
    const wide = this.ensureWideParts();
    const wattUnit = t("components.stepper.unit");
    const current = this.#pendingFtp ?? dto.ftpW;

    wide.ftpLabel.textContent = ftpRowLabel(dto);
    wide.ftpValue.textContent = String(current);
    wide.ftpUnit.textContent = wattUnit;
    wide.ftpBounds.textContent = rangeLine(dto.ftpMinW, dto.ftpMaxW, wattUnit);
    for (const step of wide.ftpButtons) {
      // Each button is disabled once its delta cannot move the value any more
      // (the 150 W / 300 W bounds of the DTO — WKT-08: nothing emitted there).
      step.button.disabled = clampValue(current + step.delta, dto.ftpMinW, dto.ftpMaxW) === current;
    }

    wide.effective.textContent = effectiveFtpLine(dto);

    wide.saveError.hidden = this.#saveError === null;
    wide.saveError.textContent =
      this.#saveError === null
        ? ""
        : `${t("screens.preRideCheck.saveFailed")} (${this.#saveError.message})`;

    this.setHeader?.(t("screens.preRideCheck.title"), preRideSubtitle(dto, this.controlMode));
  }

  private createStat(cell: SummaryCell): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-pre-ride-check__stat";
    item.setAttribute("data-stat", cell.key);

    const label = document.createElement("span");
    label.className = "sb-screen-pre-ride-check__stat-label";
    label.textContent = cell.label;

    const value = document.createElement("span");
    value.className = "sb-screen-pre-ride-check__stat-value";
    value.textContent = cell.value;

    item.append(label, value);
    return item;
  }

  private createDeviceLine(device: DeviceLineDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-pre-ride-check__device";
    item.setAttribute("data-role", device.role);
    item.setAttribute("data-state", device.state);
    item.setAttribute("data-ready", device.ready ? "true" : "false");

    const row = document.createElement("sb-device-row") as DeviceRow;
    row.applyProps({
      name: device.name,
      meta: deviceRoleLabel(device.role),
      state: deviceStateLabel(device.state),
      tone: deviceTone(device)
    });
    item.append(row);
    return item;
  }

  private createMissingLine(metric: string): HTMLParagraphElement {
    const line = document.createElement("p");
    line.className = "sb-screen-pre-ride-check__missing-line";
    line.setAttribute("data-metric", metric);

    const dot = document.createElement("span");
    dot.className = "sb-screen-pre-ride-check__missing-dot";
    dot.setAttribute("aria-hidden", "true");

    const text = document.createElement("span");
    text.className = "sb-screen-pre-ride-check__missing-text";
    text.textContent = missingMetricLabel(metric);

    line.append(dot, text);
    return line;
  }

  /** Put the compact body or the wide L02 columns under the host. */
  private applyLayout(parts: PreRideParts): void {
    if (this.#appliedWide === this.#wide) return;
    if (this.#wide) {
      const wide = this.ensureWideParts();
      wide.check.append(
        wide.ftpControl,
        wide.effective,
        wide.saveError,
        parts.mode
      );
      wide.side.append(parts.plan, parts.devices);
      wide.actions.append(parts.footer);
      wide.grid.append(wide.check, wide.side);
      wide.layout.append(wide.grid, wide.actions);
      this.replaceChildren(wide.layout, parts.errorView);
    } else {
      parts.body.replaceChildren(parts.plan, parts.values, parts.mode, parts.devices);
      this.replaceChildren(parts.header, parts.body, parts.footer, parts.errorView);
    }
    this.#appliedWide = this.#wide;
  }

  private ensureParts(): PreRideParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-pre-ride-check__header");
    header.applyProps({ title: t("screens.preRideCheck.title"), back: true });

    const body = document.createElement("div");
    body.className = "sb-screen-pre-ride-check__body";

    const plan = document.createElement("section");
    plan.className = "sb-screen-pre-ride-check__plan";

    const planName = document.createElement("h2");
    planName.className = "sb-screen-pre-ride-check__plan-name";

    const stats = document.createElement("ul");
    stats.className = "sb-screen-pre-ride-check__stats";

    plan.append(planName, stats);

    const values = document.createElement("div");
    values.className = "sb-screen-pre-ride-check__values";

    const ftpRow = document.createElement("sb-pref-row") as PrefRow;
    ftpRow.classList.add("sb-screen-pre-ride-check__ftp");

    values.append(ftpRow);

    const mode = document.createElement("section");
    mode.className = "sb-screen-pre-ride-check__mode";

    const modeLabel = document.createElement("sb-section-label") as SectionLabel;
    modeLabel.applyProps({ label: t("screens.preRideCheck.controlMode") });

    const control = document.createElement("sb-segmented-control") as SegmentedControl;
    control.classList.add("sb-screen-pre-ride-check__control");

    mode.append(modeLabel, control);

    const devices = document.createElement("section");
    devices.className = "sb-screen-pre-ride-check__devices";

    const devicesLabel = document.createElement("sb-section-label") as SectionLabel;
    devicesLabel.applyProps({ label: t("screens.preRideCheck.devicesLabel") });

    const deviceList = document.createElement("ul");
    deviceList.className = "sb-screen-pre-ride-check__device-list";

    const missing = document.createElement("div");
    missing.className = "sb-screen-pre-ride-check__missing";

    devices.append(devicesLabel, deviceList, missing);

    body.append(plan, values, mode, devices);

    const footer = document.createElement("div");
    footer.className = "sb-screen-pre-ride-check__footer";

    const go = document.createElement("sb-button-primary") as ButtonPrimary;
    go.applyProps({ label: t("screens.preRideCheck.go"), action: PRE_RIDE_ACTIONS.go });

    footer.append(go);

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-pre-ride-check__error");
    errorView.hidden = true;

    this.replaceChildren(header, body, footer, errorView);
    this.#parts = {
      header,
      body,
      plan,
      planName,
      stats,
      values,
      ftpRow,
      mode,
      control,
      devices,
      deviceList,
      missing,
      footer,
      go,
      errorView
    };
    return this.#parts;
  }

  /** Build the wide L02 columns once; applyLayout moves the shared blocks in. */
  private ensureWideParts(): WideParts {
    if (this.#wideParts !== null) return this.#wideParts;

    const layout = document.createElement("div");
    layout.className = "sb-screen-pre-ride-check__wide-layout";

    const grid = document.createElement("div");
    grid.className = "sb-screen-pre-ride-check__wide-grid";

    const check = document.createElement("section");
    check.className = "sb-screen-pre-ride-check__wide-check";

    const side = document.createElement("div");
    side.className = "sb-screen-pre-ride-check__wide-side";

    const ftpControl = document.createElement("div");
    ftpControl.className = "sb-screen-pre-ride-check__wide-ftp";

    const ftpLabel = document.createElement("p");
    ftpLabel.className = "sb-screen-pre-ride-check__ftp-label";

    const ftpControls = document.createElement("div");
    ftpControls.className = "sb-screen-pre-ride-check__ftp-controls";

    const ftpValueSlot = document.createElement("span");
    ftpValueSlot.className = "sb-screen-pre-ride-check__ftp-value-slot";

    const ftpValue = document.createElement("span");
    ftpValue.className = "sb-screen-pre-ride-check__ftp-value";

    const ftpUnit = document.createElement("span");
    ftpUnit.className = "sb-screen-pre-ride-check__ftp-unit";

    ftpValueSlot.append(ftpValue, ftpUnit);

    const ftpButtons: FtpStepButton[] = FTP_STEPS.map((delta) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "sb-screen-pre-ride-check__ftp-step";
      button.setAttribute("data-ftp-delta", String(delta));
      button.setAttribute("aria-label", ftpStepLabel(delta));
      button.textContent = ftpStepGlyph(delta);
      return { delta, button };
    });
    ftpControls.append(
      ...ftpButtons.filter((step) => step.delta < 0).map((step) => step.button),
      ftpValueSlot,
      ...ftpButtons.filter((step) => step.delta > 0).map((step) => step.button)
    );
    ftpControls.addEventListener("click", this.onFtpStep);

    const ftpBounds = document.createElement("p");
    ftpBounds.className = "sb-screen-pre-ride-check__ftp-bounds";

    ftpControl.append(ftpLabel, ftpControls, ftpBounds);

    const effective = document.createElement("p");
    effective.className = "sb-screen-pre-ride-check__effective-ftp";

    const saveError = document.createElement("p");
    saveError.className = "sb-screen-pre-ride-check__save-error";
    saveError.setAttribute("role", "alert");
    saveError.hidden = true;

    const actions = document.createElement("div");
    actions.className = "sb-screen-pre-ride-check__wide-actions";

    this.#wideParts = {
      layout,
      grid,
      check,
      side,
      ftpControl,
      ftpLabel,
      ftpControls,
      ftpValueSlot,
      ftpValue,
      ftpUnit,
      ftpButtons,
      ftpBounds,
      effective,
      saveError,
      actions
    };
    return this.#wideParts;
  }

  /**
   * A press on one of the four FTP step buttons emits the screen's own
   * `sb-action` (`ftpDecrease` / `ftpIncrease` with the button's `delta`), so
   * the one `onAction` handler answers both directions. A disabled button
   * emits nothing (the bounds of the DTO, WKT-08).
   */
  private readonly onFtpStep = (event: Event): void => {
    const button = (event.target as Element).closest<HTMLButtonElement>(
      "button[data-ftp-delta]"
    );
    if (button === null || button.disabled) return;
    const delta = Number(button.getAttribute("data-ftp-delta"));
    if (!Number.isFinite(delta)) return;
    const name = delta < 0 ? PRE_RIDE_ACTIONS.ftpDecrease : PRE_RIDE_ACTIONS.ftpIncrease;
    button.dispatchEvent(new CustomEvent("sb-action", { detail: { name, delta }, bubbles: true }));
  };

  /**
   * Send one settings patch and re-render from the answer. The latest request
   * wins (a fast double press sends two patches; only the newest answer lands).
   */
  private savePatch(patch: SaveSettingsDto): void {
    const token = ++this.#saveToken;
    saveSettings(patch).then(
      (dto) => {
        if (token !== this.#saveToken) return;
        this.#dto = dto;
        this.#error = null;
        this.#pendingFtp = null;
        this.#saveError = null;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#saveToken) return;
        // The edit did not persist: fall back to the stored value on screen.
        this.#pendingFtp = null;
        this.#saveError = toErrorDto(error);
        this.requestRender();
      }
    );
  }

  private changeFtp(delta: number): void {
    const dto = this.#dto;
    if (dto === null || !this.#wide) return;
    const current = this.#pendingFtp ?? dto.ftpW;
    const next = clampValue(current + delta, dto.ftpMinW, dto.ftpMaxW);
    if (next === current) return;
    this.#pendingFtp = next;
    this.#saveError = null;
    this.requestRender();
    this.savePatch({ ftpW: next });
  }

  private readonly onAction = (event: Event): void => {
    // Our own re-emit (the route-carrying go action, the mode change) bubbles
    // back to the host; ignore it so the screen never answers itself.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;
    const delta = (detail as { delta?: unknown }).delta;

    switch (name) {
      case PRE_RIDE_ACTIONS.mode: {
        const requested = (detail as { mode?: unknown }).mode;
        if (requested !== "erg" && requested !== "sim") break;
        const next: ControlMode = requested;
        this.#modeOverride = next;
        this.requestRender();
        // The change is announced without a route: the toggle never navigates.
        this.emit("sb-action", { name: PRE_RIDE_ACTIONS.mode, mode: next, controlMode: next });
        break;
      }
      case PRE_RIDE_ACTIONS.ftpDecrease:
      case PRE_RIDE_ACTIONS.ftpIncrease: {
        if (typeof delta !== "number" || !Number.isFinite(delta)) break;
        this.changeFtp(delta);
        break;
      }
      case PRE_RIDE_ACTIONS.cancel:
        this.cancelEdits();
        break;
      case PRE_RIDE_ACTIONS.go: {
        const dto = this.#dto;
        if (dto === null) break;
        // Tap 3 (PLT-15): one tap emits one routed go action carrying the
        // workout and the control mode in force.
        this.emit("sb-action", {
          name: PRE_RIDE_ACTIONS.go,
          route: "workout",
          workoutId: dto.workoutId,
          controlMode: this.controlMode
        });
        break;
      }
      case PRE_RIDE_ACTIONS.retry:
        this.retry?.();
        break;
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  };
}

if (!customElements.get("sb-screen-pre-ride-check")) {
  customElements.define("sb-screen-pre-ride-check", ScreenPreRideCheck);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenPreRideCheck | null = null;

function load(screen: ScreenPreRideCheck): void {
  preRideCheck().then(
    (dto) => {
      if (active === screen) screen.dto = dto;
    },
    (error: unknown) => {
      if (active === screen) screen.error = toErrorDto(error);
    }
  );
}

/** Render the pre-ride check into the shell's screen host and fetch its read. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-pre-ride-check") as ScreenPreRideCheck;
  screen.className = "sb-screen sb-screen-pre-ride-check";
  screen.setAttribute("data-route", ctx.route);
  screen.retry = () => load(screen);
  screen.setHeader = ctx.setHeader ?? null;
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
  load(screen);
}

/** Accept a PreRideDto the shell or a test delivers (the read is the screen's own). */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as PreRideDto;
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  active.retry = null;
  active.setHeader = null;
  active.cancelEdits();
  active.remove();
  active = null;
}
