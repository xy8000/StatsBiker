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
//     the gauge. It is NOT mounted on a free ride: WKT-26 and LIVE-11
//     (amended 2026-12-24, issue 348) draw no progress bar at all on a free
//     ride — with no plan there is no timeline to divide, so the neutral
//     elapsed bar named in the 2026-12-20 revision is withdrawn;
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
// `sb-action` and the shell answers them with the BE-06 command wrappers
// (UI-22): `pause`, `resume`, `next`, the `step_scale` presses, the
// ERG↔SIM `mode` switch and the notice `Sim` slot (`set_control_mode`,
// WKT-18), and `end` / `leave` (finish_ride → summary).
//
// The guarded mid-workout leave (UI-22, PLT-16): the exit control (the wide
// RideTopbar glyph, the shell's back request on this route) opens one
// `DialogDanger` inside a `DialogShell` — it warns and names what will happen
// to the ride, sends nothing to the core while it stands (the ride keeps
// recording, the poll keeps updating the screen behind it), then `Keep
// riding` closes it and `End ride` emits `leave` for the shell to finalise
// the ride with `finish_ride` and open the summary. No ride is discarded.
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
//     The standing-row `reopen` request is re-emitted for the shell, which
//     calls `reopen_notice { noticeId }` (BE-11 follow-up, NTC-01).
//
// The wide L03 Ride composition (UI-20; `data-layout="wide"` when
// ScreenContext.wide — the same screen module, the same DTO and the same
// actions, never a second screen logic):
//   - the full-screen `RideTopbar` (no nav rail, no ScreenHeader — style-guide
//     §19 / laptop-screens.md L03): exit glyph and workout name. The nested
//     ScaleStepper the topbar's contract carries is hidden here — the v0.1.6
//     operator report moved the scale control (WKT-29) out of the top right
//     into the footer (recorded conflict with WKT-29's `ride-topbar` slot);
//   - the stats column (360): contract `StatPower` (64/700 power, delta vs
//     target · effective FTP), `StatTarget` (label `TARGET · Z3 · ENFORCED IN
//     ERG` / `20 % HOLD`, 32/600 value, zone chip), `StatTrio` (HR · CADENCE ·
//     INTERVAL LEFT — cadence as a number, LIVE-10), `CurrentBlock`;
//   - the chart column (984): the contract `ChartPanel` (Wide) wrapping the
//     live `<sb-ride-graph>` (LIVE-02 two axes, LIVE-03 zone-filled plan, the
//     coming 10 minutes | the full workout) with the **reserved notice rail**
//     as the chart's 56 px top band filled with `Notice` rows — no dialog on
//     the laptop (NTC-02), the band always present (NFR-27) — then the
//     `OverviewStrip` under the chart. The panel's overline (`LIVE RIDE GRAPH`)
//     and its duration line (`10 MIN · 27:30 – 37:30`) are gone (operator
//     report 2026-12-20): the screen passes an empty label and meta;
//   - the bottom bar (the footer): the two-slot bar Next | Pause, the
//     ScaleStepper (hidden on a free ride, WKT-29) and the one ERG|SIM
//     SegmentedControl (style-guide §20 rule 2: the mode switch appears
//     exactly once — in the wide block it sits in the bar) at the right end,
//     scale control right of the centred chips, mode switch at the right end
//     (operator report 2026-12-20; issue 789);
//   - the wide paused state: the same DSN-14 card (DialogForm 406 wide,
//     centred) over the frozen wide screen;
//   - the free ride (WKT-26, operator decisions 2026-12-20; issue 348): the
//     same composition as a workout, only without a plan and — until a manual
//     watt target exists — without a target. The chart column is the normal
//     `ChartPanel` + `<sb-ride-graph>` composition showing the watts actually
//     ridden — no plan band, no zones, no overview strip, no window switch —
//     and the playhead runs from 0:00 at the left edge of the rolling
//     10-minute window with the ride time (operator report 2026-12-20: „der
//     sollte eigentlich bei Null direkt loslaufen"). The compact gauge is the
//     same instrument, greyed only while no watt target exists and otherwise
//     live with the band, dot and delta of the manual target (the same
//     `targetW === null` rule as the wide `StatTarget` cell and the delta
//     line). The mode switch still flips SIM ↔ ERG: in ERG the footer (wide)
//     or band (compact) carries the shared `<sb-stepper>` watt target
//     (step/value from the DTO) and the wide stats column the `StatTarget`
//     cell; in SIM that stepper is the manual resistance (gear `0..=9`) and
//     the reference watt target the core keeps after the first ERG visit
//     shows the same `StatTarget` cell. The stats column also keeps the
//     `CurrentBlock` card (ride name and mode line, empty duration/zone, no
//     progress fill) and the trio's third cell is `ELAPSED` in both modes
//     (operator report 2026-12-20: the ride time was nowhere on the wide
//     screen in SIM). The wide topbar names `Free ride · Manual …`. Neither
//     free-ride stepper shows a bounds line (`bounds: ""`, operator report
//     2026-12-20: „25 bis 1500 Watt unten unter der Wattzahl — weg damit")
//     and neither shows a label line (issue 349): the gear stepper is the
//     same 44 px box as the ERG watt stepper, with `/ 9` inline and the
//     subject `RESISTANCE` carried as the controls' accessible `name`.
//     The compact 04 puts the same stepper in its control band, with the
//     target readout beside it in ERG. No scale control anywhere on a free
//     ride (no plan), no progress bar, no `Next`.
//
// The live trace and the plan watts: the read DTO carries both. The wide
// screen hands `live.graph.samples` (`LiveSampleDto[]`, every recorded sample
// stamped with the plan clock `planTMs` — the core neither decimates nor cuts
// it at the plan span, cadence never included — LIVE-10) straight to
// `<sb-ride-graph>` and keeps no 1 Hz buffer of its own, so a missed poll or
// a reload leaves no hole the DTO does not already carry. A ride that runs
// past the plan end keeps its samples past the plan end and the graph's x
// axis grows with the ridden time (ISSUE-332).
// The plan segments carry `overview[].targetW` (a block's mean) and its
// resolved endpoints `fromW`/`toW`; the current-block line names a ramp's
// endpoints (`124 → 158 W · 55–70 % FTP`) and a steady block's single figure
// (`203 W · 90 % FTP`), and the TARGET labels carry the range — the screen
// projects no domain figure (ADR-0006, ISSUE-324).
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
//   - Free-ride progress bar: LIVE-11 asked for a neutral elapsed bar while
//     WKT-26 and the `07` frame draw no bar; LIVE-11 was amended 2026-12-24
//     (issue 348) to name no bar at all, and the unused `free-ride` variant
//     of `<sb-zone-progress-bar>` is removed.
//   - Free-ride header sub line: the `07` frame draws `Free ride` /
//     `Manual resistance`; the DTO carries no free-ride name, so the screen
//     falls back to the catalogue's `Free ride` when `name` is empty.
//   - The pause target (`TARGET · 20 % HOLD` / `writtenTargetW`) is rendered
//     from the DTO's `writtenTargetW`; a DTO without it falls back to
//     `targetW` so the readout never blanks.
import "./Workout.css";
import "../lib/compactFooterBar.css";
import "../lib/wideActionBar.css";
import { BottomBarTwoAction } from "../components/BottomBarTwoAction";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { ChartPanel } from "../components/ChartPanel";
import { CurrentBlock } from "../components/CurrentBlock";
import { DialogDanger } from "../components/DialogDanger";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { Notice } from "../components/Notice";
import { NoticeBadge } from "../components/NoticeBadge";
import { NoticeDialog } from "../components/NoticeDialog";
import { OverviewStrip } from "../components/OverviewStrip";
import { RideTopbar } from "../components/RideTopbar";
import { ScaleStepper } from "../components/ScaleStepper";
import { SegmentedControl, type ControlMode } from "../components/SegmentedControl";
import { StatPower } from "../components/StatPower";
import { StatTarget } from "../components/StatTarget";
import { StatTrio } from "../components/StatTrio";
import { Stepper } from "../components/Stepper";
import { t } from "../copy/strings";
import {
  setScreenAwake,
  type ClusterSessionDto,
  type ErrorDto,
  type LiveReadoutDto,
  type NoticeDto,
  type SessionStateDto
} from "../ipc";
import { SbElement, setAttributeIfChanged, setHiddenIfChanged } from "../lib/element";
import { createIconButton } from "../lib/iconButton";
import { LeadInCountdown } from "../lib/leadInCountdown";
import { createSpinner } from "../lib/spinner";
import { tones } from "../lib/tone";
import { Gauge } from "../ride/Gauge";
import { RideGraph, type GraphWindowMode } from "../ride/RideGraph";
import { RideHeader } from "../ride/RideHeader";
import { ZoneProgressBar } from "../ride/ZoneProgressBar";
import type { ScreenContext } from "./screen";
import {
  WORKOUT_ACTIONS,
  requestedControlMode,
  requestedGraphWindow,
  steppedValue,
  workoutActionDetail
} from "./workout/actions";
import { blockDurationMs, isLastBlock } from "./workout/clock";
import {
  ACK_TIMEOUT_MS,
  isNonMainSession,
  notAppliedClusterNotice,
  pendingAcknowledged,
  pendingControl,
  queuedClusterNotice,
  renderClusterChips,
  renderRoleSlot,
  sameClusterSession,
  type ClusterNotice,
  type PendingAction,
  type PendingControl,
  type PendingRequest
} from "./workout/cluster";
import { renderActionBar, renderSteppers } from "./workout/controlZone";
import {
  renderEndDecision,
  renderLeaveGuard,
  renderPauseOverlay
} from "./workout/dialogs";
import {
  renderGauge,
  renderHeader,
  renderMetricRows,
  renderProgressBar
} from "./workout/instruments";
import {
  activeAnnouncement,
  applyNoticeDialog,
  noticeOccurrence,
  primaryNotice,
  renderNoticeBadge,
  renderRail,
  showClusterNoticeRow,
  showHintNoticeRow,
  showStandingNoticeRow
} from "./workout/notices";
import {
  bandChildren,
  ensureChildren,
  makeMetricRow,
  makeTimeRow,
  workoutLayoutKey,
  workoutRenderState,
  workoutScreenChildren,
  type WideParts,
  type WorkoutParts,
  type WorkoutRenderState
} from "./workout/parts";
import {
  commandHintFor,
  isFreeRide,
  modeHintFor,
  modeOf,
  pollHintFor,
  targetReadoutW,
  wideBaseName,
  type ModeHint
} from "./workout/readouts";
import {
  renderWideChart,
  renderWideCurrent,
  renderWidePower,
  renderWideTarget,
  renderWideTrio,
  renderWideTopbar
} from "./workout/wide";

// The screen module keeps its public export surface: the helpers live in the
// concern modules beside it (ui/src/screens/workout/) and are re-exported here.
export { WORKOUT_ACTIONS } from "./workout/actions";
export {
  NOTICE_COOLDOWN_MS,
  activeAnnouncement,
  isActiveNotice,
  noticeCooldownMs,
  noticeCountdownSeconds,
  noticeOccurrenceKey,
  noticeRemainingMs,
  noticeSummary,
  noticeTone,
  primaryNotice,
  standingNotice
} from "./workout/notices";
export {
  GEAR_MAX,
  GEAR_MIN,
  GEAR_STEP,
  commandHintFor,
  freeRideSubtitle,
  headerBlockName,
  headerTargetLabel,
  isFreeRide,
  liveToleranceW,
  metricLabel,
  modeHintFor,
  modeOf,
  pauseContext,
  powerDeltaLine,
  resumeSeconds,
  targetReadoutW,
  wideBlockSub,
  wideTargetLabel
} from "./workout/readouts";
export {
  blockDurationMs,
  blockProgressPermille,
  isLastBlock,
  planTotalMs,
  workoutClock
} from "./workout/clock";
export type {
  ClusterChip,
  ClusterNotice,
  PendingAction,
  PendingControl,
  PendingRequest
} from "./workout/cluster";
export type { NoticeSummary } from "./workout/notices";
export type { ModeHint } from "./workout/readouts";
export type { WorkoutClock } from "./workout/clock";

const SVG_NS = "http://www.w3.org/2000/svg";
/** Four-corner brackets on the 4/20 frame, arms toward the centre: expand. */
const FULLSCREEN_ICON_ENTER = "M9 4 H4 V9 M15 4 H20 V9 M20 15 V20 H15 M9 20 H4 V15";
/** The same brackets pulled inward to the 8/16 frame, arms out: exit. */
const FULLSCREEN_ICON_EXIT = "M4 8 H8 V4 M20 8 H16 V4 M20 16 H16 V20 M4 16 H8 V20";

/** The toggle's inline four-corner-bracket icon, one <path> whose `d` swaps. */
function fullscreenIcon(pressed: boolean): SVGSVGElement {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("class", "sb-screen-workout__fullscreen-icon");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.5");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("focusable", "false");
  const path = document.createElementNS(SVG_NS, "path");
  path.setAttribute("d", pressed ? FULLSCREEN_ICON_EXIT : FULLSCREEN_ICON_ENTER);
  svg.append(path);
  return svg;
}

export class ScreenWorkout extends SbElement {
  static readonly observedAttributes = ["wide"];
  static override readonly booleanAttributes = ["wide"];

  #dto: SessionStateDto | null = null;
  #parts: WorkoutParts | null = null;
  #layoutKey = "";
  #coreMode: ControlMode | null = null;
  #modeOverride: ControlMode | null = null;
  // The hint of the last refused mode switch (operator report 2026-12-20):
  // the switch falls back to the DTO's mode and the cause sits in the reserved
  // notice box until dismissed, the next mode request or a core mode change.
  #modeHint: ModeHint | null = null;
  // A stretch of failed session polls (issue 287): the ride keeps its last DTO and
  // the poll retries; this hint shares the reserved notice box and is cleared
  // by the next successful poll (`pollRestored`).
  #pollHint: ModeHint | null = null;
  // The notice announcement on screen (UI-14): the occurrence key the last
  // render saw, and the occurrence the rider dismissed (scrim tap or an action
  // slot) — the same occurrence never reopens by itself, a fresh one does.
  #noticeKey = "";
  #noticeDismissedKey = "";
  // The notice the wide rail's fixed Pause/Sim slots act on (NTC-04): the
  // notice row the rail currently shows, when it is actionable. Cleared when
  // the rail has no actionable notice, so a slot can never carry a stale id.
  #railActionNoticeId: string | null = null;
  // The guarded mid-workout leave (UI-22, PLT-16): the exit control opens the
  // DialogDanger; while it stands the ride keeps recording (the poll runs on,
  // no command is sent) until the athlete confirms or cancels.
  #leaveOpen = false;
  // The short-ride end dialog (SYNC-18, issue 588): opened only when the core
  // answered the paused card's `End workout` with `decisionRequired`. While it
  // stands it is the one dialog on screen; the paused card behind it is hidden
  // and the ride keeps its paused snapshot (nothing is sent until the answer).
  #endDecisionOpen = false;
  // The wide L03 composition (UI-20): the layout flag, its elements and the
  // chart's window mode (the screen owns it — the graph is stateless). The
  // live trace comes from the read DTO (`live.graph.samples`), not a buffer.
  #wide = false;
  #wideParts: WideParts | null = null;
  #graphWindow: GraphWindowMode = "whole";
  // ---- the cluster surfaces (Cluster-Session CS-13) -------------------------
  // The session block of the shell's 1 Hz `cluster_state` read: the role
  // slot word, the bottom-bar chips and the cluster notice. null = no session
  // (a standalone ride shows no slot, no chips and no cluster notice).
  #clusterSession: ClusterSessionDto | null = null;
  // A control pressed on a non-Main (PLT-03, CLU-10): the ring stays on the
  // pressed control until the Main's acknowledgement shows in the polled DTO,
  // and one quiet `not applied` notice takes its place after ACK_TIMEOUT_MS.
  #pending: PendingControl | null = null;
  #pendingTimer: ReturnType<typeof setTimeout> | null = null;
  // The quiet `not applied` notice of a press that was never acknowledged.
  #clusterNotice: ClusterNotice | null = null;
  // The one pending ring (ring plus the `Applying…` word beside it).
  #pendingRing: HTMLSpanElement | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  /** True when the screen draws its wide L03 Ride composition (UI-20). */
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

  /**
   * Mirror the shell's window-fullscreen state onto the wide toggle (issue
   * 794): the shell owns the state and calls `reflectFullscreen` once it
   * settles. A compact screen builds no wide parts, so this paints nothing.
   */
  applyFullscreen(): void {
    if (this.#wideParts === null) return;
    this.syncFullscreenButton();
  }

  /** Write the fullscreen toggle's accessible name, glyph and pressed state. */
  private syncFullscreenButton(): void {
    const { fullscreen } = this.ensureWideParts();
    const on = fullscreenOn;
    fullscreen.button.setAttribute("aria-pressed", String(on));
    fullscreen.button.setAttribute(
      "aria-label",
      t(on ? "screens.workout.fullscreen.exitLabel" : "screens.workout.fullscreen.label")
    );
    const path = fullscreen.glyph.querySelector("path");
    path?.setAttribute("d", on ? FULLSCREEN_ICON_EXIT : FULLSCREEN_ICON_ENTER);
  }

  /** The cluster session block of the shell's 1 Hz `cluster_state` read (CS-13). */
  get clusterSession(): ClusterSessionDto | null {
    return this.#clusterSession;
  }

  set clusterSession(value: ClusterSessionDto | null) {
    const next = value ?? null;
    // An unchanged 1 Hz read writes nothing (NFR-50: the ride's DOM stays
    // still across the repeated session reads).
    if (sameClusterSession(next, this.#clusterSession)) return;
    this.#clusterSession = next;
    // Leaving the non-Main side of the session ends a wait for an
    // acknowledgement: the roles may have moved while the press was pending.
    if (!isNonMainSession(this.#clusterSession) && this.#pending !== null) this.clearPending();
    this.requestRender();
  }

  /** True while the session runs on another member (the pending-control rule, PLT-03). */
  get nonMain(): boolean {
    return isNonMainSession(this.#clusterSession);
  }

  /** The pending press of a control on a non-Main, or null. */
  get pending(): PendingControl | null {
    return this.#pending;
  }

  /** The chart's window as the rider last chose it (`whole` is the L03 default). */
  get graphWindow(): GraphWindowMode {
    return this.#graphWindow;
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
        this.#modeHint = null;
      }
    }
    this.#dto = value;
    // PLT-03: the pressed control is acknowledged when the polled state shows
    // what the press asked for — never before (no optimistic apply).
    if (this.#pending !== null && pendingAcknowledged(this.#pending, value)) {
      this.clearPending();
    }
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

  /** The hint of the last refused mode switch, or null. */
  get modeHint(): ModeHint | null {
    return this.#modeHint;
  }

  /**
   * A `set_control_mode` request was refused (operator report 2026-12-20):
   * drop the optimistic switch so the control follows the DTO's mode again and
   * name the cause in the reserved notice box. The shell never enters its
   * error state for a mode switch, so the ride keeps polling and recording.
   */
  rejectMode(error: Partial<ErrorDto> | null | undefined): void {
    this.#modeOverride = null;
    this.#modeHint = modeHintFor(error);
    this.requestRender();
  }

  /**
   * A ride command was refused (review 280, D3: a refused scale step, pause,
   * resume or Next): the ride stays mounted, the screen falls back to the last
   * DTO it was given and the cause sits in the reserved notice box — the same
   * pattern as a refused mode switch, without touching the mode override.
   */
  rejectCommand(error: Partial<ErrorDto> | null | undefined): void {
    this.#modeHint = commandHintFor(error);
    this.requestRender();
  }

  /**
   * N consecutive session polls failed (issue 287): the ride keeps rendering its
   * last snapshot and the poll keeps retrying; the warning takes the reserved
   * notice box. Never a shell error state.
   */
  pollLost(): void {
    this.#pollHint = pollHintFor();
    this.requestRender();
  }

  /** The next successful poll clears the poll warning (issue 287). */
  pollRestored(): void {
    if (this.#pollHint === null) return;
    this.#pollHint = null;
    this.requestRender();
  }

  /**
   * A ride command was accepted (issue 287): the last refusal hint is spent, so the
   * reserved notice box returns to the DTO's own notices.
   */
  confirmCommand(): void {
    if (this.#modeHint === null) return;
    this.#modeHint = null;
    this.requestRender();
  }

  /**
   * The shell ran a `set_control_mode` request to its end and the core's
   * answer is already applied (`dto`): the optimistic override is spent and
   * the switch follows the DTO's mode again (operator report 2026-12-20,
   * v0.1.8). Without this a request the shell could not run kept the override
   * painted, and the active segment then swallowed every further tap.
   */
  confirmMode(): void {
    if (this.#modeOverride === null) return;
    this.#modeOverride = null;
    this.requestRender();
  }

  /**
   * A control was pressed on a non-Main (PLT-03, CLU-10): the pressed control
   * shows the pending ring and nothing is applied optimistically. The ring
   * clears when the polled DTO shows the state the press asked for — the
   * Main's acknowledgement — or the quiet `not applied` notice takes over
   * after ACK_TIMEOUT_MS. Returns false when the press names no state to
   * wait for (an unknown action, a Next without a block index, a mode-less
   * switch).
   */
  beginPending(name: string, request: PendingRequest): boolean {
    const pending = pendingControl(name, request, this.#dto, Date.now());
    if (pending === null) return false;
    this.#pending = pending;
    this.#clusterNotice = null;
    this.armPendingTimer();
    this.requestRender();
    return true;
  }

  /** Dismiss the quiet `not applied` notice (a tap on the reserved row). */
  dismissClusterNotice(): void {
    if (this.#clusterNotice === null) return;
    this.#clusterNotice = null;
    this.requestRender();
  }

  /** Drop a pending press and the local notice (the screen is going away). */
  cancelPending(): void {
    this.clearPending();
    this.#clusterNotice = null;
  }

  private armPendingTimer(): void {
    this.clearPendingTimer();
    this.#pendingTimer = setTimeout(() => this.pendingTimedOut(), ACK_TIMEOUT_MS);
  }

  private clearPendingTimer(): void {
    if (this.#pendingTimer === null) return;
    clearTimeout(this.#pendingTimer);
    this.#pendingTimer = null;
  }

  /** Drop the pending press without a notice (acknowledged, or the role moved). */
  private clearPending(): void {
    this.clearPendingTimer();
    this.#pending = null;
  }

  /**
   * The Main never acknowledged within the budget (PLT-03): the ring stops
   * and one quiet notice says the action was not applied, while the screen
   * stays as it was — nothing was applied optimistically in the first place.
   */
  private pendingTimedOut(): void {
    this.#pendingTimer = null;
    if (this.#pending === null) return;
    this.#pending = null;
    this.#clusterNotice = notAppliedClusterNotice();
    this.requestRender();
  }

  /** The cluster notice the reserved surfaces show, or null (CS-13). */
  private currentClusterNotice(): ClusterNotice | null {
    return queuedClusterNotice(this.#clusterSession, this.#clusterNotice);
  }

  /** True while the guarded mid-workout leave dialog stands (UI-22, PLT-16). */
  get leaveOpen(): boolean {
    return this.#leaveOpen;
  }

  /**
   * Open the guarded mid-workout leave dialog (UI-22, PLT-16). The exit
   * control (the wide RideTopbar glyph, the shell's back request) calls this;
   * nothing is sent to the core, so the ride keeps recording behind the card
   * until the athlete confirms (`leave`) or cancels (`stay`).
   */
  requestExit(): void {
    if (this.#leaveOpen) return;
    this.#leaveOpen = true;
    this.requestRender();
  }

  /** True while the short-ride end dialog stands (SYNC-18, issue 588). */
  get endDecisionOpen(): boolean {
    return this.#endDecisionOpen;
  }

  /**
   * Open the short-ride end dialog (SYNC-18, issue 588). The shell calls this
   * only when the core answered the paused card's `End workout` with
   * `decisionRequired`: the screen computes no duration and holds no threshold
   * (ADR-0006). Two actions and no exit — `discard` and `save` are re-emitted
   * for the shell's `resolve_end_decision`.
   */
  requestEndDecision(): void {
    if (this.#endDecisionOpen) return;
    this.#endDecisionOpen = true;
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-screen-workout");
    const parts = this.ensureParts();
    const dto = this.#dto;
    const live = dto?.live ?? null;
    const state = workoutRenderState(dto, live, this.controlMode);

    this.syncRootAttributes(state);
    setAttributeIfChanged(this, "data-cluster-role", this.#clusterSession?.role ?? "");
    setAttributeIfChanged(this, "data-pending", this.#pending === null ? "" : this.#pending.action);
    this.syncLayout(parts, state.freeRide, state.mode, state.hasFreeTarget, state.hasResistance, state.hasTarget);

    // The top row: the ride header (LIVE-01, LIVE-04) and the ERG↔SIM switch
    // in its right-hand space (WKT-29, WKT-18).
    renderHeader(parts, dto, state);

    // The gauge (UI-11) — the same instrument as a planned ride (LIVE-01,
    // LIVE-02): greyed while no watt target exists, and live with the band,
    // the dot and the delta once one does (manual target, issue 348). The
    // tolerance band half width comes from the read contract
    // (`live.toleranceW`, ERG-02), never computed in the UI. The effective-FTP
    // suffix belongs to the planned ride; a manual target shows the plain
    // delta.
    renderGauge(parts, dto, live, state);

    // The notice badge in the gauge's free upper-right space (NTC-02).
    renderNoticeBadge(parts, live);

    // The standing status row (NTC-01, UI-14): the `Notice` row for a
    // condition that outlasts its announcement — no action slots, reopens the
    // announcement on tap. It sits in the gauge's free lower band
    // (fixes-2026-12-13-anchor: gauge-local 228, 8 px above the clip edge),
    // absolutely placed, so a standing state never moves the gauge, the
    // progress bar or the value rows (NFR-27). Attached only while it stands;
    // on the laptop the reserved rail carries it instead (NTC-02). With two
    // conditions open the actionable one takes the row (its Pause/Sim slots
    // must stay reachable); the badge counts them all.
    this.renderNoticeRow(parts, live);

    // The 8 s announcement on the dialog (NTC-02, NTC-04, UI-14). A fresh
    // occurrence opens it by itself; the rider's dismissal holds for that
    // occurrence only; the countdown is always clearsAtMs − elapsedMs, so
    // nothing the dialog does pauses or extends the cooldown, and at the
    // deadline the announcement is gone and the dialog closes with no tap.
    this.renderAnnouncement(parts, dto, live, state);

    // The zone progress bar directly under the gauge (LIVE-11) — plan rides
    // only: a free ride mounts no bar of any kind (WKT-26, LIVE-11 amended
    // 2026-12-24). Its cursor reads the one workout clock, like the graph
    // playhead. The clock is sampled once per render pass, so every consumer
    // sees the same position.
    renderProgressBar(parts, dto, live, state.freeRide);

    // The four-row / ten-number body (LIVE-01) with the LIVE-06 stale markers.
    renderMetricRows(parts, dto, live, state.freeRide);

    // The control band (compact 04): in SIM the shared `Stepper` carries the
    // gear with the target readout beside it on a planned ride (WKT-26, issue 346)
    // and alone on a free ride; in ERG a planned ride carries the ScaleStepper
    // (WKT-29) and a free ride the manual ERG watt target with the readout
    // beside it (bounds, step and value from the DTO). In the wide composition
    // the same two stepper elements sit in the footer and the planned ride's
    // target lives in the `StatTarget` cell.
    renderSteppers(parts, dto, live, state);

    // The action bar: Next | Pause on a planned ride (forward only — no
    // Previous anywhere), Pause only on a free ride (the 07 frame). On the
    // last block there is nothing to skip to, so Next stays visible but is
    // disabled (operator report 2026-12-20: skipping past the last block
    // crashed the app with "there is no next block").
    renderActionBar(parts, dto, state.freeRide);

    // The DSN-14 paused / resuming card over the frozen screen.
    renderPauseOverlay(parts, dto, live, state, this.#endDecisionOpen);

    // The guarded mid-workout leave (UI-22, PLT-16): the DialogDanger over the
    // real screen. No command is sent while it stands, so the poll keeps
    // updating the ride behind it (it keeps recording) until confirm or
    // cancel — cancel simply closes the card and the clock carries on. The
    // shell is attached only while the guard stands, so a ride that is not
    // being left carries no dialog element at all (the wide L03 "no dialog on
    // the laptop" contract, NTC-02).
    renderLeaveGuard(parts, this.#leaveOpen, this);

    // The short-ride end dialog (SYNC-18, issue 588): the Discard/Save answer
    // the shell asked for after the core's `decisionRequired`.
    renderEndDecision(parts, this.#endDecisionOpen, this);

    // The wide L03 block (UI-20) renders from the same DTO pass.
    if (this.#wide) {
      this.renderWide(dto, live, state.freeRide, dto === null ? 0 : dto.elapsedMs, state.targetW);
    }

    // The pending ring of a control pressed on a non-Main (CS-13, PLT-03).
    this.syncPendingRing();
  }

  /** The one pending ring element (ring plus the word beside it, style-guide 11). */
  private ensurePendingRing(): HTMLSpanElement {
    if (this.#pendingRing !== null) return this.#pendingRing;
    const ring = document.createElement("span");
    ring.className = "sb-screen-workout__pending";
    ring.setAttribute("role", "status");
    const spinner = createSpinner("sb-screen-workout__pending-ring");
    const word = document.createElement("span");
    word.className = "sb-screen-workout__pending-word";
    word.textContent = t("screens.workout.cluster.pending.applying");
    ring.append(spinner, word);
    this.#pendingRing = ring;
    return ring;
  }

  /** Move the pending ring onto the pressed control, or take it off the DOM. */
  private syncPendingRing(): void {
    const pending = this.#pending;
    if (pending === null) {
      this.#pendingRing?.remove();
      return;
    }
    const ring = this.ensurePendingRing();
    const host = this.pendingHost(pending.action);
    if (host === null) {
      ring.remove();
      return;
    }
    if (ring.parentElement !== host) host.append(ring);
  }

  /** The control a pending press sits on: the pressed bar slot, stepper or mode switch. */
  private pendingHost(action: PendingAction): HTMLElement | null {
    const parts = this.#parts;
    if (parts === null) return null;
    switch (action) {
      case "pause":
      case "resume":
        return (
          parts.actions.querySelector<HTMLElement>(".sb-bottom-bar-two-action__slot-primary") ??
          parts.actions
        );
      case "next":
        return (
          parts.actions.querySelector<HTMLElement>(".sb-bottom-bar-two-action__slot-secondary") ??
          parts.actions
        );
      case "scale":
        return parts.scale;
      case "target":
      case "gear":
        return parts.freeStepper;
      case "mode":
        return parts.mode;
    }
  }

  /** Mirror the render state on the root: ride kind, layout width and stepper. */
  private syncRootAttributes(state: WorkoutRenderState): void {
    setAttributeIfChanged(this, "data-ride", state.freeRide ? "free" : "plan");
    setAttributeIfChanged(this, "data-layout", this.#wide ? "wide" : "compact");
    setAttributeIfChanged(this, "data-free-stepper", state.hasGearStepper ? "true" : "false");
  }

  /** The local hint in force: a refused switch / command or a poll warning. */
  private currentHint(): ModeHint | null {
    return this.#modeHint ?? this.#pollHint;
  }

  /** The standing status row in the gauge's free lower band (NTC-01, UI-14). */
  private renderNoticeRow(parts: WorkoutParts, live: LiveReadoutDto | null): void {
    const hint = this.currentHint();
    if (hint !== null) {
      showHintNoticeRow(parts, hint);
      return;
    }
    const standing = this.#wide ? null : primaryNotice(live?.notices);
    if (standing !== null) {
      showStandingNoticeRow(parts, standing);
      return;
    }
    // CLU-12: a cluster notice queues behind an open core notice (the ERG
    // setpoint notice) — it takes the reserved row only while none stands.
    const cluster = this.currentClusterNotice();
    if (cluster !== null) {
      showClusterNoticeRow(parts, cluster);
      return;
    }
    parts.noticeRow.remove();
  }

  /** The 8 s announcement on the dialog (NTC-02, NTC-04, UI-14). */
  private renderAnnouncement(
    parts: WorkoutParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    state: WorkoutRenderState
  ): void {
    const announcement = activeAnnouncement(live?.notices, dto?.elapsedMs);
    const occurrenceKey = noticeOccurrence(announcement);
    this.trackNoticeOccurrence(occurrenceKey);
    const showNotice = this.noticeAnnouncementVisible(occurrenceKey, announcement, state.pauseOverlay);
    setHiddenIfChanged(parts.noticeShell, !showNotice);
    if (showNotice && announcement !== null) {
      applyNoticeDialog(parts, announcement, dto?.elapsedMs);
    }
  }

  /** A fresh occurrence resets the rider's dismissal of the last one. */
  private trackNoticeOccurrence(occurrenceKey: string): void {
    if (occurrenceKey === this.#noticeKey) return;
    this.#noticeKey = occurrenceKey;
    this.#noticeDismissedKey = "";
  }

  private noticeAnnouncementVisible(
    occurrenceKey: string,
    announcement: NoticeDto | null,
    pauseOverlay: boolean
  ): boolean {
    if (announcement === null) return false;
    if (this.#wide) return false;
    if (this.#noticeDismissedKey === occurrenceKey) return false;
    return !pauseOverlay;
  }

  // ---- wide L03 Ride (UI-20) ------------------------------------------------

  /** Fill the wide topbar, stats column, chart panel and reserved notice rail. */
  private renderWide(
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    freeRide: boolean,
    elapsedMs: number,
    targetW: number | null
  ): void {
    const wide = this.ensureWideParts();
    const mode = this.controlMode;
    const hasTarget = targetW !== null;
    const baseName = wideBaseName(dto, freeRide);
    const readoutW = targetReadoutW(dto);
    const durationMs = freeRide ? null : blockDurationMs(dto, live);

    renderWideTopbar(wide, freeRide, mode, baseName);
    renderWidePower(wide, dto, live, freeRide, hasTarget, targetW);
    renderWideTarget(wide, dto, live, freeRide, hasTarget, readoutW);
    renderWideTrio(wide, live, freeRide, elapsedMs, durationMs);
    renderWideCurrent(wide, dto, live, freeRide, mode, baseName, durationMs);
    renderWideChart(wide, dto, live, freeRide, elapsedMs, this.#graphWindow);
    // The cluster surfaces of the wide ride (CS-13): the topbar role/state
    // slot and the bottom-bar peripheral chips with score, capability word
    // and `via <device>`; both hide without a session (no cluster chrome on a
    // standalone ride).
    renderRoleSlot(wide, this.#clusterSession);
    renderClusterChips(wide, this.#clusterSession);
    this.renderRail(live?.notices);
  }

  /**
   * The reserved notice rail (NTC-02, NTC-04, NFR-27, NFR-30, requirements
   * §9.6): the graph's rail state and the notice its slots act on. The rail
   * function itself lives in `workout/notices.ts`.
   */
  private renderRail(notices: ReadonlyArray<NoticeDto> | null | undefined): void {
    const wide = this.ensureWideParts();
    const outcome = renderRail(wide, notices, this.currentHint(), this.currentClusterNotice());
    this.#railActionNoticeId = outcome.noticeId;
    wide.graph.railState = outcome.state;
  }

  // ---- layout ---------------------------------------------------------------

  /**
   * Plan rides mount the progress bar and the control band; a free ride drops
   * the progress bar (WKT-26, LIVE-11 amended 2026-12-24: no plan strip, no
   * progress bar of any kind) and shows the shared stepper band only while its
   * manual control has a DTO value (the ERG watt-target in ERG, the resistance
   * in SIM) — attach/detach instead of `hidden`, so a ride without the control
   * holds neither element. Since issue 346 a planned ride's SIM band carries the
   * same gear stepper (with the target readout beside it) and its ERG band keeps
   * the ScaleStepper. Since issue 348 a SIM free ride with its reference watt
   * target keeps the wide `StatTarget` card (and the current-block card stays in
   * both widths). The bar's and steppers' elements keep their identity across
   * the layouts.
   */
  private syncLayout(
    parts: WorkoutParts,
    freeRide: boolean,
    mode: ControlMode,
    hasFreeTarget: boolean,
    hasResistance: boolean,
    hasTarget: boolean
  ): void {
    const key = workoutLayoutKey(
      this.#wide,
      freeRide,
      mode,
      hasFreeTarget,
      hasResistance,
      hasTarget
    );
    if (key === this.#layoutKey) return;
    this.#layoutKey = key;
    if (this.#wide) {
      this.applyWideLayout(parts, freeRide, mode, hasTarget, hasFreeTarget || hasResistance, hasResistance);
      return;
    }
    ensureChildren(parts.band, bandChildren(parts, freeRide, mode, hasFreeTarget, hasResistance));
    this.replaceChildren(
      ...workoutScreenChildren(parts, freeRide, hasFreeTarget || hasResistance)
    );
  }

  /**
   * The wide L03 Ride composition (UI-20): the full-screen topbar, the body
   * grid (stats column 360 | chart column 984), the bottom bar (Next | Pause,
   * the ScaleStepper and the one mode switch at the right) and the DSN-14
   * scrim. The phone-only parts (ride header, gauge, badge, band, notice
   * dialog) are never attached; the reserved rail takes the place of the
   * notice dialog (NTC-02). The elements handed to the shared rail/panel slots
   * are appended once — render() never clears them. On a free ride the stats
   * column carries `StatPower`, the `StatTarget` cell while a watt target
   * exists (enforced in ERG, the kept reference in SIM, issue 348), the
   * `ELAPSED` trio and the `CurrentBlock` card (issue 348: the same four
   * cards as a workout), the chart is the plan-less live graph (no overview
   * strip) and the footer carries the free ride's stepper (WKT-26). A planned
   * ride in SIM keeps the target cell and puts the gear stepper in the footer
   * slot the ScaleStepper holds in ERG (issue 346).
   */
  private applyWideLayout(
    parts: WorkoutParts,
    freeRide: boolean,
    mode: ControlMode,
    hasTarget: boolean,
    hasGearStepper: boolean,
    hasResistance: boolean
  ): void {
    const wide = this.ensureWideParts();

    const statsChildren: HTMLElement[] = [wide.power];
    if (!freeRide || hasTarget) statsChildren.push(wide.target);
    statsChildren.push(wide.trio, wide.current);
    ensureChildren(wide.stats, statsChildren);

    if (wide.graph.parentElement !== wide.panel.plotSlot) wide.panel.plotSlot.append(wide.graph);
    if (wide.railContent.parentElement !== wide.graph.railSlot) {
      wide.graph.railSlot.append(wide.railContent);
    }
    ensureChildren(wide.chart, freeRide ? [wide.panel] : [wide.panel, wide.overview]);

    // The footer (issue 789): Next | Pause at the left, the cluster chips
    // centred on the bar, the stepper right of the chips and the one ERG|SIM
    // switch at the right end (operator report 2026-12-20: the scale control
    // moved out of the topbar into the footer). A free ride has no scale
    // control (WKT-29); its manual target or resistance stepper takes the
    // same slot — as the gear stepper does on a planned ride in SIM
    // (issue 346).
    const endChildren: HTMLElement[] = [];
    if (!freeRide && mode === "sim") {
      if (hasResistance) endChildren.push(parts.freeStepper);
    } else if (!freeRide) {
      endChildren.push(parts.scale);
    } else if (hasGearStepper) {
      endChildren.push(parts.freeStepper);
    }
    endChildren.push(parts.mode);
    ensureChildren(wide.barEnd, endChildren);
    // The cluster chips sit centred between the two side clusters (DSN-10:
    // the chips row is the during-ride surface; hidden while the inventory
    // is empty, so a standalone ride keeps the bar it always had).
    ensureChildren(wide.bar, [parts.actions, wide.chips, wide.barEnd]);
    ensureChildren(wide.body, [wide.stats, wide.chart]);
    this.replaceChildren(wide.top, wide.body, wide.bar, parts.scrim);
  }

  /** Build the wide L03 elements once (UI-20). */
  private ensureWideParts(): WideParts {
    if (this.#wideParts !== null) return this.#wideParts;

    const top = document.createElement("div");
    top.className = "sb-screen-workout__wide-top";

    const topbar = document.createElement("sb-ride-topbar") as RideTopbar;
    topbar.classList.add("sb-screen-workout__topbar");

    // The fullscreen toggle (#658, #691): a ride-header control, so the contract
    // RideTopbar owns the slot. The button is appended into the topbar's
    // trailing slot — the header's `--color-bg-surface` is its backdrop at rest
    // and the 1 px bottom hairline now runs the full width. Glyph-only, 44 px
    // at analysis density, 24 px end inset from the topbar's own padding.
    const fullscreen = createIconButton(
      "sb-screen-workout__fullscreen",
      "sb-screen-workout__fullscreen-glyph",
      t("screens.workout.fullscreen.label"),
      fullscreenIcon(false)
    );
    fullscreen.button.addEventListener("click", () =>
      this.emit("sb-action", { name: WORKOUT_ACTIONS.fullscreen })
    );
    topbar.trailingSlot.append(fullscreen.button);

    // The topbar role/state slot (CS-13): `Main`, `Mirrored · <device> leads`,
    // `Main · no write`, `Record only`, `reconnecting cluster` — absolutely
    // positioned in the topbar row, so the ride's value row and chart plot
    // area keep their boxes in every state (NFR-27, NFR-50).
    const roleSlot = document.createElement("span");
    roleSlot.className = "sb-screen-workout__role";
    roleSlot.hidden = true;
    top.append(topbar, roleSlot);

    const body = document.createElement("div");
    body.className = "sb-screen-workout__wide-body";

    const stats = document.createElement("aside");
    stats.className = "sb-screen-workout__wide-stats";

    const power = document.createElement("sb-stat-power") as StatPower;
    power.classList.add("sb-screen-workout__wide-power");

    const target = document.createElement("sb-stat-target") as StatTarget;
    target.classList.add("sb-screen-workout__wide-target");

    const trio = document.createElement("sb-stat-trio") as StatTrio;
    trio.classList.add("sb-screen-workout__wide-trio");

    const current = document.createElement("sb-current-block") as CurrentBlock;
    current.classList.add("sb-screen-workout__wide-current");

    const chart = document.createElement("section");
    chart.className = "sb-screen-workout__wide-chart";

    const panel = document.createElement("sb-chart-panel") as ChartPanel;
    panel.classList.add("sb-screen-workout__wide-panel");

    const graph = document.createElement("sb-ride-graph") as RideGraph;
    graph.classList.add("sb-screen-workout__wide-graph");

    const overview = document.createElement("sb-overview-strip") as OverviewStrip;
    overview.classList.add("sb-screen-workout__wide-overview");

    const bar = document.createElement("div");
    bar.className = "sb-screen-workout__wide-bar sb-wide-action-bar";

    const chips = document.createElement("div");
    chips.className = "sb-screen-workout__chips";
    chips.hidden = true;

    const barEnd = document.createElement("div");
    barEnd.className = "sb-screen-workout__wide-bar-end";

    // The reserved notice rail's content (§9.6, NTC-04): one Notice row, the
    // `N open` queue count and the two fixed action slots Pause then Sim.
    const railContent = document.createElement("div");
    railContent.className = "sb-screen-workout__rail";

    const railNotice = document.createElement("sb-notice") as Notice;
    railNotice.classList.add("sb-screen-workout__rail-notice");
    railNotice.hidden = true;

    const railCount = document.createElement("span");
    railCount.className = "sb-screen-workout__rail-count";
    railCount.hidden = true;

    const railPause = document.createElement("sb-button-primary") as ButtonPrimary;
    railPause.classList.add("sb-screen-workout__rail-slot", "sb-screen-workout__rail-pause");
    railPause.applyProps({ label: t("common.pause"), action: WORKOUT_ACTIONS.pause });
    railPause.hidden = true;

    const railSim = document.createElement("sb-button-secondary") as ButtonSecondary;
    railSim.classList.add("sb-screen-workout__rail-slot", "sb-screen-workout__rail-sim");
    railSim.applyProps({ label: t("common.sim"), action: WORKOUT_ACTIONS.sim });
    railSim.hidden = true;

    railContent.append(railNotice, railCount, railPause, railSim);

    this.#wideParts = {
      top,
      topbar,
      fullscreen,
      roleSlot,
      body,
      stats,
      power,
      target,
      trio,
      current,
      chart,
      panel,
      graph,
      overview,
      bar,
      chips,
      barEnd,
      railContent,
      railNotice,
      railCount,
      railPause,
      railSim
    };
    this.syncFullscreenButton();
    return this.#wideParts;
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

    // The free ride's manual control (WKT-26): the shared contract Stepper —
    // the ERG watt target or the SIM resistance, one element reconfigured by
    // the mode (it travels between the band and the wide footer like the
    // ScaleStepper, no second control). A planned ride's SIM band carries it
    // as the gear stepper too (issue 346).
    const freeStepper = document.createElement("sb-stepper") as Stepper;
    freeStepper.classList.add("sb-screen-workout__free-stepper");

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
    actions.classList.add("sb-screen-workout__actions", "sb-compact-footer-bar");

    // The DSN-14 overlay: a full-frame scrim with the dialog card centred on
    // it. The card's body slot carries the shared <sb-lead-in-countdown> —
    // the frozen ELAPSED figure, the context line and the five-segment track.
    const scrim = document.createElement("div");
    scrim.className = "sb-screen-workout__scrim";
    scrim.hidden = true;

    const dialog = document.createElement("sb-dialog-form") as DialogForm;
    dialog.classList.add("sb-screen-workout__dialog");

    const countdown = document.createElement("sb-lead-in-countdown") as LeadInCountdown;
    countdown.classList.add("sb-screen-workout__countdown");
    dialog.bodySlot.append(countdown);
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

    // The guarded mid-workout leave (UI-22, PLT-16): the DialogDanger inside a
    // DialogShell — the same fixed scrim + centred card frame as the notice
    // dialog, so opening it never reflows the ride behind (NFR-27). Hidden
    // until the exit control asks for it; the scrim tap is a cancel (`stay`).
    const leaveShell = document.createElement("sb-dialog-shell") as DialogShell;
    leaveShell.classList.add("sb-screen-workout__leave-shell");
    leaveShell.hidden = true;
    leaveShell.dismissName = WORKOUT_ACTIONS.stay;

    const leaveDialog = document.createElement("sb-dialog-danger") as DialogDanger;
    leaveShell.cardSlot.append(leaveDialog);

    // The short-ride end dialog (SYNC-18, issue 588): the paused DSN-14
    // pattern again — a DialogForm inside a DialogShell, above every other
    // layer. No close control and no third action; the scrim tap answers
    // `endDecisionDismiss`, which the screen swallows (a backdrop tap does
    // nothing). Attached only while it stands, like the leave guard.
    const endShell = document.createElement("sb-dialog-shell") as DialogShell;
    endShell.classList.add("sb-screen-workout__end-shell");
    endShell.hidden = true;
    endShell.dismissName = WORKOUT_ACTIONS.endDecisionDismiss;

    const endDialog = document.createElement("sb-dialog-form") as DialogForm;
    endShell.cardSlot.append(endDialog);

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
      freeStepper,
      target,
      targetLabel,
      targetValue,
      actions,
      scrim,
      dialog,
      countdown,
      noticeShell,
      noticeDialog,
      leaveShell,
      leaveDialog,
      endShell,
      endDialog
    };
    return this.#parts;
  }

  // ---- actions --------------------------------------------------------------

  private readonly onAction = (event: Event): void => {
    // Our own re-emit (the routed end action, the mode change) bubbles back
    // to the host; ignore it so the screen never answers itself.
    if (event.target === this) return;
    const detail = workoutActionDetail(event);
    if (detail === null) return;
    const name = (detail as { name?: unknown }).name;
    if (this.handleEndDecisionAction(event, name)) return;
    if (this.handleLeaveAction(event, name)) return;
    if (this.handleModeAction(event, name, detail)) return;
    if (this.handleStepperAction(event, name, detail)) return;
    if (this.handleNoticeAction(event, name)) return;
    // next / resume / scaleDown / scaleUp bubble from the components with
    // their own detail; the shell (UI-22) forwards them.
    this.handleRideAction(event, name);
  };

  /** The guarded-leave and end actions (exit, stay, leave, end). */
  private handleLeaveAction(event: Event, name: unknown): boolean {
    switch (name) {
      case WORKOUT_ACTIONS.exit:
        // The exit control (the wide RideTopbar glyph, the shell's back
        // request) never leaves or ends the ride by itself: it opens the
        // guarded DialogDanger (UI-22, PLT-16) over the recording ride.
        event.stopPropagation();
        this.requestExit();
        return true;
      case WORKOUT_ACTIONS.stay:
        // Cancel of the guarded leave (or a scrim tap on its shell): the card
        // closes and the ride goes on recording — no command is sent.
        event.stopPropagation();
        if (this.#leaveOpen) {
          this.#leaveOpen = false;
          this.requestRender();
        }
        return true;
      case WORKOUT_ACTIONS.leave:
        // Confirm of the guarded leave: hand the finish request to the shell,
        // which calls `finish_ride` (no ride is discarded — it is finalised)
        // and routes to the summary once the summary DTO is available.
        event.stopPropagation();
        this.emit("sb-action", { name: WORKOUT_ACTIONS.leave });
        return true;
      case WORKOUT_ACTIONS.end:
        // LIVE-12 + SYNC-18: one tap in the paused card, no confirmation. The
        // shell asks the core (`end_workout`): a ride of five minutes or more
        // lands on the summary as before, a shorter one opens the Discard/Save
        // dialog here — the screen never decides that itself.
        event.stopPropagation();
        this.emit("sb-action", { name: WORKOUT_ACTIONS.end });
        return true;
      default:
        return false;
    }
  }

  /** The short-ride end dialog's two answers and its inert backdrop (SYNC-18). */
  private handleEndDecisionAction(event: Event, name: unknown): boolean {
    switch (name) {
      case WORKOUT_ACTIONS.discard:
      case WORKOUT_ACTIONS.save: {
        // One tap, one answer: the shell sends `resolve_end_decision` with the
        // word and routes on the core's answer. The host's own re-emit bubbles
        // back and is ignored by the `event.target === this` guard.
        event.stopPropagation();
        this.emit("sb-action", { name });
        return true;
      }
      case WORKOUT_ACTIONS.endDecisionDismiss:
        // A backdrop tap does nothing: no action reaches the shell and the
        // dialog stays up until the athlete picks Discard or Save.
        event.stopPropagation();
        return true;
      default:
        return false;
    }
  }

  /** The mode switch, its local dismiss and the graph window switch. */
  private handleModeAction(event: Event, name: unknown, detail: object): boolean {
    switch (name) {
      case WORKOUT_ACTIONS.mode: {
        const requested = requestedControlMode(detail);
        if (requested === null) return true;
        // One tap, one command: the switch is re-emitted below with the mode
        // and its control-mode word, so the host's own event must not reach
        // the shell as a second request (the shell answers both otherwise:
        // the original is a plain `mode` detail).
        event.stopPropagation();
        // PLT-03: a control pressed on a non-Main is never applied
        // optimistically — the switch follows the DTO until the Main
        // acknowledges it (CS-13).
        if (!this.nonMain) this.#modeOverride = requested;
        this.#modeHint = null;
        this.requestRender();
        // WKT-18: the switch never navigates and never interrupts the clock.
        this.emit("sb-action", {
          name: WORKOUT_ACTIONS.mode,
          mode: requested,
          controlMode: requested
        });
        return true;
      }
      case WORKOUT_ACTIONS.dismissModeHint:
        // A tap on the refused-mode-switch hint (operator report 2026-12-20):
        // a local dismiss, nothing is sent to the core. A poll warning (issue 287)
        // shares the row, so the dismiss clears it too.
        event.stopPropagation();
        this.#modeHint = null;
        this.#pollHint = null;
        this.requestRender();
        return true;
      case WORKOUT_ACTIONS.window: {
        const requested = requestedGraphWindow(detail);
        if (requested === null) return true;
        // The live graph's window switch (LIVE-02): the screen owns the mode
        // and the graph is a stateless view; the switch never navigates. Every
        // press is answered — no guard here swallows a request that matches
        // the current window (operator report 2026-12-20: the click must
        // switch every time, deterministically).
        this.#graphWindow = requested;
        this.requestRender();
        this.emit("sb-action", { name: WORKOUT_ACTIONS.window, mode: requested });
        return true;
      }
      default:
        return false;
    }
  }

  /** The manual ERG watt target and the SIM gear steppers. */
  private handleStepperAction(event: Event, name: unknown, detail: object): boolean {
    switch (name) {
      case WORKOUT_ACTIONS.freeTargetDown:
      case WORKOUT_ACTIONS.freeTargetUp: {
        // The free ride's manual ERG watt target (WKT-26, operator decision
        // 2026-12-20): the Stepper emits `{ name, delta }`; the core command
        // takes the absolute target, so the screen adds the delta to the
        // DTO's current target and re-emits it for the shell's
        // `set_free_target`. Nothing is clamped here — the stepper disables at
        // the DTO's bounds (freeTargetMinW/MaxW) and the core validates.
        const targetW = steppedValue(detail, this.#dto?.targetW ?? null);
        if (targetW === null) return true;
        event.stopPropagation();
        this.emit("sb-action", { name, targetW });
        return true;
      }
      case WORKOUT_ACTIONS.resistanceDown:
      case WORKOUT_ACTIONS.resistanceUp: {
        // The ride's SIM gear (WKT-26, operator decision 2026-12-23; a
        // planned ride too since issue 346): same step contract — the DTO's
        // `live.gearLevel` plus the stepper's delta goes to the shell's
        // `set_gear`.
        const gear = steppedValue(detail, this.#dto?.live?.gearLevel ?? null);
        if (gear === null) return true;
        event.stopPropagation();
        this.emit("sb-action", { name, gear });
        return true;
      }
      default:
        return false;
    }
  }

  /** The notice badge, the standing row's reopen and the dialog dismiss. */
  private handleNoticeAction(event: Event, name: unknown): boolean {
    switch (name) {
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
        return true;
      case WORKOUT_ACTIONS.reopen:
        // The standing status row (NTC-01): reopen the announcement as a new
        // occurrence with its own 8 s. The screen re-emits the request with
        // the notice record it belongs to.
        this.reopenStandingNotice();
        return true;
      case WORKOUT_ACTIONS.dismiss:
        // The scrim tap of the notice dialog (style-guide §18 "not now"):
        // closes the dialog for this occurrence only — the cooldown runs on.
        this.#noticeDismissedKey = this.#noticeKey;
        this.requestRender();
        return true;
      case WORKOUT_ACTIONS.dismissClusterNotice:
        // A tap on the quiet `not applied` cluster notice (CS-13): a local
        // dismiss — nothing is sent to the core or to the Main.
        this.dismissClusterNotice();
        return true;
      case WORKOUT_ACTIONS.clusterNotice:
        // A session cluster notice is read-only status (CLU-12): a tap does
        // nothing and never reaches the shell as a reopen.
        event.stopPropagation();
        return true;
      default:
        return false;
    }
  }

  /** The Next block skip and the Pause / Sim slots (notice-aware). */
  private handleRideAction(event: Event, name: unknown): boolean {
    switch (name) {
      case WORKOUT_ACTIONS.next:
        // No next block on the last block (`blockIndex + 1 >= blockCount`): the
        // bar's Next is disabled, and a stray action (a programmatic dispatch,
        // a key pressed while the state flips) stops here instead of reaching
        // the core's `NoNextBlock` refusal (operator report 2026-12-20).
        if (isLastBlock(this.#dto)) event.stopPropagation();
        return true;
      case WORKOUT_ACTIONS.pause:
      case WORKOUT_ACTIONS.sim: {
        const target = event.target as Node | null;
        const noticeId = this.noticeSlotId(name as string, target);
        // An action tapped inside the dialog takes effect at once and the
        // dialog steps aside for that occurrence (NTC-02).
        this.hideNoticeDialogForTap(target);
        if (noticeId !== null) {
          // The notice slots (ACT-02, NTC-04): act on the notice, not on the
          // plain ride control. Re-emit with the notice id so the shell calls
          // `notice_action { noticeId, action }`, which acknowledges the
          // notice as the athlete's and records the notice's own intervention.
          // A plain Pause / Pause+Sim control carries no id and bubbles as is.
          event.stopPropagation();
          this.emit("sb-action", { name, noticeId });
        }
        return true;
      }
      default:
        return false;
    }
  }

  /** A tap inside the notice dialog steps it aside for that occurrence. */
  private hideNoticeDialogForTap(target: Node | null): void {
    const parts = this.#parts;
    if (parts === null) return;
    if (target === null) return;
    if (!parts.noticeShell.contains(target)) return;
    this.#noticeDismissedKey = this.#noticeKey;
    this.requestRender();
  }

  /** The announcement currently running according to the last rendered DTO. */
  private currentAnnouncement(): NoticeDto | null {
    const dto = this.#dto;
    return activeAnnouncement(dto?.live?.notices, dto?.elapsedMs);
  }

  /**
   * The notice id a Pause/Sim slot acts on (ACT-02, NTC-04), or null when the
   * tap came from a plain ride control. The dialog's slots belong to the
   * running announcement; the wide rail's two slots belong to the notice row
   * the rail shows while it is actionable.
   */
  private noticeSlotId(name: string, target: Node | null): string | null {
    if (name !== WORKOUT_ACTIONS.pause && name !== WORKOUT_ACTIONS.sim) return null;
    if (target === null) return null;
    const parts = this.#parts;
    if (parts?.noticeShell.contains(target)) {
      return this.currentAnnouncement()?.id ?? null;
    }
    const wide = this.#wideParts;
    if (
      wide !== null &&
      (wide.railPause.contains(target) || wide.railSim.contains(target))
    ) {
      return this.#railActionNoticeId;
    }
    return null;
  }

  /** Ask the core for a fresh occurrence of the primary notice (NTC-01). */
  private reopenStandingNotice(): void {
    const dto = this.#dto;
    const standing = primaryNotice(dto?.live?.notices);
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

// The shell's window-fullscreen state (issue 794): the wide header toggle
// mirrors it; the screen never calls `set_fullscreen` itself.
let fullscreenOn = false;

/** The shell's window-fullscreen state (issue 794): the header toggle mirrors it. */
export function reflectFullscreen(on: boolean): void {
  fullscreenOn = Boolean(on);
  if (active !== null) active.applyFullscreen();
}

/** Render the workout screen into the shell's screen host (no read of its own). */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  // A mount is a fresh ride (UI-17, WKT-21): the tone module forgets which
  // signals it already consumed and drops the audio context the last ride
  // used. The category flags are the athlete's and survive.
  tones.reset();
  const screen = document.createElement("sb-screen-workout") as ScreenWorkout;
  screen.className = "sb-screen sb-screen-workout";
  screen.dataset.route = ctx.route;
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
  // The display is held awake exactly while the workout screen is visible
  // (PLT-22, BE-102): the shell sets the phone's window flag (BE-101; a no-op
  // on the laptop). A refused call is swallowed — the ride never depends on
  // the screen flag.
  void setScreenAwake(true).catch(() => undefined);
}

/** Accept the polled SessionStateDto (the shell owns the 100 ms poll). */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as SessionStateDto;
}

/**
 * Whether the mounted workout may advance to another block. The shell's
 * `next` command guard: on the last block (or a free ride / no ride state)
 * nothing is sent to the core, so its `NoNextBlock` refusal can never reach
 * the shell's error state (operator report 2026-12-20).
 */
export function nextAvailable(): boolean {
  if (active === null) return false;
  const dto = active.dto;
  return dto !== null && !isFreeRide(dto) && !isLastBlock(dto);
}

/**
 * Ask the mounted workout screen for the guarded mid-workout leave dialog
 * (UI-22, PLT-16): the shell's `back` path on the workout route calls this
 * instead of navigating, so leaving a recording ride always goes through the
 * DialogDanger. Returns false when no workout screen is mounted.
 */
export function requestExit(): boolean {
  if (active === null) return false;
  active.requestExit();
  return true;
}

/**
 * Ask the mounted workout screen for the short-ride end dialog (SYNC-18,
 * issue 588): the shell calls this only when the core answered its paused
 * card's `End workout` with `decisionRequired`. Returns false when no workout
 * screen is mounted.
 */
export function requestEndDecision(): boolean {
  if (active === null) return false;
  active.requestEndDecision();
  return true;
}

/**
 * A `set_control_mode` request was refused (operator report 2026-12-20): the
 * shell hands the ErrorDto to the mounted screen instead of failing the app —
 * the optimistic switch falls back to the DTO's mode and the cause shows in the
 * reserved notice box. Returns false when no workout screen is mounted.
 */
export function rejectMode(error: Partial<ErrorDto> | null | undefined): boolean {
  if (active === null) return false;
  active.rejectMode(error);
  return true;
}

/**
 * A ride command was refused (review 280, D3): the mounted workout shows the
 * cause in its reserved notice box and stays mounted. Returns false when no
 * workout screen is mounted.
 */
export function rejectCommand(error: Partial<ErrorDto> | null | undefined): boolean {
  if (active === null) return false;
  active.rejectCommand(error);
  return true;
}

/**
 * N consecutive session polls failed (issue 287): the mounted workout shows the
 * warning in its reserved notice box and keeps its last snapshot — the shell
 * never drops a ride into its error state for a poll. Returns false when no
 * workout screen is mounted.
 */
export function pollLost(): boolean {
  if (active === null) return false;
  active.pollLost();
  return true;
}

/**
 * The cluster session block of the shell's 1 Hz `cluster_state` read (CS-13):
 * the screen takes the role slot word, the bottom-bar chips and the cluster
 * notice from it. `null` (no session) clears every cluster surface.
 */
export function updateCluster(session: unknown): void {
  if (active === null) return;
  active.clusterSession =
    typeof session === "object" && session !== null ? (session as ClusterSessionDto) : null;
}

/** True while the mounted workout runs on a non-Main member (the shell's pending guard). */
export function isNonMainCluster(): boolean {
  return active !== null && active.nonMain;
}

/**
 * A control was pressed on a non-Main (CS-13, PLT-03): the screen shows the
 * pending ring on that control until the polled DTO carries the Main's
 * acknowledgement. Returns false when the press names no state to wait for.
 */
export function beginPending(name: string, request: PendingRequest): boolean {
  if (active === null) return false;
  return active.beginPending(name, request);
}

/**
 * A session poll answered again (issue 287): clear the poll warning on the mounted
 * workout so the ride continues normally. Returns false when no workout
 * screen is mounted.
 */
export function pollRestored(): boolean {
  if (active === null) return false;
  active.pollRestored();
  return true;
}

/**
 * A ride command was accepted (issue 287): the mounted workout drops its refusal
 * hint and follows the core's answer again. Returns false when no workout
 * screen is mounted.
 */
export function confirmCommand(): boolean {
  if (active === null) return false;
  active.confirmCommand();
  return true;
}

/**
 * The shell finished a mode request whose answer is in the DTO: end the
 * optimistic override so the switch follows the core's mode again. Returns
 * false when no workout screen is mounted.
 */
export function confirmMode(): boolean {
  if (active === null) return false;
  active.confirmMode();
  return true;
}

/**
 * Remove everything mount created; a late poll answer finds no active screen.
 * Leaving the route lets the display turn off normally again (PLT-22, BE-102):
 * the awake flag is cleared; a refused call is swallowed.
 */
export function unmount(): void {
  if (active === null) return;
  active.cancelPending();
  active.remove();
  active = null;
  void setScreenAwake(false).catch(() => undefined);
}
