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
// Unfinished ride (issue 462 finding 11): the screen reads `home_state` on mount
// (`fetchUnfinishedRideId`, tolerant). While an unfinished ride waits, the
// shared `<sb-unfinished-ride-offer>` stands in for the plan, mode, devices
// and GO (both compositions): the footer is hidden, GO is disabled and no
// `go` / `mode` / FTP action is emitted — Resume and Start fresh are the only
// answers until it is resolved. The core's `go` refusal stays the backstop.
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
//     the MODE block; neither the bounds line nor an effective-FTP line is
//     drawn (operator decision 2026-12-20: the internal 150–400 W range stays
//     invisible, and the effective FTP line is dropped); there is NO SCALE
//     control (every new ride starts at 100 %, operator rule 2026-12-20) and
//     no `MAX HR` row in v0.1 (Q19 = a);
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
// from `preRideCheck()` and re-reads it while mounted (issue 714); `update(dto)`
// accepts a PreRideDto the shell or a test delivers; `unmount()` drops the
// element and ignores a late answer. The screen never computes a domain figure
// (ADR-0006) — it formats the DTO and composes contract components only.

import "./PreRideCheck.css";
import "../lib/compactFooterBar.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { DeviceRow } from "../components/DeviceRow";
import { EmptyState } from "../components/EmptyState";
import { FtpStepper } from "../lib/ftpStepper";
import { PrefRow } from "../components/PrefRow";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { SegmentedControl, normaliseMode, type ControlMode } from "../components/SegmentedControl";
import { t, type StringKey } from "../copy/strings";
import {
  clusterState,
  preRideCheck,
  saveSettings,
  toErrorDto,
  type ClusterStateDto,
  type DeviceLineDto,
  type ErrorDto,
  type PreRideDto,
  type SaveSettingsDto
} from "../ipc";
import {
  SbElement,
  reconcileKeyedChildren,
  removeAttributeIfPresent,
  setAttributeIfChanged,
  setHiddenIfChanged,
  setTextIfChanged,
  type BoolProps,
  type TextProps
} from "../lib/element";
import { createMountedRefresh, type MountedRefresh } from "../lib/mountedRefresh";
import { contentionNote, deviceLimitNote } from "../lib/contention";
import {
  deviceRoleLabel,
  deviceStateBusy,
  deviceStateLabel,
  deviceTone
} from "../lib/deviceStatus";
import { formatDuration, formatKj, formatWatts } from "../lib/format";
import { clusterHeadWords, clusterStatusMark, clusterStatusTone, CLUSTER_POLL_MS } from "./Cluster";
import { createSpinner } from "../lib/spinner";
import {
  fetchUnfinishedRideId,
  SbUnfinishedRideOffer,
  UNFINISHED_OFFER_ACTIONS
} from "../lib/unfinishedRideOffer";
import type { ScreenContext } from "./screen";

/** The sb-action names the pre-ride screen handles (and the shell may observe). */
export const PRE_RIDE_ACTIONS = {
  go: "go",
  mode: "mode",
  retry: "retry",
  ftpDecrease: "ftpDecrease",
  ftpIncrease: "ftpIncrease",
  cancel: "cancel",
  // The §8.6 3 + 1 entry (UI-33): a missing-metric line opens the Pair device
  // surface as a routed action; the shell remembers `preRide` as the pair
  // origin and the pair surface returns here after a successful pair, where
  // this screen re-reads `pre_ride_check` on mount.
  openPair: "openPair"
} as const;

/**
 * The four FTP step deltas of the wide check, left to right around the value
 * (operator report 2026-12-20: −5 / −1 / +1 / +5 beside the value, so the
 * athlete can move fast or fine; the bounds `ftpMinW`/`ftpMaxW` arrive on the
 * `PreRideDto`). Re-exported from the shared stepper used by the Settings FTP
 * dialog too (`ui/src/lib/ftpStepper.ts`).
 */
export { FTP_STEPS, ftpStepGlyph, ftpStepLabel } from "../lib/ftpStepper";

const MISSING_KEYS: Readonly<Record<string, StringKey>> = {
  control: "screens.preRideCheck.missing.control",
  power: "screens.preRideCheck.missing.power",
  cadence: "screens.preRideCheck.missing.cadence",
  heartRate: "screens.preRideCheck.missing.heartRate"
};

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
  cluster: HTMLElement;
  clusterMark: HTMLSpanElement;
  clusterDot: HTMLSpanElement;
  clusterSpinner: HTMLSpanElement;
  clusterWord: HTMLSpanElement;
  clusterSepA: HTMLSpanElement;
  clusterRole: HTMLSpanElement;
  clusterSepB: HTMLSpanElement;
  clusterChip: HTMLSpanElement;
  clusterCaption: HTMLSpanElement;
  plan: HTMLElement;
  planName: HTMLHeadingElement;
  stats: HTMLUListElement;
  values: HTMLDivElement;
  ftpRow: PrefRow;
  mode: HTMLElement;
  control: SegmentedControl;
  devices: HTMLElement;
  contention: HTMLParagraphElement;
  deviceList: HTMLUListElement;
  missing: HTMLDivElement;
  footer: HTMLDivElement;
  go: ButtonPrimary;
  offer: SbUnfinishedRideOffer;
  errorView: EmptyState;
}

interface WideParts {
  layout: HTMLDivElement;
  grid: HTMLDivElement;
  check: HTMLElement;
  side: HTMLDivElement;
  ftpStepper: FtpStepper;
  saveError: HTMLParagraphElement;
}

function clampValue(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export class ScreenPreRideCheck extends SbElement {
  static readonly observedAttributes = ["wide"];
  static override readonly booleanAttributes = ["wide"];

  static override readonly textProps: TextProps = {
    /**
     * The unfinished ride waiting in the core, or null (issue 462 finding 11). While
     * set, the offer stands in for the plan, the mode control, the devices and
     * GO; nothing starts a ride.
     */
    unfinishedRideId: { nullable: true }
  };

  static override readonly boolProps: BoolProps = {
    wide: false
  };

  declare unfinishedRideId: string | null;
  declare wide: boolean;

  #dto: PreRideDto | null = null;
  #error: ErrorDto | null = null;
  #modeOverride: ControlMode | null = null;
  #parts: PreRideParts | null = null;
  #appliedWide: boolean | null = null;
  #appliedBlocked: boolean | null = null;
  #wideParts: WideParts | null = null;
  #pendingFtp: number | null = null;
  #pendingDto: PreRideDto | null = null;
  #saveToken = 0;
  #saveError: ErrorDto | null = null;
  #cluster: ClusterStateDto | null = null;

  /** Called when the error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

  /**
   * Report the wide shell header copy (title, subtitle) when the DTO is on
   * screen (set by mount from ScreenContext.setHeader; null in compact).
   */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  /**
   * The wide shell footer writer (mount passes ScreenContext.setFooterAction):
   * the one `GO` primary of the wide composition sits in the LaptopShell
   * footer bar (ISSUE-271). An empty label hides the bar while the read is in
   * flight or failed — the same semantics the compact footer's `hidden` had.
   */
  public setFooterAction:
    | ((label: string, actionName: string, disabled?: boolean) => void)
    | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
    this.addEventListener("click", this.onClick);
  }

  /** True when the screen draws its wide L02 composition (UI-19). */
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
    this.#pendingDto = null;
    this.#saveError = null;
    this.requestRender();
  }

  /**
   * Apply a changed polled `pre_ride_check` (issue 714) without a remount: the
   * FTP label/value, the plan and the carried control mode repaint on the same
   * screen. A local control-mode override and a pending FTP edit stay; the
   * polled DTO waits until the pending edit is settled (WKT-16).
   */
  applyRefreshed(value: PreRideDto): void {
    if (this.#pendingFtp !== null) {
      this.#pendingDto = value;
      return;
    }
    this.#pendingDto = null;
    this.#dto = value;
    this.#error = null;
    this.renderKeepingFocus();
  }

  /** Apply a polled DTO that waited for a pending FTP edit to settle. */
  private flushPendingRefresh(): void {
    const pending = this.#pendingDto;
    if (pending === null) return;
    this.#pendingDto = null;
    this.#dto = pending;
    this.#error = null;
    this.renderKeepingFocus();
  }

  /** Queue one render and keep the focused control across the repaint. */
  private renderKeepingFocus(): void {
    const focused = document.activeElement as Element;
    this.requestRender();
    if (this.contains(focused)) queueMicrotask(() => (focused as HTMLElement).focus());
  }

  /** The latest `cluster_state` answer, or null (issue 696). */
  get cluster(): ClusterStateDto | null {
    return this.#cluster;
  }

  set cluster(value: ClusterStateDto | null) {
    this.#cluster = value;
    // The 1 Hz answer repaints the cluster line only — never the plan/device
    // DOM or the FTP stepper (NFR-53 node identity).
    this.applyCluster();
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
    this.flushPendingRefresh();
  }

  protected render(): void {
    this.classList.add("sb-screen-pre-ride-check");
    this.dataset.layout = this.wide ? "wide" : "compact";
    const parts = this.ensureParts();
    this.applyLayout(parts);
    this.renderCluster(parts);

    const blocked = this.unfinishedRideId !== null;
    parts.offer.rideId = this.unfinishedRideId ?? "";

    if (this.#error !== null) {
      parts.body.hidden = true;
      parts.footer.hidden = true;
      if (this.wide) this.ensureWideParts().layout.hidden = true;
      this.renderFooter(false);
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
    if (blocked || dto === null) {
      // An unfinished ride waiting (issue 462 finding 11): the offer is the only
      // content; GO stays out of reach (footer hidden, button disabled) and
      // no plan, mode or FTP control is drawn.
      parts.body.hidden = true;
      parts.footer.hidden = true;
      parts.go.disabled = blocked;
      if (this.wide) {
        this.ensureWideParts().layout.hidden = true;
        this.setHeader?.(t("screens.preRideCheck.title"), "");
      }
      this.renderFooter(false);
      return;
    }
    parts.go.disabled = false;
    if (this.wide) {
      parts.body.hidden = true;
      parts.footer.hidden = false;
      this.ensureWideParts().layout.hidden = false;
    } else {
      parts.body.hidden = false;
      parts.footer.hidden = false;
    }
    this.renderFooter(true);
    this.renderDto(parts, dto);
  }

  /**
   * The one `GO` primary (ISSUE-271). Wide: it lives in the LaptopShell footer
   * bar, written whenever the screen renders and hidden (empty label) while no
   * plan is on screen. Compact/medium keeps its own `__footer` bar, so the
   * shell writer only gets the empty label there.
   */
  private renderFooter(visible: boolean): void {
    if (!this.wide || !visible) {
      this.setFooterAction?.("", "", false);
      return;
    }
    this.setFooterAction?.(t("screens.preRideCheck.go"), PRE_RIDE_ACTIONS.go, false);
  }

  private renderDto(parts: PreRideParts, dto: PreRideDto): void {
    parts.planName.textContent = dto.name;
    parts.stats.replaceChildren(...summaryCells(dto).map((cell) => this.createStat(cell)));

    parts.ftpRow.applyProps({
      label: ftpRowLabel(dto),
      value: formatWatts(dto.ftpW)
    });

    parts.control.applyProps({ mode: this.controlMode, action: PRE_RIDE_ACTIONS.mode });

    // issue 553: the contention suspicion is one page-level hint in the
    // devices block, never repeated under every device line.
    const contention = contentionNote(dto.devices);
    parts.contention.hidden = contention === null;
    parts.contention.textContent = contention?.label ?? "";
    parts.contention.dataset.contention = contention?.word ?? "";

    // Keyed reconcile: an unchanged device row (and its busy ring) keeps its
    // node across a poll that changed another field (issue 731).
    const seenRoles = new Map<string, number>();
    reconcileKeyedChildren(
      parts.deviceList,
      dto.devices.map((device) => {
        const occurrence = seenRoles.get(device.role) ?? 0;
        seenRoles.set(device.role, occurrence + 1);
        return {
          key: occurrence === 0 ? device.role : `${device.role}#${occurrence}`,
          signature: `${device.role}|${device.name}|${device.state}|${
            device.ready ? 1 : 0
          }|${deviceTone(device)}`,
          build: () => this.createDeviceLine(device)
        };
      })
    );
    parts.missing.replaceChildren(
      ...dto.missingMetrics.map((metric) => this.createMissingLine(metric))
    );
    parts.missing.hidden = dto.missingMetrics.length === 0;

    if (this.wide) this.renderWide(dto);
  }

  /** Draw the stored cluster answer into the one cluster line (issue 696). */
  private applyCluster(): void {
    if (this.#parts === null) return;
    this.renderCluster(this.#parts);
  }

  /**
   * The one-line cluster state of the check (issue 696), now the CLUSTER
   * section below the devices (issue 736): the Cluster screen head's own
   * words (word · role · quorum chip, `no session` caption) with a tone mark
   * in front of the untoned word. The colour tone is the head's own mapping
   * (`clusterStatusTone`) so the two surfaces cannot drift.
   */
  private renderCluster(parts: PreRideParts): void {
    const words = clusterHeadWords(this.#cluster);
    const visible = words.status !== "";
    setHiddenIfChanged(parts.cluster, !visible);
    if (!visible) {
      removeAttributeIfPresent(parts.cluster, "data-status");
      removeAttributeIfPresent(parts.cluster, "data-tone");
      setHiddenIfChanged(parts.clusterMark, true);
      setHiddenIfChanged(parts.clusterDot, true);
      setHiddenIfChanged(parts.clusterSpinner, true);
      setTextIfChanged(parts.clusterWord, "");
      setHiddenIfChanged(parts.clusterSepA, true);
      setTextIfChanged(parts.clusterSepA, "");
      setHiddenIfChanged(parts.clusterRole, true);
      setTextIfChanged(parts.clusterRole, "");
      setHiddenIfChanged(parts.clusterSepB, true);
      setTextIfChanged(parts.clusterSepB, "");
      setHiddenIfChanged(parts.clusterChip, true);
      setTextIfChanged(parts.clusterChip, "");
      removeAttributeIfPresent(parts.clusterChip, "data-held");
      setHiddenIfChanged(parts.clusterCaption, true);
      setTextIfChanged(parts.clusterCaption, "");
      return;
    }
    const join = t("screens.cluster.words.join");
    const hasRole = words.role !== "";
    const hasChip = words.chip !== "";
    const mark = clusterStatusMark(words.status);
    setAttributeIfChanged(parts.cluster, "data-status", words.status);
    setAttributeIfChanged(parts.cluster, "data-tone", clusterStatusTone(words.status));
    setHiddenIfChanged(parts.clusterMark, false);
    setHiddenIfChanged(parts.clusterDot, mark !== "dot");
    setHiddenIfChanged(parts.clusterSpinner, mark === "dot");
    setTextIfChanged(parts.clusterWord, words.word);
    setHiddenIfChanged(parts.clusterSepA, !hasRole);
    setTextIfChanged(parts.clusterSepA, hasRole ? join : "");
    setHiddenIfChanged(parts.clusterRole, !hasRole);
    setTextIfChanged(parts.clusterRole, words.role);
    setHiddenIfChanged(parts.clusterSepB, !hasChip);
    setTextIfChanged(parts.clusterSepB, hasChip ? join : "");
    setHiddenIfChanged(parts.clusterChip, !hasChip);
    setTextIfChanged(parts.clusterChip, words.chip);
    if (hasChip) {
      setAttributeIfChanged(parts.clusterChip, "data-held", words.held ? "true" : "false");
    } else {
      removeAttributeIfPresent(parts.clusterChip, "data-held");
    }
    setHiddenIfChanged(parts.clusterCaption, words.caption === "");
    setTextIfChanged(parts.clusterCaption, words.caption);
  }

  /** Fill the wide L02 FTP control and the shell header. */
  private renderWide(dto: PreRideDto): void {
    const wide = this.ensureWideParts();
    const current = this.#pendingFtp ?? dto.ftpW;

    wide.ftpStepper.applyProps({
      label: ftpRowLabel(dto),
      value: String(current),
      min: dto.ftpMinW,
      max: dto.ftpMaxW,
      editable: false,
      decreaseName: PRE_RIDE_ACTIONS.ftpDecrease,
      increaseName: PRE_RIDE_ACTIONS.ftpIncrease
    });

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
    item.dataset.stat = cell.key;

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
    item.dataset.role = device.role;
    item.dataset.state = device.state;
    item.dataset.ready = device.ready ? "true" : "false";

    const row = document.createElement("sb-device-row") as DeviceRow;
    row.applyProps({
      name: device.name,
      meta: deviceRoleLabel(device.role),
      state: deviceStateLabel(device.state),
      tone: deviceTone(device),
      busy: deviceStateBusy(device.state)
    });
    item.append(row);
    const limit = deviceLimitNote(device);
    if (limit !== "") {
      const line = document.createElement("p");
      line.className = "sb-screen-pre-ride-check__device-note";
      line.textContent = limit;
      item.append(line);
    }
    return item;
  }

  private createMissingLine(metric: string): HTMLButtonElement {
    // The §8.6 3 + 1 entry: the line is a native button (tabbable, Enter /
    // Space activate it, NFR-63 44 px floor) that opens the pair surface —
    // `openPair` is re-emitted with the pair route on the screen host.
    const line = document.createElement("button");
    line.type = "button";
    line.className = "sb-screen-pre-ride-check__missing-line";
    line.dataset.metric = metric;

    const dot = document.createElement("span");
    dot.className = "sb-screen-pre-ride-check__missing-dot";
    dot.setAttribute("aria-hidden", "true");

    const text = document.createElement("span");
    text.className = "sb-screen-pre-ride-check__missing-text";
    text.textContent = missingMetricLabel(metric);

    line.append(dot, text);
    return line;
  }

  /** A missing-metric line tap opens the pair surface (one extra step, §8.6). */
  private readonly onClick = (event: MouseEvent): void => {
    const line = (event.target as Element).closest<HTMLElement>(".sb-screen-pre-ride-check__missing-line");
    if (line === null) return;
    this.emit("sb-action", {
      name: PRE_RIDE_ACTIONS.openPair,
      route: "pair",
      metric: line.dataset.metric ?? null
    });
  };

  /** Put the compact body or the wide L02 columns under the host; or the offer (issue 462). */
  private applyLayout(parts: PreRideParts): void {
    const blocked = this.unfinishedRideId !== null;
    if (this.#appliedWide === this.wide && this.#appliedBlocked === blocked) return;
    if (this.wide) {
      const wide = this.ensureWideParts();
      wide.check.append(wide.ftpStepper, wide.saveError, parts.mode);
      wide.side.append(parts.plan, parts.devices, parts.cluster);
      wide.grid.append(wide.check, wide.side);
      wide.layout.replaceChildren(wide.grid);
      this.replaceChildren(blocked ? parts.offer : wide.layout, parts.errorView);
    } else {
      parts.body.replaceChildren(
        parts.plan,
        parts.values,
        parts.mode,
        parts.devices,
        parts.cluster
      );
      this.replaceChildren(
        parts.header,
        blocked ? parts.offer : parts.body,
        parts.footer,
        parts.errorView
      );
    }
    this.#appliedWide = this.wide;
    this.#appliedBlocked = blocked;
  }

  private ensureParts(): PreRideParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-pre-ride-check__header");
    header.applyProps({ title: t("screens.preRideCheck.title"), back: true });

    const body = document.createElement("div");
    body.className = "sb-screen-pre-ride-check__body";

    // issue 696 / 736: the CLUSTER section below the devices — one persistent
    // DOM block moved by applyLayout into the compact body / the wide side
    // column (never duplicated). The mark is decorative (aria-hidden, colour
    // never the message alone); the separator spans stay in the accessibility
    // tree (issue 716) so the accessible text reads
    // `synced · Main · Quorum 1 of 2 · pair`, not `syncedMain ...`.
    const cluster = document.createElement("section");
    cluster.className = "sb-screen-pre-ride-check__cluster";
    cluster.hidden = true;
    const clusterLabel = document.createElement("sb-section-label") as SectionLabel;
    clusterLabel.classList.add("sb-screen-pre-ride-check__cluster-label");
    clusterLabel.applyProps({ label: t("screens.preRideCheck.clusterLabel") });
    const clusterRow = document.createElement("div");
    clusterRow.className = "sb-screen-pre-ride-check__cluster-row";
    const clusterLine = document.createElement("div");
    clusterLine.className = "sb-screen-pre-ride-check__cluster-line";
    const clusterMark = document.createElement("span");
    clusterMark.className = "sb-screen-pre-ride-check__cluster-mark";
    clusterMark.setAttribute("aria-hidden", "true");
    clusterMark.hidden = true;
    const clusterDot = document.createElement("span");
    clusterDot.className = "sb-screen-pre-ride-check__cluster-dot";
    clusterDot.hidden = true;
    const clusterSpinner = createSpinner("sb-screen-pre-ride-check__cluster-spinner");
    clusterSpinner.hidden = true;
    clusterMark.append(clusterDot, clusterSpinner);
    const clusterWord = document.createElement("span");
    clusterWord.className = "sb-screen-pre-ride-check__cluster-word";
    const clusterSepA = document.createElement("span");
    clusterSepA.className = "sb-screen-pre-ride-check__cluster-sep";
    const clusterRole = document.createElement("span");
    clusterRole.className = "sb-screen-pre-ride-check__cluster-role";
    const clusterSepB = document.createElement("span");
    clusterSepB.className = "sb-screen-pre-ride-check__cluster-sep";
    const clusterChip = document.createElement("span");
    clusterChip.className = "sb-screen-pre-ride-check__cluster-chip";
    const clusterCaption = document.createElement("span");
    clusterCaption.className = "sb-screen-pre-ride-check__cluster-caption";
    clusterLine.append(
      clusterMark,
      clusterWord,
      clusterSepA,
      clusterRole,
      clusterSepB,
      clusterChip
    );
    clusterRow.append(clusterLine, clusterCaption);
    cluster.append(clusterLabel, clusterRow);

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

    // issue 553: one page-level contention hint under the devices label.
    const contention = document.createElement("p");
    contention.className = "sb-screen-pre-ride-check__contention-note";
    contention.hidden = true;

    const missing = document.createElement("div");
    missing.className = "sb-screen-pre-ride-check__missing";

    devices.append(devicesLabel, contention, deviceList, missing);

    body.append(plan, values, mode, devices, cluster);

    const footer = document.createElement("div");
    // The shared compact pin (ISSUE-438): GO keeps its bar on the screen
    // bottom when the check column outgrows the viewport.
    footer.className = "sb-screen-pre-ride-check__footer sb-compact-footer-bar";

    const go = document.createElement("sb-button-primary") as ButtonPrimary;
    go.applyProps({ label: t("screens.preRideCheck.go"), action: PRE_RIDE_ACTIONS.go });

    footer.append(go);

    // The shared unfinished-ride offer (issue 462 finding 11); attached to the host
    // only while an unfinished ride waits (render -> applyLayout).
    const offer = document.createElement("sb-unfinished-ride-offer") as SbUnfinishedRideOffer;

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-pre-ride-check__error");
    errorView.hidden = true;

    this.replaceChildren(header, body, footer, errorView);
    this.#parts = {
      header,
      body,
      cluster,
      clusterMark,
      clusterDot,
      clusterSpinner,
      clusterWord,
      clusterSepA,
      clusterRole,
      clusterSepB,
      clusterChip,
      clusterCaption,
      plan,
      planName,
      stats,
      values,
      ftpRow,
      mode,
      control,
      devices,
      contention,
      deviceList,
      missing,
      footer,
      go,
      offer,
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

    const ftpStepper = document.createElement("sb-ftp-stepper") as FtpStepper;
    ftpStepper.applyProps({
      label: t("screens.preRideCheck.ftp"),
      editable: false,
      decreaseName: PRE_RIDE_ACTIONS.ftpDecrease,
      increaseName: PRE_RIDE_ACTIONS.ftpIncrease
    });

    const saveError = document.createElement("p");
    saveError.className = "sb-screen-pre-ride-check__save-error";
    saveError.setAttribute("role", "alert");
    saveError.hidden = true;

    this.#wideParts = {
      layout,
      grid,
      check,
      side,
      ftpStepper,
      saveError
    };
    return this.#wideParts;
  }

  /**
   * Send one settings patch and re-render from the answer. The latest request
   * wins (a fast double press sends two patches; only the newest answer lands).
   * The answer (`SaveSettingsAnswerDto`, issue 461) carries the rebuilt
   * pre-ride check while a workout is selected — this screen only exists with
   * one — so the re-priced plan and the new FTP land in one call.
   */
  private savePatch(patch: SaveSettingsDto): void {
    const token = ++this.#saveToken;
    saveSettings(patch).then(
      (answer) => {
        if (token !== this.#saveToken) return;
        if (answer.preRide !== null) this.#dto = answer.preRide;
        this.#error = null;
        this.#pendingFtp = null;
        this.#pendingDto = null;
        this.#saveError = null;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#saveToken) return;
        // The edit did not persist: fall back to the stored value on screen.
        this.#pendingFtp = null;
        this.#saveError = toErrorDto(error);
        this.flushPendingRefresh();
        this.requestRender();
      }
    );
  }

  private changeFtp(delta: number): void {
    const dto = this.#dto;
    if (dto === null || !this.wide) return;
    const current = this.#pendingFtp ?? dto.ftpW;
    const next = clampValue(current + delta, dto.ftpMinW, dto.ftpMaxW);
    if (next === current) return;
    this.#pendingFtp = next;
    this.#saveError = null;
    this.requestRender();
    this.savePatch({ ftpW: next });
  }

  private readonly onAction = (event: Event): void => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;
    // Our own re-emit (the route-carrying go action, the mode change) bubbles
    // back to the host; ignore it so the screen never answers itself. A
    // shell-forwarded footer primary arrives with the same screen target but
    // carries no `route` (ISSUE-271: the footer GO must reach the action).
    if (event.target === this && ("route" in detail || name === PRE_RIDE_ACTIONS.mode)) {
      return;
    }
    const delta = (detail as { delta?: unknown }).delta;
    const blocked = this.unfinishedRideId !== null;
    this.dispatchAction(name, detail, delta, blocked);
  };

  private dispatchAction(
    name: unknown,
    detail: object,
    delta: unknown,
    blocked: boolean
  ): void {
    switch (name) {
      case UNFINISHED_OFFER_ACTIONS.resume:
        // While an unfinished ride waits the offer is the one start path
        // (issue 462 finding 11): Resume carries the waiting ride id to the shell.
        this.emit("sb-action", {
          name: UNFINISHED_OFFER_ACTIONS.resume,
          route: "workout",
          rideId: this.unfinishedRideId
        });
        break;
      case UNFINISHED_OFFER_ACTIONS.startFresh:
        this.emit("sb-action", { name: UNFINISHED_OFFER_ACTIONS.startFresh, route: "choose" });
        break;
      case PRE_RIDE_ACTIONS.mode:
        this.handleModeChange(detail as { mode?: unknown }, blocked);
        break;
      case PRE_RIDE_ACTIONS.ftpDecrease:
      case PRE_RIDE_ACTIONS.ftpIncrease:
        this.handleFtpDelta(delta, blocked);
        break;
      case PRE_RIDE_ACTIONS.cancel:
        this.cancelEdits();
        break;
      case PRE_RIDE_ACTIONS.go:
        this.handleGo(blocked);
        break;
      case PRE_RIDE_ACTIONS.retry:
        this.retry?.();
        break;
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  }

  private handleModeChange(detail: { mode?: unknown }, blocked: boolean): void {
    if (blocked) return;
    const requested = detail.mode;
    if (requested !== "erg" && requested !== "sim") return;
    const next: ControlMode = requested;
    this.#modeOverride = next;
    this.requestRender();
    // The change is announced without a route: the toggle never navigates.
    this.emit("sb-action", { name: PRE_RIDE_ACTIONS.mode, mode: next, controlMode: next });
  }

  private handleFtpDelta(delta: unknown, blocked: boolean): void {
    if (blocked) return;
    if (typeof delta !== "number" || !Number.isFinite(delta)) return;
    this.changeFtp(delta);
  }

  private handleGo(blocked: boolean): void {
    // No GO while an unfinished ride waits (issue 462 finding 11): the core's
    // refusal stays the backstop, the screen never emits the command.
    if (blocked) return;
    const dto = this.#dto;
    if (dto === null) return;
    // Tap 3 (PLT-15): one tap emits one routed go action carrying the
    // workout and the control mode in force.
    this.emit("sb-action", {
      name: PRE_RIDE_ACTIONS.go,
      route: "workout",
      workoutId: dto.workoutId,
      controlMode: this.controlMode
    });
  }
}

if (!customElements.get("sb-screen-pre-ride-check")) {
  customElements.define("sb-screen-pre-ride-check", ScreenPreRideCheck);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenPreRideCheck | null = null;
let refresh: MountedRefresh | null = null;
let clusterTimer: ReturnType<typeof setInterval> | null = null;
let clusterToken = 0;
let clusterInFlight = false;

function stopClusterPoll(): void {
  if (clusterTimer !== null) {
    clearInterval(clusterTimer);
    clusterTimer = null;
  }
  clusterToken += 1;
  clusterInFlight = false;
}

/**
 * One `cluster_state` read of the pre-ride poll (issue 696): at most one
 * request in flight, best-effort — a failure keeps the last rendered line.
 */
function clusterTick(screen: ScreenPreRideCheck, token: number): void {
  if (clusterInFlight) return;
  clusterInFlight = true;
  clusterState().then(
    (dto) => {
      clusterInFlight = false;
      if (screen !== active || token !== clusterToken) return;
      screen.cluster = dto;
    },
    () => {
      // Best effort: a failed cluster read leaves the last state standing.
      clusterInFlight = false;
    }
  );
}

function startClusterPoll(screen: ScreenPreRideCheck): void {
  stopClusterPoll();
  const token = clusterToken;
  clusterTick(screen, token);
  clusterTimer = setInterval(() => clusterTick(screen, token), CLUSTER_POLL_MS);
}

function load(screen: ScreenPreRideCheck): void {
  preRideCheck().then(
    (dto) => {
      if (active === screen) screen.dto = dto;
    },
    (error: unknown) => {
      if (active === screen) screen.error = toErrorDto(error);
    }
  );
  // issue 462 finding 11: the same mount reads the unfinished-ride gate, tolerant —
  // a failed home read never becomes a pre-ride error.
  void fetchUnfinishedRideId().then((rideId) => {
    if (active === screen) screen.unfinishedRideId = rideId;
  });
}

/** Render the pre-ride check into the shell's screen host and fetch its read. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-pre-ride-check") as ScreenPreRideCheck;
  screen.className = "sb-screen sb-screen-pre-ride-check";
  screen.dataset.route = ctx.route;
  screen.retry = () => load(screen);
  screen.setHeader = ctx.setHeader ?? null;
  screen.setFooterAction = ctx.setFooterAction ?? null;
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
  load(screen);
  startClusterPoll(screen);
  refresh?.stop();
  refresh = createMountedRefresh(
    preRideCheck,
    () => screen.dto,
    (dto) => screen.applyRefreshed(dto)
  );
  refresh.start();
}

/** Accept a PreRideDto the shell or a test delivers (the read is the screen's own). */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as PreRideDto;
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  refresh?.stop();
  refresh = null;
  stopClusterPoll();
  active.retry = null;
  active.setHeader = null;
  active.setFooterAction?.("", "", false);
  active.setFooterAction = null;
  active.cancelEdits();
  active.remove();
  active = null;
}
