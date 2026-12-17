// <sb-screen-workout> — 04 Workout, the gauge screen and its control zone
// (plan §3 orders 16–17, UI-12 + UI-13; LIVE-01, LIVE-04, LIVE-06, LIVE-10,
// LIVE-11, LIVE-12, WKT-12, WKT-18, WKT-26, WKT-29, NFR-59).
//
// The compact/medium composition of the phone frame `04 Workout (gauge)` in
// its newest form (fixes-2026-12-14-scale-stepper §3 — the 04 master after
// the in-ride scale control):
//   - the top row: `<sb-ride-header>` (the current block's name as the h1,
//     `INTERVAL n / m` under it, `Manual resistance` on a free ride) and the
//     ERG↔SIM `SegmentedControl` in the header's right-hand space (WKT-29:
//     `cmp / segmented` 176 x 40 at header-local 182, 4);
//   - the gauge (`<sb-gauge>`, UI-11) with the notice badge (`NoticeBadge`,
//     contract `cmp / notice-badge`) in its free upper-right space (NTC-02),
//     absolutely placed so showing or hiding it never moves the gauge
//     (NFR-27);
//   - the zone progress bar (`<sb-zone-progress-bar>`, UI-11) directly under
//     the gauge. It is NOT mounted on a free ride: WKT-26 and the `07` frame
//     draw no progress bar (no plan, no zones) and card UI-13 says "no zone
//     bar" — recorded conflict with LIVE-11's neutral elapsed bar, which the
//     component can still render for a screen that wants it;
//   - the four-row / ten-number body of LIVE-01 (358 x 274 at 16, 404): the
//     `NOW` / `AVG` captions, POWER / HEART RATE / CADENCE each current left
//     and interval average right, then `INTERVAL LEFT` and `WORKOUT LEFT`.
//     A missing source reads `N.A.` in its cell (no unit) and the row stays
//     in place. On a free ride the two remaining-time rows become `ELAPSED`
//     and `RESISTANCE` (the manual SIM resistance as a stat, WKT-26);
//   - the LIVE-06 stale marker: a stale source's label becomes
//     `POWER · STALE 18 s` (DSN-02) and its current value dims to
//     color.text.secondary;
//   - the control band (spacer 16, 694 · 358 x 62; `clipContent false`): the
//     contract `ScaleStepper` (`SCALE − 100 % +`, 190 x 56 at 16, 690) with
//     the recomputed target readout beside it (label 11/400 over 24/600 at
//     218, 690) — hidden on free rides (WKT-29: no plan, no target, no
//     scale). While paused the target reads `TARGET · 20 % HOLD` and the
//     value is `writtenTargetW` (DSN-14);
//   - the action bar (`<sb-bottom-bar-two-action>` at the bottom edge, 390 x
//     88 at 0, 756): `Next` (secondary 132) | `Pause` (primary 200). Forward
//     only — `Previous` exists nowhere (WKT-12, NFR-30). A free ride carries
//     `Pause` only (the `07` frame's bar: no block to advance to);
//   - the DSN-14 paused state: a `DialogForm` over a full-frame scrim —
//     `Paused`, the frozen `ELAPSED` figure 44/600 (the DTO's `elapsedMs`,
//     the core freezes the clock), the one context line (`Sweet Spot ·
//     interval 6 of 7`; `Free ride · Manual resistance` on a free ride),
//     `End workout` (warning tone) and `Continue`. The close control is
//     hidden; `End workout` is one tap, no confirmation, and lands on
//     `summary`;
//   - the DSN-14 resuming state (`inLeadIn`): the same frozen card, the
//     five-segment track with `n` of 5 lit, and one full-width DISABLED
//     `Resuming in n` slot in place of the pair — no tap is offered and no
//     cancel control exists (LIVE-12: the lead-in runs through; the clock
//     stays frozen until the core clears it).
//
// The screen is a pure function of the SessionStateDto the shell polls every
// 100 ms (UI-06): `update(dto)` stores it and re-renders. It computes no
// domain figure (ADR-0006) — the numbers are the DTO's, the strings are the
// catalogue, the timers are the core's (the screen owns no clock of its own,
// so a frozen figure stays frozen). The control actions are announced as
// `sb-action`: the live command wiring (pause, resume, next_block,
// step_scale, finish_ride and the mid-workout mode switch) arrives with
// BE-06/UI-22, and the guarded mid-workout exit with UI-22.
//
// The interval tones (UI-17; WKT-21, NTC-03, NFR-29): every poll's
// `live.signals` and `live.notices` go to the tone module (`ui/src/lib/tone.ts`)
// from the `dto` setter — each signal is consumed once, the three categories
// `countdown`, `workoutEnd` and `notice` switch independently from
// `localStorage`, and a `work`-phase notice stays silent. A mount is a fresh
// ride and resets the consumed signals. The module never fails a render: a
// runtime without WebAudio is silent.
//
// The notice surfaces (UI-14; NTC-01, NTC-02, NTC-04, NFR-27, NFR-30, DSN-03):
//   - the announcement shows in the `<sb-notice-dialog>` inside the
//     `<sb-dialog-shell>` (the scrim and the centred card) — a fixed overlay,
//     so the gauge, the progress bar and the value rows behind it never move
//     (NFR-27). A fresh occurrence (new `raisedAtMs`) opens it by itself; the
//     two fixed slots Pause then Sim render while `actionability ==
//     "actionable"` and no action group at all while recoverable (NTC-04);
//   - the 8 s cooldown is `clearsAtMs − elapsedMs`, recomputed from every
//     poll: nothing the dialog does restarts, extends or freezes it, and at
//     the deadline the announcement is no longer live so the dialog closes
//     itself with no tap (NTC-01, NTC-02);
//   - the standing state — a condition that outlasts its announcement — is
//     the `<sb-notice>` row inside the gauge's free lower band
//     (fixes-2026-12-13-anchor.md: gauge-local 228, 8 px above the gauge's
//     bottom edge): no cooldown of its own, no action slots, and a tap asks
//     for a fresh announcement occurrence (one `sb-action { name: "reopen",
//     noticeId }` re-emit); its scrim tap (`dismiss`) closes the dialog for
//     that occurrence only, and the badge reopens a running announcement.
//     No ipc.ts wrapper is added: the reopen command wiring arrives with
//     BE-06/UI-22.
//
// Recorded conflicts / gaps (PR body):
//   - Card UI-13 puts the `SegmentedControl` "in the bottom control zone
//     (DSN-04: 176 x 40, 10 px above the action row)". That is the pre-
//     2026-12-14 `04` frame: the 78 px band above the bar cannot carry both
//     the 56 px ScaleStepper and the 40 px switch, which is why WKT-29 (the
//     binding requirement, revised 2026-12-14) and the master moved the
//     switch into the header and the target into the band beside the
//     stepper. The master is followed and UI-12's header target moved into
//     the band at 24/600.
//   - Card UI-13 names `BottomBarThreeAction` with a `Back`/exit-guard slot.
//     LIVE-12 says the phone carries no back control (back is the platform
//     gesture), WKT-12 allows one block action, and the 2026-12-15 `04` master
//     carries one `bottom-bar-2`: `Next` | `Pause`. The bar is the two-slot
//     master; the guarded exit is UI-22's `DialogDanger`.
//   - RC-02's LiveReadoutDto carries no tolerance field, so the gauge's
//     tolerance band half width comes from `gaugeToleranceW(targetW)` — a
//     stand-in for ERG-02's `max(10 W, 5 %)` that the gauge itself never
//     computes (UI-11). Follow-up card t_eb98a601 asks BE-04 for the field;
//     when the DTO carries `toleranceW`, `liveToleranceW(live)` wins.
//   - FREE RIDE progress bar: LIVE-11 asks for a neutral elapsed bar while
//     WKT-26 and the `07` frame draw no bar; UI-13's card says "no zone bar",
//     so the bar is detached on a free ride.
//   - Free-ride header sub line: the `07` frame draws `Free ride` /
//     `Manual resistance`; the DTO carries no free-ride name, so the screen
//     falls back to the catalogue's `Free ride` when `name` is empty.
//   - The pause target (`TARGET · 20 % HOLD` / `writtenTargetW`) is rendered
//     from the DTO's `writtenTargetW`; a DTO without it falls back to
//     `targetW` so the readout never blanks.

import "./Workout.css";
import { BottomBarTwoAction } from "../components/BottomBarTwoAction";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { Notice } from "../components/Notice";
import { NoticeBadge, type NoticeTone } from "../components/NoticeBadge";
import { NoticeDialog } from "../components/NoticeDialog";
import { ScaleStepper } from "../components/ScaleStepper";
import {
  SegmentedControl,
  type ControlMode
} from "../components/SegmentedControl";
import { t } from "../copy/strings";
import type { LiveReadoutDto, NoticeDto, SessionStateDto } from "../ipc";
import { SbElement } from "../lib/element";
import {
  formatDuration,
  formatMetricValue,
  formatWatts,
  formatAge
} from "../lib/format";
import { tones } from "../lib/tone";
import { Gauge } from "../ride/Gauge";
import { RideHeader } from "../ride/RideHeader";
import { ZoneProgressBar } from "../ride/ZoneProgressBar";
import type { ScreenContext } from "./screen";

/** The sb-action names the workout screen emits or forwards (UI-13, UI-14). */
export const WORKOUT_ACTIONS = {
  notice: "notice",
  reopen: "reopen",
  sim: "sim",
  dismiss: "dismiss",
  next: "next",
  pause: "pause",
  resume: "resume",
  end: "end",
  scaleDown: "scaleDown",
  scaleUp: "scaleUp",
  mode: "mode"
} as const;

/** The five segments of the DSN-14 lead-in track. */
export const LEAD_IN_SEGMENTS = 5;

const NOTICE_TONES: readonly NoticeTone[] = ["danger", "info", "success", "warning"];
const RESOLVED_STATE = "resolved";
const DEFAULT_NOTICE_TONE: NoticeTone = "warning";
const ROUTE_SUMMARY = "summary";

/** One active notice as the badge shows it: its tone and how many are open. */
export interface NoticeSummary {
  readonly tone: NoticeTone;
  readonly count: number;
}

/** The badge tone of a DTO severity word; an unknown word is a warning. */
export function noticeTone(severity: string | null | undefined): NoticeTone {
  const word = String(severity ?? "").trim().toLowerCase();
  return (NOTICE_TONES as readonly string[]).includes(word)
    ? (word as NoticeTone)
    : DEFAULT_NOTICE_TONE;
}

/**
 * A notice is active while it stands or has not been resolved yet (NTC-01,
 * NTC-02): a standing entry keeps the badge up after its 8 s announcement,
 * a raised / escalated / acknowledged one is still open, a resolved one is
 * gone.
 */
export function isActiveNotice(notice: NoticeDto): boolean {
  return notice.standing === true || notice.state !== RESOLVED_STATE;
}

/**
 * What the notice badge shows for the DTO's notices: null when nothing is
 * standing or active (the badge is hidden), else the tone of the primary
 * notice (a standing one first) and the number of active notices.
 */
export function noticeSummary(
  notices: ReadonlyArray<NoticeDto> | null | undefined
): NoticeSummary | null {
  const active = Array.isArray(notices) ? notices.filter(isActiveNotice) : [];
  if (active.length === 0) return null;
  const primary = active.find((notice) => notice.standing === true) ?? active[0];
  return { tone: noticeTone(primary?.severity), count: active.length };
}

/** A free ride: no plan, no target, no zones (WKT-26). */
export function isFreeRide(dto: SessionStateDto | null): boolean {
  return dto?.live?.freeRide === true;
}

// ---- notices: the standing row and the 8 s announcement (UI-14) -----------

/** The uniform 8 s announcement window (NTC-01) — fallback when a record's span is unusable. */
export const NOTICE_COOLDOWN_MS = 8000;

/** A notice record is open until it resolves (§9.5 lifecycle: raised → resolved). */
function isOpenNotice(notice: NoticeDto): boolean {
  return notice.state !== RESOLVED_STATE;
}

/**
 * The milliseconds still left on a notice's 8 s announcement at `elapsedMs`
 * (NTC-01). `clearsAtMs` is fixed when the notice is raised and both figures
 * are ride-relative, so this is `clearsAtMs − elapsedMs`: opening, reading or
 * dismissing the dialog never restarts, extends or freezes it, and 0 means the
 * announcement has ended (`cleared automatically`).
 */
export function noticeRemainingMs(
  notice: Pick<NoticeDto, "clearsAtMs"> | null | undefined,
  elapsedMs: number | null | undefined
): number {
  if (notice === null || notice === undefined) return 0;
  const clears = notice.clearsAtMs;
  const elapsed = typeof elapsedMs === "number" && Number.isFinite(elapsedMs) ? elapsedMs : 0;
  if (!Number.isFinite(clears)) return 0;
  const left = clears - elapsed;
  return left > 0 ? left : 0;
}

/**
 * The whole cooldown window of one occurrence (`clearsAtMs − raisedAtMs`) —
 * the denominator of the dialog's track. Falls back to the uniform 8 s when a
 * record carries no usable span.
 */
export function noticeCooldownMs(
  notice: Pick<NoticeDto, "clearsAtMs" | "raisedAtMs"> | null | undefined
): number {
  if (notice === null || notice === undefined) return NOTICE_COOLDOWN_MS;
  const span = notice.clearsAtMs - notice.raisedAtMs;
  return Number.isFinite(span) && span > 0 ? span : NOTICE_COOLDOWN_MS;
}

/** The whole seconds the caption prints: what is left, rounded up (0 at the deadline). */
export function noticeCountdownSeconds(remainingMs: number | null | undefined): number {
  if (typeof remainingMs !== "number" || !Number.isFinite(remainingMs) || remainingMs <= 0) return 0;
  return Math.ceil(remainingMs / 1000);
}

/**
 * The announcement running on the live screen: an open notice whose cooldown
 * has not ended, newest occurrence first (a re-raised notice carries a new
 * `raisedAtMs` and replaces the older announcement). null once every
 * announcement has cleared or resolved — the point where the dialog closes by
 * itself (NTC-02).
 */
export function activeAnnouncement(
  notices: ReadonlyArray<NoticeDto> | null | undefined,
  elapsedMs: number | null | undefined
): NoticeDto | null {
  const live = (Array.isArray(notices) ? notices : []).filter(
    (notice) => isOpenNotice(notice) && noticeRemainingMs(notice, elapsedMs) > 0
  );
  if (live.length === 0) return null;
  return live.reduce((best, notice) => (notice.raisedAtMs > best.raisedAtMs ? notice : best));
}

/**
 * The standing state (NTC-01): a condition that outlasts its announcement,
 * read from the same record — no cooldown of its own, no action slots, gone
 * only when the condition clears or the ride ends. Shown in the phone's
 * status row (the `Notice` row inside the gauge's free lower band).
 */
export function standingNotice(
  notices: ReadonlyArray<NoticeDto> | null | undefined
): NoticeDto | null {
  const standing = (Array.isArray(notices) ? notices : []).filter(
    (notice) => notice.standing === true && isOpenNotice(notice)
  );
  return standing[0] ?? null;
}

/**
 * The identity of one occurrence: the same record re-raised is a new
 * occurrence with its own 8 s (`raisedAtMs` moves), so the screen re-announces
 * it and a dismissal of the old occurrence no longer applies.
 */
export function noticeOccurrenceKey(notice: NoticeDto): string {
  return `${notice.id}@${notice.raisedAtMs}`;
}

/**
 * The ride header's block name: the running block's label (`plan.blocks` at
 * `blockIndex`), else the workout name, else "" (LIVE-04). The screen falls
 * back to the catalogue's `Free ride` when a free ride carries no name.
 */
export function headerBlockName(dto: SessionStateDto | null): string {
  if (dto === null) return "";
  const blocks = dto.plan?.blocks ?? [];
  const index = dto.blockIndex;
  if (typeof index === "number" && index >= 0 && index < blocks.length) {
    const label = String(blocks[index]?.label ?? "").trim();
    if (label !== "") return label;
  }
  return dto.name ?? "";
}

/** The interval context's name: the running block's label, else the workout. */
function intervalName(dto: SessionStateDto): string {
  const blocks = dto.plan?.blocks ?? [];
  const index = dto.blockIndex;
  if (typeof index === "number" && index >= 0 && index < blocks.length) {
    const label = String(blocks[index]?.label ?? "").trim();
    if (label !== "") return label;
  }
  return String(dto.name ?? "").trim();
}

/**
 * The target label rendered beside the ScaleStepper (WKT-29; LIVE-01):
 * `TARGET · ENFORCED IN ERG` while the core enforces the target,
 * `TARGET · NOT ENFORCED` otherwise, `TARGET · 20 % HOLD` while paused (DSN-14)
 * and "" without a target (free ride — the target block is hidden).
 */
export function headerTargetLabel(
  dto: Pick<SessionStateDto, "targetW" | "enforcing" | "paused"> | null
): string {
  if (dto === null || dto.targetW === null) return "";
  const base = t("screens.workout.target");
  if (dto.paused) return `${base} · ${t("screens.workout.twentyPercentHold")}`;
  const state = dto.enforcing ? t("screens.workout.enforcedInErg") : t("screens.workout.notEnforced");
  return `${base} · ${state}`;
}

/**
 * The target figure in the band: while paused the value the trainer actually
 * holds (`writtenTargetW`, 20 % of the target — DSN-14), else the full target.
 */
export function targetReadoutW(
  dto: Pick<SessionStateDto, "targetW" | "writtenTargetW" | "paused"> | null
): number | null {
  if (dto === null || dto.targetW === null) return null;
  if (dto.paused && typeof dto.writtenTargetW === "number" && Number.isFinite(dto.writtenTargetW)) {
    return dto.writtenTargetW;
  }
  return dto.targetW;
}

/**
 * The control mode in force on the ride (WKT-18): ERG while the core enforces
 * the target, SIM when it does not. The DTO carries `enforcing` only — the
 * mode word arrives with BE's switch.
 */
export function modeOf(dto: Pick<SessionStateDto, "enforcing"> | null): ControlMode {
  if (dto === null) return "erg";
  return dto.enforcing ? "erg" : "sim";
}

/**
 * Stand-in for ERG-02's tolerance band half width — `max(10 W, 5 % of the
 * target)` — until the read contract carries it (LIVE-01, follow-up card
 * t_eb98a601 for BE-04). The gauge takes the figure as a geometry input and
 * never computes it (UI-11); the screen supplies it so the success band is
 * drawn at its real width. Delete this helper once the DTO has the field.
 */
export function gaugeToleranceW(targetW: number | null | undefined): number | null {
  if (typeof targetW !== "number" || !Number.isFinite(targetW) || targetW <= 0) return null;
  return Math.max(10, targetW * 0.05);
}

/**
 * A tolerance figure on the live DTO when the read contract carries one
 * (BE-04). Runtime read so the screen is ready the day the field lands; null
 * while RC-02's LiveReadoutDto has no such property.
 */
export function liveToleranceW(live: LiveReadoutDto | null | undefined): number | null {
  if (live === null || live === undefined) return null;
  const candidate = (live as unknown as Record<string, unknown>)["toleranceW"];
  return typeof candidate === "number" && Number.isFinite(candidate) && candidate > 0
    ? candidate
    : null;
}

/**
 * The LIVE-06 stale marker label: the metric's own label, and when the source
 * is stale ` · STALE <age>` (DSN-02 `POWER · STALE 18 s`).
 */
export function metricLabel(base: string, stale: boolean, ageMs: number | null): string {
  if (!stale) return base;
  return `${base} · ${t("screens.workout.stale")} ${formatAge(ageMs)}`;
}

/**
 * The DSN-14 paused card's one context line: `Sweet Spot · interval 6 of 7`
 * on a planned ride, `Free ride · Manual resistance` on a free ride (no
 * interval, no block).
 */
export function pauseContext(dto: SessionStateDto | null): string {
  if (dto === null) return "";
  const freeRide = isFreeRide(dto);
  if (freeRide) {
    return `${t("screens.workout.freeRide")} · ${t("screens.workout.manualResistance")}`;
  }
  const name = intervalName(dto);
  const index = dto.blockIndex;
  const count = dto.blockCount;
  if (typeof index !== "number" || count <= 0) return name;
  const interval = `${t("screens.workout.intervalOf")} ${index + 1} ${t("screens.workout.of")} ${count}`;
  return name === "" ? interval : `${name} · ${interval}`;
}

/**
 * The seconds left on the 5 s lead-in as the resuming card prints them
 * (`Resuming in 3`, LIVE-12): the DTO's `leadInRemainingMs` rounded up to
 * whole seconds, clamped to 1…5; a missing readout means the full 5 s.
 */
export function resumeSeconds(live: LiveReadoutDto | null | undefined): number {
  const ms = live?.leadInRemainingMs;
  if (typeof ms !== "number" || !Number.isFinite(ms)) return LEAD_IN_SEGMENTS;
  if (ms <= 0) return 1;
  return Math.min(LEAD_IN_SEGMENTS, Math.max(1, Math.ceil(ms / 1000)));
}

/**
 * Which of the five lead-in track segments are lit (DSN-14: `Resuming in 3`
 * with 3 of 5 lit; Continue starts the run at 5).
 */
export function leadInLit(seconds: number): boolean[] {
  const lit = Math.min(LEAD_IN_SEGMENTS, Math.max(0, Math.trunc(seconds)));
  const segments: boolean[] = [];
  for (let i = 0; i < LEAD_IN_SEGMENTS; i += 1) segments.push(i < lit);
  return segments;
}

interface FigureParts {
  root: HTMLSpanElement;
  value: HTMLSpanElement;
  unit: HTMLSpanElement;
}

interface MetricRowParts {
  row: HTMLDivElement;
  label: HTMLSpanElement;
  current: FigureParts;
  average: FigureParts;
}

interface TimeRowParts {
  row: HTMLDivElement;
  label: HTMLSpanElement;
  cell: FigureParts;
}

interface WorkoutParts {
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
  target: HTMLDivElement;
  targetLabel: HTMLParagraphElement;
  targetValue: HTMLParagraphElement;
  actions: BottomBarTwoAction;
  scrim: HTMLDivElement;
  dialog: DialogForm;
  pauseValue: HTMLParagraphElement;
  pauseContext: HTMLParagraphElement;
  leadIn: HTMLDivElement;
  leadInSegments: HTMLSpanElement[];
  noticeShell: DialogShell;
  noticeDialog: NoticeDialog;
}

function makeFigure(className: string): FigureParts {
  const root = document.createElement("span");
  root.className = className;

  const value = document.createElement("span");
  value.className = "sb-screen-workout__value";

  const unit = document.createElement("span");
  unit.className = "sb-screen-workout__unit";

  root.append(value, unit);
  return { root, value, unit };
}

function makeMetricRow(metric: string, labelText: string): MetricRowParts {
  const row = document.createElement("div");
  row.className = "sb-screen-workout__row";
  row.setAttribute("data-metric", metric);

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

function makeTimeRow(metric: string, labelText: string): TimeRowParts {
  const row = document.createElement("div");
  row.className = "sb-screen-workout__row sb-screen-workout__row-time";
  row.setAttribute("data-metric", metric);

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

export class ScreenWorkout extends SbElement {
  #dto: SessionStateDto | null = null;
  #parts: WorkoutParts | null = null;
  #layoutKey = "";
  #coreMode: ControlMode | null = null;
  #modeOverride: ControlMode | null = null;
  // The notice announcement on screen (UI-14): the occurrence key the last
  // render saw, and the occurrence the rider dismissed (scrim tap or an action
  // slot) — the same occurrence never reopens by itself, a fresh one does.
  #noticeKey = "";
  #noticeDismissedKey = "";

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  /** The SessionStateDto the screen renders, or null before the first poll. */
  get dto(): SessionStateDto | null {
    return this.#dto;
  }

  set dto(value: SessionStateDto | null) {
    // Clear the optimistic mode override once the core reports the new mode
    // (the poll after the switch), so the control always follows the core.
    if (value !== null) {
      const core = modeOf(value);
      if (core !== this.#coreMode) {
        this.#coreMode = core;
        this.#modeOverride = null;
      }
    }
    this.#dto = value;
    if (value !== null) {
      // WKT-21 / NTC-03 (UI-17): the poll's signals drive the tone module —
      // each signal is consumed once, a switched-off category and a work-phase
      // notice stay silent, and every tone already has its visual counterpart
      // on this screen (the remaining time and progress bar for the countdown
      // and boundary, the summary for the workout end, the notice surface for
      // the warm-up notice). The tone module never throws on a runtime without
      // WebAudio (it is a no-op there).
      tones.consume(value.live?.signals ?? [], value.live?.notices ?? []);
    }
    this.requestRender();
  }

  /** The control mode in force on screen: the pending override, else the DTO's. */
  get controlMode(): ControlMode {
    return this.#modeOverride ?? modeOf(this.#dto);
  }

  protected render(): void {
    this.classList.add("sb-screen-workout");
    const parts = this.ensureParts();
    const dto = this.#dto;
    const live = dto?.live ?? null;
    const freeRide = isFreeRide(dto);
    const resuming = dto?.inLeadIn === true;
    const paused = !resuming && dto?.paused === true;

    this.setAttribute("data-ride", freeRide ? "free" : "plan");
    this.syncLayout(parts, freeRide);

    // The top row: the ride header (LIVE-01, LIVE-04) and the ERG↔SIM switch
    // in its right-hand space (WKT-29, WKT-18).
    parts.header.applyProps({
      blockName: headerBlockName(dto) || (freeRide ? t("screens.workout.freeRide") : ""),
      blockIndex:
        dto?.blockIndex === null || dto?.blockIndex === undefined ? null : dto.blockIndex + 1,
      blockCount: dto?.blockCount ?? null,
      subtitle: freeRide ? t("screens.workout.manualResistance") : ""
    });
    parts.mode.applyProps({ mode: this.controlMode, action: WORKOUT_ACTIONS.mode });

    // The gauge (UI-11) — greyed on a free ride (WKT-26); the tolerance band
    // half width from the read contract, or the ERG-02 stand-in until it lands.
    parts.gauge.applyProps({
      powerW: live?.powerW ?? null,
      targetW: freeRide ? null : dto?.targetW ?? null,
      toleranceW: liveToleranceW(live) ?? gaugeToleranceW(dto?.targetW ?? null),
      effectiveFtpW: dto?.effectiveFtpW ?? null,
      greyed: freeRide
    });

    // The notice badge in the gauge's free upper-right space (NTC-02).
    const notice = noticeSummary(live?.notices);
    parts.badge.hidden = notice === null;
    if (notice !== null) {
      parts.badge.applyProps({
        tone: notice.tone,
        count: notice.count > 1 ? notice.count : null
      });
    }

    // The standing status row (NTC-01, UI-14): the `Notice` row for a
    // condition that outlasts its announcement — no action slots, reopens the
    // announcement on tap. It sits in the gauge's free lower band
    // (fixes-2026-12-13-anchor: gauge-local 228, 8 px above the clip edge),
    // absolutely placed, so a standing state never moves the gauge, the
    // progress bar or the value rows (NFR-27). Attached only while it stands.
    const standing = standingNotice(live?.notices);
    if (standing === null) {
      parts.noticeRow.remove();
    } else {
      parts.noticeRow.applyProps({
        tone: noticeTone(standing.severity),
        label: standing.title ?? "",
        cause: standing.body ?? "",
        action: WORKOUT_ACTIONS.reopen
      });
      if (parts.noticeRow.parentElement !== parts.gaugeRegion) {
        parts.gaugeRegion.append(parts.noticeRow);
      }
    }

    // The 8 s announcement on the dialog (NTC-02, NTC-04, UI-14). A fresh
    // occurrence opens it by itself; the rider's dismissal holds for that
    // occurrence only; the countdown is always clearsAtMs − elapsedMs, so
    // nothing the dialog does pauses or extends the cooldown, and at the
    // deadline the announcement is gone and the dialog closes with no tap.
    const announcement = activeAnnouncement(live?.notices, dto?.elapsedMs);
    const occurrenceKey = announcement === null ? "" : noticeOccurrenceKey(announcement);
    if (occurrenceKey !== this.#noticeKey) {
      this.#noticeKey = occurrenceKey;
      this.#noticeDismissedKey = "";
    }
    const pauseOverlay = paused || resuming;
    const showNotice =
      announcement !== null &&
      this.#noticeDismissedKey !== occurrenceKey &&
      !pauseOverlay;
    parts.noticeShell.hidden = !showNotice;
    if (showNotice && announcement !== null) {
      parts.noticeDialog.applyProps({
        tone: noticeTone(announcement.severity),
        title: announcement.title ?? "",
        body: announcement.body ?? "",
        actionability: announcement.actionability === "recoverable" ? "recoverable" : "actionable",
        pauseName: WORKOUT_ACTIONS.pause,
        simName: WORKOUT_ACTIONS.sim,
        countdownMs: noticeRemainingMs(announcement, dto?.elapsedMs),
        cooldownMs: noticeCooldownMs(announcement)
      });
    }

    // The zone progress bar directly under the gauge (LIVE-11) — plan rides
    // only: WKT-26 and UI-13's free-ride variant draw no bar.
    if (!freeRide) {
      parts.bar.applyProps({
        segments: (live?.overview ?? []).map((block) => ({
          zone: block.zone,
          durationS: block.durationS
        })),
        progressPermille: live?.progressPermille ?? 0,
        freeRide: false
      });
    }

    // The four-row / ten-number body (LIVE-01) with the LIVE-06 stale markers.
    const intervalAvg = live?.intervalAvg;
    this.renderMetric(
      parts.power,
      t("screens.workout.metric.power"),
      live?.powerW ?? null,
      intervalAvg?.powerW ?? null,
      t("screens.workout.unit.power"),
      live?.powerStale === true,
      live?.powerAgeMs ?? null
    );
    this.renderMetric(
      parts.heartRate,
      t("screens.workout.metric.heartRate"),
      live?.heartRateBpm ?? null,
      intervalAvg?.heartRateBpm ?? null,
      t("screens.workout.unit.heartRate"),
      live?.heartRateStale === true,
      live?.heartRateAgeMs ?? null
    );
    this.renderMetric(
      parts.cadence,
      t("screens.workout.metric.cadence"),
      live?.cadenceRpm ?? null,
      intervalAvg?.cadenceRpm ?? null,
      t("screens.workout.unit.cadence"),
      live?.cadenceStale === true,
      live?.cadenceAgeMs ?? null
    );

    if (freeRide) {
      // WKT-26 / the 07 frame: `ELAPSED` and `RESISTANCE` replace the two
      // remaining-time rows.
      this.renderSingle(
        parts.intervalLeft,
        t("screens.workout.elapsed"),
        dto !== null && typeof dto.elapsedMs === "number" && Number.isFinite(dto.elapsedMs)
          ? formatDuration(dto.elapsedMs)
          : t("common.notAvailable"),
        dto !== null ? t("screens.workout.unit.time") : ""
      );
      const resistance = live?.resistanceLevel ?? null;
      const hasResistance = typeof resistance === "number" && Number.isFinite(resistance);
      this.renderSingle(
        parts.workoutLeft,
        t("screens.workout.metric.resistance"),
        formatMetricValue(resistance),
        hasResistance ? t("screens.workout.unit.resistance") : ""
      );
    } else {
      this.renderSingle(
        parts.intervalLeft,
        t("screens.workout.metric.intervalLeft"),
        this.timeText(live, live?.blockRemainingMs ?? null),
        this.timeUnit(live, live?.blockRemainingMs ?? null)
      );
      this.renderSingle(
        parts.workoutLeft,
        t("screens.workout.metric.workoutLeft"),
        this.timeText(live, live?.workoutRemainingMs ?? null),
        this.timeUnit(live, live?.workoutRemainingMs ?? null)
      );
    }

    // The control band: the ScaleStepper and the target readout (WKT-29) —
    // detached on a free ride.
    if (!freeRide) {
      parts.scale.applyProps({
        value: dto?.scalePercent ?? 100,
        canDecrease: dto === null ? null : dto.canScaleDown,
        canIncrease: dto === null ? null : dto.canScaleUp,
        decreaseName: WORKOUT_ACTIONS.scaleDown,
        increaseName: WORKOUT_ACTIONS.scaleUp
      });
      const label = headerTargetLabel(dto);
      const targetW = targetReadoutW(dto);
      parts.targetLabel.hidden = label === "";
      parts.targetLabel.textContent = label;
      parts.targetValue.hidden = targetW === null;
      parts.targetValue.textContent = targetW === null ? "" : formatWatts(targetW);
      parts.target.hidden = label === "" && targetW === null;
    }

    // The action bar: Next | Pause on a planned ride (forward only — no
    // Previous anywhere), Pause only on a free ride (the 07 frame).
    parts.actions.applyProps({
      secondaryLabel: freeRide ? "" : t("common.next"),
      secondaryAction: WORKOUT_ACTIONS.next,
      primaryLabel: t("common.pause"),
      primaryAction: WORKOUT_ACTIONS.pause
    });

    // The DSN-14 paused / resuming card over the frozen screen.
    const overlay = paused || resuming;
    parts.scrim.hidden = !overlay;
    if (overlay) this.renderPauseCard(parts, dto, live, resuming);
    else parts.leadIn.hidden = true;
  }

  // ---- DSN-14 paused / resuming card ---------------------------------------

  private renderPauseCard(
    parts: WorkoutParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    resuming: boolean
  ): void {
    const seconds = resumeSeconds(live);
    parts.dialog.applyProps({
      title: t("screens.workout.paused"),
      body: "",
      closable: false,
      secondaryLabel: resuming ? "" : t("screens.workout.endWorkout"),
      secondaryName: WORKOUT_ACTIONS.end,
      primaryLabel: resuming
        ? `${t("screens.workout.resumingIn")} ${seconds}`
        : t("common.continue"),
      primaryName: WORKOUT_ACTIONS.resume,
      primaryDisabled: resuming
    });

    // The frozen figure is the DTO's elapsedMs — the core freezes the clock
    // on pause and through the lead-in; the screen owns no timer of its own.
    const elapsedMs = dto?.elapsedMs;
    parts.pauseValue.textContent =
      typeof elapsedMs === "number" && Number.isFinite(elapsedMs)
        ? formatDuration(elapsedMs)
        : t("common.notAvailable");
    parts.pauseContext.textContent = pauseContext(dto);

    parts.leadIn.hidden = !resuming;
    const lit = leadInLit(resuming ? seconds : 0);
    parts.leadInSegments.forEach((segment, index) => {
      segment.setAttribute("data-lit", lit[index] === true ? "true" : "false");
    });
  }

  // ---- layout ---------------------------------------------------------------

  /**
   * Plan rides mount the progress bar and the control band; a free ride drops
   * both (WKT-26, WKT-29: no plan strip, no scale stepper, no zone bar) —
   * attach/detach instead of `hidden`, so the free ride's DOM holds neither
   * element. The bar's elements keep their identity across the two layouts.
   */
  private syncLayout(parts: WorkoutParts, freeRide: boolean): void {
    const key = freeRide ? "free" : "plan";
    if (key === this.#layoutKey) return;
    this.#layoutKey = key;
    const children: HTMLElement[] = [parts.top, parts.gaugeRegion];
    if (!freeRide) children.push(parts.bar);
    children.push(parts.stats);
    if (!freeRide) children.push(parts.band);
    // The notice shell sits before the DSN-14 scrim, so the pause scrim stays
    // the screen's last layer; both are fixed overlays (z-index in Workout.css).
    children.push(parts.actions, parts.noticeShell, parts.scrim);
    this.replaceChildren(...children);
  }

  // ---- stats rows -----------------------------------------------------------

  private renderMetric(
    row: MetricRowParts,
    label: string,
    current: number | null,
    average: number | null,
    unit: string,
    stale: boolean,
    ageMs: number | null
  ): void {
    row.row.setAttribute("data-stale", stale ? "true" : "false");
    row.label.textContent = metricLabel(label, stale, ageMs);
    this.renderFigure(row.current, current, unit);
    this.renderFigure(row.average, average, unit);
  }

  private renderFigure(figure: FigureParts, reading: number | null, unit: string): void {
    const value = formatMetricValue(reading);
    figure.value.textContent = value;
    // A missing source reads N.A. and carries no unit (LIVE-01: `N.A.`, no
    // unit, never 0); the cell keeps its box so the row never collapses.
    const unitHidden = reading === null || reading === undefined || !Number.isFinite(reading);
    figure.unit.hidden = unitHidden;
    figure.unit.textContent = unitHidden ? "" : unit;
  }

  private timeText(live: LiveReadoutDto | null, ms: number | null): string {
    return live !== null && typeof ms === "number" && Number.isFinite(ms)
      ? formatDuration(ms)
      : t("common.notAvailable");
  }

  private timeUnit(live: LiveReadoutDto | null, ms: number | null): string {
    return live !== null && typeof ms === "number" && Number.isFinite(ms)
      ? t("screens.workout.unit.time")
      : "";
  }

  private renderSingle(row: TimeRowParts, label: string, value: string, unit: string): void {
    row.label.textContent = label;
    row.cell.value.textContent = value;
    row.cell.unit.hidden = unit === "";
    row.cell.unit.textContent = unit;
  }

  // ---- parts ----------------------------------------------------------------

  private ensureParts(): WorkoutParts {
    if (this.#parts !== null) return this.#parts;

    const top = document.createElement("div");
    top.className = "sb-screen-workout__top";

    const header = document.createElement("sb-ride-header") as RideHeader;
    header.classList.add("sb-screen-workout__header");

    const mode = document.createElement("sb-segmented-control") as SegmentedControl;
    mode.classList.add("sb-screen-workout__mode");

    top.append(header, mode);

    const gaugeRegion = document.createElement("div");
    gaugeRegion.className = "sb-screen-workout__gauge-region";

    const gauge = document.createElement("sb-gauge") as Gauge;

    const badge = document.createElement("sb-notice-badge") as NoticeBadge;
    badge.classList.add("sb-screen-workout__badge");
    badge.applyProps({ action: WORKOUT_ACTIONS.notice });
    badge.hidden = true;

    gaugeRegion.append(gauge, badge);

    const bar = document.createElement("sb-zone-progress-bar") as ZoneProgressBar;
    bar.classList.add("sb-screen-workout__bar");

    const stats = document.createElement("section");
    stats.className = "sb-screen-workout__stats";

    const captions = document.createElement("div");
    captions.className = "sb-screen-workout__captions";

    const captionNow = document.createElement("span");
    captionNow.className = "sb-screen-workout__caption sb-screen-workout__caption-now";
    captionNow.textContent = t("screens.workout.captions.now");

    const captionAvg = document.createElement("span");
    captionAvg.className = "sb-screen-workout__caption sb-screen-workout__caption-avg";
    captionAvg.textContent = t("screens.workout.captions.avg");

    captions.append(captionNow, captionAvg);

    const power = makeMetricRow("power", t("screens.workout.metric.power"));
    const heartRate = makeMetricRow("heartRate", t("screens.workout.metric.heartRate"));
    const cadence = makeMetricRow("cadence", t("screens.workout.metric.cadence"));
    const intervalLeft = makeTimeRow("intervalLeft", t("screens.workout.metric.intervalLeft"));
    const workoutLeft = makeTimeRow("workoutLeft", t("screens.workout.metric.workoutLeft"));

    stats.append(
      captions,
      power.row,
      heartRate.row,
      cadence.row,
      intervalLeft.row,
      workoutLeft.row
    );

    // The control band (the 04 frame's `spacer`: 358 x 62 at 16, 694): the
    // ScaleStepper 190 x 56 at the left and the target readout 156 wide at
    // the right (target-label 11/400 over target-value 24/600, right-aligned).
    const band = document.createElement("div");
    band.className = "sb-screen-workout__band";

    const scale = document.createElement("sb-scale-stepper") as ScaleStepper;
    scale.classList.add("sb-screen-workout__scale");

    const target = document.createElement("div");
    target.className = "sb-screen-workout__target";

    const targetLabel = document.createElement("p");
    targetLabel.className = "sb-screen-workout__target-label";

    const targetValue = document.createElement("p");
    targetValue.className = "sb-screen-workout__target-value";

    target.append(targetLabel, targetValue);
    band.append(scale, target);

    // The action bar: the 2026-12-15 04 master's one bottom-bar-2 — Next
    // (secondary 132) | Pause (primary 200) — anchored at the screen's bottom
    // edge (frame 0, 756 · 390 x 88).
    const actions = document.createElement("sb-bottom-bar-two-action") as BottomBarTwoAction;
    actions.classList.add("sb-screen-workout__actions");

    // The DSN-14 overlay: a full-frame scrim with the dialog card centred on
    // it. The card's body slot carries the frozen ELAPSED figure, the context
    // line and the five-segment lead-in track.
    const scrim = document.createElement("div");
    scrim.className = "sb-screen-workout__scrim";
    scrim.hidden = true;

    const dialog = document.createElement("sb-dialog-form") as DialogForm;
    dialog.classList.add("sb-screen-workout__dialog");

    const pauseBlock = document.createElement("div");
    pauseBlock.className = "sb-screen-workout__paused";

    const pauseCaption = document.createElement("p");
    pauseCaption.className = "sb-screen-workout__paused-caption";
    pauseCaption.textContent = t("screens.workout.elapsed");

    const pauseValue = document.createElement("p");
    pauseValue.className = "sb-screen-workout__paused-value";

    const pauseLine = document.createElement("p");
    pauseLine.className = "sb-screen-workout__paused-context";

    const leadIn = document.createElement("div");
    leadIn.className = "sb-screen-workout__lead-in";
    leadIn.hidden = true;

    const leadInSegments: HTMLSpanElement[] = [];
    for (let i = 0; i < LEAD_IN_SEGMENTS; i += 1) {
      const segment = document.createElement("span");
      segment.className = "sb-screen-workout__lead-in-segment";
      segment.setAttribute("data-lit", "false");
      leadInSegments.push(segment);
    }
    leadIn.append(...leadInSegments);

    pauseBlock.append(pauseCaption, pauseValue, pauseLine, leadIn);
    dialog.bodySlot.append(pauseBlock);
    scrim.append(dialog);

    // The phone standing status row (UI-14): the Notice row that replaces the
    // notice strip for a condition outlasting its announcement. Not attached
    // until a standing notice exists (render attaches it inside the gauge's
    // free lower band).
    const noticeRow = document.createElement("sb-notice") as Notice;
    noticeRow.classList.add("sb-screen-workout__notice-row");

    // The notice dialog (UI-14, NTC-02): `NoticeDialog` inside `DialogShell` —
    // the shell is the scrim and the centred card. Hidden until an
    // announcement is running; a fixed overlay, so it never reflows the screen
    // behind it (NFR-27).
    const noticeShell = document.createElement("sb-dialog-shell") as DialogShell;
    noticeShell.classList.add("sb-screen-workout__notice-shell");
    noticeShell.hidden = true;

    const noticeDialog = document.createElement("sb-notice-dialog") as NoticeDialog;
    noticeShell.cardSlot.append(noticeDialog);

    this.#parts = {
      top,
      header,
      mode,
      gaugeRegion,
      gauge,
      badge,
      noticeRow,
      bar,
      stats,
      power,
      heartRate,
      cadence,
      intervalLeft,
      workoutLeft,
      band,
      scale,
      target,
      targetLabel,
      targetValue,
      actions,
      scrim,
      dialog,
      pauseValue,
      pauseContext: pauseLine,
      leadIn,
      leadInSegments,
      noticeShell,
      noticeDialog
    };
    return this.#parts;
  }

  // ---- actions --------------------------------------------------------------

  private readonly onAction = (event: Event): void => {
    // Our own re-emit (the routed end action, the mode change) bubbles back
    // to the host; ignore it so the screen never answers itself.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;

    switch (name) {
      case WORKOUT_ACTIONS.end:
        // LIVE-12: one tap, no confirmation, lands on the summary.
        this.emit("sb-action", { name: WORKOUT_ACTIONS.end, route: ROUTE_SUMMARY });
        break;
      case WORKOUT_ACTIONS.mode: {
        const requested = (detail as { mode?: unknown }).mode;
        if (requested !== "erg" && requested !== "sim") break;
        this.#modeOverride = requested;
        this.requestRender();
        // WKT-18: the switch never navigates and never interrupts the clock.
        this.emit("sb-action", {
          name: WORKOUT_ACTIONS.mode,
          mode: requested,
          controlMode: requested
        });
        break;
      }
      case WORKOUT_ACTIONS.notice:
        // The gauge badge (NTC-02): opens the running announcement again
        // while its 8 s last; once the announcement has cleared the only way
        // back to Pause/Sim is a fresh occurrence, so the tap asks for one
        // (same request as the standing row).
        if (this.currentAnnouncement() !== null) {
          this.#noticeDismissedKey = "";
          this.requestRender();
        } else {
          this.reopenStandingNotice();
        }
        break;
      case WORKOUT_ACTIONS.reopen:
        // The standing status row (NTC-01): reopen the announcement as a new
        // occurrence with its own 8 s. The screen re-emits the request with
        // the notice record it belongs to.
        this.reopenStandingNotice();
        break;
      case WORKOUT_ACTIONS.dismiss:
        // The scrim tap of the notice dialog (style-guide §18 "not now"):
        // closes the dialog for this occurrence only — the cooldown runs on.
        this.#noticeDismissedKey = this.#noticeKey;
        this.requestRender();
        break;
      case WORKOUT_ACTIONS.pause:
      case WORKOUT_ACTIONS.sim: {
        const parts = this.#parts;
        const target = event.target as Node | null;
        // An action tapped inside the dialog takes effect at once and the
        // dialog steps aside for that occurrence (NTC-02); the action itself
        // bubbles on to the shell with its own detail.
        if (parts !== null && target !== null && parts.noticeShell.contains(target)) {
          this.#noticeDismissedKey = this.#noticeKey;
          this.requestRender();
        }
        break;
      }
      default:
        // next / resume / scaleDown / scaleUp bubble from the components with
        // their own detail; the shell (UI-22) forwards them.
        break;
    }
  };

  /** The announcement currently running according to the last rendered DTO. */
  private currentAnnouncement(): NoticeDto | null {
    const dto = this.#dto;
    return activeAnnouncement(dto?.live?.notices, dto?.elapsedMs);
  }

  /** Ask the core for a fresh occurrence of the standing notice (NTC-01). */
  private reopenStandingNotice(): void {
    const dto = this.#dto;
    const standing = standingNotice(dto?.live?.notices);
    if (standing === null) return;
    this.#noticeDismissedKey = "";
    this.emit("sb-action", { name: WORKOUT_ACTIONS.reopen, noticeId: standing.id });
    this.requestRender();
  }
}

if (!customElements.get("sb-screen-workout")) {
  customElements.define("sb-screen-workout", ScreenWorkout);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenWorkout | null = null;

/** Render the workout screen into the shell's screen host (no read of its own). */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  // A mount is a fresh ride (UI-17, WKT-21): the tone module forgets which
  // signals it already consumed and drops the audio context the last ride
  // used. The category flags are the athlete's and survive.
  tones.reset();
  const screen = document.createElement("sb-screen-workout") as ScreenWorkout;
  screen.className = "sb-screen sb-screen-workout";
  screen.setAttribute("data-route", ctx.route);
  active = screen;
  root.replaceChildren(screen);
}

/** Accept the polled SessionStateDto (the shell owns the 100 ms poll). */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as SessionStateDto;
}

/** Remove everything mount created; a late poll answer finds no active screen. */
export function unmount(): void {
  if (active === null) return;
  active.remove();
  active = null;
}
