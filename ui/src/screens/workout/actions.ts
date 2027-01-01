// The sb-action vocabulary of the workout screen and the parsing of incoming
// `sb-action` details (UI-13, UI-14, UI-20, UI-22).
import type { ControlMode } from "../../components/SegmentedControl";
import type { GraphWindowMode } from "../../ride/RideGraph";
import { isFiniteNumber } from "./readouts";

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
  // The local quiet `not applied` cluster notice (CS-13, PLT-03): a tap on
  // the reserved row dismisses it — nothing is sent to the core or the Main.
  dismissClusterNotice: "dismissClusterNotice",
  // A session cluster notice is a read-only status display (CLU-12): a tap
  // emits this inert word so the row never reopens an unrelated announcement.
  clusterNotice: "clusterNotice",
  // The wide ride header's fullscreen toggle (issue 794): the shell owns the
  // window state and answers `set_fullscreen`; the screen only requests it.
  fullscreen: "fullscreen",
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

/** The `detail` of an `sb-action` event, or null when it carries none. */
export function workoutActionDetail(event: Event): object | null {
  const detail = (event as CustomEvent<unknown>).detail;
  if (typeof detail !== "object") return null;
  if (detail === null) return null;
  return detail;
}

/** The ERG/SIM mode a `mode` action requests, or null for an unknown word. */
export function requestedControlMode(detail: object): ControlMode | null {
  const requested = (detail as { mode?: unknown }).mode;
  if (requested !== "erg" && requested !== "sim") return null;
  return requested;
}

/** The graph window a `window` action requests, or null for an unknown word. */
export function requestedGraphWindow(detail: object): GraphWindowMode | null {
  const requested = (detail as { mode?: unknown }).mode;
  if (requested !== "10min" && requested !== "whole") return null;
  return requested;
}

/**
 * The stepped value of a `{ name, delta }` stepper action: the DTO's current
 * value plus the delta, or null when either is unusable.
 */
export function steppedValue(detail: object, current: number | null): number | null {
  const delta = (detail as { delta?: unknown }).delta;
  if (typeof delta !== "number") return null;
  if (!Number.isFinite(delta)) return null;
  if (!isFiniteNumber(current)) return null;
  return current + delta;
}
