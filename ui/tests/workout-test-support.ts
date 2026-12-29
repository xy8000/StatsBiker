// Shared DOM helpers and fixture builders for the 04 Workout screen tests
// (split out of Workout.test.ts with the screen's concern modules).
import sessionFixture from "./fixtures/session-state.json";
import { BottomBarTwoAction } from "../src/components/BottomBarTwoAction";
import { DialogForm } from "../src/components/DialogForm";
import { DialogShell } from "../src/components/DialogShell";
import { Notice } from "../src/components/Notice";
import { NoticeDialog } from "../src/components/NoticeDialog";
import { ScaleStepper } from "../src/components/ScaleStepper";
import type { NoticeDto, SessionStateDto } from "../src/ipc";
import type { RideGraph } from "../src/ride/RideGraph";
import type { ScreenWorkout } from "../src/screens/Workout";

export const flush = async (turns = 8): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

export function fixtureDto(): SessionStateDto {
  return structuredClone(sessionFixture) as unknown as SessionStateDto;
}

export function withLive(overrides: Record<string, unknown>): SessionStateDto {
  const dto = fixtureDto();
  if (dto.live !== null) dto.live = { ...dto.live, ...overrides } as SessionStateDto["live"];
  return dto;
}

/** A WKT-26 free ride: no plan, no target, greyed gauge, SIM resistance. */
export function freeRideDto(): SessionStateDto {
  const dto = fixtureDto();
  dto.workoutId = null;
  dto.name = null;
  dto.description = null;
  dto.plan = null;
  dto.repeat = null;
  dto.blockIndex = null;
  dto.blockCount = 0;
  dto.targetW = null;
  dto.writtenTargetW = null;
  dto.enforcing = false;
  dto.controlMode = "sim";
  dto.elapsedMs = 761_000;
  if (dto.live !== null) {
    dto.live = {
      ...dto.live,
      freeRide: true,
      targetZone: null,
      overview: [],
      // The ridden watts the wide live graph draws (operator decision
      // 2026-12-20): power and heart rate, no plan.
      graph: {
        samples: [
          { tMs: 755_000, planTMs: null, powerW: 214, heartRateBpm: 141 },
          { tMs: 760_000, planTMs: null, powerW: 218, heartRateBpm: 142 },
          { tMs: 761_000, planTMs: null, powerW: 221, heartRateBpm: 142 }
        ]
      },
      progressPermille: 0,
      gearLevel: 3,
      toleranceW: null
    };
  }
  return dto;
}

/** The ERG-02 band of a manual target: `max(10 W, 5 % of target)`, rounded half-up. */
export function ergToleranceW(targetW: number): number {
  return Math.max(10, Math.floor((targetW * 5 + 50) / 100));
}

/** The same free ride switched to ERG with a manual watt target (WKT-26). */
export function freeRideErgDto(targetW = 230): SessionStateDto {
  const dto = freeRideDto();
  dto.controlMode = "erg";
  dto.enforcing = true;
  dto.setpoint = "applied";
  dto.targetW = targetW;
  dto.writtenTargetW = targetW;
  if (dto.live !== null) {
    dto.live = { ...dto.live, gearLevel: null, toleranceW: ergToleranceW(targetW) };
  }
  return dto;
}

/**
 * The free ride back in SIM after an ERG visit: the core keeps the manual
 * target as the SIM reference and reports its ERG-02 band (issue 348).
 */
export function freeRideSimReferenceDto(targetW = 230): SessionStateDto {
  const dto = freeRideErgDto(targetW);
  dto.controlMode = "sim";
  dto.enforcing = false;
  dto.setpoint = "idle";
  dto.writtenTargetW = null;
  if (dto.live !== null) dto.live = { ...dto.live, gearLevel: 3 };
  return dto;
}

export function pausedDto(): SessionStateDto {
  const dto = fixtureDto();
  dto.paused = true;
  dto.inLeadIn = false;
  dto.writtenTargetW = 41;
  return dto;
}

export function resumingDto(leadInRemainingMs: number): SessionStateDto {
  const dto = fixtureDto();
  dto.paused = false;
  dto.inLeadIn = true;
  if (dto.live !== null) dto.live = { ...dto.live, leadInRemainingMs };
  return dto;
}

export function notice(overrides: Partial<NoticeDto> = {}): NoticeDto {
  return {
    id: "n-1",
    severity: "warning",
    tone: false,
    phase: "work",
    title: "ERG target not taken",
    body: "The trainer took 203 W but power did not follow.",
    actionability: "actionable",
    actions: ["pause", "sim"],
    raisedAtMs: 2_250_000,
    clearsAtMs: 2_258_000,
    standing: false,
    state: "raised",
    ...overrides
  };
}

export async function renderDto(dto: SessionStateDto): Promise<ScreenWorkout> {
  const screen = document.createElement("sb-screen-workout") as ScreenWorkout;
  document.body.appendChild(screen);
  screen.dto = dto;
  await flush();
  return screen;
}

export function row(screen: ScreenWorkout, metric: string): HTMLElement {
  const element = screen.querySelector<HTMLElement>(`[data-metric="${metric}"]`);
  if (element === null) throw new Error(`missing row ${metric}`);
  return element;
}

export function currentValue(screen: ScreenWorkout, metric: string): string {
  return (
    row(screen, metric).querySelector(".sb-screen-workout__current .sb-screen-workout__value")
      ?.textContent ?? ""
  );
}

export function averageValue(screen: ScreenWorkout, metric: string): string {
  return (
    row(screen, metric).querySelector(".sb-screen-workout__average .sb-screen-workout__value")
      ?.textContent ?? ""
  );
}

export function timeValue(screen: ScreenWorkout, metric: string): string {
  return (
    row(screen, metric).querySelector(".sb-screen-workout__average .sb-screen-workout__value")
      ?.textContent ?? ""
  );
}

export function rowLabel(screen: ScreenWorkout, metric: string): string {
  return row(screen, metric).querySelector(".sb-screen-workout__label")?.textContent ?? "";
}

export function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

/** Every sb-action detail that reaches the screen (the components bubble). */
export function listen(screen: ScreenWorkout): Array<Record<string, unknown>> {
  const events: Array<Record<string, unknown>> = [];
  screen.addEventListener("sb-action", (event) => {
    events.push({ ...(event as CustomEvent<Record<string, unknown>>).detail });
  });
  return events;
}

/** Only the actions the screen itself re-emitted (routes, the mode change). */
export function listenOwn(screen: ScreenWorkout): Array<Record<string, unknown>> {
  const events: Array<Record<string, unknown>> = [];
  screen.addEventListener("sb-action", (event) => {
    if (event.target !== screen) return;
    events.push({ ...(event as CustomEvent<Record<string, unknown>>).detail });
  });
  return events;
}

export function scaleStepper(screen: ScreenWorkout): ScaleStepper {
  const el = screen.querySelector("sb-scale-stepper") as ScaleStepper | null;
  if (el === null) throw new Error("missing ScaleStepper");
  return el;
}

export function actionBar(screen: ScreenWorkout): BottomBarTwoAction {
  const el = screen.querySelector("sb-bottom-bar-two-action") as BottomBarTwoAction | null;
  if (el === null) throw new Error("missing action bar");
  return el;
}

export function dialog(screen: ScreenWorkout): DialogForm {
  const el = screen.querySelector("sb-dialog-form") as DialogForm | null;
  if (el === null) throw new Error("missing DialogForm");
  return el;
}

export function scrim(screen: ScreenWorkout): HTMLElement {
  const el = screen.querySelector<HTMLElement>(".sb-screen-workout__scrim");
  if (el === null) throw new Error("missing scrim");
  return el;
}

export function leaveShellOf(screen: ScreenWorkout): DialogShell {
  const el = screen.querySelector<DialogShell>(".sb-screen-workout__leave-shell");
  if (el === null) throw new Error("missing leave DialogShell");
  return el;
}

export function leaveDialogOf(screen: ScreenWorkout): HTMLElement {
  const el = screen.querySelector<HTMLElement>("sb-dialog-danger");
  if (el === null) throw new Error("missing DialogDanger");
  return el;
}

export function pauseValue(screen: ScreenWorkout): string {
  return screen.querySelector(".sb-lead-in-countdown__figure")?.textContent ?? "";
}

export function pauseCaption(screen: ScreenWorkout): string {
  return screen.querySelector(".sb-lead-in-countdown__caption")?.textContent ?? "";
}

export function pauseLine(screen: ScreenWorkout): string {
  return screen.querySelector(".sb-lead-in-countdown__context")?.textContent ?? "";
}

export function leadInSegments(screen: ScreenWorkout): string[] {
  return [...screen.querySelectorAll(".sb-lead-in-countdown__segment")].map(
    (segment) => segment.getAttribute("data-lit") ?? ""
  );
}

/** A DTO with the given notices and the ride clock set to `elapsedMs`. */
export function withNotices(notices: NoticeDto[], elapsedMs: number): SessionStateDto {
  const dto = withLive({ notices });
  dto.elapsedMs = elapsedMs;
  return dto;
}

export function noticeShellOf(screen: ScreenWorkout): DialogShell {
  const el = screen.querySelector("sb-dialog-shell") as DialogShell | null;
  if (el === null) throw new Error("missing DialogShell");
  return el;
}

export function noticeDialogOf(screen: ScreenWorkout): NoticeDialog {
  const el = screen.querySelector("sb-notice-dialog") as NoticeDialog | null;
  if (el === null) throw new Error("missing NoticeDialog");
  return el;
}

export function standingRowOf(screen: ScreenWorkout): Notice | null {
  return screen.querySelector("sb-notice") as Notice | null;
}

export async function renderWideScreen(dto: SessionStateDto): Promise<ScreenWorkout> {
  const screen = document.createElement("sb-screen-workout") as ScreenWorkout;
  screen.wide = true;
  document.body.appendChild(screen);
  screen.dto = dto;
  await flush();
  return screen;
}

export function wideGraph(screen: ScreenWorkout): RideGraph {
  const graph = screen.querySelector("sb-ride-graph") as RideGraph | null;
  if (graph === null) throw new Error("missing RideGraph");
  return graph;
}
