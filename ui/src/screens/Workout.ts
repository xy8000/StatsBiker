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
//     scale control beside the mode switch (operator report 2026-12-20);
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
import { NoticeBadge, type NoticeTone } from "../components/NoticeBadge";
import { NoticeDialog } from "../components/NoticeDialog";
import { OverviewStrip } from "../components/OverviewStrip";
import { RideTopbar } from "../components/RideTopbar";
import { ScaleStepper } from "../components/ScaleStepper";
import {
  SegmentedControl,
  type ControlMode
} from "../components/SegmentedControl";
import { StatPower } from "../components/StatPower";
import { StatTarget } from "../components/StatTarget";
import { StatTrio } from "../components/StatTrio";
import { Stepper } from "../components/Stepper";
import { t } from "../copy/strings";
import {
  setScreenAwake,
  type ErrorDto,
  type LiveReadoutDto,
  type NoticeDto,
  type OverviewBlockDto,
  type SessionStateDto
} from "../ipc";
import { SbElement, setAttributeIfChanged, setHiddenIfChanged } from "../lib/element";
import {
  LeadInCountdown,
  LEAD_IN_SEGMENTS
} from "../lib/leadInCountdown";
import {
  formatDeltaWatts,
  formatDuration,
  formatMetricValue,
  formatPercent,
  formatRampPercent,
  formatRampWatts,
  formatWatts,
  formatAge,
  formatZoneLabel
} from "../lib/format";
import { tones } from "../lib/tone";
import { Gauge } from "../ride/Gauge";
import {
  RideGraph,
  planSegments,
  type GraphWindowMode,
  type PlanSegment,
  type RailState
} from "../ride/RideGraph";
import { RideHeader } from "../ride/RideHeader";
import { ZoneProgressBar } from "../ride/ZoneProgressBar";
import type { ScreenContext } from "./screen";

/** The sb-action names the workout screen emits or forwards (UI-13, UI-14, UI-20, UI-22). */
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
  mode: "mode",
  // The free ride's manual controls (WKT-26, operator decision 2026-12-20,
  // SIM gear since 2026-12-23): the ERG watt-target stepper (only while ERG
  // is in force) and the SIM gear stepper 0..=9 (only while SIM is in force).
  // The shell maps the re-emitted `targetW` / `gear` to `set_free_target` /
  // `set_gear`.
  freeTargetDown: "freeTargetDown",
  freeTargetUp: "freeTargetUp",
  resistanceDown: "resistanceDown",
  resistanceUp: "resistanceUp",
  // The local hint of a refused mode switch (operator report 2026-12-20): a
  // tap on the reserved notice row dismisses it without asking the core.
  dismissModeHint: "dismissModeHint",
  exit: "exit",
  window: "window",
  // The guarded mid-workout leave (UI-22, PLT-16): `exit` opens the
  // DialogDanger, `stay` closes it without touching the ride and `leave` is
  // the confirm the shell answers with `finish_ride` → summary.
  stay: "stay",
  leave: "leave",
  // The short-ride end dialog (SYNC-18, issue 588): the two answers the shell
  // turns into `resolve_end_decision { decision }`, and the dialog shell's
  // dismiss name — a backdrop tap does nothing, so the screen swallows it and
  // no action reaches the shell.
  discard: "discard",
  save: "save",
  endDecisionDismiss: "endDecisionDismiss"
} as const;

const NOTICE_TONES: readonly NoticeTone[] = ["danger", "info", "success", "warning"];
const RESOLVED_STATE = "resolved";
const DEFAULT_NOTICE_TONE: NoticeTone = "warning";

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
 * notice (an actionable one first) and the number of active notices.
 */
export function noticeSummary(
  notices: ReadonlyArray<NoticeDto> | null | undefined
): NoticeSummary | null {
  const active = Array.isArray(notices) ? notices.filter(isActiveNotice) : [];
  if (active.length === 0) return null;
  const primary = orderPrimary(active);
  return { tone: noticeTone(primary?.severity), count: active.length };
}

/**
 * The one notice a surface puts in front when several are open (NTC-02,
 * NTC-04): an **actionable** one first — its Pause/Sim slots are the actions
 * the athlete must be able to reach while a recoverable notice stands beside
 * it — then a standing one, else the first active record. The badge still
 * counts every active notice.
 */
export function primaryNotice(
  notices: ReadonlyArray<NoticeDto> | null | undefined
): NoticeDto | null {
  const active = Array.isArray(notices) ? notices.filter(isActiveNotice) : [];
  return orderPrimary(active);
}

/** The ordering `primaryNotice` and the rail share: actionable, then standing, then first. */
function orderPrimary(active: ReadonlyArray<NoticeDto>): NoticeDto | null {
  return (
    active.find((notice) => notice.actionability === "actionable") ??
    active.find((notice) => notice.standing === true) ??
    active[0] ??
    null
  );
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
  return live.reduce<NoticeDto | null>(
    (best, notice) => (best === null || notice.raisedAtMs > best.raisedAtMs ? notice : best),
    null
  );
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

/** The running block's label as the DTO carries it, or "" when there is none. */
function runningBlockLabel(dto: SessionStateDto): string {
  const blocks = dto.plan?.blocks ?? [];
  const index = dto.blockIndex;
  if (typeof index === "number" && index >= 0 && index < blocks.length) {
    return String(blocks[index]?.label ?? "").trim();
  }
  return "";
}

/**
 * The ride header's block name: the running block's label (`plan.blocks` at
 * `blockIndex`), else the workout name, else "" (LIVE-04). The screen falls
 * back to the catalogue's `Free ride` when a free ride carries no name.
 */
export function headerBlockName(dto: SessionStateDto | null): string {
  if (dto === null) return "";
  const label = runningBlockLabel(dto);
  return label !== "" ? label : dto.name ?? "";
}

/** The interval context's name: the running block's label, else the workout. */
function intervalName(dto: SessionStateDto): string {
  const label = runningBlockLabel(dto);
  return label !== "" ? label : String(dto.name ?? "").trim();
}

/**
 * The overview block the session is executing right now, if any: the read
 * contract's `overview[dto.blockIndex]`.
 */
function currentOverviewBlock(
  dto: { readonly blockIndex?: number | null } | null | undefined,
  live: LiveReadoutDto | null | undefined
): OverviewBlockDto | undefined {
  const index = dto?.blockIndex;
  return typeof index === "number" && index >= 0 ? live?.overview?.[index] : undefined;
}

/** A ramp block's endpoints from the overview: per-mille heights and resolved watts. */
interface RampEndpoints {
  readonly fromPermille: number;
  readonly toPermille: number;
  readonly fromW: number;
  readonly toW: number;
}

/**
 * The ramp a block carries, or null for a steady block (ISSUE-324): a ramp's
 * endpoint heights differ (`fromPermille !== toPermille`); a steady block
 * repeats one height and is described by its single watt/percent figure. The
 * DTO carries both endpoints always, so no branch invents numbers — a block
 * without them reads as steady.
 */
function rampEndpoints(block: OverviewBlockDto | undefined): RampEndpoints | null {
  if (block === undefined) return null;
  const fromPermille = Number(block.fromPermille);
  const toPermille = Number(block.toPermille);
  if (!Number.isFinite(fromPermille) || !Number.isFinite(toPermille)) return null;
  if (fromPermille === toPermille) return null;
  const target = Number(block.targetW);
  const fromRaw = Number(block.fromW);
  const toRaw = Number(block.toW);
  const fromW = Number.isFinite(fromRaw) ? fromRaw : target;
  const toW = Number.isFinite(toRaw) ? toRaw : target;
  return { fromPermille, toPermille, fromW, toW };
}

/** The target's enforcement state word: paused hold, enforced in ERG, or not enforced. */
function targetStateLabel(dto: Pick<SessionStateDto, "enforcing" | "paused">): string {
  return dto.paused
    ? t("screens.workout.twentyPercentHold")
    : dto.enforcing
      ? t("screens.workout.enforcedInErg")
      : t("screens.workout.notEnforced");
}

/**
 * The target label rendered beside the ScaleStepper (WKT-29; LIVE-01):
 * `TARGET · ENFORCED IN ERG` while the core enforces the target,
 * `TARGET · NOT ENFORCED` otherwise, `TARGET · 20 % HOLD` while paused (DSN-14)
 * and "" without a target (free ride — the target block is hidden). A ramp
 * block names its range: `TARGET · 55–70 % · ENFORCED IN ERG` (ISSUE-324), so
 * the ramp is readable on the phone where the momentary figure alone moves
 * only slowly.
 */
export function headerTargetLabel(
  dto: Pick<SessionStateDto, "targetW" | "enforcing" | "paused"> &
    Partial<Pick<SessionStateDto, "blockIndex">> | null,
  live?: LiveReadoutDto | null
): string {
  if (dto === null || dto.targetW === null) return "";
  const base = t("screens.workout.target");
  const state = targetStateLabel(dto);
  const ramp = rampEndpoints(currentOverviewBlock(dto, live));
  if (ramp !== null) {
    return `${base} · ${formatRampPercent(ramp.fromPermille, ramp.toPermille)} · ${state}`;
  }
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
 * The wide L03 target cell's label (StatTarget; LIVE-01, LIVE-03, ANA-11):
 * `TARGET · Z3 · ENFORCED IN ERG`, `TARGET · Z3 · 20 % HOLD` while paused,
 * `TARGET · Z3 · NOT ENFORCED` in SIM; the zone word (the DTO's
 * `live.targetZone`) rides between the label and the state, and is omitted
 * when the DTO carries none. A ramp block adds its range after the zone:
 * `TARGET · Z3 · 55–70 % · ENFORCED IN ERG` (ISSUE-324). "" without a target
 * (free ride — the cell is not shown).
 */
export function wideTargetLabel(
  dto:
    | (Pick<SessionStateDto, "targetW" | "enforcing" | "paused"> &
        Partial<Pick<SessionStateDto, "blockIndex">>)
    | null,
  live: LiveReadoutDto | null | undefined
): string {
  if (dto === null || dto.targetW === null) return "";
  const base = t("screens.workout.target");
  const zone = formatZoneLabel(live?.targetZone ?? "");
  const state = targetStateLabel(dto);
  const ramp = rampEndpoints(currentOverviewBlock(dto, live));
  const parts = [base];
  if (zone !== "") parts.push(zone);
  if (ramp !== null) parts.push(formatRampPercent(ramp.fromPermille, ramp.toPermille));
  parts.push(state);
  return parts.join(" · ");
}

/**
 * The wide power cell's delta line (StatPower; LIVE-03 "plus a numeric delta,
 * updated with every sample"): `+15 W · effective FTP 225 W` — the same wording
 * the gauge's delta line uses (the caller supplies the difference). "" while
 * power or target is missing.
 */
export function powerDeltaLine(
  powerW: number | null | undefined,
  targetW: number | null | undefined,
  effectiveFtpW: number | null | undefined
): string {
  if (typeof powerW !== "number" || !Number.isFinite(powerW)) return "";
  if (typeof targetW !== "number" || !Number.isFinite(targetW)) return "";
  const delta = formatDeltaWatts(powerW - targetW);
  if (typeof effectiveFtpW !== "number" || !Number.isFinite(effectiveFtpW) || effectiveFtpW <= 0) {
    return delta;
  }
  return `${delta} · ${t("components.gauge.effectiveFtp")} ${formatWatts(effectiveFtpW)}`;
}

/** The running block's duration in ms from the DTO's overview (index = blockIndex). */
export function blockDurationMs(
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null | undefined
): number | null {
  const index = dto?.blockIndex;
  const overview = live?.overview ?? [];
  if (typeof index !== "number" || index < 0 || index >= overview.length) return null;
  const durationS = overview[index]?.durationS;
  if (typeof durationS !== "number" || !Number.isFinite(durationS) || durationS <= 0) return null;
  return Math.max(0, durationS * 1000);
}

/**
 * The current block's progress in per-mille for the CurrentBlock card: the
 * DTO's `blockRemainingMs` against the block's duration from the overview —
 * the same display ratio the gauge's dot derives from the DTO's numbers. null
 * while the block duration or remaining time is unknown (the fill is hidden).
 */
export function blockProgressPermille(
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null | undefined
): number | null {
  const durationMs = blockDurationMs(dto, live);
  const remaining = live?.blockRemainingMs;
  if (durationMs === null || durationMs <= 0) return null;
  if (typeof remaining !== "number" || !Number.isFinite(remaining)) return null;
  const elapsed = Math.min(durationMs, Math.max(0, durationMs - remaining));
  return Math.round((elapsed / durationMs) * 1000);
}

/**
 * The current block's sub line (CurrentBlock; L03 `203 W · 90 % FTP`): the
 * block's target in watts read from the overview (the core computed it
 * against the ride's effective FTP; a steady block's wattage — the screen
 * projects no figure, ADR-0006) and its target as a `% FTP` from the same
 * block's per-mille (`heightPermille / 10`, the formatSharePercent
 * convention). A ramp block names its endpoints instead of the mean
 * (ISSUE-324): `124 → 158 W · 55–70 % FTP`, steady stays `203 W · 90 % FTP`.
 * A missing piece drops out; without an overview block the session's own
 * targetW stands in for the watts.
 */
export function wideBlockSub(
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null | undefined
): string {
  const parts: string[] = [];
  const block = currentOverviewBlock(dto, live);
  const ramp = rampEndpoints(block);
  if (ramp !== null) {
    parts.push(formatRampWatts(ramp.fromW, ramp.toW));
    parts.push(
      `${formatRampPercent(ramp.fromPermille, ramp.toPermille)} ${t("screens.workout.wide.ftpSuffix")}`
    );
    return parts.join(" · ");
  }
  const blockTargetW = block?.targetW;
  if (typeof blockTargetW === "number" && Number.isFinite(blockTargetW) && blockTargetW > 0) {
    parts.push(formatWatts(blockTargetW));
  } else if (dto !== null && dto.targetW !== null) {
    parts.push(formatWatts(dto.targetW));
  }
  const permille = block?.heightPermille;
  if (typeof permille === "number" && Number.isFinite(permille) && permille > 0) {
    parts.push(`${formatPercent(permille / 10)} ${t("screens.workout.wide.ftpSuffix")}`);
  }
  return parts.join(" · ");
}

/** The plan's whole duration in ms: the plan DTO's total, else the last segment's end. */
export function planTotalMs(
  dto: SessionStateDto | null,
  plan: readonly PlanSegment[]
): number {
  const totalS = dto?.plan?.totalDurationS;
  if (typeof totalS === "number" && Number.isFinite(totalS) && totalS > 0) return totalS * 1000;
  const last = plan[plan.length - 1];
  return last === undefined ? 0 : last.tEndMs;
}

/**
 * The one workout clock of the live ride (operator report 2026-12-19): where
 * the athlete stands inside the workout plan. The position is the core's own
 * unclamped plan clock (`live.planElapsedMs`, ISSUE-332) — the same clock the
 * graph samples are stamped with — so a ride that continues past the plan end
 * keeps moving the graph playhead and its x axis while the overview progress
 * stays clamped at 1000. Only when the DTO carries no plan clock (older
 * snapshots, fixtures) the position falls back to the clipped derivation from
 * `blockIndex`, `live.blockRemainingMs` and the overview durations. After a
 * skip the plan position jumps to the next block while the ride clock keeps
 * counting from the start.
 */
export interface WorkoutClock {
  /**
   * Time inside the workout plan, not the ride clock. It passes `totalMs`
   * while the ride continues past the plan end (ISSUE-332).
   */
  readonly elapsedMs: number;
  /** The plan's full length in ms. */
  readonly totalMs: number;
  /** The plan position in per-mille (0 ... 1000) of `totalMs`, clamped. */
  readonly progressPermille: number;
}

export function workoutClock(dto: SessionStateDto | null): WorkoutClock {
  const live = dto?.live ?? null;
  const blocks = live?.overview ?? [];
  const durationsMs = blocks.map((block) => {
    const duration = Number(block?.durationS);
    return Number.isFinite(duration) && duration > 0 ? duration * 1000 : 0;
  });
  const totalMs = durationsMs.reduce((sum, value) => sum + value, 0);
  if (totalMs <= 0) return { elapsedMs: 0, totalMs: 0, progressPermille: 0 };
  const rawIndex = dto?.blockIndex;
  const requested =
    typeof rawIndex === "number" && Number.isFinite(rawIndex) ? Math.floor(rawIndex) : 0;
  const index = Math.min(Math.max(requested, 0), durationsMs.length - 1);
  let completedBefore = 0;
  for (const duration of durationsMs.slice(0, index)) {
    completedBefore += duration;
  }
  const blockMs = durationsMs.slice(index, index + 1).reduce((sum, value) => sum + value, 0);
  const remaining = live?.blockRemainingMs;
  const remainingMs =
    typeof remaining === "number" && Number.isFinite(remaining)
      ? Math.min(Math.max(remaining, 0), blockMs)
      : blockMs;
  // The core's plan clock is uncapped (ISSUE-332): a ride past the plan end
  // keeps counting, so the graph's x axis grows with the ridden time.
  const planElapsed = live?.planElapsedMs;
  const positionMs =
    typeof planElapsed === "number" && Number.isFinite(planElapsed)
      ? Math.max(planElapsed, 0)
      : Math.min(Math.max(completedBefore + (blockMs - remainingMs), 0), totalMs);
  return {
    elapsedMs: positionMs,
    totalMs,
    progressPermille: Math.min((positionMs / totalMs) * 1000, 1000)
  };
}

/**
 * True when the ride stands on its last block (`blockIndex + 1 >= blockCount`):
 * there is no next block to skip to, so `Next` is disabled and the screen /
 * shell never send `next_block` (operator report 2026-12-20: the core's
 * `NoNextBlock` refusal crashed the app with "there is no next block"). A
 * missing index or a zero count (a free ride) is not a last block.
 */
export function isLastBlock(dto: SessionStateDto | null | undefined): boolean {
  const index = dto?.blockIndex;
  const count = dto?.blockCount;
  if (typeof index !== "number" || typeof count !== "number") return false;
  return count > 0 && index + 1 >= count;
}

/**
 * The control mode in force on the ride (WKT-18): the DTO's `controlMode`
 * word (`erg` or `sim`) when the core carries one, falling back to `enforcing`
 * (ERG while the core enforces the target, SIM when it does not) for a DTO
 * from before the switch. In SIM the target stays a reference.
 */
export function modeOf(
  dto: Partial<Pick<SessionStateDto, "enforcing" | "controlMode">> | null
): ControlMode {
  if (dto === null) return "erg";
  if (dto.controlMode === "erg" || dto.controlMode === "sim") return dto.controlMode;
  return dto.enforcing ? "erg" : "sim";
}

/**
 * The hint of a refused mode switch (operator report 2026-12-20): the notice
 * row's tone, headline and cause, carried in the reserved notice box (phone
 * status row / laptop rail) instead of the shell's error state. The core's
 * device refusals keep their own words — DEV-05 "no device connected" (no
 * trainer), DEV-01 (a read-only trainer whose missing characteristic the
 * message names) and §8.8 rule 5 (a trainer without simulation control) — and
 * any other failure (a real write fault with a connected trainer) quotes the
 * core's message under the `danger` tone.
 */
export interface ModeHint {
  readonly tone: NoticeTone;
  readonly label: string;
  readonly cause: string;
}

export function modeHintFor(error: Partial<ErrorDto> | null | undefined): ModeHint {
  const raw = typeof error?.message === "string" ? error.message.trim() : "";
  const message = raw.replace(/^unsupported:\s*/i, "").trim();
  const lower = message.toLowerCase();
  const label = t("screens.workout.modeError.label");
  if (lower.includes("no device connected")) {
    return { tone: "warning", label, cause: t("screens.workout.modeError.noDevice") };
  }
  if (lower.includes("simulation control")) {
    return { tone: "warning", label, cause: t("screens.workout.modeError.simUnsupported") };
  }
  if (lower.includes("read-only") || (lower.includes("ftms") && lower.includes("missing"))) {
    return { tone: "warning", label, cause: t("screens.workout.modeError.readOnly") };
  }
  return {
    tone: "danger",
    label,
    cause: message !== "" ? message : t("screens.workout.modeError.unknown")
  };
}

/**
 * The hint of a refused ride command (review 280, D3): the core's reason in
 * the reserved notice box while the ride stays mounted.
 */
export function commandHintFor(error: Partial<ErrorDto> | null | undefined): ModeHint {
  const message = typeof error?.message === "string" ? error.message.trim() : "";
  return {
    tone: "warning",
    label: t("screens.workout.commandError.label"),
    cause: message !== "" ? message : t("screens.workout.commandError.unknown")
  };
}

/**
 * The hint for a stretch of failed session polls (issue 287): the ride keeps its
 * last snapshot and the poll keeps retrying; this warning names the state in
 * the reserved notice box without the shell error screen.
 */
export function pollHintFor(): ModeHint {
  return {
    tone: "warning",
    label: t("screens.workout.pollError.label"),
    cause: t("screens.workout.pollError.cause")
  };
}

/**
 * The ERG-02 tolerance band half-width of the current target in whole watts,
 * `max(10 W, 5 % of target)` (ERG-02, §9.3, LIVE-01) — read straight from the
 * read contract (`LiveReadoutDto.toleranceW`), never computed here: the core
 * owns the one rule the D1 fault decision shares. `null` with no live readout,
 * no target, or a non-positive figure.
 */
export function liveToleranceW(live: LiveReadoutDto | null | undefined): number | null {
  if (live === null || live === undefined) return null;
  const figure = live.toleranceW;
  return typeof figure === "number" && Number.isFinite(figure) && figure > 0 ? figure : null;
}

/**
 * The LIVE-06 stale marker label: the metric's own label, and when the source
 * is stale ` · STALE <age>` (DSN-02 `POWER · STALE 18 s`).
 */
export function metricLabel(base: string, stale: boolean, ageMs: number | null): string {
  if (!stale) return base;
  return `${base} · ${t("common.stale")} ${formatAge(ageMs)}`;
}

/**
 * The SIM gear bounds and step of the free ride's gear stepper (WKT-26,
 * operator decision 2026-12-23): ten gear steps mirror `sb_domain::gear`
 * (`0..=9`, `0` = no resistance); the step is the UI's stepper step. The DTO
 * carries the gear level only (no bounds fields), so they live here as layout
 * constants; the ERG watt target takes its bounds and step from the DTO
 * (`freeTargetMinW/MaxW/StepW`).
 */
export const GEAR_MIN = 0;
export const GEAR_MAX = 9;
export const GEAR_STEP = 1;

/** The free-ride subtitle line for a mode: `Manual resistance` (SIM) or `Manual target` (ERG). */
export function freeRideSubtitle(mode: ControlMode): string {
  return t(
    mode === "erg" ? "screens.workout.manualTarget" : "screens.workout.manualResistance"
  );
}

/**
 * The DSN-14 paused card's one context line: `Sweet Spot · interval 6 of 7`
 * on a planned ride, `Free ride · Manual resistance` in SIM and
 * `Free ride · Manual target` in ERG (no interval, no block).
 */
export function pauseContext(dto: SessionStateDto | null): string {
  if (dto === null) return "";
  const freeRide = isFreeRide(dto);
  if (freeRide) {
    return `${t("screens.workout.freeRide")} · ${freeRideSubtitle(modeOf(dto))}`;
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
 * The lead-in track itself is the shared <sb-lead-in-countdown>.
 */
export function resumeSeconds(live: LiveReadoutDto | null | undefined): number {
  const ms = live?.leadInRemainingMs;
  if (typeof ms !== "number" || !Number.isFinite(ms)) return LEAD_IN_SEGMENTS;
  if (ms <= 0) return 1;
  return Math.min(LEAD_IN_SEGMENTS, Math.max(1, Math.ceil(ms / 1000)));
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
interface WideParts {
  topbar: RideTopbar;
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
  railContent: HTMLDivElement;
  railNotice: Notice;
  railCount: HTMLSpanElement;
  railPause: ButtonPrimary;
  railSim: ButtonSecondary;
}

/** Replace `host`'s children only when the sequence differs (keeps identities). */
function ensureChildren(host: HTMLElement, children: readonly HTMLElement[]): void {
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

function isFiniteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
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

/** The render state one pass derives from the DTO and the control mode. */
interface WorkoutRenderState {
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
function workoutGear(mode: ControlMode, live: LiveReadoutDto | null): number | null {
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
function workoutTargetW(dto: SessionStateDto | null): number | null {
  const target = dto?.targetW ?? null;
  if (!isFiniteNumber(target)) return null;
  return target;
}

/** Whether the free ride's manual ERG watt target is set on this DTO. */
function freeRideTargetSet(
  dto: SessionStateDto | null,
  freeRide: boolean,
  mode: ControlMode
): boolean {
  if (!freeRide || mode !== "erg") return false;
  return isFiniteNumber(dto?.targetW ?? null);
}

/** Derive the render state of one pass: ride kind, mode, gear and targets. */
function workoutRenderState(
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

/** The header's block name: the DTO's block name, else the free ride word. */
function workoutHeaderName(dto: SessionStateDto | null, freeRide: boolean): string {
  const name = headerBlockName(dto);
  if (name !== "") return name;
  return freeRide ? t("screens.workout.freeRide") : "";
}

/** The 1-based block index the header prints, or null when the DTO has none. */
function headerBlockIndex(dto: SessionStateDto | null): number | null {
  const index = dto?.blockIndex ?? null;
  if (index === null) return null;
  return index + 1;
}

/** The dialog's occurrence key; the empty string while no announcement runs. */
function noticeOccurrence(announcement: NoticeDto | null): string {
  return announcement === null ? "" : noticeOccurrenceKey(announcement);
}

/** The notice dialog's actionability word: `recoverable`, else `actionable`. */
function noticeActionability(announcement: NoticeDto): "recoverable" | "actionable" {
  return announcement.actionability === "recoverable" ? "recoverable" : "actionable";
}

/**
 * The action slots the notice DTO carries (NTC-04, NFR-30): `["pause", "sim"]`
 * in ERG, `["pause"]` in SIM, empty while the notice is recoverable. The
 * screen renders exactly these slots — the core owns the rule, the screen
 * derives no slot from the control mode.
 */
function noticeActionSlots(announcement: NoticeDto | null | undefined): string[] {
  return Array.isArray(announcement?.actions) ? announcement.actions : [];
}

/** The free ride's ELAPSED row text: the ride time, or the not-available word. */
function freeRideElapsedText(dto: SessionStateDto | null): string {
  if (dto === null) return t("common.notAvailable");
  if (typeof dto.elapsedMs !== "number") return t("common.notAvailable");
  if (!Number.isFinite(dto.elapsedMs)) return t("common.notAvailable");
  return formatDuration(dto.elapsedMs);
}

/** The wide topbar's ride name: the DTO's name, the block name, the free ride word. */
function wideBaseName(dto: SessionStateDto | null, freeRide: boolean): string {
  const name = String(dto?.name ?? "").trim();
  if (name !== "") return name;
  const blockName = headerBlockName(dto);
  if (blockName !== "") return blockName;
  return freeRide ? t("screens.workout.freeRide") : "";
}

/**
 * Q6 (issue 348): after issue 349 drops the stepper label the wide topbar carries
 * the mode line, the same `Free ride · Manual …` context the pause card
 * prints, so the word resistance stays on the wide free ride.
 */
function wideTopbarName(baseName: string, freeRide: boolean, mode: ControlMode): string {
  if (!freeRide || baseName === "") return baseName;
  return `${baseName} · ${freeRideSubtitle(mode)}`;
}

/** One cell of the wide `StatTrio` card. */
interface WideMetricCell {
  readonly label: string;
  readonly value: string;
  readonly sub: string;
}

/** One metric cell: the stale-aware label, the figure and its unit word. */
function wideMetricCell(
  labelText: string,
  reading: number | null,
  stale: boolean,
  ageMs: number | null,
  unit: string
): WideMetricCell {
  return {
    label: metricLabel(labelText, stale, ageMs),
    value: formatMetricValue(reading),
    sub: isFiniteNumber(reading) ? unit : ""
  };
}

/**
 * The third cell: the elapsed ride time on a free ride (SIM and ERG —
 * operator report 2026-12-20: the ride time was nowhere on the wide
 * screen in SIM; the manual resistance is the footer stepper).
 */
function freeRideElapsedCell(elapsedMs: number): WideMetricCell {
  const label = t("screens.workout.elapsed");
  if (!isFiniteNumber(elapsedMs)) {
    return { label, value: t("common.notAvailable"), sub: "" };
  }
  return { label, value: formatDuration(elapsedMs), sub: t("screens.workout.unit.time") };
}

/** The plan segments of the wide graph: none on a free ride. */
function widePlan(live: LiveReadoutDto | null, freeRide: boolean): PlanSegment[] {
  if (freeRide) return [];
  return planSegments(live?.overview ?? []);
}

/**
 * One clock for both components (operator report 2026-12-19): the graph
 * playhead and the overview strip cursor read the same plan position — the
 * ride-clock `elapsedMs` no longer drives the playhead, so a skip moves
 * both markers to the next block together. The clock is the core's
 * uncapped plan clock (ISSUE-332), so a ride past the plan end keeps the
 * graph's x axis growing while `progressPermille` stays at 1000.
 */
function wideGraphElapsedMs(freeRide: boolean, elapsedMs: number, clock: WorkoutClock): number {
  if (!freeRide) return clock.elapsedMs;
  return isFiniteNumber(elapsedMs) ? elapsedMs : 0;
}

function wideGraphTotalMs(freeRide: boolean, clock: WorkoutClock): number {
  return freeRide ? 0 : clock.totalMs;
}

/**
 * The delta line reads against an existing target only (issue 348, Befund A):
 * on a SIM free ride before the first visit to ERG there is none, so the
 * line stays empty instead of measuring against a hidden target. A
 * manual target shows the plain `+x W`; the effective-FTP suffix belongs
 * to the planned ride.
 */
function widePowerDelta(
  dto: SessionStateDto | null,
  powerW: number | null,
  targetW: number | null,
  hasTarget: boolean,
  freeRide: boolean
): string {
  if (freeRide) return powerDeltaLine(powerW, hasTarget ? targetW : null, null);
  return powerDeltaLine(powerW, targetW, dto?.effectiveFtpW ?? null);
}

/** The rail state of an open notice queue: queued, actionable or recoverable. */
function railActiveState(activeCount: number, actionable: boolean): RailState {
  if (activeCount > 1) return "queued";
  return actionable ? "actionable" : "recoverable";
}

/**
 * Coming back from the wide footer the steppers return to the band: the
 * one element of each travels between the two slots (no second stepper).
 * Planned ERG: [scale, target]; planned SIM: [gearStepper, target]; free
 * ERG: [freeStepper, target] (the readout stands beside the stepper only
 * while a target exists); free SIM: [freeStepper].
 */
function bandChildren(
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
function workoutLayoutKey(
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
function workoutScreenChildren(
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

/** The `detail` of an `sb-action` event, or null when it carries none. */
function workoutActionDetail(event: Event): object | null {
  const detail = (event as CustomEvent<unknown>).detail;
  if (typeof detail !== "object") return null;
  if (detail === null) return null;
  return detail;
}

/** The ERG/SIM mode a `mode` action requests, or null for an unknown word. */
function requestedControlMode(detail: object): ControlMode | null {
  const requested = (detail as { mode?: unknown }).mode;
  if (requested !== "erg" && requested !== "sim") return null;
  return requested;
}

/** The graph window a `window` action requests, or null for an unknown word. */
function requestedGraphWindow(detail: object): GraphWindowMode | null {
  const requested = (detail as { mode?: unknown }).mode;
  if (requested !== "10min" && requested !== "whole") return null;
  return requested;
}

/**
 * The stepped value of a `{ name, delta }` stepper action: the DTO's current
 * value plus the delta, or null when either is unusable.
 */
function steppedValue(detail: object, current: number | null): number | null {
  const delta = (detail as { delta?: unknown }).delta;
  if (typeof delta !== "number") return null;
  if (!Number.isFinite(delta)) return null;
  if (!isFiniteNumber(current)) return null;
  return current + delta;
}

export class ScreenWorkout extends SbElement {
  static observedAttributes = ["wide"];
  static override booleanAttributes = ["wide"];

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
    this.syncLayout(parts, state.freeRide, state.mode, state.hasFreeTarget, state.hasResistance, state.hasTarget);

    // The top row: the ride header (LIVE-01, LIVE-04) and the ERG↔SIM switch
    // in its right-hand space (WKT-29, WKT-18).
    this.renderHeader(parts, dto, state);

    // The gauge (UI-11) — the same instrument as a planned ride (LIVE-01,
    // LIVE-02): greyed while no watt target exists, and live with the band,
    // the dot and the delta once one does (manual target, issue 348). The
    // tolerance band half width comes from the read contract
    // (`live.toleranceW`, ERG-02), never computed in the UI. The effective-FTP
    // suffix belongs to the planned ride; a manual target shows the plain
    // delta.
    this.renderGauge(parts, dto, live, state);

    // The notice badge in the gauge's free upper-right space (NTC-02).
    this.renderNoticeBadge(parts, live);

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
    this.renderProgressBar(parts, dto, live, state.freeRide);

    // The four-row / ten-number body (LIVE-01) with the LIVE-06 stale markers.
    this.renderMetricRows(parts, dto, live, state.freeRide);

    // The control band (compact 04): in SIM the shared `Stepper` carries the
    // gear with the target readout beside it on a planned ride (WKT-26, issue 346)
    // and alone on a free ride; in ERG a planned ride carries the ScaleStepper
    // (WKT-29) and a free ride the manual ERG watt target with the readout
    // beside it (bounds, step and value from the DTO). In the wide composition
    // the same two stepper elements sit in the footer and the planned ride's
    // target lives in the `StatTarget` cell.
    this.renderSteppers(parts, dto, live, state);

    // The action bar: Next | Pause on a planned ride (forward only — no
    // Previous anywhere), Pause only on a free ride (the 07 frame). On the
    // last block there is nothing to skip to, so Next stays visible but is
    // disabled (operator report 2026-12-20: skipping past the last block
    // crashed the app with "there is no next block").
    this.renderActionBar(parts, dto, state.freeRide);

    // The DSN-14 paused / resuming card over the frozen screen.
    this.renderPauseOverlay(parts, dto, live, state);

    // The guarded mid-workout leave (UI-22, PLT-16): the DialogDanger over the
    // real screen. No command is sent while it stands, so the poll keeps
    // updating the ride behind it (it keeps recording) until confirm or
    // cancel — cancel simply closes the card and the clock carries on. The
    // shell is attached only while the guard stands, so a ride that is not
    // being left carries no dialog element at all (the wide L03 "no dialog on
    // the laptop" contract, NTC-02).
    this.renderLeaveGuard(parts);

    // The short-ride end dialog (SYNC-18, issue 588): the Discard/Save answer
    // the shell asked for after the core's `decisionRequired`.
    this.renderEndDecision(parts);

    // The wide L03 block (UI-20) renders from the same DTO pass.
    if (this.#wide) {
      this.renderWide(dto, live, state.freeRide, dto === null ? 0 : dto.elapsedMs, state.targetW);
    }
  }

  /** Mirror the render state on the root: ride kind, layout width and stepper. */
  private syncRootAttributes(state: WorkoutRenderState): void {
    setAttributeIfChanged(this, "data-ride", state.freeRide ? "free" : "plan");
    setAttributeIfChanged(this, "data-layout", this.#wide ? "wide" : "compact");
    setAttributeIfChanged(this, "data-free-stepper", state.hasGearStepper ? "true" : "false");
  }

  /** The top row: the ride header plus the ERG↔SIM switch (WKT-29). */
  private renderHeader(
    parts: WorkoutParts,
    dto: SessionStateDto | null,
    state: WorkoutRenderState
  ): void {
    parts.header.applyProps({
      blockName: workoutHeaderName(dto, state.freeRide),
      blockIndex: headerBlockIndex(dto),
      blockCount: dto?.blockCount ?? null,
      subtitle: state.freeRide ? freeRideSubtitle(state.mode) : ""
    });
    parts.mode.applyProps({ mode: state.mode, action: WORKOUT_ACTIONS.mode });
  }

  /** The gauge (UI-11): greyed without a watt target, live with one. */
  private renderGauge(
    parts: WorkoutParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    state: WorkoutRenderState
  ): void {
    parts.gauge.applyProps({
      powerW: live?.powerW ?? null,
      targetW: state.targetW,
      toleranceW: liveToleranceW(live),
      effectiveFtpW: state.freeRide ? null : dto?.effectiveFtpW ?? null,
      greyed: !state.hasTarget
    });
  }

  /** The notice count badge in the gauge's free upper-right space (NTC-02). */
  private renderNoticeBadge(parts: WorkoutParts, live: LiveReadoutDto | null): void {
    const notice = noticeSummary(live?.notices);
    setHiddenIfChanged(parts.badge, notice === null);
    if (notice === null) return;
    parts.badge.applyProps({
      tone: notice.tone,
      count: notice.count > 1 ? notice.count : null
    });
  }

  /** The local hint in force: a refused switch / command or a poll warning. */
  private currentHint(): ModeHint | null {
    return this.#modeHint ?? this.#pollHint;
  }

  /** The standing status row in the gauge's free lower band (NTC-01, UI-14). */
  private renderNoticeRow(parts: WorkoutParts, live: LiveReadoutDto | null): void {
    const hint = this.currentHint();
    if (hint !== null) {
      this.showHintNoticeRow(parts, hint);
      return;
    }
    const standing = this.#wide ? null : primaryNotice(live?.notices);
    if (standing !== null) {
      this.showStandingNoticeRow(parts, standing);
      return;
    }
    parts.noticeRow.remove();
  }

  private showHintNoticeRow(parts: WorkoutParts, hint: ModeHint): void {
    // A refused mode switch (operator report 2026-12-20, v0.1.8: "ich
    // kriege überhaupt kein Feedback") or a stretch of failed polls (issue 287)
    // takes the reserved status row while it stands — even when a core
    // notice is standing — so neither is ever invisible. The switch fell
    // back to the DTO's mode and the row names the cause; a tap dismisses
    // the local hint and the core's standing notice (still counted by the
    // badge) returns.
    parts.noticeRow.applyProps({
      tone: hint.tone,
      label: hint.label,
      cause: hint.cause,
      action: WORKOUT_ACTIONS.dismissModeHint
    });
    this.attachNoticeRow(parts);
  }

  private showStandingNoticeRow(parts: WorkoutParts, standing: NoticeDto): void {
    parts.noticeRow.applyProps({
      tone: noticeTone(standing.severity),
      label: standing.title ?? "",
      cause: standing.body ?? "",
      action: WORKOUT_ACTIONS.reopen
    });
    this.attachNoticeRow(parts);
  }

  private attachNoticeRow(parts: WorkoutParts): void {
    if (parts.noticeRow.parentElement !== parts.gaugeRegion) {
      parts.gaugeRegion.append(parts.noticeRow);
    }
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
      this.applyNoticeDialog(parts, announcement, dto?.elapsedMs);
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

  private applyNoticeDialog(
    parts: WorkoutParts,
    announcement: NoticeDto,
    elapsedMs: number | undefined
  ): void {
    parts.noticeDialog.applyProps({
      tone: noticeTone(announcement.severity),
      title: announcement.title ?? "",
      body: announcement.body ?? "",
      actionability: noticeActionability(announcement),
      actions: noticeActionSlots(announcement),
      pauseName: WORKOUT_ACTIONS.pause,
      simName: WORKOUT_ACTIONS.sim,
      countdownMs: noticeRemainingMs(announcement, elapsedMs),
      cooldownMs: noticeCooldownMs(announcement)
    });
  }

  /** The zone progress bar directly under the gauge (LIVE-11) — plan rides only. */
  private renderProgressBar(
    parts: WorkoutParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    freeRide: boolean
  ): void {
    // The clock is sampled once per render pass, so every consumer sees the
    // same position.
    const clock = workoutClock(dto);
    if (freeRide) return;
    parts.bar.applyProps({
      segments: (live?.overview ?? []).map((block) => ({
        zone: block.zone,
        durationS: block.durationS
      })),
      progressPermille: clock.progressPermille
    });
  }

  /** The four-row / ten-number body (LIVE-01) with the LIVE-06 stale markers. */
  private renderMetricRows(
    parts: WorkoutParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    freeRide: boolean
  ): void {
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
    if (freeRide) this.renderFreeRideRows(parts, dto, live);
    else this.renderPlannedRows(parts, live);
  }

  private renderFreeRideRows(
    parts: WorkoutParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null
  ): void {
    // WKT-26 / the 07 frame: `ELAPSED` and `RESISTANCE` replace the two
    // remaining-time rows.
    this.renderSingle(
      parts.intervalLeft,
      t("screens.workout.elapsed"),
      freeRideElapsedText(dto),
      dto !== null ? t("screens.workout.unit.time") : ""
    );
    const resistanceValue = live?.gearLevel ?? null;
    const hasResistanceRow = isFiniteNumber(resistanceValue);
    this.renderSingle(
      parts.workoutLeft,
      t("screens.workout.metric.resistance"),
      formatMetricValue(resistanceValue),
      hasResistanceRow ? t("screens.workout.unit.resistance") : ""
    );
  }

  private renderPlannedRows(parts: WorkoutParts, live: LiveReadoutDto | null): void {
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

  /** The control band: the scale, the manual target / gear stepper and readout. */
  private renderSteppers(
    parts: WorkoutParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    state: WorkoutRenderState
  ): void {
    if (!state.freeRide && !state.hasResistance) this.renderScaleStepper(parts, dto);
    this.renderBandStepper(parts, dto, state);
    this.renderTargetReadout(parts, dto, live, state);
  }

  private renderScaleStepper(parts: WorkoutParts, dto: SessionStateDto | null): void {
    // The footer/band stepper shows no `SCALE` word (operator report
    // 2026-12-20: "unten steht 'scale 100%' — scale streichen"): the value
    // with its `%` speaks for itself, and without the label the stepper is
    // the same 44 px box as Next/Pause and ERG/SIM on the footer line.
    parts.scale.applyProps({
      label: "",
      value: dto?.scalePercent ?? 100,
      canDecrease: dto === null ? null : dto.canScaleDown,
      canIncrease: dto === null ? null : dto.canScaleUp,
      decreaseName: WORKOUT_ACTIONS.scaleDown,
      increaseName: WORKOUT_ACTIONS.scaleUp
    });
  }

  private renderBandStepper(
    parts: WorkoutParts,
    dto: SessionStateDto | null,
    state: WorkoutRenderState
  ): void {
    if (state.freeRide && state.hasFreeTarget && dto !== null && isFiniteNumber(dto.targetW)) {
      parts.freeStepper.applyProps({
        label: "",
        // The same element was the gear stepper a moment ago (SIM): the
        // accessible subject moves with the mode, so the watt target reads
        // `Increase POWER`, never a stale `RESISTANCE`.
        name: t("screens.workout.metric.power"),
        value: dto.targetW,
        unit: t("screens.workout.unit.power"),
        // No bounds line under the watt stepper (operator report 2026-12-20:
        // "25 bis 1500 Watt unten unter der Wattzahl ... weg damit").
        bounds: "",
        min: dto.freeTargetMinW,
        max: dto.freeTargetMaxW,
        step: dto.freeTargetStepW,
        decreaseName: WORKOUT_ACTIONS.freeTargetDown,
        increaseName: WORKOUT_ACTIONS.freeTargetUp
      });
      return;
    }
    if (state.gear === null) return;
    parts.freeStepper.applyProps({
      // No label line above the gear stepper (issue 349, operator report
      // 2026-12-24: „re-designe bitte die Resistance-Auswahl, sodass sie
      // nicht höher als die Watt-Anzahl ist. Es ist eigentlich klar, dass
      // hier Resistance eingestellt wird."): with the label hidden the
      // stepper is the same 44 px box as the ERG watt stepper right above
      // and the compact band keeps its 56 px in both modes (NFR-27). The
      // unit `/ 9` stays inline; `name` keeps the subject in the controls'
      // accessible names, which the hidden label no longer supplies.
      label: "",
      name: t("screens.workout.metric.resistance"),
      value: state.gear,
      unit: t("screens.workout.unit.resistance"),
      // No bounds line under the gear stepper either (same report).
      bounds: "",
      min: GEAR_MIN,
      max: GEAR_MAX,
      step: GEAR_STEP,
      decreaseName: WORKOUT_ACTIONS.resistanceDown,
      increaseName: WORKOUT_ACTIONS.resistanceUp
    });
  }

  private renderTargetReadout(
    parts: WorkoutParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    state: WorkoutRenderState
  ): void {
    if (state.freeRide && !state.hasFreeTarget) return;
    const label = headerTargetLabel(dto, live);
    const targetW = targetReadoutW(dto);
    setHiddenIfChanged(parts.targetLabel, label === "");
    parts.targetLabel.textContent = label;
    setHiddenIfChanged(parts.targetValue, targetW === null);
    parts.targetValue.textContent = targetW === null ? "" : formatWatts(targetW);
    setHiddenIfChanged(parts.target, label === "" && targetW === null);
  }

  private renderActionBar(
    parts: WorkoutParts,
    dto: SessionStateDto | null,
    freeRide: boolean
  ): void {
    parts.actions.applyProps({
      secondaryLabel: freeRide ? "" : t("common.next"),
      secondaryAction: WORKOUT_ACTIONS.next,
      secondaryDisabled: !freeRide && isLastBlock(dto),
      primaryLabel: t("common.pause"),
      primaryAction: WORKOUT_ACTIONS.pause
    });
  }

  private renderPauseOverlay(
    parts: WorkoutParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    state: WorkoutRenderState
  ): void {
    // The short-ride end dialog replaces the paused card while it stands
    // (SYNC-18): ONE dialog on screen, never two stacked cards.
    setHiddenIfChanged(parts.scrim, !state.pauseOverlay || this.#endDecisionOpen);
    if (state.pauseOverlay) this.renderPauseCard(parts, dto, live, state.resuming);
    else parts.countdown.seconds = 0;
  }

  /** The guarded mid-workout leave dialog over the real screen (UI-22, PLT-16). */
  private renderLeaveGuard(parts: WorkoutParts): void {
    if (!this.#leaveOpen) {
      parts.leaveShell.remove();
      return;
    }
    parts.leaveDialog.applyProps({
      title: t("screens.workout.leave.title"),
      body: t("screens.workout.leave.body"),
      secondaryLabel: t("screens.workout.leave.stay"),
      secondaryName: WORKOUT_ACTIONS.stay,
      primaryLabel: t("screens.workout.leave.end"),
      primaryName: WORKOUT_ACTIONS.leave
    });
    if (parts.leaveShell.parentElement !== this) this.append(parts.leaveShell);
    parts.leaveShell.hidden = false;
  }

  /**
   * The short-ride end dialog (SYNC-18, issue 588): the DSN-14 paused pattern
   * again — a `DialogForm` inside a `DialogShell`, no close control and no
   * third action, above the guarded leave. Attached only while it stands, so a
   * ride that does not ask carries no dialog element at all (NTC-02).
   */
  private renderEndDecision(parts: WorkoutParts): void {
    if (!this.#endDecisionOpen) {
      parts.endShell.remove();
      return;
    }
    parts.endDialog.applyProps({
      title: t("screens.workout.endDecision.title"),
      body: t("screens.workout.endDecision.body"),
      closable: false,
      secondaryLabel: t("screens.workout.endDecision.discard"),
      secondaryName: WORKOUT_ACTIONS.discard,
      primaryLabel: t("screens.workout.endDecision.save"),
      primaryName: WORKOUT_ACTIONS.save
    });
    if (parts.endShell.parentElement !== this) this.append(parts.endShell);
    parts.endShell.hidden = false;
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

    this.renderWideTopbar(wide, freeRide, mode, baseName);
    this.renderWidePower(wide, dto, live, freeRide, hasTarget, targetW);
    this.renderWideTarget(wide, dto, live, freeRide, hasTarget, readoutW);
    this.renderWideTrio(wide, live, freeRide, elapsedMs, durationMs);
    this.renderWideCurrent(wide, dto, live, freeRide, mode, baseName, durationMs);
    this.renderWideChart(wide, dto, live, freeRide, elapsedMs);
    this.renderRail(live?.notices);
  }

  private renderWideTopbar(
    wide: WideParts,
    freeRide: boolean,
    mode: ControlMode,
    baseName: string
  ): void {
    wide.topbar.applyProps({
      name: wideTopbarName(baseName, freeRide, mode),
      exitLabel: t("components.rideTopbar.exit"),
      exitName: WORKOUT_ACTIONS.exit,
      // The scale control lives in the footer since v0.1.6 (operator report
      // 2026-12-20): the topbar keeps its contract slot, the screen hides it.
      scaleHidden: true
    });
  }

  /** StatPower (64/700 + the LIVE-03 delta line). */
  private renderWidePower(
    wide: WideParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    freeRide: boolean,
    hasTarget: boolean,
    targetW: number | null
  ): void {
    // The delta is measured against the plan's target (`dto.targetW`) in every
    // state, never the 20 % hold the target cell shows while paused (DSN-14):
    // the frozen L03 behind the paused scrim keeps its delta line, and
    // dropping the line would move the power cell and the stats column by
    // 24 px (NFR-27).
    const powerW = live?.powerW ?? null;
    wide.power.applyProps({
      label: metricLabel(
        t("screens.workout.wide.powerLabel"),
        live?.powerStale === true,
        live?.powerAgeMs ?? null
      ),
      value: formatMetricValue(powerW),
      unit: isFiniteNumber(powerW) ? t("screens.workout.unit.power") : "",
      delta: widePowerDelta(dto, powerW, targetW, hasTarget, freeRide),
      stale: live?.powerStale === true
    });
  }

  /**
   * StatTarget: label with the zone word, value 32/600, zone chip. On a free
   * ride it stands in the target position whenever a watt target exists
   * (WKT-26, issue 348): the enforced manual target in ERG, and the reference the
   * core keeps in SIM after the first ERG visit; a SIM free ride before that
   * has no target and no card.
   */
  private renderWideTarget(
    wide: WideParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    freeRide: boolean,
    hasTarget: boolean,
    readoutW: number | null
  ): void {
    if (freeRide && !hasTarget) return;
    wide.target.applyProps({
      label: wideTargetLabel(dto, live),
      value: readoutW === null ? "" : formatWatts(readoutW),
      zone: live?.targetZone ?? ""
    });
  }

  /** StatTrio: HEART RATE · CADENCE · INTERVAL LEFT (planned) / ELAPSED (free). */
  private renderWideTrio(
    wide: WideParts,
    live: LiveReadoutDto | null,
    freeRide: boolean,
    elapsedMs: number,
    durationMs: number | null
  ): void {
    // The free ride's third cell is the elapsed ride time in both modes
    // (WKT-26, operator report 2026-12-20: the ride time was nowhere on the
    // wide screen in SIM; the resistance stays on the footer stepper).
    const heartRateCell = wideMetricCell(
      t("screens.workout.metric.heartRate"),
      live?.heartRateBpm ?? null,
      live?.heartRateStale === true,
      live?.heartRateAgeMs ?? null,
      t("screens.workout.unit.heartRate")
    );
    const cadenceCell = wideMetricCell(
      t("screens.workout.metric.cadence"),
      live?.cadenceRpm ?? null,
      live?.cadenceStale === true,
      live?.cadenceAgeMs ?? null,
      t("screens.workout.unit.cadence")
    );
    const thirdCell = freeRide
      ? freeRideElapsedCell(elapsedMs)
      : this.plannedThirdCell(live, durationMs);
    wide.trio.applyProps({
      cell0Label: heartRateCell.label,
      cell0Value: heartRateCell.value,
      cell0Sub: heartRateCell.sub,
      cell1Label: cadenceCell.label,
      cell1Value: cadenceCell.value,
      cell1Sub: cadenceCell.sub,
      cell2Label: thirdCell.label,
      cell2Value: thirdCell.value,
      cell2Sub: thirdCell.sub
    });
  }

  /** The interval's remaining time on a planned ride, with its block length. */
  private plannedThirdCell(live: LiveReadoutDto | null, durationMs: number | null): WideMetricCell {
    return {
      label: t("screens.workout.metric.intervalLeft"),
      value: this.timeText(live, live?.blockRemainingMs ?? null),
      sub:
        durationMs === null
          ? ""
          : `${t("screens.workout.wide.blockOf")} ${formatDuration(durationMs)}`
    };
  }

  private renderWideCurrent(
    wide: WideParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    freeRide: boolean,
    mode: ControlMode,
    baseName: string,
    durationMs: number | null
  ): void {
    if (freeRide) {
      // CurrentBlock: the same card as a planned ride (Q5, issue 348) — the ride
      // name and its mode line, with no plan block to draw: empty duration
      // and zone, no progress fill (the track box stays, NFR-59).
      wide.current.applyProps({
        name: baseName,
        sub: freeRideSubtitle(mode),
        duration: "",
        zone: "",
        progressPermille: null
      });
      return;
    }
    // CurrentBlock: the running block's card (LIVE-04, LIVE-11).
    wide.current.applyProps({
      name: headerBlockName(dto),
      sub: wideBlockSub(dto, live),
      duration: durationMs === null ? "" : formatDuration(durationMs),
      zone: live?.targetZone ?? "",
      progressPermille: blockProgressPermille(dto, live)
    });
  }

  /**
   * The chart column: ChartPanel(Wide) + RideGraph (+ the OverviewStrip on a
   * planned ride — a free ride has no plan strip). A free ride draws the
   * watts actually ridden in the same live graph: no plan band, no zones,
   * no window switch, but the playhead follows the ride time from 0:00
   * (WKT-26, LIVE-02; operator decisions 2026-12-20).
   */
  private renderWideChart(
    wide: WideParts,
    dto: SessionStateDto | null,
    live: LiveReadoutDto | null,
    freeRide: boolean,
    elapsedMs: number
  ): void {
    const clock = workoutClock(dto);
    wide.graph.applyProps({
      mode: this.#graphWindow,
      free: freeRide,
      samples: live?.graph?.samples ?? [],
      plan: widePlan(live, freeRide),
      elapsedMs: wideGraphElapsedMs(freeRide, elapsedMs, clock),
      totalMs: wideGraphTotalMs(freeRide, clock),
      // The playhead's value markers (ISSUE-275): the same readings as the
      // metric slots, with their stale flags; a missing value hides its dot.
      powerW: live?.powerW ?? null,
      heartRateBpm: live?.heartRateBpm ?? null,
      powerStale: live?.powerStale === true,
      heartRateStale: live?.heartRateStale === true
    });
    wide.panel.applyProps({
      bp: "wide",
      // The `LIVE RIDE GRAPH` overline and the duration line in the top right
      // (`10 MIN · 27:30 – 37:30` / `WHOLE RIDE · 00:00 – 50:00`) are gone
      // (operator report 2026-12-20): "" hides both in the contract panel;
      // the `Power (W)` caption above the plot is gone since 2026-12-19 and
      // the vertical axis titles of the plot stay.
      label: "",
      meta: "",
      axisUnit: ""
    });
    if (!freeRide) this.renderWideOverview(wide, live, clock);
  }

  private renderWideOverview(
    wide: WideParts,
    live: LiveReadoutDto | null,
    clock: WorkoutClock
  ): void {
    wide.overview.blocks = (live?.overview ?? []).map((block) => ({
      label: block.label,
      zone: block.zone,
      durationS: block.durationS
    }));
    wide.overview.progressPermille = clock.progressPermille;
  }

  /**
   * The reserved notice rail (NTC-02, NTC-04, NFR-27, NFR-30, requirements
   * §9.6): one notice row at a time — an actionable one first, then the
   * standing one — a `N open` queue count when more are open, the two fixed
   * slots Pause then Sim only while the notice is actionable. No dialog on the
   * laptop. Nothing is attached or removed from the band — the rows toggle
   * `hidden`, so the band keeps its 56 px in all five states.
   */
  private renderRail(notices: ReadonlyArray<NoticeDto> | null | undefined): void {
    const wide = this.ensureWideParts();
    const list = Array.isArray(notices) ? notices : [];
    const active = list.filter(isActiveNotice);
    const state = this.renderRailContent(wide, list, active);
    wide.graph.railState = state;
  }

  private renderRailContent(
    wide: WideParts,
    list: ReadonlyArray<NoticeDto>,
    active: ReadonlyArray<NoticeDto>
  ): RailState {
    const hint = this.currentHint();
    if (hint !== null) return this.showRailHint(wide, hint);
    if (active.length > 0) return this.showRailNotices(wide, active);
    return this.showRailEmpty(wide, list);
  }

  private showRailHint(wide: WideParts, hint: ModeHint): RailState {
    // A refused mode switch (operator report 2026-12-20, v0.1.8: "ich
    // kriege überhaupt kein Feedback") or a stretch of failed polls (issue 287)
    // takes the rail while it stands, even when the core has an open notice
    // — never a silent refusal. No dialog on the laptop, no action slots; a
    // tap dismisses the local hint and the core's notice (still counted by
    // the badge) returns.
    wide.railNotice.applyProps({
      tone: hint.tone,
      label: hint.label,
      cause: hint.cause,
      action: WORKOUT_ACTIONS.dismissModeHint
    });
    setHiddenIfChanged(wide.railNotice, false);
    setHiddenIfChanged(wide.railCount, true);
    wide.railCount.textContent = "";
    setHiddenIfChanged(wide.railPause, true);
    setHiddenIfChanged(wide.railSim, true);
    this.#railActionNoticeId = null;
    return "recoverable";
  }

  private showRailNotices(wide: WideParts, active: ReadonlyArray<NoticeDto>): RailState {
    const primary = orderPrimary(active);
    // NTC-04, NFR-30: the rail draws the slots the notice carries — Pause only
    // while the ride is in SIM, Pause then Sim in ERG, none while recoverable.
    const slots = noticeActionSlots(primary);
    const pause = slots.includes(WORKOUT_ACTIONS.pause);
    const sim = slots.includes(WORKOUT_ACTIONS.sim);
    const actionable = pause || sim;
    const state = railActiveState(active.length, actionable);
    wide.railNotice.applyProps({
      tone: noticeTone(primary?.severity),
      label: primary?.title ?? "",
      cause: primary?.body ?? "",
      action: WORKOUT_ACTIONS.reopen
    });
    setHiddenIfChanged(wide.railNotice, false);
    setHiddenIfChanged(wide.railCount, active.length <= 1);
    wide.railCount.textContent =
      active.length > 1 ? `${active.length} ${t("screens.workout.wide.railOpen")}` : "";
    setHiddenIfChanged(wide.railPause, !pause);
    setHiddenIfChanged(wide.railSim, !sim);
    this.#railActionNoticeId = actionable && primary !== null ? primary.id : null;
    return state;
  }

  private showRailEmpty(wide: WideParts, list: ReadonlyArray<NoticeDto>): RailState {
    const hasResolved = list.some((notice) => notice.state === RESOLVED_STATE);
    setHiddenIfChanged(wide.railNotice, true);
    setHiddenIfChanged(wide.railCount, true);
    wide.railCount.textContent = "";
    setHiddenIfChanged(wide.railPause, true);
    setHiddenIfChanged(wide.railSim, true);
    this.#railActionNoticeId = null;
    return hasResolved ? "resolved" : "empty";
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

    // The frozen time is the DTO's elapsedMs — the core freezes the clock on
    // pause and through the lead-in; the screen owns no timer of its own and
    // hands the shared <sb-lead-in-countdown> the DTO-driven values.
    //
    // Resuming (LIVE-12 lead-in, v0.1.8 operator report 2026-12-20: "mir
    // fehlt nur die Zahl 5-4-3-2-1, so wie vorher"): the big 44/600 figure is
    // the remaining seconds 5 … 1 from the core's `leadInRemainingMs` (one
    // number per second, the same figure the free-ride start shows), the
    // frozen ELAPSED time moves into the caption line (`ELAPSED 37:30`) and
    // `seconds` of the five segments stay lit. Paused (no lead-in) keeps the
    // frozen time as the big figure and hides the track (seconds = 0).
    const elapsedMs = dto?.elapsedMs;
    const elapsedFigure =
      typeof elapsedMs === "number" && Number.isFinite(elapsedMs)
        ? formatDuration(elapsedMs)
        : t("common.notAvailable");
    const elapsedCaption = t("screens.workout.elapsed");
    parts.countdown.applyProps({
      caption: resuming ? `${elapsedCaption} ${elapsedFigure}` : elapsedCaption,
      figure: resuming ? String(seconds) : elapsedFigure,
      context: pauseContext(dto),
      seconds: resuming ? seconds : 0
    });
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
    statsChildren.push(wide.trio);
    statsChildren.push(wide.current);
    ensureChildren(wide.stats, statsChildren);

    if (wide.graph.parentElement !== wide.panel.plotSlot) wide.panel.plotSlot.append(wide.graph);
    if (wide.railContent.parentElement !== wide.graph.railSlot) {
      wide.graph.railSlot.append(wide.railContent);
    }
    ensureChildren(wide.chart, freeRide ? [wide.panel] : [wide.panel, wide.overview]);

    // The footer: Next | Pause at the left, the stepper beside the one
    // ERG|SIM switch at the right (operator report 2026-12-20: the scale
    // control moves out of the topbar into the footer). A free ride has no
    // scale control (WKT-29); its manual target or resistance stepper takes
    // the same slot — as the gear stepper does on a planned ride in SIM
    // (issue 346).
    const barChildren: HTMLElement[] = [parts.actions];
    if (!freeRide && mode === "sim") {
      if (hasResistance) barChildren.push(parts.freeStepper);
    } else if (!freeRide) {
      barChildren.push(parts.scale);
    } else if (hasGearStepper) {
      barChildren.push(parts.freeStepper);
    }
    barChildren.push(parts.mode);
    ensureChildren(wide.bar, barChildren);
    ensureChildren(wide.body, [wide.stats, wide.chart]);
    this.replaceChildren(wide.topbar, wide.body, wide.bar, parts.scrim);
  }

  /** Build the wide L03 elements once (UI-20). */
  private ensureWideParts(): WideParts {
    if (this.#wideParts !== null) return this.#wideParts;

    const topbar = document.createElement("sb-ride-topbar") as RideTopbar;
    topbar.classList.add("sb-screen-workout__topbar");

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
      topbar,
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
      railContent,
      railNotice,
      railCount,
      railPause,
      railSim
    };
    return this.#wideParts;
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
    if (this.handleNoticeAction(name)) return;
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
        this.#modeOverride = requested;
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
  private handleNoticeAction(name: unknown): boolean {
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
    if (parts !== null && parts.noticeShell.contains(target)) {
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

/** Render the workout screen into the shell's screen host (no read of its own). */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  // A mount is a fresh ride (UI-17, WKT-21): the tone module forgets which
  // signals it already consumed and drops the audio context the last ride
  // used. The category flags are the athlete's and survive.
  tones.reset();
  const screen = document.createElement("sb-screen-workout") as ScreenWorkout;
  screen.className = "sb-screen sb-screen-workout";
  screen.setAttribute("data-route", ctx.route);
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
  active.remove();
  active = null;
  void setScreenAwake(false).catch(() => undefined);
}
