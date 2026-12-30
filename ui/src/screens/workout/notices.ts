// Notice derivation and the notice surfaces of the workout screen: the badge,
// the standing status row, the 8 s announcement dialog and the wide rail
// (UI-14; NTC-01, NTC-02, NTC-04, NFR-27, NFR-30, DSN-03).
import type { NoticeTone } from "../../components/NoticeBadge";
import { t } from "../../copy/strings";
import type { LiveReadoutDto, NoticeDto } from "../../ipc";
import { setHiddenIfChanged } from "../../lib/element";
import type { RailState } from "../../ride/RideGraph";
import { WORKOUT_ACTIONS } from "./actions";
import type { ClusterNotice } from "./cluster";
import type { WideParts, WorkoutParts } from "./parts";
import type { ModeHint } from "./readouts";

export const NOTICE_TONES: readonly NoticeTone[] = ["danger", "info", "success", "warning"];
export const RESOLVED_STATE = "resolved";
export const DEFAULT_NOTICE_TONE: NoticeTone = "warning";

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
export function orderPrimary(active: ReadonlyArray<NoticeDto>): NoticeDto | null {
  return (
    active.find((notice) => notice.actionability === "actionable") ??
    active.find((notice) => notice.standing === true) ??
    active[0] ??
    null
  );
}

// ---- notices: the standing row and the 8 s announcement (UI-14) -----------

/** The uniform 8 s announcement window (NTC-01) — fallback when a record's span is unusable. */
export const NOTICE_COOLDOWN_MS = 8000;

/** A notice record is open until it resolves (§9.5 lifecycle: raised → resolved). */
export function isOpenNotice(notice: NoticeDto): boolean {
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

/** The dialog's occurrence key; the empty string while no announcement runs. */
export function noticeOccurrence(announcement: NoticeDto | null): string {
  return announcement === null ? "" : noticeOccurrenceKey(announcement);
}

/** The notice dialog's actionability word: `recoverable`, else `actionable`. */
export function noticeActionability(announcement: NoticeDto): "recoverable" | "actionable" {
  return announcement.actionability === "recoverable" ? "recoverable" : "actionable";
}

/**
 * The action slots the notice DTO carries (NTC-04, NFR-30): `["pause", "sim"]`
 * in ERG, `["pause"]` in SIM, empty while the notice is recoverable. The
 * screen renders exactly these slots — the core owns the rule, the screen
 * derives no slot from the control mode.
 */
export function noticeActionSlots(announcement: NoticeDto | null | undefined): string[] {
  return Array.isArray(announcement?.actions) ? announcement.actions : [];
}

/** The rail state of an open notice queue: queued, actionable or recoverable. */
export function railActiveState(activeCount: number, actionable: boolean): RailState {
  if (activeCount > 1) return "queued";
  return actionable ? "actionable" : "recoverable";
}

/** The notice count badge in the gauge's free upper-right space (NTC-02). */
export function renderNoticeBadge(parts: WorkoutParts, live: LiveReadoutDto | null): void {
  const notice = noticeSummary(live?.notices);
  setHiddenIfChanged(parts.badge, notice === null);
  if (notice === null) return;
  parts.badge.applyProps({
    tone: notice.tone,
    count: notice.count > 1 ? notice.count : null
  });
}

export function showHintNoticeRow(parts: WorkoutParts, hint: ModeHint): void {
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
  attachNoticeRow(parts);
}

export function showStandingNoticeRow(parts: WorkoutParts, standing: NoticeDto): void {
  parts.noticeRow.applyProps({
    tone: noticeTone(standing.severity),
    label: standing.title ?? "",
    cause: standing.body ?? "",
    action: WORKOUT_ACTIONS.reopen
  });
  attachNoticeRow(parts);
}

export function attachNoticeRow(parts: WorkoutParts): void {
  if (parts.noticeRow.parentElement !== parts.gaugeRegion) {
    parts.gaugeRegion.append(parts.noticeRow);
  }
}

export function applyNoticeDialog(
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

/** The rail render outcome: the graph's rail state and the notice its slots act on. */
export interface RailOutcome {
  readonly state: RailState;
  readonly noticeId: string | null;
}

export function showRailHint(wide: WideParts, hint: ModeHint): RailOutcome {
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
  
  return { state: "recoverable", noticeId: null };
}

export function showRailNotices(wide: WideParts, active: ReadonlyArray<NoticeDto>): RailOutcome {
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
  const noticeId = actionable && primary !== null ? primary.id : null;
  return { state, noticeId };
}

export function showRailEmpty(wide: WideParts, list: ReadonlyArray<NoticeDto>): RailOutcome {
  const hasResolved = list.some((notice) => notice.state === RESOLVED_STATE);
  setHiddenIfChanged(wide.railNotice, true);
  setHiddenIfChanged(wide.railCount, true);
  wide.railCount.textContent = "";
  setHiddenIfChanged(wide.railPause, true);
  setHiddenIfChanged(wide.railSim, true);
  
  return { state: hasResolved ? "resolved" : "empty", noticeId: null };
}

/** One cluster notice in the phone's reserved status row (CLU-12, CLU-19, CS-13). */
export function showClusterNoticeRow(parts: WorkoutParts, notice: ClusterNotice): void {
  parts.noticeRow.applyProps({
    tone: notice.tone,
    label: notice.label,
    cause: notice.cause,
    // CLU-12: a cluster notice carries no action; the row is a read-only
    // status display, so a tap emits the inert `clusterNotice` word.
    action: notice.action === "" ? WORKOUT_ACTIONS.clusterNotice : notice.action
  });
  attachNoticeRow(parts);
}

/**
 * One cluster notice in the wide reserved rail (CLU-12, CLU-19, CS-13): no
 * action slots — a cluster notice never carries one — and the rail keeps its
 * 56 px, so nothing on the ride moves (NFR-27, NFR-50).
 */
export function showRailClusterNotice(wide: WideParts, notice: ClusterNotice): RailOutcome {
  wide.railNotice.applyProps({
    tone: notice.tone,
    label: notice.label,
    cause: notice.cause,
    action: notice.action === "" ? WORKOUT_ACTIONS.clusterNotice : notice.action
  });
  setHiddenIfChanged(wide.railNotice, false);
  setHiddenIfChanged(wide.railCount, true);
  wide.railCount.textContent = "";
  setHiddenIfChanged(wide.railPause, true);
  setHiddenIfChanged(wide.railSim, true);
  return { state: "recoverable", noticeId: null };
}

export function renderRailContent(
  wide: WideParts,
  list: ReadonlyArray<NoticeDto>,
  active: ReadonlyArray<NoticeDto>,
  hint: ModeHint | null,
  cluster: ClusterNotice | null = null
): RailOutcome {
  if (hint !== null) return showRailHint(wide, hint);
  if (active.length > 0) return showRailNotices(wide, active);
  // CLU-12: a cluster notice queues behind an open core notice (the ERG
  // setpoint notice) instead of replacing it — it takes the rail only while
  // no core notice is open.
  if (cluster !== null) return showRailClusterNotice(wide, cluster);
  return showRailEmpty(wide, list);
}

/**
 * The reserved notice rail (NTC-02, NTC-04, NFR-27, NFR-30, requirements
 * §9.6): one notice row at a time — an actionable one first, then the
 * standing one — a `N open` queue count when more are open, the two fixed
 * slots Pause then Sim only while the notice is actionable. No dialog on the
 * laptop. Nothing is attached or removed from the band — the rows toggle
 * `hidden`, so the band keeps its 56 px in all five states.
 */
export function renderRail(
  wide: WideParts,
  notices: ReadonlyArray<NoticeDto> | null | undefined,
  hint: ModeHint | null,
  cluster: ClusterNotice | null = null
): RailOutcome {
  const list = Array.isArray(notices) ? notices : [];
  const active = list.filter(isActiveNotice);
  return renderRailContent(wide, list, active, hint, cluster);
}
