// The workout screen's persistent element parts, its render state and the
// compact/wide layout composition (UI-12, UI-13, UI-20).
import type { BottomBarTwoAction } from "../../components/BottomBarTwoAction";
import type { ButtonPrimary } from "../../components/ButtonPrimary";
import type { ButtonSecondary } from "../../components/ButtonSecondary";
import type { ChartPanel } from "../../components/ChartPanel";
import type { CurrentBlock } from "../../components/CurrentBlock";
import type { DialogDanger } from "../../components/DialogDanger";
import type { DialogForm } from "../../components/DialogForm";
import type { DialogShell } from "../../components/DialogShell";
import type { Notice } from "../../components/Notice";
import type { NoticeBadge } from "../../components/NoticeBadge";
import type { NoticeDialog } from "../../components/NoticeDialog";
import type { OverviewStrip } from "../../components/OverviewStrip";
import type { RideTopbar } from "../../components/RideTopbar";
import type { ScaleStepper } from "../../components/ScaleStepper";
import type { ControlMode, SegmentedControl } from "../../components/SegmentedControl";
import type { StatPower } from "../../components/StatPower";
import type { StatTarget } from "../../components/StatTarget";
import type { StatTrio } from "../../components/StatTrio";
import type { Stepper } from "../../components/Stepper";
import type { LiveReadoutDto, SessionStateDto } from "../../ipc";
import type { IconButton } from "../../lib/iconButton";
import type { LeadInCountdown } from "../../lib/leadInCountdown";
import type { Gauge } from "../../ride/Gauge";
import type { RideGraph } from "../../ride/RideGraph";
import type { RideHeader } from "../../ride/RideHeader";
import type { ZoneProgressBar } from "../../ride/ZoneProgressBar";
import { isFiniteNumber, isFreeRide } from "./readouts";

export interface FigureParts {
  root: HTMLSpanElement;
  value: HTMLSpanElement;
  unit: HTMLSpanElement;
}

export interface MetricRowParts {
  row: HTMLDivElement;
  label: HTMLSpanElement;
  current: FigureParts;
  average: FigureParts;
}

export interface TimeRowParts {
  row: HTMLDivElement;
  label: HTMLSpanElement;
  cell: FigureParts;
}

export interface WorkoutParts {
  top: HTMLDivElement;
  header: RideHeader;
  mode: SegmentedControl;
  gaugeRegion: HTMLDivElement;
  gauge: Gauge;
  badge: NoticeBadge;
  noticeRow: Notice;
  bar: ZoneProgressBar;
  stats: HTMLElement;
  power: MetricRowParts;
  heartRate: MetricRowParts;
  cadence: MetricRowParts;
  intervalLeft: TimeRowParts;
  workoutLeft: TimeRowParts;
  band: HTMLDivElement;
  scale: ScaleStepper;
  freeStepper: Stepper;
  target: HTMLDivElement;
  targetLabel: HTMLParagraphElement;
  targetValue: HTMLParagraphElement;
  actions: BottomBarTwoAction;
  scrim: HTMLDivElement;
  dialog: DialogForm;
  countdown: LeadInCountdown;
  noticeShell: DialogShell;
  noticeDialog: NoticeDialog;
  leaveShell: DialogShell;
  leaveDialog: DialogDanger;
  endShell: DialogShell;
  endDialog: DialogForm;
}

/** The wide L03 Ride elements (UI-20): the Laptop-shell-free full-screen block. */
export interface WideParts {
  /** The topbar row: the contract RideTopbar plus the cluster role/state slot (CS-13). */
  top: HTMLDivElement;
  topbar: RideTopbar;
  /** The ride-header fullscreen toggle inside the contract `RideTopbar`'s trailing slot (issue 658, 691). */
  fullscreen: IconButton;
  /** The role/state slot word (`Main`, `Mirrored · <device> leads`, …); hidden without a session. */
  roleSlot: HTMLSpanElement;
  body: HTMLDivElement;
  stats: HTMLElement;
  power: StatPower;
  target: StatTarget;
  trio: StatTrio;
  current: CurrentBlock;
  chart: HTMLElement;
  panel: ChartPanel;
  graph: RideGraph;
  overview: OverviewStrip;
  bar: HTMLDivElement;
  /** The bottom-bar peripheral chips (CS-13, CLU-19); hidden when the inventory has none. */
  chips: HTMLDivElement;
  /** The right cluster of the wide footer: stepper + the one ERG|SIM switch (issue 789). */
  barEnd: HTMLDivElement;
  railContent: HTMLDivElement;
  railNotice: Notice;
  railCount: HTMLSpanElement;
  railPause: ButtonPrimary;
  railSim: ButtonSecondary;
}

/** Replace `host`'s children only when the sequence differs (keeps identities). */
export function ensureChildren(host: HTMLElement, children: readonly HTMLElement[]): void {
  const current = host.children;
  if (current.length === children.length) {
    let same = true;
    for (let index = 0; index < children.length; index += 1) {
      if (current[index] !== children[index]) {
        same = false;
        break;
      }
    }
    if (same) return;
  }
  host.replaceChildren(...children);
}

export function makeFigure(className: string): FigureParts {
  const root = document.createElement("span");
  root.className = className;

  const value = document.createElement("span");
  value.className = "sb-screen-workout__value";

  const unit = document.createElement("span");
  unit.className = "sb-screen-workout__unit";

  root.append(value, unit);
  return { root, value, unit };
}

export function makeMetricRow(metric: string, labelText: string): MetricRowParts {
  const row = document.createElement("div");
  row.className = "sb-screen-workout__row";
  row.dataset.metric = metric;

  const label = document.createElement("span");
  label.className = "sb-screen-workout__label";
  label.textContent = labelText;

  const values = document.createElement("div");
  values.className = "sb-screen-workout__values";

  const current = makeFigure("sb-screen-workout__current");
  const average = makeFigure("sb-screen-workout__average");
  values.append(current.root, average.root);

  row.append(label, values);
  return { row, label, current, average };
}

export function makeTimeRow(metric: string, labelText: string): TimeRowParts {
  const row = document.createElement("div");
  row.className = "sb-screen-workout__row sb-screen-workout__row-time";
  row.dataset.metric = metric;

  const label = document.createElement("span");
  label.className = "sb-screen-workout__label";
  label.textContent = labelText;

  const values = document.createElement("div");
  values.className = "sb-screen-workout__values";

  const cell = makeFigure("sb-screen-workout__average");
  values.append(cell.root);

  row.append(label, values);
  return { row, label, cell };
}

/** The render state one pass derives from the DTO and the control mode. */
export interface WorkoutRenderState {
  readonly freeRide: boolean;
  readonly resuming: boolean;
  readonly paused: boolean;
  readonly pauseOverlay: boolean;
  readonly mode: ControlMode;
  readonly gear: number | null;
  readonly hasFreeTarget: boolean;
  readonly hasResistance: boolean;
  readonly hasGearStepper: boolean;
  readonly targetW: number | null;
  readonly hasTarget: boolean;
}

/**
 * The SIM gear control (WKT-26, operator decision 2026-12-23; both ride
 * kinds in SIM since issue 346): ERG shows the ERG control — the ScaleStepper
 * on a planned ride, the manual watt-target stepper on a free ride — and
 * SIM always shows the gear stepper. Both values are the DTO's; nothing
 * is derived here.
 */
export function workoutGear(mode: ControlMode, live: LiveReadoutDto | null): number | null {
  if (mode !== "sim") return null;
  // SIM governs the gear stepper on both ride kinds (issue 346); ERG
  // reports no gear, so the same check keeps the two modes apart.
  const reportedGear = live?.gearLevel ?? null;
  return isFiniteNumber(reportedGear) ? reportedGear : null;
}

/**
 * The one "a watt target exists" rule (WKT-26, LIVE-01, issue 348): a
 * planned ride always carries one; a free ride only once its manual ERG
 * target is set — enforced in ERG, kept as the SIM reference after the
 * round trip. It gates the gauge's greyed state, the wide StatTarget cell
 * and the wide delta line: no free-ride special case.
 */
export function workoutTargetW(dto: SessionStateDto | null): number | null {
  const target = dto?.targetW ?? null;
  if (!isFiniteNumber(target)) return null;
  return target;
}

/** Whether the free ride's manual ERG watt target is set on this DTO. */
export function freeRideTargetSet(
  dto: SessionStateDto | null,
  freeRide: boolean,
  mode: ControlMode
): boolean {
  if (!freeRide || mode !== "erg") return false;
  return isFiniteNumber(dto?.targetW ?? null);
}

/** Derive the render state of one pass: ride kind, mode, gear and targets. */
export function workoutRenderState(
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null,
  mode: ControlMode
): WorkoutRenderState {
  const resuming = dto?.inLeadIn === true;
  const paused = !resuming && dto?.paused === true;
  const freeRide = isFreeRide(dto);
  const gear = workoutGear(mode, live);
  const hasFreeTarget = freeRideTargetSet(dto, freeRide, mode);
  const hasResistance = gear !== null;
  const targetW = workoutTargetW(dto);
  return {
    freeRide,
    resuming,
    paused,
    pauseOverlay: paused || resuming,
    mode,
    gear,
    hasFreeTarget,
    hasResistance,
    hasGearStepper: hasFreeTarget || hasResistance,
    targetW,
    hasTarget: targetW !== null
  };
}

/**
 * Coming back from the wide footer the steppers return to the band: the
 * one element of each travels between the two slots (no second stepper).
 * Planned ERG: [scale, target]; planned SIM: [gearStepper, target]; free
 * ERG: [freeStepper, target] (the readout stands beside the stepper only
 * while a target exists); free SIM: [freeStepper].
 */
export function bandChildren(
  parts: WorkoutParts,
  freeRide: boolean,
  mode: ControlMode,
  hasFreeTarget: boolean,
  hasResistance: boolean
): HTMLElement[] {
  if (!freeRide) {
    if (mode === "sim") {
      return hasResistance ? [parts.freeStepper, parts.target] : [parts.target];
    }
    return [parts.scale, parts.target];
  }
  if (hasFreeTarget) return [parts.freeStepper, parts.target];
  if (hasResistance) return [parts.freeStepper];
  return [];
}

/** The memo key of one layout arrangement. */
export function workoutLayoutKey(
  wide: boolean,
  freeRide: boolean,
  mode: ControlMode,
  hasFreeTarget: boolean,
  hasResistance: boolean,
  hasTarget: boolean
): string {
  const control = `${mode}:${hasFreeTarget ? "target" : ""}${hasResistance ? "resist" : ""}`;
  // The target's existence is part of the key: a SIM free ride gains the
  // StatTarget card the moment its reference target exists (issue 348).
  return `${wide ? "wide" : "compact"}:${freeRide ? "free" : "plan"}:${control}:${hasTarget ? "t" : "-"}`;
}

/** The compact screen's top-level children in order. */
export function workoutScreenChildren(
  parts: WorkoutParts,
  freeRide: boolean,
  gearStepper: boolean
): HTMLElement[] {
  const children: HTMLElement[] = [parts.top, parts.gaugeRegion];
  if (!freeRide) children.push(parts.bar);
  children.push(parts.stats);
  if (!freeRide || gearStepper) children.push(parts.band);
  // The notice shell sits before the DSN-14 scrim, so the pause scrim stays
  // the screen's last layer; both are fixed overlays (z-index in Workout.css).
  // The guarded-leave shell (UI-22) is attached only while it stands.
  children.push(parts.actions, parts.noticeShell, parts.scrim);
  return children;
}
