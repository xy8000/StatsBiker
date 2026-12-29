// The workout screen's pause/resume card and its guarded leave / short-ride
// end dialogs (DSN-14, LIVE-12; UI-22, PLT-16; SYNC-18, issue 588).
import { t } from "../../copy/strings";
import type { LiveReadoutDto, SessionStateDto } from "../../ipc";
import { setHiddenIfChanged } from "../../lib/element";
import { formatDuration } from "../../lib/format";
import { WORKOUT_ACTIONS } from "./actions";
import type { WorkoutParts, WorkoutRenderState } from "./parts";
import { pauseContext, resumeSeconds } from "./readouts";

export function renderPauseOverlay(parts: WorkoutParts, dto: SessionStateDto | null, live: LiveReadoutDto | null, state: WorkoutRenderState, endDecisionOpen: boolean): void {
  // The short-ride end dialog replaces the paused card while it stands
  // (SYNC-18): ONE dialog on screen, never two stacked cards.
  setHiddenIfChanged(parts.scrim, !state.pauseOverlay || endDecisionOpen);
  if (state.pauseOverlay) renderPauseCard(parts, dto, live, state.resuming);
  else parts.countdown.seconds = 0;
}

/** The guarded mid-workout leave dialog over the real screen (UI-22, PLT-16). */
export function renderLeaveGuard(parts: WorkoutParts, leaveOpen: boolean, host: HTMLElement): void {
  if (!leaveOpen) {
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
  if (parts.leaveShell.parentElement !== host) host.append(parts.leaveShell);
  parts.leaveShell.hidden = false;
}

/**
 * The short-ride end dialog (SYNC-18, issue 588): the DSN-14 paused pattern
 * again — a `DialogForm` inside a `DialogShell`, no close control and no
 * third action, above the guarded leave. Attached only while it stands, so a
 * ride that does not ask carries no dialog element at all (NTC-02).
 */
export function renderEndDecision(parts: WorkoutParts, endDecisionOpen: boolean, host: HTMLElement): void {
  if (!endDecisionOpen) {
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
  if (parts.endShell.parentElement !== host) host.append(parts.endShell);
  parts.endShell.hidden = false;
}

export function renderPauseCard(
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
