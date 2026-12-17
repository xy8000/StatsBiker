// <sb-screen-pre-ride-check> — 03 Pre-ride check (plan §3 order 14, UI-10;
// PLT-15 tap 3 "GO", WKT-16, WKT-17, WKT-19, WKT-07, DEV-05, DEV-11, NFR-31).
//
// What the screen renders from the pre-ride read (`pre_ride_check`):
//   - the contract ScreenHeaderPhone (`Ready to ride` + back — the shell's
//     route table follows `back` to `choose`); no action slot, no Settings link;
//   - the plan summary: the workout name, and the duration with the WKT-07
//     wording `Duration · from the repeat count`, the block count, the work in
//     kJ (no load figure — Q18 = a) and, when the plan has a repeat group, its
//     repeat count;
//   - the read-only value rows (`PrefRow`): `FTP` — with the `defaults to
//     200 W` label while `ftpIsDefault` (WKT-16) — and `SCALE`, the stored
//     start scale with the effective FTP (WKT-19). There is NO `MAX HR` row in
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
  toErrorDto,
  type DeviceLineDto,
  type ErrorDto,
  type PreRideDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { formatDuration, formatKj, formatPercent, formatWatts } from "../lib/format";
import type { ScreenContext } from "./screen";

/** The sb-action names the pre-ride screen handles (and the shell may observe). */
export const PRE_RIDE_ACTIONS = {
  go: "go",
  mode: "mode",
  retry: "retry"
} as const;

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
 * wherever a `% FTP` target is shown).
 */
export function ftpRowLabel(dto: Pick<PreRideDto, "ftpIsDefault" | "ftpW">): string {
  const label = t("screens.preRideCheck.ftp");
  if (!dto.ftpIsDefault) return label;
  return `${label} · ${t("screens.preRideCheck.defaultsTo")} ${formatWatts(dto.ftpW)}`;
}

/** The SCALE value row's value: the stored start scale and the effective FTP (WKT-19). */
export function scaleRowValue(
  dto: Pick<PreRideDto, "startScalePercent" | "effectiveFtpW">
): string {
  return `${formatPercent(dto.startScalePercent)} · ${t("screens.preRideCheck.effectiveFtp")} ${formatWatts(dto.effectiveFtpW)}`;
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
  scaleRow: PrefRow;
  mode: HTMLElement;
  control: SegmentedControl;
  devices: HTMLElement;
  deviceList: HTMLUListElement;
  missing: HTMLDivElement;
  footer: HTMLDivElement;
  go: ButtonPrimary;
  errorView: EmptyState;
}

export class ScreenPreRideCheck extends SbElement {
  #dto: PreRideDto | null = null;
  #error: ErrorDto | null = null;
  #modeOverride: ControlMode | null = null;
  #parts: PreRideParts | null = null;

  /** Called when the error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  /** The PreRideDto the screen renders, or null while the read is in flight. */
  get dto(): PreRideDto | null {
    return this.#dto;
  }

  set dto(value: PreRideDto | null) {
    this.#dto = value;
    if (value !== null) this.#error = null;
    this.#modeOverride = null;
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

  /**
   * The control mode in force: the one-tap override of this visit, else the
   * mode the DTO carries (WKT-17: the mode a workout started in, carried
   * visibly on the pre-start screen).
   */
  get controlMode(): ControlMode {
    if (this.#modeOverride !== null) return this.#modeOverride;
    return normaliseMode(this.#dto?.controlMode);
  }

  protected render(): void {
    this.classList.add("sb-screen-pre-ride-check");
    const parts = this.ensureParts();

    if (this.#error !== null) {
      parts.body.hidden = true;
      parts.footer.hidden = true;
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
      return;
    }
    parts.body.hidden = false;
    parts.footer.hidden = false;
    this.renderDto(parts, dto);
  }

  private renderDto(parts: PreRideParts, dto: PreRideDto): void {
    parts.planName.textContent = dto.name;
    parts.stats.replaceChildren(...summaryCells(dto).map((cell) => this.createStat(cell)));

    parts.ftpRow.applyProps({
      label: ftpRowLabel(dto),
      value: formatWatts(dto.ftpW)
    });
    parts.scaleRow.applyProps({
      label: t("screens.preRideCheck.scale"),
      value: scaleRowValue(dto)
    });

    parts.control.applyProps({ mode: this.controlMode, action: PRE_RIDE_ACTIONS.mode });

    parts.deviceList.replaceChildren(
      ...dto.devices.map((device) => this.createDeviceLine(device))
    );
    parts.missing.replaceChildren(
      ...dto.missingMetrics.map((metric) => this.createMissingLine(metric))
    );
    parts.missing.hidden = dto.missingMetrics.length === 0;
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

    const scaleRow = document.createElement("sb-pref-row") as PrefRow;
    scaleRow.classList.add("sb-screen-pre-ride-check__scale");

    values.append(ftpRow, scaleRow);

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
      scaleRow,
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

  private readonly onAction = (event: Event): void => {
    // Our own re-emit (the route-carrying go action, the mode change) bubbles
    // back to the host; ignore it so the screen never answers itself.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;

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
  active.remove();
  active = null;
}
