// <sb-screen-workout> DOM tests (UI-12 + UI-13): the 04 Workout gauge screen
// rendered from the SessionStateDto fixture — the ride header, the ERG|SIM
// switch in the header row, the gauge inputs, the zone progress bar, the
// four-row / ten-number body of LIVE-01, the N.A. heart rate (the row does not
// collapse), the LIVE-06 stale marker and age, the notice badge's visibility,
// no graph element at this width (Q16 = a), the UI-13 control zone (the
// ScaleStepper bounds from canScaleUp/canScaleDown, the target readout, the
// Next | Pause action bar with no Previous anywhere), the DSN-14 paused and
// resuming cards (frozen ELAPSED, no tick, one-action End, disabled lead-in
// slot with no cancel), the WKT-26 free-ride variant, the helpers and the
// module lifecycle.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import sessionFixture from "../../tests/fixtures/session-state.json";
import rampFixture from "../../tests/fixtures/session-state-ramp.json";
import { FakeAudioContext } from "../../tests/fake-audio";
import { BottomBarTwoAction } from "../components/BottomBarTwoAction";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { Notice } from "../components/Notice";
import { NoticeBadge } from "../components/NoticeBadge";
import { NoticeDialog } from "../components/NoticeDialog";
import { OverviewStrip } from "../components/OverviewStrip";
import { ScaleStepper } from "../components/ScaleStepper";
import { SegmentedControl } from "../components/SegmentedControl";
import { Stepper } from "../components/Stepper";
import { t } from "../copy/strings";
import { setTransport } from "../ipc";
import type { NoticeDto, SessionStateDto, SignalDto } from "../ipc";
import { Gauge } from "../ride/Gauge";
import { RideGraph, planSegments } from "../ride/RideGraph";
import { RideHeader } from "../ride/RideHeader";
import { ZoneProgressBar } from "../ride/ZoneProgressBar";
import {
  AUDIO_FLAGS_KEY,
  BOUNDARY_BEEP_HZ,
  NOTICE_BEEP_HZ,
  SHORT_BEEP_HZ,
  tones
} from "../lib/tone";
import { LEAD_IN_SEGMENTS, leadInLit } from "../lib/leadInCountdown";
import * as Workout from "./Workout";
import {
  NOTICE_COOLDOWN_MS,
  GEAR_MAX,
  GEAR_MIN,
  GEAR_STEP,
  ScreenWorkout,
  WORKOUT_ACTIONS,
  activeAnnouncement,
  blockDurationMs,
  blockProgressPermille,
  freeRideSubtitle,
  headerBlockName,
  headerTargetLabel,
  isActiveNotice,
  isFreeRide,
  isLastBlock,
  liveToleranceW,
  metricLabel,
  modeOf,
  modeHintFor,
  nextAvailable,
  noticeCooldownMs,
  noticeCountdownSeconds,
  noticeOccurrenceKey,
  noticeRemainingMs,
  noticeSummary,
  noticeTone,
  pauseContext,
  planTotalMs,
  powerDeltaLine,
  primaryNotice,
  resumeSeconds,
  standingNotice,
  targetReadoutW,
  wideBlockSub,
  wideTargetLabel,
  workoutClock
} from "./Workout";
import { setPlotDriver } from "../ride/uplot";
import type { ScreenContext } from "./screen";

const flush = async (turns = 8): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function fixtureDto(): SessionStateDto {
  return structuredClone(sessionFixture) as unknown as SessionStateDto;
}

function withLive(overrides: Record<string, unknown>): SessionStateDto {
  const dto = fixtureDto();
  if (dto.live !== null) dto.live = { ...dto.live, ...overrides } as SessionStateDto["live"];
  return dto;
}

/** A WKT-26 free ride: no plan, no target, greyed gauge, SIM resistance. */
function freeRideDto(): SessionStateDto {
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
function ergToleranceW(targetW: number): number {
  return Math.max(10, Math.floor((targetW * 5 + 50) / 100));
}

/** The same free ride switched to ERG with a manual watt target (WKT-26). */
function freeRideErgDto(targetW = 230): SessionStateDto {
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
function freeRideSimReferenceDto(targetW = 230): SessionStateDto {
  const dto = freeRideErgDto(targetW);
  dto.controlMode = "sim";
  dto.enforcing = false;
  dto.setpoint = "idle";
  dto.writtenTargetW = null;
  if (dto.live !== null) dto.live = { ...dto.live, gearLevel: 3 };
  return dto;
}

function pausedDto(): SessionStateDto {
  const dto = fixtureDto();
  dto.paused = true;
  dto.inLeadIn = false;
  dto.writtenTargetW = 41;
  return dto;
}

function resumingDto(leadInRemainingMs: number): SessionStateDto {
  const dto = fixtureDto();
  dto.paused = false;
  dto.inLeadIn = true;
  if (dto.live !== null) dto.live = { ...dto.live, leadInRemainingMs };
  return dto;
}

function notice(overrides: Partial<NoticeDto> = {}): NoticeDto {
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

async function renderDto(dto: SessionStateDto): Promise<ScreenWorkout> {
  const screen = document.createElement("sb-screen-workout") as ScreenWorkout;
  document.body.appendChild(screen);
  screen.dto = dto;
  await flush();
  return screen;
}

function row(screen: ScreenWorkout, metric: string): HTMLElement {
  const element = screen.querySelector<HTMLElement>(`[data-metric="${metric}"]`);
  if (element === null) throw new Error(`missing row ${metric}`);
  return element;
}

function currentValue(screen: ScreenWorkout, metric: string): string {
  return (
    row(screen, metric).querySelector(".sb-screen-workout__current .sb-screen-workout__value")
      ?.textContent ?? ""
  );
}

function averageValue(screen: ScreenWorkout, metric: string): string {
  return (
    row(screen, metric).querySelector(".sb-screen-workout__average .sb-screen-workout__value")
      ?.textContent ?? ""
  );
}

function timeValue(screen: ScreenWorkout, metric: string): string {
  return (
    row(screen, metric).querySelector(".sb-screen-workout__average .sb-screen-workout__value")
      ?.textContent ?? ""
  );
}

function rowLabel(screen: ScreenWorkout, metric: string): string {
  return row(screen, metric).querySelector(".sb-screen-workout__label")?.textContent ?? "";
}

function click(element: Element | null): void {
  if (element === null) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

/** Every sb-action detail that reaches the screen (the components bubble). */
function listen(screen: ScreenWorkout): Array<Record<string, unknown>> {
  const events: Array<Record<string, unknown>> = [];
  screen.addEventListener("sb-action", (event) => {
    events.push({ ...(event as CustomEvent<Record<string, unknown>>).detail });
  });
  return events;
}

/** Only the actions the screen itself re-emitted (routes, the mode change). */
function listenOwn(screen: ScreenWorkout): Array<Record<string, unknown>> {
  const events: Array<Record<string, unknown>> = [];
  screen.addEventListener("sb-action", (event) => {
    if (event.target !== screen) return;
    events.push({ ...(event as CustomEvent<Record<string, unknown>>).detail });
  });
  return events;
}

function scaleStepper(screen: ScreenWorkout): ScaleStepper {
  const el = screen.querySelector("sb-scale-stepper") as ScaleStepper | null;
  if (el === null) throw new Error("missing ScaleStepper");
  return el;
}

function actionBar(screen: ScreenWorkout): BottomBarTwoAction {
  const el = screen.querySelector("sb-bottom-bar-two-action") as BottomBarTwoAction | null;
  if (el === null) throw new Error("missing action bar");
  return el;
}

function dialog(screen: ScreenWorkout): DialogForm {
  const el = screen.querySelector("sb-dialog-form") as DialogForm | null;
  if (el === null) throw new Error("missing DialogForm");
  return el;
}

function scrim(screen: ScreenWorkout): HTMLElement {
  const el = screen.querySelector<HTMLElement>(".sb-screen-workout__scrim");
  if (el === null) throw new Error("missing scrim");
  return el;
}

function leaveShellOf(screen: ScreenWorkout): DialogShell {
  const el = screen.querySelector<DialogShell>(".sb-screen-workout__leave-shell");
  if (el === null) throw new Error("missing leave DialogShell");
  return el;
}

function leaveDialogOf(screen: ScreenWorkout): HTMLElement {
  const el = screen.querySelector<HTMLElement>("sb-dialog-danger");
  if (el === null) throw new Error("missing DialogDanger");
  return el;
}

function pauseValue(screen: ScreenWorkout): string {
  return screen.querySelector(".sb-lead-in-countdown__figure")?.textContent ?? "";
}

function pauseCaption(screen: ScreenWorkout): string {
  return screen.querySelector(".sb-lead-in-countdown__caption")?.textContent ?? "";
}

function pauseLine(screen: ScreenWorkout): string {
  return screen.querySelector(".sb-lead-in-countdown__context")?.textContent ?? "";
}

function leadInSegments(screen: ScreenWorkout): string[] {
  return [...screen.querySelectorAll(".sb-lead-in-countdown__segment")].map(
    (segment) => segment.getAttribute("data-lit") ?? ""
  );
}

/** A DTO with the given notices and the ride clock set to `elapsedMs`. */
function withNotices(notices: NoticeDto[], elapsedMs: number): SessionStateDto {
  const dto = withLive({ notices });
  dto.elapsedMs = elapsedMs;
  return dto;
}

function noticeShellOf(screen: ScreenWorkout): DialogShell {
  const el = screen.querySelector("sb-dialog-shell") as DialogShell | null;
  if (el === null) throw new Error("missing DialogShell");
  return el;
}

function noticeDialogOf(screen: ScreenWorkout): NoticeDialog {
  const el = screen.querySelector("sb-notice-dialog") as NoticeDialog | null;
  if (el === null) throw new Error("missing NoticeDialog");
  return el;
}

function standingRowOf(screen: ScreenWorkout): Notice | null {
  return screen.querySelector("sb-notice") as Notice | null;
}

afterEach(() => {
  Workout.unmount();
  document.body.replaceChildren();
  vi.useRealTimers();
});

describe("04 Workout screen — the LIVE-01 body", () => {
  it("renders the ride header, the gauge, the bar and every number in its row", async () => {
    const screen = await renderDto(fixtureDto());

    // The ride header (LIVE-01 header rule, LIVE-04): block name and interval
    // only — the target lives in the band beside the ScaleStepper (WKT-29).
    const header = screen.querySelector("sb-ride-header") as RideHeader;
    expect(header).not.toBeNull();
    expect(header.querySelector("h1")?.textContent).toBe("10 min at 90 %");
    expect(header.querySelector(".sb-ride-header__interval")?.textContent).toBe("INTERVAL 6 / 7");
    expect(header.querySelector(".sb-ride-header__target-label")).toBeNull();

    // The four-row / ten-number body (LIVE-01).
    expect(screen.querySelector(".sb-screen-workout__caption-now")?.textContent).toBe(
      t("screens.workout.captions.now")
    );
    expect(screen.querySelector(".sb-screen-workout__caption-avg")?.textContent).toBe(
      t("screens.workout.captions.avg")
    );
    expect(currentValue(screen, "power")).toBe("218");
    expect(averageValue(screen, "power")).toBe("214");
    expect(currentValue(screen, "heartRate")).toBe("142");
    expect(averageValue(screen, "heartRate")).toBe("138");
    expect(currentValue(screen, "cadence")).toBe("87");
    expect(averageValue(screen, "cadence")).toBe("88");
    expect(timeValue(screen, "intervalLeft")).toBe("06:30");
    expect(timeValue(screen, "workoutLeft")).toBe("12:30");

    // Every value carries its unit in the same row (style-guide §10).
    expect(
      row(screen, "power").querySelector(".sb-screen-workout__current .sb-screen-workout__unit")
        ?.textContent
    ).toBe("W");
    expect(
      row(screen, "heartRate").querySelector(".sb-screen-workout__current .sb-screen-workout__unit")
        ?.textContent
    ).toBe("bpm");
    expect(
      row(screen, "cadence").querySelector(".sb-screen-workout__average .sb-screen-workout__unit")
        ?.textContent
    ).toBe("rpm");
    expect(
      row(screen, "intervalLeft").querySelector(".sb-screen-workout__unit")?.textContent
    ).toBe("min");
    expect(
      row(screen, "workoutLeft").querySelector(".sb-screen-workout__unit")?.textContent
    ).toBe("min");

    // The rows are in the master's order, all five present.
    expect([...screen.querySelectorAll("[data-metric]")].map((el) => el.getAttribute("data-metric"))).toEqual([
      "power",
      "heartRate",
      "cadence",
      "intervalLeft",
      "workoutLeft"
    ]);

    // The gauge takes its inputs from the DTO.
    const gauge = screen.querySelector("sb-gauge") as Gauge;
    expect(gauge.powerW).toBe(218);
    expect(gauge.targetW).toBe(203);
    expect(gauge.effectiveFtpW).toBe(225);
    expect(gauge.toleranceW).toBe(10);
    expect(gauge.greyed).toBe(false);

    // The zone progress bar is fed from live.overview and live.progressPermille.
    const bar = screen.querySelector("sb-zone-progress-bar") as ZoneProgressBar;
    expect(bar.progressPermille).toBe(750);
    expect(bar.hasAttribute("free-ride")).toBe(false);
    expect(bar.geometry.segments).toHaveLength(7);
    expect(bar.geometry.segments.map((segment) => segment.zone)).toEqual([
      "z2",
      "z3",
      "z2",
      "z3",
      "z2",
      "z3",
      "z1"
    ]);
    expect(bar.geometry.segments.map((segment) => segment.durationS)).toEqual([
      600, 600, 120, 600, 120, 600, 360
    ]);

    // No notices in the fixture: the badge is hidden.
    const badge = screen.querySelector("sb-notice-badge") as NoticeBadge;
    expect(badge.hidden).toBe(true);
  });

  it("renders a null heart rate as N.A. with no unit and keeps the row in place", async () => {
    const dto = withLive({ heartRateBpm: null, heartRateAgeMs: null });
    if (dto.live !== null) {
      dto.live.intervalAvg = { ...dto.live.intervalAvg, heartRateBpm: null };
    }
    const screen = await renderDto(dto);

    expect(currentValue(screen, "heartRate")).toBe(t("common.notAvailable"));
    expect(averageValue(screen, "heartRate")).toBe(t("common.notAvailable"));
    const units = row(screen, "heartRate").querySelectorAll<HTMLElement>(".sb-screen-workout__unit");
    expect(units).toHaveLength(2);
    expect([...units].every((unit) => unit.hidden && unit.textContent === "")).toBe(true);
    // The four-row pattern is identical on every ride: the row is still there.
    expect(screen.querySelectorAll("[data-metric]")).toHaveLength(5);
    expect(rowLabel(screen, "heartRate")).toBe(t("screens.workout.metric.heartRate"));
    // The other rows are untouched.
    expect(currentValue(screen, "power")).toBe("218");
    expect(currentValue(screen, "cadence")).toBe("87");
  });

  it("marks a stale source with its age and lets the other metrics keep updating", async () => {
    const screen = await renderDto(withLive({ powerStale: true, powerAgeMs: 18_000 }));

    expect(row(screen, "power").getAttribute("data-stale")).toBe("true");
    expect(rowLabel(screen, "power")).toBe("POWER · STALE 18 s");
    expect(row(screen, "heartRate").getAttribute("data-stale")).toBe("false");
    expect(row(screen, "cadence").getAttribute("data-stale")).toBe("false");
    expect(rowLabel(screen, "heartRate")).toBe("HEART RATE");

    // A later poll: power is back, heart rate moved on — the marker clears and
    // the other streams kept their rows.
    const next = withLive({ powerStale: false, powerAgeMs: 90, heartRateBpm: 150 });
    screen.dto = next;
    await flush();
    expect(row(screen, "power").getAttribute("data-stale")).toBe("false");
    expect(rowLabel(screen, "power")).toBe("POWER");
    expect(currentValue(screen, "heartRate")).toBe("150");
    expect(currentValue(screen, "power")).toBe("218");
  });

  it("shows the stale age in minutes past one minute", async () => {
    const screen = await renderDto(withLive({ cadenceStale: true, cadenceAgeMs: 65_000 }));
    expect(rowLabel(screen, "cadence")).toBe("CADENCE · STALE 1:05 min");
  });

  it("renders nothing of its own before the first poll and N.A. without a live readout", async () => {
    const empty = document.createElement("sb-screen-workout") as ScreenWorkout;
    document.body.appendChild(empty);
    await flush();
    expect(empty.querySelector<HTMLElement>("sb-notice-badge")?.hidden).toBe(true);
    expect(currentValue(empty, "power")).toBe(t("common.notAvailable"));

    const dto = fixtureDto();
    dto.live = null;
    const screen = await renderDto(dto);
    expect(currentValue(screen, "power")).toBe(t("common.notAvailable"));
    expect(currentValue(screen, "heartRate")).toBe(t("common.notAvailable"));
    expect(timeValue(screen, "intervalLeft")).toBe(t("common.notAvailable"));
    expect(row(screen, "intervalLeft").querySelector<HTMLElement>(".sb-screen-workout__unit")?.hidden).toBe(
      true
    );
    expect(screen.querySelector<HTMLElement>("sb-notice-badge")?.hidden).toBe(true);
  });
});

describe("04 Workout screen — the notice badge (NTC-02)", () => {
  it("stays hidden while notices is empty or holds only resolved entries", async () => {
    const screen = await renderDto(fixtureDto());
    expect(screen.querySelector<HTMLElement>("sb-notice-badge")?.hidden).toBe(true);

    screen.dto = withLive({ notices: [notice({ state: "resolved", standing: false })] });
    await flush();
    expect(screen.querySelector<HTMLElement>("sb-notice-badge")?.hidden).toBe(true);
  });

  it("shows the badge with the severity tone for a raised notice", async () => {
    const screen = await renderDto(
      withLive({ notices: [notice({ severity: "danger", state: "raised" })] })
    );
    const badge = screen.querySelector("sb-notice-badge") as NoticeBadge;

    expect(badge.hidden).toBe(false);
    expect(badge.getAttribute("data-tone")).toBe("danger");
    expect(badge.count).toBeNull();
  });

  it("keeps the badge up for a standing entry and counts the open notices", async () => {
    const screen = await renderDto(
      withLive({
        notices: [
          notice({ id: "n-1", severity: "warning", state: "acknowledged", standing: true }),
          notice({ id: "n-2", severity: "danger", state: "raised" })
        ]
      })
    );
    const badge = screen.querySelector("sb-notice-badge") as NoticeBadge;

    expect(badge.hidden).toBe(false);
    // A standing notice is the primary one (NTC-01: the standing row stays).
    expect(badge.getAttribute("data-tone")).toBe("warning");
    expect(badge.count).toBe(2);
    expect(badge.querySelector(".sb-notice-badge__count")?.textContent).toBe("2");
    expect(badge.querySelector<HTMLElement>(".sb-notice-badge__count")?.hidden).toBe(false);
  });

  it("emits one notice action when the badge is tapped", async () => {
    const screen = await renderDto(withLive({ notices: [notice()] }));
    const seen = listen(screen);

    click(screen.querySelector("sb-notice-badge button"));
    await flush();

    expect(seen).toEqual([{ name: WORKOUT_ACTIONS.notice }]);
  });
});

describe("04 Workout screen — the control zone (UI-13)", () => {
  it("renders the ERG|SIM switch in the header row, fed from the DTO's enforcing flag", async () => {
    const screen = await renderDto(fixtureDto());
    const top = screen.querySelector(".sb-screen-workout__top");
    const mode = top?.querySelector("sb-segmented-control") as SegmentedControl;
    expect(mode).not.toBeNull();
    expect(top?.querySelector("sb-ride-header")).not.toBeNull();
    expect(mode.mode).toBe("erg");
    expect(mode.getAttribute("data-mode")).toBe("erg");
  });

  it("emits the mode change without navigation and follows the core on the next poll", async () => {
    const screen = await renderDto(fixtureDto());
    const own = listenOwn(screen);
    const all = listen(screen);
    const mode = screen.querySelector("sb-segmented-control") as SegmentedControl;

    click(mode.querySelector('[data-option="sim"]'));
    await flush();

    expect(screen.controlMode).toBe("sim");
    expect(mode.mode).toBe("sim");
    expect(mode.getAttribute("mode")).toBe("sim");
    // No event carries a route: the switch never navigates (WKT-18).
    expect(all.every((detail) => detail.route === undefined)).toBe(true);
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.mode, mode: "sim", controlMode: "sim" }]);

    // The core reports the switch (controlMode sim, enforcing false) — no
    // reset of the state.
    screen.dto = { ...fixtureDto(), controlMode: "sim", enforcing: false };
    await flush();
    expect(screen.controlMode).toBe("sim");
    expect(mode.mode).toBe("sim");

    // The core switches back to ERG: the override clears and follows the core.
    screen.dto = fixtureDto();
    await flush();
    expect(screen.controlMode).toBe("erg");
    expect(mode.mode).toBe("erg");
  });

  it("falls back to the DTO's mode and names the cause when set_control_mode is refused (operator report 2026-12-20)", async () => {
    const simDto: SessionStateDto = { ...fixtureDto(), controlMode: "sim", enforcing: false };
    const screen = await renderDto(simDto);
    const mode = screen.querySelector("sb-segmented-control") as SegmentedControl;
    const own = listenOwn(screen);

    // SIM → ERG without a trainer: the switch is optimistic until the core answers.
    click(mode.querySelector('[data-option="erg"]'));
    await flush();
    expect(screen.controlMode).toBe("erg");
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.mode, mode: "erg", controlMode: "erg" }]);

    // The answer is a refusal: the override falls back to the DTO's SIM and the
    // cause sits in the reserved status row — never a navigation or a crash.
    screen.rejectMode({ message: "unsupported: no device connected", retryable: false });
    await flush();
    expect(screen.controlMode).toBe("sim");
    expect(mode.mode).toBe("sim");
    expect(mode.getAttribute("mode")).toBe("sim");
    expect(screen.modeHint).toEqual({
      tone: "warning",
      label: t("screens.workout.modeError.label"),
      cause: t("screens.workout.modeError.noDevice")
    });

    const row = standingRowOf(screen);
    expect(row).not.toBeNull();
    expect(row?.parentElement).toBe(
      screen.querySelector(".sb-screen-workout__gauge-region") as HTMLElement
    );
    expect(row?.tone).toBe("warning");
    expect(row?.label).toBe(t("screens.workout.modeError.label"));
    expect(row?.cause).toBe("Trainer not connected");
    expect(row?.action).toBe(WORKOUT_ACTIONS.dismissModeHint);

    // A tap on the hint dismisses it locally: no sb-action reaches the shell.
    const ownBefore = own.length;
    click(row?.querySelector("button") ?? null);
    await flush();
    expect(standingRowOf(screen)).toBeNull();
    expect(screen.modeHint).toBeNull();
    expect(own).toHaveLength(ownBefore);
  });

  it("keeps a real write fault an error hint (danger tone) and clears the hint on the next mode request", async () => {
    const screen = await renderDto(fixtureDto());
    const mode = screen.querySelector("sb-segmented-control") as SegmentedControl;

    click(mode.querySelector('[data-option="sim"]'));
    await flush();
    screen.rejectMode({ message: "timed out after 2000 ms", retryable: true });
    await flush();

    expect(screen.controlMode).toBe("erg");
    const row = standingRowOf(screen);
    expect(row?.tone).toBe("danger");
    expect(row?.label).toBe(t("screens.workout.modeError.label"));
    expect(row?.cause).toBe("timed out after 2000 ms");

    // The next attempt clears the old hint at once; a core mode change does too.
    click(mode.querySelector('[data-option="sim"]'));
    await flush();
    expect(standingRowOf(screen)).toBeNull();
    screen.rejectMode({ message: "timed out after 2000 ms", retryable: true });
    await flush();
    expect(standingRowOf(screen)).not.toBeNull();
    screen.dto = { ...fixtureDto(), controlMode: "sim", enforcing: false };
    await flush();
    expect(standingRowOf(screen)).toBeNull();
    expect(screen.modeHint).toBeNull();
  });

  it("shows a refused-mode hint ahead of a standing core notice and hands the row back when dismissed", async () => {
    // Operator report 2026-12-20, v0.1.8: a refused mode switch is a direct
    // answer to the athlete's tap and must never be invisible behind a core
    // notice — it takes the reserved status row while it stands; the core's
    // notice (still counted by the badge) returns when the hint is dismissed.
    const stale = notice({
      id: "n-stale",
      title: "Stale · 18 s",
      body: "last sample 18 s ago",
      standing: true,
      state: "acknowledged",
      actionability: "recoverable",
      actions: null,
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const screen = await renderDto(withNotices([stale], 2_250_000));
    screen.rejectMode({ message: "unsupported: no device connected", retryable: false });
    await flush();

    const row = standingRowOf(screen);
    expect(row?.label).toBe(t("screens.workout.modeError.label"));
    expect(row?.cause).toBe("Trainer not connected");
    expect(row?.action).toBe(WORKOUT_ACTIONS.dismissModeHint);

    // Dismissing the hint gives the row back to the standing core notice.
    click(row?.querySelector("button") ?? null);
    await flush();
    const back = standingRowOf(screen);
    expect(back?.label).toBe("Stale · 18 s");
    expect(back?.action).toBe(WORKOUT_ACTIONS.reopen);

    // A core mode change clears a hint too: the notice is back without a tap.
    screen.rejectMode({ message: "unsupported: no device connected", retryable: false });
    await flush();
    expect(standingRowOf(screen)?.label).toBe(t("screens.workout.modeError.label"));
    screen.dto = {
      ...withNotices([stale], 2_250_000),
      controlMode: "sim",
      enforcing: false
    };
    await flush();
    expect(standingRowOf(screen)?.label).toBe("Stale · 18 s");
  });

  it("shows the target readout beside the stepper and the ScaleStepper on the ride's scale", async () => {
    const screen = await renderDto(fixtureDto());

    expect(screen.querySelector(".sb-screen-workout__target-label")?.textContent).toBe(
      "TARGET · ENFORCED IN ERG"
    );
    expect(screen.querySelector(".sb-screen-workout__target-value")?.textContent).toBe("203 W");
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__target")?.hidden).toBe(false);

    const scale = scaleStepper(screen);
    expect(scale.value).toBe(100);
    expect(scale.min).toBe(50);
    expect(scale.max).toBe(200);
    expect(scale.canDecrease).toBe(true);
    expect(scale.canIncrease).toBe(true);
    expect(scale.decreaseName).toBe(WORKOUT_ACTIONS.scaleDown);
    expect(scale.increaseName).toBe(WORKOUT_ACTIONS.scaleUp);
    // The footer/band stepper carries no SCALE word (operator report
    // 2026-12-20): the label slot is hidden and empty in both layouts, so the
    // stepper is the same 44 px box as the buttons around it.
    const scaleLabel = scale.querySelector<HTMLElement>(".sb-scale-stepper__label");
    expect(scaleLabel?.hidden).toBe(true);
    expect(scaleLabel?.textContent).toBe("");
  });

  it("takes the stepper bounds from canScaleUp / canScaleDown", async () => {
    const screen = await renderDto({ ...fixtureDto(), scalePercent: 200, canScaleUp: false });
    let scale = scaleStepper(screen);
    expect(scale.value).toBe(200);
    expect(scale.canIncrease).toBe(false);
    expect(scale.canDecrease).toBe(true);
    expect(scale.querySelector<HTMLButtonElement>(".sb-scale-stepper__button-plus")?.disabled).toBe(true);
    expect(scale.getAttribute("data-state")).toBe("at max");

    screen.dto = { ...fixtureDto(), scalePercent: 50, canScaleDown: false };
    await flush();
    scale = scaleStepper(screen);
    expect(scale.value).toBe(50);
    expect(scale.canDecrease).toBe(false);
    expect(scale.canIncrease).toBe(true);
    expect(scale.querySelector<HTMLButtonElement>(".sb-scale-stepper__button-minus")?.disabled).toBe(true);
    expect(scale.getAttribute("data-state")).toBe("at min");
  });

  it("emits one scale step per press and stays silent at a bound", async () => {
    const screen = await renderDto(fixtureDto());
    const scale = scaleStepper(screen);
    const events = listen(screen);

    click(scale.querySelector(".sb-scale-stepper__button-plus"));
    click(scale.querySelector(".sb-scale-stepper__button-minus"));
    expect(events).toEqual([
      { name: WORKOUT_ACTIONS.scaleUp, delta: 1 },
      { name: WORKOUT_ACTIONS.scaleDown, delta: -1 }
    ]);

    const silent = listen(screen);
    screen.dto = { ...fixtureDto(), scalePercent: 200, canScaleUp: false };
    await flush();
    click(scaleStepper(screen).querySelector(".sb-scale-stepper__button-plus"));
    expect(silent).toEqual([]);
  });

  it("carries Next and Pause in the action bar and no Previous anywhere", async () => {
    const screen = await renderDto(fixtureDto());
    const bar = actionBar(screen);

    expect(bar.secondaryLabel).toBe("Next");
    expect(bar.secondaryAction).toBe(WORKOUT_ACTIONS.next);
    expect(bar.primaryLabel).toBe("Pause");
    expect(bar.primaryAction).toBe(WORKOUT_ACTIONS.pause);

    const slots = [...bar.querySelectorAll(".sb-bottom-bar__slot")];
    expect(slots.map((slot) => slot.textContent)).toEqual(["Next", "Pause"]);
    // Forward only (WKT-12, NFR-30): no Previous control or label, and no
    // three-slot bar carrying a hidden prev slot.
    expect(screen.querySelector("sb-bottom-bar-three-action")).toBeNull();
    expect(screen.querySelector('[class*="slot-prev"]')).toBeNull();
    expect((screen.textContent ?? "").toLowerCase()).not.toContain("previous");
    // The overlays are last: the DSN-14 pause scrim closes the compact stack
    // and the guarded-leave shell (UI-22) is not attached while the ride runs.
    const children = [...screen.children];
    expect(children[children.length - 1]?.className).toBe("sb-screen-workout__scrim");
    expect(screen.querySelector(".sb-screen-workout__leave-shell")).toBeNull();
  });

  it("emits next and pause from the action bar", async () => {
    const screen = await renderDto(fixtureDto());
    const events = listen(screen);

    click(screen.querySelector(".sb-bottom-bar-two-action__slot-secondary"));
    click(screen.querySelector(".sb-bottom-bar-two-action__slot-primary"));
    expect(events).toEqual([{ name: WORKOUT_ACTIONS.next }, { name: WORKOUT_ACTIONS.pause }]);
  });

  it("disables Next on the last block (visible, not activatable) and re-enables it off the last block", async () => {
    const screen = await renderDto(fixtureDto());
    const bar = actionBar(screen);
    const nextButton = (): HTMLButtonElement | null =>
      actionBar(screen).querySelector<HTMLButtonElement>(
        ".sb-bottom-bar-two-action__slot-secondary"
      );
    expect(nextButton()?.disabled).toBe(false);
    expect(bar.secondaryDisabled).toBe(false);

    // blockIndex 6 of 7 (blockCount 7) is the last block: Next stays visible
    // with its label but is a disabled native button.
    const last = fixtureDto();
    last.blockIndex = (last.blockCount ?? 0) - 1;
    screen.dto = last;
    await flush();
    expect(actionBar(screen).secondaryDisabled).toBe(true);
    expect(actionBar(screen).hasAttribute("secondary-disabled")).toBe(true);
    expect(nextButton()?.disabled).toBe(true);
    expect(nextButton()?.hidden).toBe(false);
    expect(nextButton()?.textContent).toBe("Next");

    // Clicking it emits nothing; a stray `next` bubbling from the bar is
    // stopped at the screen so the shell never calls `next_block`.
    const parent = document.createElement("div");
    document.body.append(parent);
    parent.append(screen);
    const bubbled: Array<Record<string, unknown>> = [];
    parent.addEventListener("sb-action", (event) => {
      bubbled.push({ ...(event as CustomEvent<Record<string, unknown>>).detail });
    });
    click(nextButton());
    actionBar(screen).dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: WORKOUT_ACTIONS.next }, bubbles: true })
    );
    expect(bubbled).toEqual([]);

    // Off the last block Next is enabled again and bubbles as before.
    screen.dto = fixtureDto();
    await flush();
    expect(actionBar(screen).secondaryDisabled).toBe(false);
    expect(actionBar(screen).hasAttribute("secondary-disabled")).toBe(false);
    expect(nextButton()?.disabled).toBe(false);
    click(nextButton());
    expect(bubbled).toEqual([{ name: WORKOUT_ACTIONS.next }]);
    parent.remove();
  });

  it("detects the last block from blockIndex and blockCount", () => {
    const base = fixtureDto();
    expect(isLastBlock({ ...base, blockIndex: 5, blockCount: 7 })).toBe(false);
    expect(isLastBlock({ ...base, blockIndex: 6, blockCount: 7 })).toBe(true);
    expect(isLastBlock({ ...base, blockIndex: 7, blockCount: 7 })).toBe(true);
    // Free rides (blockCount 0), missing figures and a missing DTO are not a last block.
    expect(isLastBlock({ ...base, blockIndex: 0, blockCount: 0 })).toBe(false);
    expect(
      isLastBlock({ ...base, blockIndex: null } as unknown as SessionStateDto)
    ).toBe(false);
    expect(
      isLastBlock({ ...base, blockCount: null } as unknown as SessionStateDto)
    ).toBe(false);
    expect(isLastBlock(null)).toBe(false);
  });

  it("answers nextAvailable from the mounted ride's block position", async () => {
    expect(nextAvailable()).toBe(false);
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    expect(nextAvailable()).toBe(false);
    Workout.update(fixtureDto());
    await flush();
    expect(nextAvailable()).toBe(true);
    const last = fixtureDto();
    last.blockIndex = (last.blockCount ?? 0) - 1;
    Workout.update(last);
    await flush();
    expect(nextAvailable()).toBe(false);
    Workout.unmount();
    expect(nextAvailable()).toBe(false);
    root.remove();
  });
});

describe("04 Workout screen — the DSN-14 paused state (LIVE-12)", () => {
  it("shows the paused card over the frozen screen with the two actions and no close", async () => {
    const screen = await renderDto(pausedDto());

    expect(scrim(screen).hidden).toBe(false);
    const card = dialog(screen);
    expect(card.querySelector(".sb-dialog-form__title")?.textContent).toBe("Paused");
    expect(card.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);
    expect(card.querySelector<HTMLElement>(".sb-dialog-form__body")?.hidden).toBe(true);

    expect(card.querySelector(".sb-lead-in-countdown__caption")?.textContent).toBe("ELAPSED");
    expect(pauseValue(screen)).toBe("37:30");
    expect(pauseLine(screen)).toBe("10 min at 90 % · interval 6 of 7");

    const secondary = card.querySelector("sb-button-secondary");
    const primary = card.querySelector<HTMLElement>("sb-button-primary");
    expect(secondary?.textContent).toBe("End workout");
    expect(primary?.textContent).toBe("Continue");
    expect(primary?.hidden).toBe(false);
    expect(card.hasSecondary).toBe(true);
    // The paused card carries no countdown track: the lead-in is not running.
    expect(screen.querySelector<HTMLElement>(".sb-lead-in-countdown__track")?.hidden).toBe(true);
    expect(leadInSegments(screen)).toEqual(["false", "false", "false", "false", "false"]);
  });

  it("shows the frozen elapsedMs and does not tick on its own", async () => {
    vi.useFakeTimers();
    const screen = await renderDto(pausedDto());
    expect(pauseValue(screen)).toBe("37:30");

    await vi.advanceTimersByTimeAsync(10_000);
    expect(pauseValue(screen)).toBe("37:30");

    // The core freezes the clock, so the poll brings the same figure back.
    screen.dto = pausedDto();
    await flush();
    expect(pauseValue(screen)).toBe("37:30");

    // And the moment the core's clock moves again the card follows the DTO.
    const later = pausedDto();
    later.elapsedMs = 2_251_000;
    screen.dto = later;
    await flush();
    expect(pauseValue(screen)).toBe("37:31");
  });

  it("reads TARGET · 20 % HOLD over the written 20 % target while paused (DSN-14)", async () => {
    const screen = await renderDto(pausedDto());
    expect(screen.querySelector(".sb-screen-workout__target-label")?.textContent).toBe(
      "TARGET · 20 % HOLD"
    );
    expect(screen.querySelector(".sb-screen-workout__target-value")?.textContent).toBe("41 W");
  });

  it("emits end in one action and lets the shell ask the core whether the short-ride dialog is due", async () => {
    const screen = await renderDto(pausedDto());
    const own = listenOwn(screen);

    click(screen.querySelector("sb-dialog-form sb-button-secondary"));
    await flush();

    // SYNC-18: the screen decides nothing — the action carries no route and
    // opens no dialog of its own; the shell's `end_workout` answer does that.
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.end }]);
    expect(screen.endDecisionOpen).toBe(false);
    expect(screen.querySelector(".sb-screen-workout__end-shell")).toBeNull();
    // The card has no close control and no second confirm step.
    expect(screen.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);
    expect(screen.querySelectorAll("sb-dialog-form").length).toBe(1);
  });

  it("emits resume from Continue", async () => {
    const screen = await renderDto(pausedDto());
    const events = listen(screen);

    click(screen.querySelector("sb-dialog-form sb-button-primary"));
    await flush();

    expect(events).toEqual([{ name: WORKOUT_ACTIONS.resume }]);
  });

  it("drops the interval context on a free ride's pause sheet (WKT-26)", async () => {
    const dto = pausedDto();
    const free = freeRideDto();
    free.paused = true;
    free.writtenTargetW = null;
    free.elapsedMs = dto.elapsedMs;
    if (free.live !== null) free.live = { ...free.live, leadInRemainingMs: 0 };
    const screen = await renderDto(free);

    expect(scrim(screen).hidden).toBe(false);
    expect(pauseValue(screen)).toBe("37:30");
    expect(pauseLine(screen)).toBe("Free ride · Manual resistance");
    expect((screen.textContent ?? "").toLowerCase()).not.toContain("interval");
  });
});

describe("04 Workout screen — the short-ride end dialog (SYNC-18, issue 588)", () => {
  function endShellOf(screen: ScreenWorkout): DialogShell | null {
    return screen.querySelector<DialogShell>(".sb-screen-workout__end-shell");
  }

  function endCardOf(screen: ScreenWorkout): Element | null {
    return screen.querySelector(".sb-screen-workout__end-shell sb-dialog-form");
  }

  /** The dialogs actually on screen (not hidden by the scrim or a shell). */
  function visibleDialogs(screen: ScreenWorkout): Element[] {
    return [...screen.querySelectorAll("sb-dialog-form")].filter(
      (el) => el.closest("[hidden]") === null
    );
  }

  it("stays absent until the core asks for the decision, in compact and wide", async () => {
    const compact = await renderDto(pausedDto());
    expect(compact.endDecisionOpen).toBe(false);
    expect(endShellOf(compact)).toBeNull();

    const wide = await renderWideScreen(pausedDto());
    expect(wide.endDecisionOpen).toBe(false);
    expect(endShellOf(wide)).toBeNull();
  });

  it("shows ONE dialog: Discard and Save, no close control, the paused card behind it hidden", async () => {
    const screen = await renderDto(pausedDto());
    screen.requestEndDecision();
    await flush();

    expect(screen.endDecisionOpen).toBe(true);
    expect(endShellOf(screen)?.hidden).toBe(false);
    // The DSN-14 card behind it is hidden: one dialog stands on screen.
    expect(scrim(screen).hidden).toBe(true);
    expect(visibleDialogs(screen).length).toBe(1);
    const card = endCardOf(screen);
    expect(card?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("screens.workout.endDecision.title")
    );
    expect(card?.querySelector(".sb-dialog-form__body")?.textContent).toBe(
      t("screens.workout.endDecision.body")
    );
    expect(card?.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);
    // Two actions only: Discard in the secondary slot (the warning tone lives
    // in the screen CSS, like `End workout`), Save in the primary slot.
    const actions = [...(card?.querySelectorAll("sb-button-secondary, sb-button-primary") ?? [])];
    expect(actions.map((el) => el.textContent)).toEqual(["Discard", "Save"]);
    expect(card?.querySelector("sb-button-secondary")?.textContent).toBe(
      t("screens.workout.endDecision.discard")
    );
    expect(card?.querySelector("sb-button-primary")?.textContent).toBe(
      t("screens.workout.endDecision.save")
    );
  });

  it("shows the same dialog over the wide L03 layout", async () => {
    const screen = await renderWideScreen(pausedDto());
    screen.requestEndDecision();
    await flush();

    expect(endShellOf(screen)?.hidden).toBe(false);
    expect(scrim(screen).hidden).toBe(true);
    expect(visibleDialogs(screen).length).toBe(1);
    const actions = [
      ...(endCardOf(screen)?.querySelectorAll("sb-button-secondary, sb-button-primary") ?? [])
    ];
    expect(actions.map((el) => el.textContent)).toEqual(["Discard", "Save"]);
    // The ride behind the dialog is the real wide screen, still there.
    expect(screen.querySelector("sb-ride-graph")).not.toBeNull();
  });

  it("re-emits Discard and Save once each for the shell to send resolve_end_decision", async () => {
    const screen = await renderDto(pausedDto());
    screen.requestEndDecision();
    await flush();
    const own = listenOwn(screen);

    click(endCardOf(screen)?.querySelector("sb-button-secondary") ?? null);
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.discard }]);
    // The screen decides nothing itself: the dialog stands until the shell
    // routes away on the core's answer.
    expect(screen.endDecisionOpen).toBe(true);

    click(endCardOf(screen)?.querySelector("sb-button-primary") ?? null);
    await flush();
    expect(own).toEqual([
      { name: WORKOUT_ACTIONS.discard },
      { name: WORKOUT_ACTIONS.save }
    ]);
  });

  it("ignores a backdrop tap: the dialog stays up and no action reaches the shell", async () => {
    const screen = await renderDto(pausedDto());
    screen.requestEndDecision();
    await flush();
    const own = listenOwn(screen);

    endShellOf(screen)?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    await flush();

    expect(screen.endDecisionOpen).toBe(true);
    expect(endShellOf(screen)?.hidden).toBe(false);
    expect(own).toEqual([]);
  });

  it("opens once and keeps the dialog across poll updates while the ride stays paused", async () => {
    const screen = await renderDto(pausedDto());
    screen.requestEndDecision();
    screen.requestEndDecision();
    await flush();
    screen.dto = pausedDto();
    await flush();

    expect(screen.endDecisionOpen).toBe(true);
    expect(endShellOf(screen)?.hidden).toBe(false);
    expect(visibleDialogs(screen).length).toBe(1);
  });

  it("asks the mounted screen from the module and answers false with no screen", async () => {
    Workout.unmount();
    expect(Workout.requestEndDecision()).toBe(false);

    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    Workout.update(pausedDto());
    await flush();
    expect(Workout.requestEndDecision()).toBe(true);
    await flush();
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout | null;
    expect(screen?.endDecisionOpen).toBe(true);
    expect(screen?.querySelector<HTMLElement>(".sb-screen-workout__end-shell")?.hidden).toBe(false);
    Workout.unmount();
    expect(Workout.requestEndDecision()).toBe(false);
  });

  it("holds no five-minute threshold and no duration check: the core decides (ADR-0006)", () => {
    for (const rel of ["src/screens/Workout.ts", "src/app.ts"]) {
      const source = readFileSync(resolve(process.cwd(), rel), "utf8");
      expect(source, rel).not.toMatch(/\b300[_,]?000\b/);
      expect(source, rel).not.toMatch(/\b5\s*\*\s*60/);
    }
  });
});

describe("04 Workout screen — the guarded mid-workout leave (UI-22, PLT-16)", () => {
  it("opens the DialogDanger from the exit request: warns, names the ride and emits nothing yet", async () => {
    const screen = await renderDto(fixtureDto());
    const own = listenOwn(screen);
    expect(screen.querySelector(".sb-screen-workout__leave-shell")).toBeNull();

    screen.requestExit();
    await flush();

    expect(screen.leaveOpen).toBe(true);
    expect(leaveShellOf(screen).hidden).toBe(false);
    const card = leaveDialogOf(screen);
    expect(card.getAttribute("role")).toBe("dialog");
    expect(card.querySelector(".sb-dialog-danger__title")?.textContent).toBe(
      t("screens.workout.leave.title")
    );
    expect(card.querySelector(".sb-dialog-danger__body")?.textContent).toBe(
      t("screens.workout.leave.body")
    );
    // Both labels in the master's order: secondary (stay) then primary (leave).
    expect([...card.querySelectorAll("sb-button-secondary, sb-button-primary")].map((el) => el.textContent)).toEqual([
      t("screens.workout.leave.stay"),
      t("screens.workout.leave.end")
    ]);
    // Opening the guard ends nothing: no action reaches the shell, the ride is
    // not paused and the paused card is not up.
    expect(own).toEqual([]);
    expect(scrim(screen).hidden).toBe(true);
    expect(screen.dto?.paused).toBe(false);
  });

  it("cancels on Keep riding: closes the guard, sends no command and the ride keeps recording", async () => {
    const screen = await renderDto(fixtureDto());
    const own = listenOwn(screen);
    screen.requestExit();
    await flush();
    const all = listen(screen);

    click(leaveDialogOf(screen).querySelector("sb-button-secondary"));
    await flush();

    expect(screen.leaveOpen).toBe(false);
    expect(screen.querySelector(".sb-screen-workout__leave-shell")).toBeNull();
    expect(own).toEqual([]);
    expect(all.some((detail) => detail.name === WORKOUT_ACTIONS.stay)).toBe(true);
    expect(screen.dto?.paused).toBe(false);

    // The clock still advances with the next poll: the ride never stopped.
    const later = fixtureDto();
    later.elapsedMs = 2_251_000;
    screen.dto = later;
    await flush();
    expect(screen.dto?.elapsedMs).toBe(2_251_000);
    expect(screen.querySelector(".sb-screen-workout__leave-shell")).toBeNull();
  });

  it("treats a scrim tap on the leave shell as cancel (stay)", async () => {
    const screen = await renderDto(fixtureDto());
    const all = listen(screen);
    screen.requestExit();
    await flush();

    leaveShellOf(screen).dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    await flush();

    expect(screen.leaveOpen).toBe(false);
    expect(screen.querySelector(".sb-screen-workout__leave-shell")).toBeNull();
    expect(all.some((detail) => detail.name === WORKOUT_ACTIONS.stay)).toBe(true);
  });

  it("confirms the leave with one own action: the shell answers it with finish_ride → summary", async () => {
    const screen = await renderDto(fixtureDto());
    const own = listenOwn(screen);
    screen.requestExit();
    await flush();

    click(leaveDialogOf(screen).querySelector("sb-button-primary"));
    await flush();

    expect(own).toEqual([{ name: WORKOUT_ACTIONS.leave }]);
    // The dialog stays up until the shell routes away after finish_ride.
    expect(screen.leaveOpen).toBe(true);
  });

  it("stays open across poll updates while the ride keeps recording", async () => {
    const screen = await renderDto(fixtureDto());
    screen.requestExit();
    await flush();

    const later = fixtureDto();
    later.elapsedMs = 2_252_000;
    later.live = later.live === null ? null : { ...later.live, powerW: 233 };
    screen.dto = later;
    await flush();

    expect(leaveShellOf(screen).hidden).toBe(false);
    expect(currentValue(screen, "power")).toBe("233");
  });
});

describe("04 Workout screen — the DSN-14 resuming state (LIVE-12)", () => {
  it("shows the remaining seconds large, the frozen elapsed time in the caption and one disabled slot", async () => {
    const screen = await renderDto(resumingDto(3000));

    expect(scrim(screen).hidden).toBe(false);
    const card = dialog(screen);
    expect(card.querySelector(".sb-dialog-form__title")?.textContent).toBe("Paused");
    // The big 44/600 figure is the lead-in countdown (3 of 5 left); the
    // frozen ELAPSED time stays visible in the caption line.
    expect(pauseValue(screen)).toBe("3");
    expect(pauseCaption(screen)).toBe("ELAPSED 37:30");
    expect(pauseLine(screen)).toBe("10 min at 90 % · interval 6 of 7");

    const primary = card.querySelector<HTMLButtonElement & { disabled: boolean }>(
      "sb-button-primary"
    );
    expect(primary?.textContent).toBe("Resuming in 3");
    expect(primary?.disabled).toBe(true);
    expect(primary?.getAttribute("aria-disabled")).toBe("true");
    expect(card.hasSecondary).toBe(false);
    expect(card.querySelector<HTMLElement>("sb-button-secondary")?.hidden).toBe(true);
    expect(card.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);

    // Three of five segments lit, the track visible.
    expect(screen.querySelector<HTMLElement>(".sb-lead-in-countdown__track")?.hidden).toBe(false);
    expect(leadInSegments(screen)).toEqual(["true", "true", "true", "false", "false"]);

    // No cancel control exists and the disabled slot emits nothing: the one
    // visible control of the card is the disabled countdown slot.
    const visibleControls = [...card.querySelectorAll<HTMLElement>("button, sb-button-primary, sb-button-secondary")]
      .filter((el) => !el.hidden && el.getAttribute("aria-hidden") !== "true");
    expect(visibleControls.map((el) => el.textContent?.trim())).toEqual(["Resuming in 3"]);
    const events = listen(screen);
    click(primary);
    await flush();
    expect(events).toEqual([]);
  });

  it("counts the big figure down 5 … 1 from the core's leadInRemainingMs and keeps the frozen elapsed time in the caption", async () => {
    const screen = await renderDto(resumingDto(5000));
    expect(pauseValue(screen)).toBe("5");
    expect(pauseCaption(screen)).toBe("ELAPSED 37:30");
    expect(pauseLine(screen)).toBe("10 min at 90 % · interval 6 of 7");
    expect(dialog(screen).querySelector("sb-button-primary")?.textContent).toBe("Resuming in 5");
    expect(leadInSegments(screen)).toEqual(["true", "true", "true", "true", "true"]);

    // The lead-in clock is the core's (leadInRemainingMs), one number per
    // second: 4, 3, 2, 1 — the screen runs no timer of its own.
    for (const [remaining, seconds] of [
      [4000, 4],
      [3000, 3],
      [2000, 2],
      [100, 1]
    ] as const) {
      screen.dto = resumingDto(remaining);
      await flush();
      expect(pauseValue(screen)).toBe(String(seconds));
      expect(pauseCaption(screen)).toBe("ELAPSED 37:30");
      expect(pauseLine(screen)).toBe("10 min at 90 % · interval 6 of 7");
      expect(dialog(screen).querySelector("sb-button-primary")?.textContent).toBe(
        `Resuming in ${seconds}`
      );
      expect(leadInSegments(screen).filter((lit) => lit === "true")).toHaveLength(seconds);
    }

    // The lead-in clears (the core's clock restarts): the overlay is gone.
    const cleared = fixtureDto();
    screen.dto = cleared;
    await flush();
    expect(scrim(screen).hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-lead-in-countdown__track")?.hidden).toBe(true);
  });

  it("falls back to the full five seconds when the live readout is missing and prints N.A. without an elapsed clock", async () => {
    const missingLive = resumingDto(3000);
    missingLive.live = null;
    const screen = await renderDto(missingLive);
    expect(pauseValue(screen)).toBe("5");
    expect(pauseCaption(screen)).toBe("ELAPSED 37:30");

    const missingClock = resumingDto(2000);
    missingClock.elapsedMs = Number.NaN;
    screen.dto = missingClock;
    await flush();
    expect(pauseValue(screen)).toBe("2");
    expect(pauseCaption(screen)).toBe("ELAPSED N.A.");
  });
});

describe("04 Workout screen — the WKT-26 free-ride variant", () => {
  it("drops the zone bar and scale stepper, keeps the gauge, and puts the resistance stepper in the band (SIM)", async () => {
    const screen = await renderDto(freeRideDto());

    expect(screen.querySelector("sb-zone-progress-bar")).toBeNull();
    expect(screen.querySelector("sb-scale-stepper")).toBeNull();
    expect(screen.querySelector("sb-overview-strip")).toBeNull();
    // The compact/phone free ride keeps the greyed gauge and draws no graph
    // (LIVE-01, LIVE-02; the live graph is the wide composition).
    expect(screen.querySelector("sb-ride-graph")).toBeNull();
    expect(screen.querySelector(".sb-screen-workout__target")).toBeNull();
    // No plan zones anywhere in the live tree (the greyed gauge draws no
    // zone colours and no element carries a data-zone segment).
    expect(screen.querySelector("[data-zone]")).toBeNull();

    // The band carries the shared contract Stepper as the SIM resistance
    // control, with the DTO's value and the core's percent limits, and no
    // bounds line under it (operator report 2026-12-20: "0 – 100 %" is gone).
    const band = screen.querySelector(".sb-screen-workout__band");
    expect(band).not.toBeNull();
    const stepper = screen.querySelector("sb-stepper") as Stepper;
    expect(stepper).not.toBeNull();
    expect(stepper.classList.contains("sb-screen-workout__free-stepper")).toBe(true);
    expect([...(band?.children ?? [])]).toEqual([stepper]);
    expect(stepper.label).toBe("");
    // Issue 349: the SIM gear stepper carries no label line, so it is the same
    // 44 px box as the ERG watt stepper; the unit `/ 9` stays inline and the
    // subject lives in the controls' accessible names.
    expect(stepper.name).toBe("RESISTANCE");
    const labelLine = stepper.querySelector<HTMLElement>(".sb-stepper__label");
    expect(labelLine?.hidden).toBe(true);
    expect(labelLine?.textContent).toBe("");
    expect(stepper.querySelector(".sb-stepper__button-plus")?.getAttribute("aria-label")).toBe(
      "Increase RESISTANCE"
    );
    expect(stepper.value).toBe(3);
    expect(stepper.unit).toBe("/ 9");
    expect(stepper.querySelector(".sb-stepper__unit")?.textContent).toBe("/ 9");
    expect(stepper.bounds).toBe("");
    const boundsLine = stepper.querySelector<HTMLElement>(".sb-stepper__bounds");
    expect(boundsLine?.hidden).toBe(true);
    expect(boundsLine?.textContent).toBe("");
    expect(screen.textContent).not.toContain("0 – 100 %");
    expect(stepper.min).toBe(GEAR_MIN);
    expect(stepper.max).toBe(GEAR_MAX);
    expect(stepper.step).toBe(GEAR_STEP);
    expect(stepper.decreaseName).toBe(WORKOUT_ACTIONS.resistanceDown);
    expect(stepper.increaseName).toBe(WORKOUT_ACTIONS.resistanceUp);
    expect(stepper.canDecrease).toBe(true);
    expect(stepper.canIncrease).toBe(true);
    expect(screen.getAttribute("data-free-stepper")).toBe("true");
  });

  it("disables the − at gear 0 and the + at gear 9 (WKT-08 shape)", async () => {
    const atZero = freeRideDto();
    if (atZero.live !== null) atZero.live = { ...atZero.live, gearLevel: 0 };
    const screen = await renderDto(atZero);
    const stepper = screen.querySelector("sb-stepper") as Stepper;
    expect(stepper.value).toBe(0);
    expect(stepper.canDecrease).toBe(false);
    expect(stepper.canIncrease).toBe(true);
    expect(stepper.querySelector<HTMLButtonElement>(".sb-stepper__button-minus")?.disabled).toBe(true);
    expect(stepper.querySelector<HTMLButtonElement>(".sb-stepper__button-plus")?.disabled).toBe(false);
    expect(screen.textContent).not.toContain("0 – 9");

    screen.dto = freeRideDto();
    if (screen.dto.live !== null) {
      screen.dto = { ...screen.dto, live: { ...screen.dto.live, gearLevel: 9 } };
    }
    await flush();
    expect(stepper.value).toBe(9);
    expect(stepper.canDecrease).toBe(true);
    expect(stepper.canIncrease).toBe(false);
    expect(stepper.querySelector<HTMLButtonElement>(".sb-stepper__button-plus")?.disabled).toBe(true);
    expect(stepper.querySelector<HTMLButtonElement>(".sb-stepper__button-minus")?.disabled).toBe(false);
  });

  it("greys the gauge and shows ELAPSED and the SIM resistance as stats", async () => {
    const screen = await renderDto(freeRideDto());

    const gauge = screen.querySelector("sb-gauge") as Gauge;
    expect(gauge.greyed).toBe(true);
    expect(gauge.hasAttribute("greyed")).toBe(true);
    expect(gauge.targetW).toBeNull();
    expect(gauge.scene.deltaText).toBe("");

    expect(rowLabel(screen, "intervalLeft")).toBe("ELAPSED");
    expect(timeValue(screen, "intervalLeft")).toBe("12:41");
    expect(row(screen, "intervalLeft").querySelector(".sb-screen-workout__unit")?.textContent).toBe(
      "min"
    );
    expect(rowLabel(screen, "workoutLeft")).toBe("RESISTANCE");
    expect(timeValue(screen, "workoutLeft")).toBe("3");
    expect(row(screen, "workoutLeft").querySelector(".sb-screen-workout__unit")?.textContent).toBe(
      "/ 9"
    );
    // The three metric rows keep their place.
    expect(currentValue(screen, "power")).toBe("218");
    expect(currentValue(screen, "heartRate")).toBe("142");
    expect(currentValue(screen, "cadence")).toBe("87");
  });

  it("renders N.A. for a missing resistance, hides the stepper and names the ride in the header", async () => {
    const dto = freeRideDto();
    if (dto.live !== null) dto.live = { ...dto.live, gearLevel: null };
    const screen = await renderDto(dto);

    expect(timeValue(screen, "workoutLeft")).toBe(t("common.notAvailable"));
    expect(row(screen, "workoutLeft").querySelector<HTMLElement>(".sb-screen-workout__unit")?.hidden).toBe(
      true
    );
    // No DTO value: the band and its stepper are not attached at all.
    expect(screen.querySelector("sb-stepper")).toBeNull();
    expect(screen.querySelector(".sb-screen-workout__band")).toBeNull();
    expect(screen.getAttribute("data-free-stepper")).toBe("false");
    // A stray resistance step without a DTO resistance is dropped.
    const statsHost = screen.querySelector(".sb-screen-workout__stats");
    statsHost?.dispatchEvent(
      new CustomEvent("sb-action", {
        bubbles: true,
        detail: { name: WORKOUT_ACTIONS.resistanceUp, delta: 5 }
      })
    );
    await flush();

    const header = screen.querySelector("sb-ride-header") as RideHeader;
    expect(header.querySelector("h1")?.textContent).toBe("Free ride");
    expect(header.querySelector(".sb-ride-header__interval")?.textContent).toBe("Manual resistance");
    expect(header.querySelector<HTMLElement>(".sb-ride-header__interval")?.hidden).toBe(false);
  });

  it("keeps the mode switch (SIM active) and carries Pause only in the action bar", async () => {
    const screen = await renderDto(freeRideDto());

    const mode = screen.querySelector("sb-segmented-control") as SegmentedControl;
    expect(mode.mode).toBe("sim");
    expect(mode.getAttribute("data-mode")).toBe("sim");

    const bar = actionBar(screen);
    expect(bar.primaryLabel).toBe("Pause");
    expect(bar.querySelector<HTMLElement>(".sb-bottom-bar-two-action__slot-secondary")?.hidden).toBe(true);
    expect(bar.querySelectorAll(".sb-bottom-bar__slot:not([hidden])").length).toBe(1);
    expect(screen.querySelector('[class*="slot-next"]')).toBeNull();
  });

  it("shows the watt-target stepper and the target readout in ERG, from the DTO", async () => {
    const screen = await renderDto(freeRideErgDto(230));

    const mode = screen.querySelector("sb-segmented-control") as SegmentedControl;
    expect(mode.mode).toBe("erg");

    // With a manual watt target the gauge is the live instrument (LIVE-01,
    // issue 348): not greyed, the target set, the ERG-02 band from `live.toleranceW`
    // (230 W -> 12 W) and the plain delta (no effective-FTP suffix).
    const gauge = screen.querySelector("sb-gauge") as Gauge;
    expect(gauge.greyed).toBe(false);
    expect(gauge.hasAttribute("greyed")).toBe(false);
    expect(gauge.targetW).toBe(230);
    expect(gauge.toleranceW).toBe(ergToleranceW(230));
    expect(gauge.scene.bandHalfAngleDeg).toBeGreaterThan(0);
    expect(gauge.scene.dotAngleDeg).not.toBeNull();
    expect(gauge.scene.deltaText).toBe("−12 W");

    const stepper = screen.querySelector("sb-stepper") as Stepper;
    expect(stepper).not.toBeNull();
    expect(stepper.label).toBe("");
    expect(stepper.value).toBe(230);
    expect(stepper.unit).toBe("W");
    expect(stepper.bounds).toBe("");
    const boundsLine = stepper.querySelector<HTMLElement>(".sb-stepper__bounds");
    expect(boundsLine?.hidden).toBe(true);
    expect(boundsLine?.textContent).toBe("");
    expect(screen.textContent).not.toContain("25 – 1500 W");
    expect(stepper.min).toBe(25);
    expect(stepper.max).toBe(1500);
    expect(stepper.step).toBe(5);
    expect(stepper.decreaseName).toBe(WORKOUT_ACTIONS.freeTargetDown);
    expect(stepper.increaseName).toBe(WORKOUT_ACTIONS.freeTargetUp);

    // The target readout stands beside the stepper in the planned position.
    const target = screen.querySelector(".sb-screen-workout__target");
    expect(target?.querySelector(".sb-screen-workout__target-label")?.textContent).toBe(
      "TARGET · ENFORCED IN ERG"
    );
    expect(target?.querySelector(".sb-screen-workout__target-value")?.textContent).toBe("230 W");
    const band = screen.querySelector(".sb-screen-workout__band");
    expect([...(band?.children ?? [])]).toEqual([stepper, target]);

    // The core reports no resistance while ERG is in force: the row reads N.A.
    expect(timeValue(screen, "workoutLeft")).toBe(t("common.notAvailable"));
    // The header sub line follows the mode; no scale control on a free ride.
    expect(screen.querySelector(".sb-ride-header__interval")?.textContent).toBe("Manual target");
    expect(screen.querySelector("sb-scale-stepper")).toBeNull();
  });

  it("takes the free-target limits and step from the DTO and shows the 20 % hold while paused", async () => {
    const dto = freeRideErgDto(200);
    dto.freeTargetMinW = 40;
    dto.freeTargetMaxW = 900;
    dto.freeTargetStepW = 10;
    const screen = await renderDto(dto);
    const stepper = screen.querySelector("sb-stepper") as Stepper;
    expect(stepper.min).toBe(40);
    expect(stepper.max).toBe(900);
    expect(stepper.step).toBe(10);
    // The DTO's limits stay internal: no `40 – 900 W` line under the value.
    expect(stepper.bounds).toBe("");
    expect(stepper.querySelector<HTMLElement>(".sb-stepper__bounds")?.textContent).toBe("");
    expect(screen.textContent).not.toContain("40 – 900 W");

    // Paused: the readout shows the written 20 % hold and the pause context
    // names the manual target; the stepper still shows the DTO's full target.
    const paused = freeRideErgDto(200);
    paused.paused = true;
    paused.enforcing = false;
    paused.writtenTargetW = 40;
    const frozen = await renderDto(paused);
    expect(frozen.querySelector(".sb-screen-workout__target-value")?.textContent).toBe("40 W");
    expect(frozen.querySelector(".sb-screen-workout__target-label")?.textContent).toBe(
      "TARGET · 20 % HOLD"
    );
    expect((frozen.querySelector("sb-stepper") as Stepper).value).toBe(200);
    expect(pauseLine(frozen)).toBe("Free ride · Manual target");
  });

  it("follows the poll between SIM and ERG, swapping the band control on the one stepper", async () => {
    const screen = await renderDto(freeRideDto());
    const stepper = screen.querySelector("sb-stepper");
    const gauge = screen.querySelector("sb-gauge") as Gauge;
    expect(stepper).not.toBeNull();
    expect(gauge.greyed).toBe(true);
    expect((stepper as Stepper).unit).toBe("/ 9");

    screen.dto = freeRideErgDto(225);
    await flush();
    expect(screen.querySelector("sb-stepper")).toBe(stepper);
    expect((stepper as Stepper).unit).toBe("W");
    expect((stepper as Stepper).value).toBe(225);
    // The accessible subject moves with the mode (issue 349): the one element
    // never keeps the gear's `RESISTANCE` on the watt target.
    expect((stepper as Stepper).name).toBe("POWER");
    expect(
      (stepper as Stepper).querySelector(".sb-stepper__button-plus")?.getAttribute("aria-label")
    ).toBe("Increase POWER");
    expect(screen.querySelector(".sb-screen-workout__target")?.textContent).toContain("225 W");
    expect(screen.querySelector(".sb-ride-header__interval")?.textContent).toBe("Manual target");
    expect(gauge.greyed).toBe(false);
    expect(gauge.targetW).toBe(225);

    screen.dto = freeRideDto();
    await flush();
    expect(screen.querySelector("sb-stepper")).toBe(stepper);
    expect((stepper as Stepper).unit).toBe("/ 9");
    expect((stepper as Stepper).label).toBe("");
    expect((stepper as Stepper).name).toBe("RESISTANCE");
    expect(screen.querySelector(".sb-screen-workout__target")).toBeNull();
    expect(screen.querySelector(".sb-ride-header__interval")?.textContent).toBe("Manual resistance");
    expect(gauge.greyed).toBe(true);
    expect(gauge.targetW).toBeNull();
  });

  it("keeps the gauge live in SIM once the manual target exists as the reference (issue 348)", async () => {
    const screen = await renderDto(freeRideSimReferenceDto(230));

    // The core keeps the manual target in SIM as the reference and reports
    // its ERG-02 band: the gauge shows band, dot and delta; the band control
    // stays the SIM gear stepper (no dead watt target stepper in SIM).
    const gauge = screen.querySelector("sb-gauge") as Gauge;
    expect(gauge.greyed).toBe(false);
    expect(gauge.targetW).toBe(230);
    expect(gauge.toleranceW).toBe(ergToleranceW(230));
    expect(gauge.scene.bandHalfAngleDeg).toBeGreaterThan(0);
    expect(gauge.scene.dotAngleDeg).not.toBeNull();

    const stepper = screen.querySelector("sb-stepper") as Stepper;
    expect(stepper.unit).toBe("/ 9");
    expect(stepper.value).toBe(3);
    expect(stepper.decreaseName).toBe(WORKOUT_ACTIONS.resistanceDown);
    // The compact readout stays the ERG band's: in SIM the resistance cell
    // shows the gear and no target readout stands in the band.
    expect(screen.querySelector(".sb-screen-workout__target")).toBeNull();
    expect(rowLabel(screen, "intervalLeft")).toBe("ELAPSED");
    expect(rowLabel(screen, "workoutLeft")).toBe("RESISTANCE");
    expect(timeValue(screen, "workoutLeft")).toBe("3");
  });

  it("emits the resistance and free-target steps with the absolute DTO-derived value", async () => {
    const screen = await renderDto(freeRideDto());
    const own = listenOwn(screen);
    const stepper = screen.querySelector("sb-stepper") as Stepper;

    click(stepper.querySelector(".sb-stepper__button-plus"));
    await flush();
    click(stepper.querySelector(".sb-stepper__button-minus"));
    await flush();
    expect(own).toEqual([
      { name: WORKOUT_ACTIONS.resistanceUp, gear: 4 },
      { name: WORKOUT_ACTIONS.resistanceDown, gear: 2 }
    ]);

    // A malformed action (no finite delta / no DTO value) is dropped.
    stepper.dispatchEvent(
      new CustomEvent("sb-action", { bubbles: true, detail: { name: WORKOUT_ACTIONS.resistanceUp } })
    );
    stepper.dispatchEvent(
      new CustomEvent("sb-action", {
        bubbles: true,
        detail: { name: WORKOUT_ACTIONS.resistanceUp, delta: Number.POSITIVE_INFINITY }
      })
    );
    stepper.dispatchEvent(
      new CustomEvent("sb-action", {
        bubbles: true,
        detail: { name: WORKOUT_ACTIONS.freeTargetUp, delta: 5 }
      })
    );
    await flush();
    expect(own).toHaveLength(2);
  });

  it("emits the watt-target step in ERG from the DTO's target", async () => {
    const screen = await renderDto(freeRideErgDto(230));
    const own = listenOwn(screen);
    const stepper = screen.querySelector("sb-stepper") as Stepper;

    click(stepper.querySelector(".sb-stepper__button-plus"));
    await flush();
    click(stepper.querySelector(".sb-stepper__button-minus"));
    await flush();
    expect(own).toEqual([
      { name: WORKOUT_ACTIONS.freeTargetUp, targetW: 235 },
      { name: WORKOUT_ACTIONS.freeTargetDown, targetW: 225 }
    ]);

    // No numeric delta / no DTO target: nothing is emitted.
    stepper.dispatchEvent(
      new CustomEvent("sb-action", { bubbles: true, detail: { name: WORKOUT_ACTIONS.freeTargetUp } })
    );
    await flush();
    expect(own).toHaveLength(2);
  });

  it("restores the plan blocks when the poll leaves the free ride", async () => {
    const screen = await renderDto(freeRideDto());
    expect(screen.querySelector("sb-zone-progress-bar")).toBeNull();
    expect(screen.querySelector("sb-stepper")).not.toBeNull();

    screen.dto = fixtureDto();
    await flush();
    expect(screen.querySelector("sb-zone-progress-bar")).not.toBeNull();
    expect(screen.querySelector("sb-scale-stepper")).not.toBeNull();
    // The free ride's stepper left with the band's plan layout.
    expect(screen.querySelector("sb-stepper")).toBeNull();
    expect(screen.querySelector<HTMLElement>("sb-segmented-control")?.getAttribute("data-mode")).toBe(
      "erg"
    );
  });
});

describe("04 Workout screen — the planned ride in SIM (WKT-26, issue 346)", () => {
  /** The planned ride fixture switched to SIM: a gear is in force, the scale
   * is not enforced and the target stays the plan's reference line. */
  function plannedSimDto(gear = 2): SessionStateDto {
    const dto = fixtureDto();
    dto.controlMode = "sim";
    dto.enforcing = false;
    dto.setpoint = "idle";
    dto.writtenTargetW = null;
    if (dto.live !== null) dto.live = { ...dto.live, gearLevel: gear };
    return dto;
  }

  it("replaces the % ScaleStepper with the gear stepper in the compact band", async () => {
    const screen = await renderDto(plannedSimDto());

    // No dead % control in SIM: the ScaleStepper is gone, the band carries the
    // shared contract Stepper as the gear control beside the target readout.
    expect(screen.querySelector("sb-scale-stepper")).toBeNull();
    const band = screen.querySelector(".sb-screen-workout__band");
    expect(band).not.toBeNull();
    const stepper = screen.querySelector("sb-stepper") as Stepper;
    expect(stepper).not.toBeNull();
    expect(stepper.classList.contains("sb-screen-workout__free-stepper")).toBe(true);
    expect([...(band?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-stepper",
      "div"
    ]);
    expect(stepper.label).toBe("");
    expect(stepper.name).toBe("RESISTANCE");
    expect(stepper.value).toBe(2);
    expect(stepper.unit).toBe("/ 9");
    expect(stepper.bounds).toBe("");
    const boundsLine = stepper.querySelector<HTMLElement>(".sb-stepper__bounds");
    expect(boundsLine?.hidden).toBe(true);
    expect(boundsLine?.textContent).toBe("");
    expect(stepper.min).toBe(GEAR_MIN);
    expect(stepper.max).toBe(GEAR_MAX);
    expect(stepper.step).toBe(GEAR_STEP);
    expect(stepper.decreaseName).toBe(WORKOUT_ACTIONS.resistanceDown);
    expect(stepper.increaseName).toBe(WORKOUT_ACTIONS.resistanceUp);
    expect(stepper.canDecrease).toBe(true);
    expect(stepper.canIncrease).toBe(true);
    expect(screen.getAttribute("data-free-stepper")).toBe("true");

    // The plan target stays the reference: `TARGET · NOT ENFORCED`, the plan's
    // watts in the readout and the plan rows untouched (no extra RESISTANCE).
    expect(screen.querySelector(".sb-screen-workout__target-label")?.textContent).toBe(
      "TARGET · NOT ENFORCED"
    );
    expect(screen.querySelector(".sb-screen-workout__target-value")?.textContent).toBe("203 W");
    expect(rowLabel(screen, "intervalLeft")).toBe("INTERVAL LEFT");
    expect(rowLabel(screen, "workoutLeft")).toBe("WORKOUT LEFT");
    expect(screen.querySelector("sb-zone-progress-bar")).not.toBeNull();
  });

  it("disables the − at gear 0 and the + at gear 9 on a planned ride", async () => {
    const screen = await renderDto(plannedSimDto(0));
    const stepper = screen.querySelector("sb-stepper") as Stepper;
    expect(stepper.value).toBe(0);
    expect(stepper.canDecrease).toBe(false);
    expect(stepper.canIncrease).toBe(true);
    expect(stepper.querySelector<HTMLButtonElement>(".sb-stepper__button-minus")?.disabled).toBe(true);

    screen.dto = plannedSimDto(9);
    await flush();
    expect(stepper.value).toBe(9);
    expect(stepper.canDecrease).toBe(true);
    expect(stepper.canIncrease).toBe(false);
    expect(stepper.querySelector<HTMLButtonElement>(".sb-stepper__button-plus")?.disabled).toBe(true);
  });

  it("emits the resistance steps from the DTO's live.gearLevel", async () => {
    const screen = await renderDto(plannedSimDto(4));
    const own = listenOwn(screen);
    const stepper = screen.querySelector("sb-stepper") as Stepper;

    click(stepper.querySelector(".sb-stepper__button-plus"));
    await flush();
    click(stepper.querySelector(".sb-stepper__button-minus"));
    await flush();
    expect(own).toEqual([
      { name: WORKOUT_ACTIONS.resistanceUp, gear: 5 },
      { name: WORKOUT_ACTIONS.resistanceDown, gear: 3 }
    ]);
  });

  it("switches the band stepper back to the ScaleStepper when the ride returns to ERG", async () => {
    const screen = await renderDto(plannedSimDto(2));
    expect(screen.querySelector("sb-scale-stepper")).toBeNull();

    screen.dto = fixtureDto();
    await flush();
    // ERG: the gear stepper leaves with the SIM layout, the scale returns.
    expect(screen.querySelector("sb-stepper")).toBeNull();
    expect(scaleStepper(screen).value).toBe(100);
    expect(screen.querySelector(".sb-screen-workout__target-label")?.textContent).toBe(
      "TARGET · ENFORCED IN ERG"
    );
    const band = screen.querySelector(".sb-screen-workout__band");
    expect([...(band?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-scale-stepper",
      "div"
    ]);
  });

  it("shows no stepper for a planned ride in SIM without a gear on the DTO", async () => {
    const dto = plannedSimDto();
    if (dto.live !== null) dto.live = { ...dto.live, gearLevel: null };
    const screen = await renderDto(dto);
    // Neither the % control nor an empty gear stepper: the band keeps the
    // target readout alone.
    expect(screen.querySelector("sb-scale-stepper")).toBeNull();
    expect(screen.querySelector("sb-stepper")).toBeNull();
    const band = screen.querySelector(".sb-screen-workout__band");
    expect([...(band?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "div"
    ]);
    expect(band?.querySelector(".sb-screen-workout__target-label")?.textContent).toBe(
      "TARGET · NOT ENFORCED"
    );
    expect(screen.getAttribute("data-free-stepper")).toBe("false");
  });
  it("puts the gear stepper in the wide footer beside StatTarget and no ScaleStepper", async () => {
    const screen = await renderWideScreen(plannedSimDto(3));

    const footer = screen.querySelector(".sb-screen-workout__wide-bar");
    expect([...(footer?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-bottom-bar-two-action",
      "sb-stepper",
      "sb-segmented-control"
    ]);
    expect(footer?.querySelector("sb-scale-stepper")).toBeNull();
    // The topbar's nested contract stepper stays hidden in its slot.
    expect(screen.querySelector<HTMLElement>(".sb-ride-topbar__scale")?.hidden).toBe(true);
    const stepper = screen.querySelector("sb-stepper") as Stepper;
    expect(stepper.label).toBe("");
    expect(stepper.name).toBe("RESISTANCE");
    expect(stepper.value).toBe(3);
    expect(stepper.unit).toBe("/ 9");
    expect(stepper.bounds).toBe("");
    // The planned ride keeps its target cell, as the reference it is in SIM.
    const target = screen.querySelector(".sb-screen-workout__wide-target");
    expect(target?.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · Z3 · NOT ENFORCED"
    );
    expect(target?.querySelector(".sb-stat-target__value")?.textContent).toBe("203 W");
    // The compact band and the progress bar stay off the wide composition.
    expect(screen.querySelector(".sb-screen-workout__band")).toBeNull();
    expect(screen.querySelector("sb-zone-progress-bar")).toBeNull();
  });
  it("keeps the wide target cell without a stepper when a planned SIM DTO has no gear", async () => {
    const dto = plannedSimDto();
    if (dto.live !== null) dto.live = { ...dto.live, gearLevel: null };
    const screen = await renderWideScreen(dto);
    const footer = screen.querySelector(".sb-screen-workout__wide-bar");
    expect([...(footer?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-bottom-bar-two-action",
      "sb-segmented-control"
    ]);
    expect(footer?.querySelector("sb-stepper")).toBeNull();
    expect(footer?.querySelector("sb-scale-stepper")).toBeNull();
    const target = screen.querySelector(".sb-screen-workout__wide-target");
    expect(target?.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · Z3 · NOT ENFORCED"
    );
  });
});

describe("04 Workout screen — gauge inputs and variants", () => {
  it("passes the tolerance band from the live DTO to the gauge and never computes it", async () => {
    // The contract's figure (12 W here) is drawn as handed in, not re-derived
    // from the 203 W target (whose ERG-02 band would be 10 W).
    const screen = await renderDto(withLive({ toleranceW: 12 }));
    const gauge = screen.querySelector("sb-gauge") as Gauge;
    expect(gauge.toleranceW).toBe(12);

    // Without a tolerance figure on the readout the gauge gets none — the
    // screen never falls back to its own max(10 W, 5 %) projection.
    const bare = await renderDto(withLive({ toleranceW: null }));
    expect((bare.querySelector("sb-gauge") as Gauge).toleranceW).toBeNull();
  });

  it("hides the target words when the core does not enforce the target (SIM)", async () => {
    const dto = fixtureDto();
    dto.enforcing = false;
    const screen = await renderDto(dto);
    expect(screen.querySelector(".sb-screen-workout__target-label")?.textContent).toBe(
      "TARGET · NOT ENFORCED"
    );
    expect(screen.querySelector(".sb-screen-workout__target-value")?.textContent).toBe("203 W");
  });

  it("hides the target block without a target", async () => {
    const dto = fixtureDto();
    dto.targetW = null;
    dto.writtenTargetW = null;
    const screen = await renderDto(dto);
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__target")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-workout__target-label")?.textContent).toBe("");
  });
});

describe("04 Workout screen — no graph at this width (Q16 = a, LIVE-10)", () => {
  it("carries no canvas, no graph or chart element and cadence only as a number", async () => {
    const screen = await renderDto(fixtureDto());

    expect(screen.querySelector("canvas")).toBeNull();
    expect(screen.querySelector('[class*="graph"]')).toBeNull();
    expect(screen.querySelector('[class*="chart"]')).toBeNull();
    expect(screen.querySelector("sb-ride-graph")).toBeNull();

    // Cadence is a number in its row (LIVE-10), never a plot.
    expect(currentValue(screen, "cadence")).toBe("87");
    expect(averageValue(screen, "cadence")).toBe("88");

    // The only SVGs on the screen are the gauge instrument, its notice badge
    // and the notice dialog's 16 px severity triangle (UI-14) — no chart.
    const svgs = [...screen.querySelectorAll("svg")];
    expect(svgs.length).toBeGreaterThan(0);
    expect(
      svgs.every(
        (svg) =>
          svg.closest("sb-gauge") !== null ||
          svg.closest("sb-notice-badge") !== null ||
          svg.closest("sb-notice-dialog") !== null
      )
    ).toBe(true);
  });
});

describe("04 Workout screen — notices: standing row, dialog and 8 s cooldown (UI-14)", () => {
  // The fixture's ride clock sits at 2 250 000 ms; `notice()` raises at that
  // moment and clears 8 000 ms later (raisedAtMs 2 250 000, clearsAtMs
  // 2 258 000), so the announcement starts with the full 8 s on the clock.

  it("hands the notice's own action slots to the dialog: Pause alone in SIM (NTC-04)", async () => {
    const simNotice = notice({
      id: "erg-link_lost-1",
      title: "Trainer connection lost",
      body: "The trainer connection dropped. Target 203 W · measured no reading · attempt 1. Choose Pause.",
      actions: ["pause"],
      state: "raised"
    });
    const dto = withNotices([simNotice], 2_250_000);
    dto.controlMode = "sim";
    dto.enforcing = false;
    const screen = await renderDto(dto);

    const dialog = noticeDialogOf(screen);
    expect(dialog.body).toBe(
      "The trainer connection dropped. Target 203 W · measured no reading · attempt 1. Choose Pause."
    );
    expect(dialog.actions).toEqual(["pause"]);
    const buttons = [...dialog.querySelectorAll<HTMLButtonElement>(".sb-notice-dialog__slot")];
    expect(buttons.map((button) => button.getAttribute("data-slot"))).toEqual(["pause"]);
    expect(dialog.querySelector('[data-slot="sim"]')).toBeNull();

    // The Pause slot emits the notice action for that notice.
    const first = buttons[0];
    if (first === undefined) throw new Error("missing the Pause slot");
    const own = listenOwn(screen);
    click(first);
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.pause, noticeId: "erg-link_lost-1" }]);
  });

  it("opens the announcement dialog for a running notice with its own copy and 8 s", async () => {
    const raised = notice({
      title: "ERG target not taken",
      body: "The trainer accepted the target but power did not follow for 28 s.",
      severity: "warning",
      state: "raised"
    });
    const screen = await renderDto(withNotices([raised], 2_250_000));

    const shell = noticeShellOf(screen);
    expect(shell.hidden).toBe(false);
    const dialog = noticeDialogOf(screen);
    expect(dialog.tone).toBe("warning");
    expect(dialog.title).toBe("ERG target not taken");
    expect(dialog.body).toBe("The trainer accepted the target but power did not follow for 28 s.");
    expect(dialog.actionability).toBe("actionable");
    expect(dialog.countdownMs).toBe(8000);
    expect(dialog.cooldownMs).toBe(8000);
    expect(dialog.querySelector(".sb-notice-dialog__caption")?.textContent).toBe(
      "Clears itself in 8 s · logs cleared automatically"
    );
    expect(
      dialog.querySelector<HTMLElement>(".sb-notice-dialog__fill")?.style.getPropertyValue("width")
    ).toBe("100.00%");

    // The badge stays up beside the dialog (the announcement's icon, NTC-02).
    const badge = screen.querySelector("sb-notice-badge") as NoticeBadge;
    expect(badge.hidden).toBe(false);
    expect(badge.getAttribute("data-tone")).toBe("warning");
  });

  it("renders exactly two slots in order Pause then Sim, equal size, while actionable", async () => {
    const raised = notice({ actionability: "actionable", actions: ["pause", "sim"] });
    const screen = await renderDto(withNotices([raised], 2_250_000));
    const dialog = noticeDialogOf(screen);

    const buttons = [...dialog.querySelectorAll<HTMLButtonElement>("button")];
    expect(buttons).toHaveLength(2);
    expect(buttons.map((button) => button.getAttribute("data-slot"))).toEqual(["pause", "sim"]);
    expect(buttons.map((button) => button.textContent)).toEqual([
      t("components.noticeDialog.pause"),
      t("components.noticeDialog.sim")
    ]);
    // Equal size: one shared slot class, one grid column each (the stylesheet
    // contract in tests/notice-components-css.test.ts pins the 2-column grid),
    // Pause primary emphasis, Sim secondary — from the theme's action tokens.
    expect(buttons[0]?.classList.contains("sb-notice-dialog__slot")).toBe(true);
    expect(buttons[1]?.classList.contains("sb-notice-dialog__slot")).toBe(true);
    expect(buttons[0]?.classList.contains("sb-notice-dialog__slot-primary")).toBe(true);
    expect(buttons[1]?.classList.contains("sb-notice-dialog__slot-secondary")).toBe(true);
    expect(dialog.querySelector(".sb-notice-dialog__actions")).not.toBeNull();
  });

  it("emits the slot's action at once and steps the dialog aside for that occurrence", async () => {
    const screen = await renderDto(withNotices([notice()], 2_250_000));
    const events = listen(screen);

    click(noticeDialogOf(screen).querySelector('[data-slot="sim"]'));
    await flush();

    // The action reaches the shell with its own name (UI-22 forwards it).
    expect(events.some((detail) => detail.name === WORKOUT_ACTIONS.sim)).toBe(true);
    // NTC-02: an action tapped inside the dialog takes effect immediately and
    // the dialog steps aside — the cooldown keeps running underneath.
    expect(noticeShellOf(screen).hidden).toBe(true);
  });

  it("renders zero action controls while the notice is recoverable (NTC-04)", async () => {
    const recoverable = notice({ actionability: "recoverable", actions: null });
    const screen = await renderDto(withNotices([recoverable], 2_250_000));
    const dialog = noticeDialogOf(screen);

    expect(dialog.actionability).toBe("recoverable");
    expect(dialog.querySelectorAll("button")).toHaveLength(0);
    expect(dialog.querySelector(".sb-notice-dialog__actions")).toBeNull();
    expect(dialog.querySelector("[data-slot]")).toBeNull();
    // The description and the caption stay; the guide's "no action group".
    expect(dialog.title).toBe(recoverable.title);
    expect(dialog.querySelector(".sb-notice-dialog__caption")?.textContent).toBe(
      "Clears itself in 8 s · logs cleared automatically"
    );
  });

  it("counts the 8 s down from clearsAtMs − elapsedMs and closes at 0 with no user action", async () => {
    const raised = notice({ standing: true, state: "raised" });
    const screen = await renderDto(withNotices([raised], 2_250_000));
    const shell = noticeShellOf(screen);
    const dialog = noticeDialogOf(screen);

    expect(shell.hidden).toBe(false);
    expect(dialog.countdownSeconds).toBe(8);

    screen.dto = withNotices([raised], 2_252_500);
    await flush();
    expect(dialog.countdownSeconds).toBe(6);
    expect(dialog.countdownMs).toBe(5500);
    expect(dialog.querySelector<HTMLElement>(".sb-notice-dialog__fill")?.style.getPropertyValue("width")).toBe(
      "68.75%"
    );

    screen.dto = withNotices([raised], 2_257_999);
    await flush();
    expect(dialog.countdownSeconds).toBe(1);

    // The deadline: the announcement is no longer live — no tap closed it.
    screen.dto = withNotices([raised], 2_258_000);
    await flush();
    expect(shell.hidden).toBe(true);

    // The record itself still stands: the status row is there (NTC-01).
    expect(standingRowOf(screen)).not.toBeNull();
    expect(screen.querySelector("sb-notice-badge")).not.toBeNull();
  });

  it("does not restart the cooldown when the dialog is dismissed and reopened", async () => {
    const raised = notice();
    const screen = await renderDto(withNotices([raised], 2_250_000));
    const shell = noticeShellOf(screen);

    // Dismiss by tapping the scrim (style-guide §18 "not now").
    click(shell);
    await flush();
    expect(shell.hidden).toBe(true);

    // Same occurrence on the next poll, clock moved on: still dismissed.
    screen.dto = withNotices([raised], 2_254_000);
    await flush();
    expect(shell.hidden).toBe(true);

    // The badge opens the announcement again — the countdown is still
    // clearsAtMs − elapsedMs (4 s), not a fresh 8 s.
    click(screen.querySelector("sb-notice-badge button"));
    await flush();
    expect(shell.hidden).toBe(false);
    expect(noticeDialogOf(screen).countdownSeconds).toBe(4);
    expect(noticeDialogOf(screen).countdownMs).toBe(4000);
  });

  it("keeps a fresh occurrence closed after its dismissal but opens a re-raised one again", async () => {
    const raised = notice({ standing: true, state: "raised" });
    const screen = await renderDto(withNotices([raised], 2_250_000));
    click(noticeShellOf(screen));
    await flush();
    expect(noticeShellOf(screen).hidden).toBe(true);

    // The same occurrence re-raised at 2 252 000 with its own clearsAtMs.
    const again = notice({
      standing: true,
      state: "raised",
      raisedAtMs: 2_252_000,
      clearsAtMs: 2_260_000
    });
    screen.dto = withNotices([again], 2_252_000);
    await flush();
    expect(noticeShellOf(screen).hidden).toBe(false);
    expect(noticeDialogOf(screen).countdownSeconds).toBe(8);
  });

  it("shows the standing row for a condition that outlasts its announcement, with no action slots", async () => {
    const stale = notice({
      id: "n-stale",
      severity: "warning",
      title: "Stale · 18 s",
      body: "last sample 18 s ago",
      standing: true,
      state: "acknowledged",
      actionability: "recoverable",
      actions: null,
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const screen = await renderDto(withNotices([stale], 2_250_000));

    // The announcement is over (2_248_000 < 2_250_000): no dialog.
    expect(noticeShellOf(screen).hidden).toBe(true);

    const row = standingRowOf(screen);
    expect(row).not.toBeNull();
    expect(row?.parentElement).toBe(
      screen.querySelector(".sb-screen-workout__gauge-region") as HTMLElement
    );
    expect(row?.tone).toBe("warning");
    expect(row?.label).toBe("Stale · 18 s");
    expect(row?.cause).toBe("last sample 18 s ago");
    expect(row?.action).toBe(WORKOUT_ACTIONS.reopen);
    // No action slots in the row: only its own tap target.
    const buttons = [...(row as Notice).querySelectorAll("button")];
    expect(buttons).toHaveLength(1);
    expect(buttons[0]?.className).toBe("sb-notice__button");
    expect(row?.querySelector("[data-slot]")).toBeNull();
    // No cooldown of its own: the row is not a dialog.
    expect(row?.querySelector(".sb-notice-dialog")).toBeNull();
  });

  it("shows a standing-only sensor notice in the status row with no dialog and no action slots", async () => {
    // #325, NTC-01: the standing-only notice has no announcement at all —
    // clearsAtMs == raisedAtMs — so the phone opens no dialog; the row names
    // the source, and a tap asks the core for a fresh occurrence.
    const hrStale = notice({
      id: "source-ble:11:22:33:44:55:66-1",
      title: "Heart rate sensor not sending",
      body: "No heart-rate data from Garmin HRM-Dual. The system is still retrying.",
      actionability: "recoverable",
      actions: null,
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_250_000,
      standing: true,
      state: "raised"
    });
    const screen = await renderDto(withNotices([hrStale], 2_250_000));

    expect(noticeShellOf(screen).hidden).toBe(true);
    const row = standingRowOf(screen);
    expect(row).not.toBeNull();
    expect(row?.tone).toBe("warning");
    expect(row?.label).toBe("Heart rate sensor not sending");
    expect(row?.cause).toBe("No heart-rate data from Garmin HRM-Dual. The system is still retrying.");
    expect(row?.action).toBe(WORKOUT_ACTIONS.reopen);
    expect(row?.querySelector("[data-slot]")).toBeNull();
    expect(row?.querySelector(".sb-notice-dialog")).toBeNull();

    const own = listenOwn(screen);
    click(row?.querySelector("button") ?? null);
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.reopen, noticeId: hrStale.id }]);
  });

  it("keeps the actionable notice's status row in front of a standing source notice", async () => {
    // Two conditions at once (#325): the standing-only HR notice stands
    // beside the actionable ERG fault — the status row shows the actionable
    // one so its Pause/Sim stay reachable; the badge counts both.
    const hrStale = notice({
      id: "source-ble:11:22:33:44:55:66-1",
      title: "Heart rate sensor not sending",
      body: "No heart-rate data from Garmin HRM-Dual. The system is still retrying.",
      actionability: "recoverable",
      actions: null,
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_250_000,
      standing: true,
      state: "raised"
    });
    const erg = notice({
      id: "erg-deviation-2",
      title: "Trainer is not following the target",
      standing: true,
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const screen = await renderDto(withNotices([hrStale, erg], 2_250_000));

    const row = standingRowOf(screen);
    expect(row?.label).toBe("Trainer is not following the target");
    const badge = screen.querySelector("sb-notice-badge") as NoticeBadge;
    expect(badge.count).toBe(2);
  });

  it("removes the standing row when the condition resolves", async () => {
    const standing = notice({ standing: true, state: "acknowledged" });
    const screen = await renderDto(withNotices([standing], 2_250_000));
    expect(standingRowOf(screen)).not.toBeNull();

    screen.dto = withNotices([{ ...standing, state: "resolved", standing: false }], 2_250_000);
    await flush();
    expect(screen.querySelector("sb-notice")).toBeNull();
  });

  it("tapping the standing row emits reopen and a fresh occurrence announces again", async () => {
    const stale = notice({
      id: "n-stale",
      standing: true,
      state: "acknowledged",
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const screen = await renderDto(withNotices([stale], 2_250_000));
    expect(noticeShellOf(screen).hidden).toBe(true);

    const own = listenOwn(screen);
    click(standingRowOf(screen)?.querySelector("button") ?? null);
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.reopen, noticeId: "n-stale" }]);

    // The fixture flow answers the reopen with a fresh occurrence: raised now,
    // clearing 8 s later — its own 8 s (NTC-01).
    const fresh = notice({
      id: "n-stale",
      standing: true,
      state: "raised",
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_258_000
    });
    screen.dto = withNotices([fresh], 2_250_000);
    await flush();

    expect(noticeShellOf(screen).hidden).toBe(false);
    const dialog = noticeDialogOf(screen);
    expect(dialog.countdownSeconds).toBe(8);
    expect(dialog.title).toBe(fresh.title);
  });

  it("asks for a fresh occurrence when the badge is tapped after the announcement cleared", async () => {
    const stale = notice({
      standing: true,
      state: "acknowledged",
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const screen = await renderDto(withNotices([stale], 2_250_000));
    expect(noticeShellOf(screen).hidden).toBe(true);

    const own = listenOwn(screen);
    click(screen.querySelector("sb-notice-badge button"));
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.reopen, noticeId: stale.id }]);
    expect(noticeShellOf(screen).hidden).toBe(true);
  });

  it("leaves the gauge, the progress bar and the value rows box-identical open vs closed (NFR-27)", async () => {
    const raised = notice({ standing: true, state: "raised" });
    const screen = await renderDto(withNotices([raised], 2_250_000));

    const gaugeRegion = screen.querySelector(".sb-screen-workout__gauge-region") as HTMLElement;
    const stats = screen.querySelector(".sb-screen-workout__stats") as HTMLElement;
    const bar = screen.querySelector("sb-zone-progress-bar") as HTMLElement;
    const gauge = screen.querySelector("sb-gauge") as HTMLElement;

    // The dialog is open: snapshot the boxes behind it.
    const open = {
      gauge: gauge.outerHTML,
      gaugeRegion: gaugeRegion.outerHTML,
      bar: bar.outerHTML,
      stats: stats.outerHTML,
      children: [...screen.children].map((child) => child.className),
      screenStyle: screen.getAttribute("style"),
      gaugeClass: gauge.className,
      barClass: bar.className,
      statsClass: stats.className
    };
    expect(noticeShellOf(screen).hidden).toBe(false);
    expect(noticeShellOf(screen).parentElement).toBe(screen);

    // Close it (scrim tap) — nothing behind it is rebuilt, re-classed or
    // re-spaced, and no inline style is written anywhere on the screen.
    click(noticeShellOf(screen));
    await flush();
    expect(noticeShellOf(screen).hidden).toBe(true);

    expect(gauge.outerHTML).toBe(open.gauge);
    expect(gaugeRegion.outerHTML).toBe(open.gaugeRegion);
    expect(bar.outerHTML).toBe(open.bar);
    expect(stats.outerHTML).toBe(open.stats);
    expect([...screen.children].map((child) => child.className)).toEqual(open.children);
    expect(screen.getAttribute("style")).toBe(open.screenStyle);
    expect(gauge.className).toBe(open.gaugeClass);
    expect(bar.className).toBe(open.barClass);
    expect(stats.className).toBe(open.statsClass);

    // And the reverse: reopening it moves nothing either.
    screen.dto = withNotices([raised], 2_251_000);
    await flush();
    screen.dto = withNotices([{ ...raised, raisedAtMs: 2_251_000, clearsAtMs: 2_259_000 }], 2_251_000);
    await flush();
    expect(noticeShellOf(screen).hidden).toBe(false);
    expect(gaugeRegion.outerHTML).toBe(open.gaugeRegion);
    expect(stats.outerHTML).toBe(open.stats);
    expect(bar.outerHTML).toBe(open.bar);
  });

  it("gives the DSN-14 pause card priority over the notice dialog while paused", async () => {
    const raised = notice();
    const paused = withNotices([raised], 2_250_000);
    paused.paused = true;
    const screen = await renderDto(paused);

    expect(scrim(screen).hidden).toBe(false);
    expect(noticeShellOf(screen).hidden).toBe(true);

    // Back to running inside the announcement's 8 s: the dialog returns.
    screen.dto = withNotices([raised], 2_250_000);
    await flush();
    expect(scrim(screen).hidden).toBe(true);
    expect(noticeShellOf(screen).hidden).toBe(false);
  });
});

describe("04 Workout screen — helpers", () => {
  it("derives the one workout clock from blockIndex, blockRemainingMs and the overview", () => {
    const dto = fixtureDto();
    // 37:30 into the 50:00 plan: 5 completed blocks (34:00) + 3:30 of block 6.
    expect(workoutClock(dto)).toEqual({
      elapsedMs: 2_250_000,
      totalMs: 3_000_000,
      progressPermille: 750
    });

    // A skip: the plan position jumps to the next block's start while the ride
    // clock (elapsedMs) stays where the skip happened.
    const skipped = structuredClone(dto);
    skipped.blockIndex = 6;
    if (skipped.live !== null) skipped.live.blockRemainingMs = 360_000;
    expect(workoutClock(skipped)).toEqual({
      elapsedMs: 2_640_000,
      totalMs: 3_000_000,
      progressPermille: 880
    });

    // The start of the first block is 0; an out-of-range index clamps to the
    // last block; a missing remaining time reads as the block's start.
    const start = structuredClone(dto);
    start.blockIndex = 0;
    if (start.live !== null) start.live.blockRemainingMs = 600_000;
    expect(workoutClock(start)).toEqual({ elapsedMs: 0, totalMs: 3_000_000, progressPermille: 0 });
    expect(workoutClock({ ...fixtureDto(), blockIndex: 99 }).elapsedMs).toBe(2_640_000);
    const noRemaining = structuredClone(dto);
    noRemaining.blockIndex = 1;
    if (noRemaining.live !== null) {
      delete (noRemaining.live as unknown as Record<string, unknown>).blockRemainingMs;
    }
    expect(workoutClock(noRemaining).elapsedMs).toBe(600_000);
    // A remaining time past the block end clamps to the block start.
    const over = structuredClone(dto);
    if (over.live !== null) over.live.blockRemainingMs = 9_999_999;
    expect(workoutClock(over).elapsedMs).toBe(2_040_000);

    // No plan / no DTO: an empty clock, never NaN.
    expect(workoutClock(freeRideDto())).toEqual({ elapsedMs: 0, totalMs: 0, progressPermille: 0 });
    expect(workoutClock(null)).toEqual({ elapsedMs: 0, totalMs: 0, progressPermille: 0 });

    // Invalid block durations contribute 0, a NaN remaining time reads as the
    // block start, and a missing/non-finite block index falls back to block 0.
    const mixed = fixtureDto();
    mixed.blockIndex = 0;
    if (mixed.live !== null) {
      mixed.live.overview = [
        { ...mixed.live.overview[0]!, durationS: 0 },
        { ...mixed.live.overview[1]!, durationS: Number.NaN },
        { ...mixed.live.overview[2]! }
      ];
      mixed.live.blockRemainingMs = Number.NaN;
    }
    expect(workoutClock(mixed)).toEqual({ elapsedMs: 0, totalMs: 120_000, progressPermille: 0 });
    expect(workoutClock({ ...fixtureDto(), blockIndex: null }).elapsedMs).toBe(210_000);
    expect(workoutClock({ ...fixtureDto(), blockIndex: Number.NaN }).elapsedMs).toBe(210_000);
  });

  it("reads the core's uncapped plan clock and clamps only the overview progress (ISSUE-332)", () => {
    const base = fixtureDto();
    // The core's plan clock drives the position — a ride past the plan end
    // keeps counting while the progress holds at 1000 per-mille.
    const overtime = structuredClone(base);
    if (overtime.live !== null) overtime.live.planElapsedMs = 3_100_000;
    expect(workoutClock(overtime)).toEqual({
      elapsedMs: 3_100_000,
      totalMs: 3_000_000,
      progressPermille: 1_000
    });

    // The plan clock wins over the clipped derivation from blockRemainingMs.
    const skipped = structuredClone(base);
    skipped.blockIndex = 6;
    if (skipped.live !== null) {
      skipped.live.planElapsedMs = 2_640_000;
      skipped.live.blockRemainingMs = 600_000;
    }
    expect(workoutClock(skipped)).toEqual({
      elapsedMs: 2_640_000,
      totalMs: 3_000_000,
      progressPermille: 880
    });

    // A negative clock clamps to the plan start, a non-finite one falls back
    // to the derivation from blockIndex and blockRemainingMs.
    const negative = structuredClone(base);
    if (negative.live !== null) negative.live.planElapsedMs = -5_000;
    expect(workoutClock(negative)).toEqual({
      elapsedMs: 0,
      totalMs: 3_000_000,
      progressPermille: 0
    });
    const nanClock = structuredClone(base);
    if (nanClock.live !== null) nanClock.live.planElapsedMs = Number.NaN;
    expect(workoutClock(nanClock)).toEqual({
      elapsedMs: 2_250_000,
      totalMs: 3_000_000,
      progressPermille: 750
    });
  });

  it("reports the plan length from the plan DTO, else the last segment, else 0", () => {
    const dto = fixtureDto();
    const plan = planSegments(dto.live?.overview ?? []);
    expect(planTotalMs(dto, plan)).toBe(3_000_000);
    expect(
      planTotalMs({ ...dto, plan: null }, [
        { tStartMs: 0, tEndMs: 60_000, targetW: 100, zone: "z1" }
      ])
    ).toBe(60_000);
    expect(planTotalMs({ ...dto, plan: null }, [])).toBe(0);
  });

  it("reads the tolerance band from the live DTO and rejects a non-positive figure", () => {
    const dto = fixtureDto();
    expect(liveToleranceW(dto.live)).toBe(10);
    expect(liveToleranceW(null)).toBeNull();
    expect(liveToleranceW(undefined)).toBeNull();
    const live = dto.live!;
    expect(liveToleranceW({ ...live, toleranceW: 12 })).toBe(12);
    expect(liveToleranceW({ ...live, toleranceW: null })).toBeNull();
    expect(liveToleranceW({ ...live, toleranceW: 0 })).toBeNull();
    expect(liveToleranceW({ ...live, toleranceW: Number.NaN })).toBeNull();
  });

  it("drops the power delta's FTP suffix when no effective FTP is known", () => {
    expect(powerDeltaLine(218, 203, 225)).toBe("+15 W · effective FTP 225 W");
    expect(powerDeltaLine(218, 203, null)).toBe("+15 W");
    expect(powerDeltaLine(218, 203, 0)).toBe("+15 W");
    expect(powerDeltaLine(218, 203, Number.NaN)).toBe("+15 W");
    expect(powerDeltaLine(null, 203, 225)).toBe("");
    expect(powerDeltaLine(218, null, 225)).toBe("");
  });

  it("reports no block duration or progress without a finite positive durationS", () => {
    const dto = fixtureDto();
    dto.blockIndex = 0;
    const live = dto.live!;
    expect(blockDurationMs(dto, live)).toBe(600_000);
    expect(
      blockDurationMs(dto, { ...live, overview: [{ ...live.overview[0]!, durationS: 0 }] })
    ).toBeNull();
    expect(
      blockDurationMs(dto, { ...live, overview: [{ ...live.overview[0]!, durationS: Number.NaN }] })
    ).toBeNull();
    expect(blockDurationMs({ ...dto, blockIndex: 9 }, live)).toBeNull();
    expect(blockDurationMs(null, live)).toBeNull();
    expect(blockProgressPermille(dto, { ...live, blockRemainingMs: Number.NaN })).toBeNull();
    expect(blockProgressPermille(dto, { ...live, blockRemainingMs: 150_000 })).toBe(750);
  });

  it("names the header block from the running block, else the workout", () => {
    const dto = fixtureDto();
    expect(headerBlockName(dto)).toBe("10 min at 90 %");

    const outOfRange = { ...fixtureDto(), blockIndex: 99 };
    expect(headerBlockName(outOfRange)).toBe("Sweet Spot 3 × 10");

    const noIndex = { ...fixtureDto(), blockIndex: null };
    expect(headerBlockName(noIndex)).toBe("Sweet Spot 3 × 10");

    expect(headerBlockName(null)).toBe("");
  });

  it("composes the target label from targetW, enforcing and paused", () => {
    const dto = fixtureDto();
    expect(headerTargetLabel(dto)).toBe("TARGET · ENFORCED IN ERG");
    expect(headerTargetLabel({ ...dto, enforcing: false })).toBe("TARGET · NOT ENFORCED");
    expect(headerTargetLabel({ ...dto, paused: true })).toBe("TARGET · 20 % HOLD");
    expect(headerTargetLabel({ ...dto, targetW: null })).toBe("");
    expect(headerTargetLabel(null)).toBe("");
  });

  it("reads the target figure from targetW, or writtenTargetW while paused", () => {
    const dto = fixtureDto();
    expect(targetReadoutW(dto)).toBe(203);
    expect(targetReadoutW({ ...dto, paused: true, writtenTargetW: 41 })).toBe(41);
    expect(targetReadoutW({ ...dto, paused: true, writtenTargetW: null })).toBe(203);
    expect(targetReadoutW({ ...dto, targetW: null, writtenTargetW: 41 })).toBeNull();
    expect(targetReadoutW(null)).toBeNull();
  });

  it("maps a refused mode switch's ErrorDto to the hint's tone, headline and cause", () => {
    const label = t("screens.workout.modeError.label");
    expect(modeHintFor({ message: "unsupported: no device connected", retryable: false })).toEqual({
      tone: "warning",
      label,
      cause: t("screens.workout.modeError.noDevice")
    });
    expect(modeHintFor({ message: "unsupported: trainer is read-only" })).toEqual({
      tone: "warning",
      label,
      cause: t("screens.workout.modeError.readOnly")
    });
    // DEV-01 names the missing characteristic in the message.
    expect(modeHintFor({ message: "unsupported: FTMS Control Point missing" })).toEqual({
      tone: "warning",
      label,
      cause: t("screens.workout.modeError.readOnly")
    });
    expect(
      modeHintFor({
        message:
          "unsupported: the trainer does not expose simulation control (SIM); staying in ERG"
      })
    ).toEqual({
      tone: "warning",
      label,
      cause: t("screens.workout.modeError.simUnsupported")
    });
    // A real write fault with a connected trainer stays an error (danger tone)
    // and quotes the core's own reason.
    expect(modeHintFor({ message: "timed out after 2000 ms", retryable: true })).toEqual({
      tone: "danger",
      label,
      cause: "timed out after 2000 ms"
    });
    expect(modeHintFor({ message: "" })).toEqual({
      tone: "danger",
      label,
      cause: t("screens.workout.modeError.unknown")
    });
    expect(modeHintFor(null)).toEqual({
      tone: "danger",
      label,
      cause: t("screens.workout.modeError.unknown")
    });
  });

  it("derives the mode from the DTO's controlMode word, falling back to enforcing", () => {
    expect(modeOf(fixtureDto())).toBe("erg");
    expect(modeOf({ ...fixtureDto(), controlMode: "sim", enforcing: false })).toBe("sim");
    // The word wins over `enforcing`: a paused ERG ride is not enforcing its
    // target yet is still in ERG mode.
    expect(modeOf({ ...fixtureDto(), controlMode: "erg", enforcing: false })).toBe("erg");
    expect(modeOf({ enforcing: false })).toBe("sim");
    expect(modeOf({ enforcing: true })).toBe("erg");
    expect(modeOf(null)).toBe("erg");
  });

  it("detects a free ride from the live readout", () => {
    expect(isFreeRide(fixtureDto())).toBe(false);
    expect(isFreeRide(freeRideDto())).toBe(true);
    expect(isFreeRide(null)).toBe(false);
  });

  it("builds the DSN-14 pause context line for a planned ride and a free ride", () => {
    expect(pauseContext(fixtureDto())).toBe("10 min at 90 % · interval 6 of 7");
    expect(pauseContext(freeRideDto())).toBe("Free ride · Manual resistance");
    expect(pauseContext(freeRideErgDto())).toBe("Free ride · Manual target");
    expect(pauseContext(null)).toBe("");
    // Without a block index the line still names the ride.
    expect(pauseContext({ ...fixtureDto(), blockIndex: null })).toBe("Sweet Spot 3 × 10");
  });

  it("names the free ride's mode subtitle from the catalogue", () => {
    expect(freeRideSubtitle("sim")).toBe("Manual resistance");
    expect(freeRideSubtitle("erg")).toBe("Manual target");
    expect(GEAR_MIN).toBe(0);
    expect(GEAR_MAX).toBe(9);
    expect(GEAR_STEP).toBe(1);
  });

  it("turns leadInRemainingMs into the 1…5 lead-in countdown and its lit segments", () => {
    const base = fixtureDto().live;
    expect(resumeSeconds(null)).toBe(5);
    expect(resumeSeconds({ ...(base as NonNullable<typeof base>), leadInRemainingMs: 5000 })).toBe(5);
    expect(resumeSeconds({ ...(base as NonNullable<typeof base>), leadInRemainingMs: 3000 })).toBe(3);
    expect(resumeSeconds({ ...(base as NonNullable<typeof base>), leadInRemainingMs: 2501 })).toBe(3);
    expect(resumeSeconds({ ...(base as NonNullable<typeof base>), leadInRemainingMs: 100 })).toBe(1);
    expect(resumeSeconds({ ...(base as NonNullable<typeof base>), leadInRemainingMs: 0 })).toBe(1);

    expect(leadInLit(5)).toEqual([true, true, true, true, true]);
    expect(leadInLit(3)).toEqual([true, true, true, false, false]);
    expect(leadInLit(0)).toEqual(Array.from({ length: LEAD_IN_SEGMENTS }, () => false));
    expect(leadInLit(99)).toHaveLength(LEAD_IN_SEGMENTS);
  });

  it("builds the LIVE-06 stale label", () => {
    expect(metricLabel("POWER", false, 18_000)).toBe("POWER");
    expect(metricLabel("POWER", true, 18_000)).toBe("POWER · STALE 18 s");
    expect(metricLabel("POWER", true, null)).toBe("POWER · STALE 0 s");
  });

  it("summarises the active notices: severity tone, actionable first, count", () => {
    expect(noticeTone("danger")).toBe("danger");
    expect(noticeTone("INFO")).toBe("info");
    expect(noticeTone("bogus")).toBe("warning");
    expect(noticeTone(null)).toBe("warning");

    expect(isActiveNotice(notice({ state: "resolved" }))).toBe(false);
    expect(isActiveNotice(notice({ state: "resolved", standing: true }))).toBe(true);
    expect(isActiveNotice(notice({ state: "raised" }))).toBe(true);

    expect(noticeSummary([])).toBeNull();
    expect(noticeSummary(null)).toBeNull();
    expect(noticeSummary([notice({ state: "resolved" })])).toBeNull();
    expect(noticeSummary([notice({ severity: "success", state: "acknowledged" })])).toEqual({
      tone: "success",
      count: 1
    });
    // #325: an actionable notice leads the summary; a standing record only
    // leads when no actionable one is open (NTC-02, NTC-04).
    expect(
      noticeSummary([
        notice({ id: "a", severity: "danger", state: "raised" }),
        notice({ id: "b", severity: "info", state: "raised", standing: true })
      ])
    ).toEqual({ tone: "danger", count: 2 });
    expect(
      noticeSummary([
        notice({ id: "c", severity: "info", state: "raised", standing: true }),
        notice({ id: "d", severity: "success", state: "raised", standing: false })
      ])
    ).toEqual({ tone: "info", count: 2 });
  });

  it("computes the cooldown from clearsAtMs − elapsedMs and never goes negative", () => {
    expect(noticeRemainingMs({ clearsAtMs: 2_258_000 }, 2_250_000)).toBe(8000);
    expect(noticeRemainingMs({ clearsAtMs: 2_258_000 }, 2_257_500)).toBe(500);
    expect(noticeRemainingMs({ clearsAtMs: 2_258_000 }, 2_258_000)).toBe(0);
    expect(noticeRemainingMs({ clearsAtMs: 2_258_000 }, 2_260_000)).toBe(0);
    expect(noticeRemainingMs({ clearsAtMs: 2_258_000 }, null)).toBe(2_258_000);
    expect(noticeRemainingMs(null, 2_250_000)).toBe(0);
    expect(noticeRemainingMs({ clearsAtMs: Number.NaN }, 2_250_000)).toBe(0);

    expect(noticeCooldownMs({ raisedAtMs: 2_250_000, clearsAtMs: 2_258_000 })).toBe(8000);
    expect(noticeCooldownMs({ raisedAtMs: 2_258_000, clearsAtMs: 2_250_000 })).toBe(
      NOTICE_COOLDOWN_MS
    );
    expect(noticeCooldownMs(null)).toBe(NOTICE_COOLDOWN_MS);

    expect(noticeCountdownSeconds(8000)).toBe(8);
    expect(noticeCountdownSeconds(7999)).toBe(8);
    expect(noticeCountdownSeconds(1000)).toBe(1);
    expect(noticeCountdownSeconds(999)).toBe(1);
    expect(noticeCountdownSeconds(0)).toBe(0);
    expect(noticeCountdownSeconds(-5)).toBe(0);
    expect(noticeCountdownSeconds(null)).toBe(0);
  });

  it("picks the running announcement newest first, skipping resolved and cleared notices", () => {
    const first = notice({
      id: "a",
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const second = notice({
      id: "b",
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_258_000
    });

    // Both live at 2_250 000: the newest occurrence is the announcement.
    expect(activeAnnouncement([first, second], 2_250_000)?.id).toBe("b");
    // First cleared (2_248 000), second resolved: nothing is announced.
    expect(activeAnnouncement([first, { ...second, state: "resolved" }], 2_250_000)).toBeNull();
    // A resolved record never announces, even inside its 8 s.
    expect(activeAnnouncement([{ ...second, state: "resolved" }], 2_250_000)).toBeNull();
    // A standing record whose announcement cleared announces nothing.
    expect(activeAnnouncement([{ ...first, standing: true }], 2_255_000)).toBeNull();
    expect(activeAnnouncement([], 2_250_000)).toBeNull();
    expect(activeAnnouncement(null, 2_250_000)).toBeNull();
  });

  it("picks the standing notice (open only) and names one occurrence", () => {
    const standingA = notice({ id: "s", standing: true, raisedAtMs: 1, clearsAtMs: 2 });
    const standingB = notice({ id: "t", standing: true, raisedAtMs: 2, clearsAtMs: 3 });

    expect(standingNotice([notice(), standingA, standingB])?.id).toBe("s");
    expect(standingNotice([{ ...standingA, state: "resolved" }])).toBeNull();
    expect(standingNotice([notice({ state: "raised" })])).toBeNull();
    expect(standingNotice(null)).toBeNull();

    expect(noticeOccurrenceKey(standingA)).toBe("s@1");
    expect(noticeOccurrenceKey({ ...standingA, raisedAtMs: 5 })).toBe("s@5");
  });

  it("puts an actionable notice ahead of a standing source notice when both are open", () => {
    // #325: a standing-only sensor notice (`clearsAtMs == raisedAtMs`,
    // recoverable, no actions) must never push the Pause/Sim slots of an
    // actionable ERG fault notice off the surface (NTC-02, NTC-04).
    const hrStale = notice({
      id: "source-ble:11:22:33:44:55:66-1",
      title: "Heart rate sensor not sending",
      body: "No heart-rate data from Garmin HRM-Dual. The system is still retrying.",
      actionability: "recoverable",
      actions: null,
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_250_000,
      standing: true,
      state: "raised"
    });
    const erg = notice({ id: "erg-deviation-2", standing: true });

    expect(primaryNotice([hrStale, erg])?.id).toBe("erg-deviation-2");
    expect(primaryNotice([hrStale])?.id).toBe(hrStale.id);
    expect(noticeSummary([hrStale, erg])).toEqual({ tone: "warning", count: 2 });
    expect(primaryNotice([{ ...erg, state: "resolved", standing: false }, hrStale])?.id).toBe(
      hrStale.id
    );
    expect(primaryNotice([])).toBeNull();
    expect(primaryNotice(null)).toBeNull();
  });
});

describe("04 Workout screen — interval tones (UI-17, WKT-21, NTC-03)", () => {
  // The poll is the only path the tones take: Workout.update(dto) → the screen
  // element's dto setter → `tones.consume(live.signals, live.notices)`. A fake
  // AudioContext stands in for WebAudio (happy-dom has none) and records the
  // beeps; the visual side of every signal is the screen's own rendering.

  let originalAudioContext: unknown;

  function installAudioContext(): FakeAudioContext[] {
    const contexts: FakeAudioContext[] = [];
    class InstalledAudioContext extends FakeAudioContext {
      constructor() {
        super();
        contexts.push(this);
      }
    }
    (globalThis as { AudioContext?: unknown }).AudioContext = InstalledAudioContext;
    return contexts;
  }

  function audioOf(contexts: FakeAudioContext[], index = 0): FakeAudioContext {
    const context = contexts[index];
    if (context === undefined) throw new Error(`no audio context at ${index}`);
    return context;
  }

  function withSignals(signals: SignalDto[], notices: NoticeDto[] = []): SessionStateDto {
    const dto = fixtureDto();
    if (dto.live !== null) dto.live = { ...dto.live, signals, notices };
    return dto;
  }

  function mountScreen(): { root: HTMLElement; screen: ScreenWorkout } {
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout;
    return { root, screen };
  }

  beforeEach(() => {
    originalAudioContext = (globalThis as { AudioContext?: unknown }).AudioContext;
    tones.reset();
    localStorage.removeItem(AUDIO_FLAGS_KEY);
  });

  afterEach(() => {
    tones.reset();
    if (originalAudioContext === undefined) {
      delete (globalThis as { AudioContext?: unknown }).AudioContext;
    } else {
      (globalThis as { AudioContext?: unknown }).AudioContext = originalAudioContext;
    }
    localStorage.removeItem(AUDIO_FLAGS_KEY);
  });

  it("plays the polled countdown and boundary signals once each: 4 short + 1 long", async () => {
    const contexts = installAudioContext();
    const { screen } = mountScreen();
    const countdown: SignalDto[] = [
      {
        id: "countdownStart-1",
        kind: "countdownStart",
        blockIndex: 1,
        noticeId: null,
        countdownMs: 4000,
        beepIntervalMs: 1000
      }
    ];

    Workout.update(withSignals(countdown));
    await flush();
    const audio = audioOf(contexts);
    expect(audio.beeps).toHaveLength(4);
    expect(audio.beeps.map((beep) => beep.frequencyHz)).toEqual([
      SHORT_BEEP_HZ,
      SHORT_BEEP_HZ,
      SHORT_BEEP_HZ,
      SHORT_BEEP_HZ
    ]);
    // The poll's DTO still renders: the remaining time and progress bar are
    // the visual side of the countdown (NTC-03, NFR-29).
    expect(screen.querySelector("h1")?.textContent).toBe("10 min at 90 %");
    expect(timeValue(screen, "intervalLeft")).not.toBe("");

    // The same poll repeated does not replay the signal.
    Workout.update(withSignals(countdown));
    await flush();
    expect(audio.beeps).toHaveLength(4);

    // The boundary poll adds exactly one long beep on the boundary tone.
    Workout.update(
      withSignals([
        {
          id: "intervalBoundary-2",
          kind: "intervalBoundary",
          blockIndex: 1,
          noticeId: null,
          countdownMs: null,
          beepIntervalMs: null
        }
      ])
    );
    await flush();
    expect(audio.beeps).toHaveLength(5);
    const long = audio.beeps[4];
    expect(long?.frequencyHz).toBe(BOUNDARY_BEEP_HZ);
    expect(long?.durationS).toBeCloseTo(0.45, 6);
  });

  it("plays the warm-up notice tone beside the notice dialog and none for a work notice", async () => {
    const contexts = installAudioContext();
    const { screen } = mountScreen();
    const warm = notice({ id: "n-warm", phase: "warmup", tone: true, standing: false });

    Workout.update(
      withSignals(
        [
          {
            id: "noticeTone-n-warm",
            kind: "noticeTone",
            blockIndex: 1,
            noticeId: "n-warm",
            countdownMs: null,
            beepIntervalMs: null
          }
        ],
        [warm]
      )
    );
    await flush();
    const audio = audioOf(contexts);
    expect(audio.beeps).toHaveLength(1);
    expect(audio.beeps[0]?.frequencyHz).toBe(NOTICE_BEEP_HZ);
    // NFR-29: the tone is never alone — the announcement dialog is on screen.
    const shell = noticeShellOf(screen);
    expect(shell.hidden).toBe(false);
    expect(noticeDialogOf(screen).title).toBe("ERG target not taken");

    // A work-phase notice signal stays silent (NTC-03).
    const work = notice({ id: "n-work", phase: "work", tone: true, standing: true });
    Workout.update(
      withSignals(
        [
          {
            id: "noticeTone-n-work",
            kind: "noticeTone",
            blockIndex: 1,
            noticeId: "n-work",
            countdownMs: null,
            beepIntervalMs: null
          }
        ],
        [work]
      )
    );
    await flush();
    expect(audio.beeps).toHaveLength(1);
  });

  it("emits nothing from the poll while its category is switched off in localStorage", async () => {
    localStorage.setItem(AUDIO_FLAGS_KEY, JSON.stringify({ countdown: false }));
    const contexts = installAudioContext();
    mountScreen();

    Workout.update(
      withSignals([
        {
          id: "countdownStart-1",
          kind: "countdownStart",
          blockIndex: 1,
          noticeId: null,
          countdownMs: 4000,
          beepIntervalMs: 1000
        }
      ])
    );
    await flush();
    expect(contexts).toHaveLength(0);

    // The other categories are independent: the workout end still sounds.
    Workout.update(
      withSignals([
        {
          id: "workoutEnd-1",
          kind: "workoutEnd",
          blockIndex: null,
          noticeId: null,
          countdownMs: null,
          beepIntervalMs: null
        }
      ])
    );
    await flush();
    expect(contexts).toHaveLength(1);
    expect(audioOf(contexts).beeps).toHaveLength(1);
  });

  it("starts a fresh ride on mount: the same block's signal plays again", async () => {
    const contexts = installAudioContext();
    const ctx: ScreenContext = { route: "workout", navigate: vi.fn() };
    const root = document.createElement("div");
    document.body.append(root);
    const signal: SignalDto[] = [
      {
        id: "shortCountdownStart-1",
        kind: "shortCountdownStart",
        blockIndex: 1,
        noticeId: null,
        countdownMs: 15000,
        beepIntervalMs: null
      }
    ];

    Workout.mount(root, ctx);
    Workout.update(withSignals(signal));
    await flush();
    expect(audioOf(contexts).beeps).toHaveLength(1);

    Workout.unmount();
    Workout.mount(root, ctx);
    Workout.update(withSignals(signal));
    await flush();
    expect(contexts).toHaveLength(2);
    expect(audioOf(contexts, 1).beeps).toHaveLength(1);
  });
});

describe("04 Workout screen — module lifecycle", () => {
  it("mounts the screen element for the route and renders the delivered DTO", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    const ctx: ScreenContext = { route: "workout", navigate: vi.fn() };
    Workout.mount(root, ctx);

    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout;
    expect(screen).not.toBeNull();
    expect(screen.classList.contains("sb-screen")).toBe(true);
    expect(screen.getAttribute("data-route")).toBe("workout");

    Workout.update(fixtureDto());
    await flush();
    expect(screen.querySelector("h1")?.textContent).toBe("10 min at 90 %");
    expect(currentValue(screen, "power")).toBe("218");
  });

  it("ignores a non-object DTO and a late answer after unmount", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });

    Workout.update("not a dto");
    Workout.update(null);
    await flush();
    expect(root.querySelector("sb-screen-workout")).not.toBeNull();

    Workout.unmount();
    expect(root.querySelector("sb-screen-workout")).toBeNull();
    expect(() => Workout.update(fixtureDto())).not.toThrow();
    await flush();
    expect(root.querySelector("sb-screen-workout")).toBeNull();
  });
});

// ---- wide L03 Ride (UI-20) -------------------------------------------------

async function renderWideScreen(dto: SessionStateDto): Promise<ScreenWorkout> {
  const screen = document.createElement("sb-screen-workout") as ScreenWorkout;
  screen.wide = true;
  document.body.appendChild(screen);
  screen.dto = dto;
  await flush();
  return screen;
}

function wideGraph(screen: ScreenWorkout): RideGraph {
  const graph = screen.querySelector("sb-ride-graph") as RideGraph | null;
  if (graph === null) throw new Error("missing RideGraph");
  return graph;
}

describe("04 Workout screen — wide L03 Ride (UI-20)", () => {
  it("renders the full-screen topbar, the stats column and the chart panel from the same DTO", async () => {
    const screen = await renderWideScreen(fixtureDto());

    expect(screen.getAttribute("data-layout")).toBe("wide");
    // The phone composition is replaced, not duplicated.
    expect(screen.querySelector("sb-ride-header")).toBeNull();
    expect(screen.querySelector("sb-gauge")).toBeNull();
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-zone-progress-bar")).toBeNull();

    // Topbar: name and exit glyph. The contract's nested scale stepper is
    // hidden — the scale control moved into the footer (operator report
    // 2026-12-20).
    expect(screen.querySelector("sb-ride-topbar h1")?.textContent).toBe("Sweet Spot 3 × 10");
    expect(screen.querySelector<HTMLElement>(".sb-ride-topbar__scale")?.hidden).toBe(true);
    expect(screen.querySelector("sb-ride-topbar .sb-ride-topbar__exit")).not.toBeNull();

    // The footer: Next | Pause, then the ScaleStepper beside the ERG|SIM switch.
    const footer = screen.querySelector(".sb-screen-workout__wide-bar");
    expect([...(footer?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-bottom-bar-two-action",
      "sb-scale-stepper",
      "sb-segmented-control"
    ]);
    expect(footer?.querySelector(".sb-scale-stepper__value")?.textContent).toBe("100");
    expect(footer?.querySelector(".sb-scale-stepper__unit")?.textContent).toBe("%");

    // Stats column: the four contract cells from the fixture (218 W / 203 W).
    const power = screen.querySelector(".sb-screen-workout__wide-power");
    expect(power?.querySelector(".sb-stat-power__label")?.textContent).toBe("POWER · NOW");
    expect(power?.querySelector(".sb-stat-power__value")?.textContent).toBe("218");
    expect(power?.querySelector(".sb-stat-power__unit")?.textContent).toBe("W");
    expect(power?.querySelector(".sb-stat-power__delta")?.textContent).toBe(
      "+15 W · effective FTP 225 W"
    );

    const target = screen.querySelector(".sb-screen-workout__wide-target");
    expect(target?.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · Z3 · ENFORCED IN ERG"
    );
    expect(target?.querySelector(".sb-stat-target__value")?.textContent).toBe("203 W");
    expect(target?.querySelector(".sb-stat-target__zone-label")?.textContent).toBe("Z3");

    const trio = screen.querySelector(".sb-screen-workout__wide-trio");
    expect(trio?.querySelector('[data-cell="0"] .sb-stat-trio__label')?.textContent).toBe(
      "HEART RATE"
    );
    expect(trio?.querySelector('[data-cell="0"] .sb-stat-trio__value')?.textContent).toBe("142");
    expect(trio?.querySelector('[data-cell="0"] .sb-stat-trio__sub')?.textContent).toBe("bpm");
    expect(trio?.querySelector('[data-cell="1"] .sb-stat-trio__value')?.textContent).toBe("87");
    expect(trio?.querySelector('[data-cell="1"] .sb-stat-trio__sub')?.textContent).toBe("rpm");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__label')?.textContent).toBe(
      "INTERVAL LEFT"
    );
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__value')?.textContent).toBe("06:30");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__sub')?.textContent).toBe("of 10:00");

    const current = screen.querySelector(".sb-screen-workout__wide-current");
    expect(current?.querySelector(".sb-current-block__name")?.textContent).toBe("10 min at 90 %");
    expect(current?.querySelector(".sb-current-block__sub")?.textContent).toBe("203 W · 90 % FTP");
    expect(current?.querySelector(".sb-current-block__duration")?.textContent).toBe("10:00");
    expect(current?.getAttribute("data-zone")).toBe("z3");

    // Chart panel (Wide) wraps the live graph; the overview strip sits under it.
    const panel = screen.querySelector("sb-chart-panel");
    expect(panel?.getAttribute("data-bp")).toBe("wide");
    // The `LIVE RIDE GRAPH` overline and the duration line in the top right
    // are gone (operator report 2026-12-20): both slots are hidden and empty.
    const panelLabel = panel?.querySelector<HTMLElement>(".sb-chart-panel__label");
    expect(panelLabel?.hidden).toBe(true);
    expect(panelLabel?.textContent).toBe("");
    const panelMeta = panel?.querySelector<HTMLElement>(".sb-chart-panel__meta");
    expect(panelMeta?.hidden).toBe(true);
    expect(panelMeta?.textContent).toBe("");
    // The `Power (W)` caption above the plot is gone (operator report 2026-12-19);
    // the vertical axis titles stay on the plot itself.
    const axisUnit = panel?.querySelector<HTMLElement>(".sb-chart-panel__axis-unit");
    expect(axisUnit?.hidden).toBe(true);
    expect(axisUnit?.textContent).toBe("");
    expect(panel?.querySelector("sb-ride-graph")).not.toBeNull();
    const overview = screen.querySelector(".sb-screen-workout__wide-overview");
    expect(overview?.querySelectorAll(".sb-overview-strip__item")).toHaveLength(7);
    expect(overview?.querySelector(".sb-overview-strip__cursor")).not.toBeNull();
    // The overview strip carries no minute scale — only the block labels.
    expect(overview?.textContent ?? "").not.toMatch(/\d+:\d{2}/);

    // The bottom bar carries the one mode switch and the Next | Pause bar.
    expect(screen.querySelectorAll("sb-segmented-control")).toHaveLength(1);
    expect(screen.querySelector(".sb-screen-workout__wide-bar sb-segmented-control")).not.toBeNull();
    expect(screen.querySelector(".sb-screen-workout__wide-bar sb-bottom-bar-two-action")).not.toBeNull();
  });

  it("keeps the reserved notice rail at 0, 1 and 2 notices without touching the stats column", async () => {
    const states: Array<{
      notices: NoticeDto[];
      rail: string;
      count: string;
      pause: boolean;
    }> = [
      { notices: [], rail: "empty", count: "", pause: false },
      {
        notices: [notice({ standing: true })],
        rail: "actionable",
        count: "",
        pause: true
      },
      {
        notices: [notice({ id: "n-1", standing: true }), notice({ id: "n-2", title: "HR strap lost" })],
        rail: "queued",
        count: "2 open",
        pause: true
      },
      {
        notices: [
          notice({ standing: true, actionability: "recoverable", actions: null, title: "Retrying" })
        ],
        rail: "recoverable",
        count: "",
        pause: false
      },
      {
        notices: [notice({ state: "resolved", standing: false })],
        rail: "resolved",
        count: "",
        pause: false
      }
    ];

    for (const entry of states) {
      const dto = withLive({ notices: entry.notices });
      const screen = await renderWideScreen(dto);

      const stats = screen.querySelector(".sb-screen-workout__wide-stats");
      const graph = wideGraph(screen);
      // Class-level stability: the stats column keeps its four cells and the
      // reserved rail band exists in every state (NFR-27, §9.6 rule 1).
      expect(stats?.children).toHaveLength(4);
      expect(graph.getAttribute("data-rail")).toBe(entry.rail);
      expect(screen.querySelectorAll(".sb-ride-graph__band")).toHaveLength(1);

      const row = screen.querySelector<HTMLElement>(".sb-screen-workout__rail-notice");
      expect(row?.hidden).toBe(entry.rail === "empty" || entry.rail === "resolved");
      const count = screen.querySelector<HTMLElement>(".sb-screen-workout__rail-count");
      expect(count?.hidden).toBe(entry.count === "");
      expect(count?.textContent).toBe(entry.count);

      const pause = screen.querySelector<HTMLElement>(".sb-screen-workout__rail-pause");
      const sim = screen.querySelector<HTMLElement>(".sb-screen-workout__rail-sim");
      expect(pause?.hidden).toBe(!entry.pause);
      expect(sim?.hidden).toBe(!entry.pause);
      if (entry.pause) {
        // NTC-04: the two fixed slots Pause then Sim, in that order, inside the band.
        const slots = [...(screen.querySelector(".sb-screen-workout__rail")?.children ?? [])].filter(
          (child) => !(child as HTMLElement).hidden
        );
        expect(slots.map((slot) => slot.tagName.toLowerCase())).toEqual([
          "sb-notice",
          ...(entry.count === "" ? [] : ["span"]),
          "sb-button-primary",
          "sb-button-secondary"
        ]);
      }

      // No dialog on the laptop (NTC-02): the notice dialog is never attached.
      expect(screen.querySelector("sb-notice-dialog")).toBeNull();
      document.body.replaceChildren();
    }
  });

  it("shows the first standing notice row's title and body in the rail", async () => {
    const dto = withLive({
      notices: [notice({ standing: true, title: "ERG target not taken", body: "Power did not follow." })]
    });
    const screen = await renderWideScreen(dto);
    const row = screen.querySelector(".sb-screen-workout__rail-notice");
    expect(row?.querySelector(".sb-notice__label")?.textContent).toBe("ERG target not taken");
    expect(row?.querySelector(".sb-notice__cause")?.textContent).toBe("Power did not follow.");
  });

  it("draws only the slots the notice carries: Pause alone in SIM, Pause then Sim in ERG (NTC-04, NFR-30)", async () => {
    // The SIM notice: the DTO carries `actions: ["pause"]` (the core's rule,
    // no Sim while already in SIM) — the rail offers Pause alone.
    const simNotice = notice({
      id: "erg-link_lost-1",
      title: "Trainer connection lost",
      body: "The trainer connection dropped. Target 203 W · measured no reading · attempt 1. Choose Pause.",
      actions: ["pause"],
      standing: true
    });
    const simDto = withLive({ notices: [simNotice] });
    simDto.controlMode = "sim";
    simDto.enforcing = false;
    const sim = await renderWideScreen(simDto);
    expect(wideGraph(sim).getAttribute("data-rail")).toBe("actionable");
    expect(sim.querySelector<HTMLElement>(".sb-screen-workout__rail-pause")?.hidden).toBe(false);
    expect(sim.querySelector<HTMLElement>(".sb-screen-workout__rail-sim")?.hidden).toBe(true);

    // A Pause tap still acts on the notice by id.
    const own = listenOwn(sim);
    click(sim.querySelector(".sb-screen-workout__rail-pause"));
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.pause, noticeId: "erg-link_lost-1" }]);
    document.body.replaceChildren();

    // The same notice with both slots (ERG) draws Pause then Sim.
    const erg = await renderWideScreen(withLive({ notices: [notice({ standing: true })] }));
    expect(erg.querySelector<HTMLElement>(".sb-screen-workout__rail-pause")?.hidden).toBe(false);
    expect(erg.querySelector<HTMLElement>(".sb-screen-workout__rail-sim")?.hidden).toBe(false);
    document.body.replaceChildren();
  });

  it("shows a standing-only sensor notice in the rail without slots and keeps an actionable one in front", async () => {
    // #325: the standing-only HR notice alone takes the rail as recoverable,
    // with no Pause/Sim slots; beside an actionable ERG fault the fault keeps
    // the rail's row and its slots, the count says 2 open.
    const hrStale = notice({
      id: "source-ble:11:22:33:44:55:66-1",
      title: "Heart rate sensor not sending",
      body: "No heart-rate data from Garmin HRM-Dual. The system is still retrying.",
      actionability: "recoverable",
      actions: null,
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_250_000,
      standing: true,
      state: "raised"
    });

    const alone = await renderWideScreen(withLive({ notices: [hrStale] }));
    const aloneRow = alone.querySelector(".sb-screen-workout__rail-notice");
    expect(aloneRow?.querySelector(".sb-notice__label")?.textContent).toBe(
      "Heart rate sensor not sending"
    );
    expect(aloneRow?.querySelector(".sb-notice__cause")?.textContent).toBe(
      "No heart-rate data from Garmin HRM-Dual. The system is still retrying."
    );
    expect(wideGraph(alone).getAttribute("data-rail")).toBe("recoverable");
    expect(alone.querySelector<HTMLElement>(".sb-screen-workout__rail-pause")?.hidden).toBe(true);
    expect(alone.querySelector<HTMLElement>(".sb-screen-workout__rail-sim")?.hidden).toBe(true);
    expect(alone.querySelector(".sb-screen-workout__rail-count")?.textContent).toBe("");
    expect(alone.querySelector("sb-notice-dialog")).toBeNull();
    document.body.replaceChildren();

    const erg = notice({
      id: "erg-deviation-2",
      title: "Trainer is not following the target",
      body: "The trainer accepted the target but measured power is outside the band.",
      standing: true,
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const both = await renderWideScreen(withLive({ notices: [hrStale, erg] }));
    const row = both.querySelector(".sb-screen-workout__rail-notice");
    expect(row?.querySelector(".sb-notice__label")?.textContent).toBe(
      "Trainer is not following the target"
    );
    expect(wideGraph(both).getAttribute("data-rail")).toBe("queued");
    expect(both.querySelector(".sb-screen-workout__rail-count")?.textContent).toBe("2 open");
    expect(both.querySelector<HTMLElement>(".sb-screen-workout__rail-pause")?.hidden).toBe(false);
    expect(both.querySelector<HTMLElement>(".sb-screen-workout__rail-sim")?.hidden).toBe(false);

    // A slot tap acts on the actionable notice (its id), not on the standing
    // source notice beside it.
    const own = listenOwn(both);
    click(both.querySelector(".sb-screen-workout__rail-sim"));
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.sim, noticeId: "erg-deviation-2" }]);
  });

  it("shows a refused mode switch in the reserved rail like a standing notice, with no dialog", async () => {
    const screen = await renderWideScreen({ ...fixtureDto(), controlMode: "sim", enforcing: false });
    const mode = screen.querySelector("sb-segmented-control") as SegmentedControl;

    click(mode.querySelector('[data-option="erg"]'));
    await flush();
    expect(mode.mode).toBe("erg");
    screen.rejectMode({ message: "unsupported: no device connected", retryable: false });
    await flush();

    // The optimistic switch fell back to SIM; the rail names the cause with no
    // action slots and no dialog (NTC-02: no dialog on the laptop).
    expect(mode.mode).toBe("sim");
    const row = screen.querySelector<HTMLElement>(".sb-screen-workout__rail-notice");
    expect(row?.hidden).toBe(false);
    expect(row?.getAttribute("data-tone")).toBe("warning");
    expect(row?.querySelector(".sb-notice__label")?.textContent).toBe(
      t("screens.workout.modeError.label")
    );
    expect(row?.querySelector(".sb-notice__cause")?.textContent).toBe("Trainer not connected");
    expect(wideGraph(screen).getAttribute("data-rail")).toBe("recoverable");
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__rail-pause")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__rail-sim")?.hidden).toBe(true);
    expect(screen.querySelector("sb-notice-dialog")).toBeNull();

    // A tap on the rail row dismisses the local hint; the band stays empty.
    click(row?.querySelector("button") ?? null);
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__rail-notice")?.hidden).toBe(true);
    expect(wideGraph(screen).getAttribute("data-rail")).toBe("empty");
  });

  it("switches the chart between the 10-minute window and the whole workout", async () => {
    const screen = await renderWideScreen(fixtureDto());
    const own = listenOwn(screen);
    const graph = wideGraph(screen);
    expect(graph.mode).toBe("whole");
    const playhead = () => wideGraph(screen).getAttribute("data-playhead");
    expect(playhead()).toBe("75");

    // The switch reads `10 min` | `Full workout` — the whole-workout option
    // names the view, never the duration (operator report 2026-12-20).
    const labels = () =>
      [...wideGraph(screen).querySelectorAll(".sb-ride-graph__window-button")].map(
        (button) => button.textContent
      );
    expect(labels()).toEqual(["10 min", "Full workout"]);
    expect(wideGraph(screen).querySelector('[data-mode="whole"]')?.getAttribute("aria-pressed")).toBe(
      "true"
    );

    click(graph.querySelector('[data-mode="10min"]'));
    await flush();

    expect(screen.graphWindow).toBe("10min");
    expect(wideGraph(screen).mode).toBe("10min");
    // The window starts 30 s behind now (37:00 on the 37:30 / 50:00 ride): the
    // playhead sits 5 % from the left edge and the next 9:30 run to the right.
    expect(playhead()).toBe("5");
    expect(wideGraph(screen).querySelector('[data-mode="10min"]')?.getAttribute("aria-pressed")).toBe(
      "true"
    );
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.window, mode: "10min" }]);

    click(wideGraph(screen).querySelector('[data-mode="whole"]'));
    await flush();
    expect(screen.graphWindow).toBe("whole");
    expect(wideGraph(screen).mode).toBe("whole");
    expect(playhead()).toBe("75");
    expect(labels()).toEqual(["10 min", "Full workout"]);
  });

  it("answers every window press (even the active window) and ignores a bogus mode", async () => {
    const screen = await renderWideScreen(fixtureDto());
    const own = listenOwn(screen);
    const graph = wideGraph(screen);

    // The screen keeps no guard that drops a press matching its current mode:
    // the click is answered every time (operator report 2026-12-20).
    click(graph.querySelector('[data-mode="whole"]'));
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.window, mode: "whole" }]);

    graph.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: WORKOUT_ACTIONS.window, mode: "bogus" },
        bubbles: true
      })
    );
    await flush();
    expect(own).toHaveLength(1);
    expect(screen.graphWindow).toBe("whole");
  });

  it("puts the graph playhead and the overview cursor on the one workout clock, so a skip moves both together", async () => {
    const screen = await renderWideScreen(fixtureDto());
    const graph = wideGraph(screen);
    const overview = screen.querySelector("sb-overview-strip") as OverviewStrip;
    expect(graph.elapsedMs).toBe(2_250_000);
    expect(graph.getAttribute("data-playhead")).toBe("75");
    expect(overview.progressPermille).toBe(750);

    // Next block: the ride clock and the core's progress figure are left at the
    // old values on purpose — the screen's one clock must still move the
    // playhead and the overview cursor to the new plan position (88 %).
    const skipped = structuredClone(fixtureDto());
    skipped.blockIndex = 6;
    skipped.elapsedMs = 2_250_000;
    if (skipped.live !== null) {
      skipped.live.blockRemainingMs = 360_000;
      skipped.live.progressPermille = 750;
    }
    screen.dto = skipped;
    await flush();

    const after = wideGraph(screen);
    expect(after.elapsedMs).toBe(2_640_000);
    expect(after.getAttribute("data-playhead")).toBe("88");
    expect((screen.querySelector("sb-overview-strip") as OverviewStrip).progressPermille).toBe(880);
    // Both markers read the same percentage of the plan: playhead = permille / 10.
    expect(Number(after.getAttribute("data-playhead"))).toBeCloseTo(880 / 10, 5);
  });

  it("extends the Full workout graph past the plan end with the core's uncapped plan clock (ISSUE-332)", async () => {
    const overtime = structuredClone(fixtureDto());
    overtime.elapsedMs = 3_100_000;
    overtime.blockIndex = 6;
    if (overtime.live !== null) {
      overtime.live.planElapsedMs = 3_100_000;
      overtime.live.blockRemainingMs = 0;
      overtime.live.workoutRemainingMs = 0;
      overtime.live.progressPermille = 1_000;
      overtime.live.graph = {
        samples: [
          { tMs: 2_985_000, planTMs: 2_985_000, powerW: 115, heartRateBpm: 148 },
          { tMs: 3_000_000, planTMs: 3_000_000, powerW: 120, heartRateBpm: 149 },
          { tMs: 3_040_000, planTMs: 3_040_000, powerW: 150, heartRateBpm: 152 },
          { tMs: 3_100_000, planTMs: 3_100_000, powerW: 155, heartRateBpm: 154 }
        ]
      };
    }
    // Record what the graph hands uPlot, so the grown x range is measured, not
    // assumed.
    const plots: Array<{ range: () => [number, number] }> = [];
    setPlotDriver({
      create(_target, options) {
        plots.push({ range: options.scales?.x?.range as () => [number, number] });
        return { setData: vi.fn(), setSize: vi.fn(), destroy: vi.fn() };
      }
    });
    try {
      const screen = await renderWideScreen(overtime);
      const graph = wideGraph(screen);
      expect(graph.elapsedMs).toBe(3_100_000);
      expect(graph.totalMs).toBe(3_000_000);
      expect(graph.mode).toBe("whole");
      // The samples beyond the plan end reach the graph, the drawn x range
      // grows with the ridden time and the overview holds at 100 %.
      expect(graph.samples.at(-1)?.planTMs).toBe(3_100_000);
      expect(plots.at(-1)?.range()).toEqual([0, 3100]);
      expect((screen.querySelector("sb-overview-strip") as OverviewStrip).progressPermille).toBe(
        1_000
      );
      expect(graph.getAttribute("data-playhead")).toBe("100");

      // The 10-minute window slides with the same clock instead of freezing at
      // the plan end: now sits 30 s inside the left edge (51:10 … 61:40).
      click(graph.querySelector('[data-mode="10min"]'));
      await flush();
      expect(plots.at(-1)?.range()).toEqual([3070, 3670]);
    } finally {
      setPlotDriver(null);
    }
  });

  it("hands the DTO's bounded graph series to the wide graph — no 1 Hz buffer (LIVE-02, LIVE-10)", async () => {
    const dto = withLive({ cadenceRpm: 987 });
    const screen = await renderWideScreen(dto);
    const series = dto.live?.graph.samples ?? [];
    expect(series.length).toBeGreaterThan(1);
    expect(wideGraph(screen).samples).toEqual(series);

    // The trace is the DTO's, not an accumulation of polls: the next poll's
    // series replaces the trace (a missed poll leaves the hole the core sent
    // and a reload renders the same trace because the screen keeps no buffer).
    const next = structuredClone(dto);
    if (next.live !== null) {
      next.live.graph = {
        samples: [
          { tMs: 2_240_000, planTMs: 2_240_000, powerW: 210, heartRateBpm: 140 },
          { tMs: 2_250_000, planTMs: 2_250_000, powerW: 220, heartRateBpm: 142 },
          { tMs: 2_251_000, planTMs: 2_251_000, powerW: 225, heartRateBpm: 143 }
        ]
      };
    }
    screen.dto = next;
    await flush();
    expect(wideGraph(screen).samples).toEqual(next.live?.graph.samples);
    expect(wideGraph(screen).samples).toHaveLength(3);

    const reloaded = await renderWideScreen(next);
    expect(wideGraph(reloaded).samples).toEqual(next.live?.graph.samples);

    // No cadence value ever enters the trace (LIVE-10).
    expect(JSON.stringify(wideGraph(screen).samples)).not.toContain("987");
    expect(JSON.stringify(wideGraph(screen).samples)).not.toContain("cadence");
    for (const sample of wideGraph(screen).samples) {
      expect(Object.keys(sample).sort()).toEqual(["heartRateBpm", "planTMs", "powerW", "tMs"]);
    }
  });

  it("reads the current block's watts and the plan's targets from the DTO's overview (no FTP projection)", async () => {
    const dto = fixtureDto();
    // overview[5].targetW differs from heightPermille x FTP (203) on purpose.
    if (dto.live !== null) {
      dto.live.overview[5] = { ...dto.live.overview[5]!, targetW: 215 };
    }
    const screen = await renderWideScreen(dto);
    expect(screen.querySelector(".sb-current-block__sub")?.textContent).toBe("215 W · 90 % FTP");
    const plan = wideGraph(screen).plan;
    expect(plan.map((segment) => segment.targetW)).toEqual([149, 203, 135, 203, 135, 215, 113]);
    // The plan's target line plots the DTO's figure, not a rounded projection.
    expect(plan[5]).toMatchObject({
      tStartMs: 2_040_000,
      tEndMs: 2_640_000,
      targetW: 215,
      zone: "z3"
    });

    // Without an overview block the session's own targetW stands in for watts.
    expect(wideBlockSub({ ...dto, blockIndex: 99 }, dto.live)).toBe("203 W");
    expect(wideBlockSub({ ...dto, targetW: null }, null)).toBe("");
  });

  it("renders the DSN-14 paused card over the frozen wide screen", async () => {
    const screen = await renderWideScreen(pausedDto());
    expect(screen.querySelector(".sb-screen-workout__scrim")?.hasAttribute("hidden")).toBe(false);
    expect(screen.querySelector(".sb-dialog-form__title")?.textContent).toBe("Paused");
    expect(screen.querySelector(".sb-lead-in-countdown__figure")?.textContent).toBe("37:30");
    expect(screen.querySelector(".sb-screen-workout__dialog sb-button-secondary")?.textContent).toBe(
      "End workout"
    );
    expect(screen.querySelector(".sb-screen-workout__dialog sb-button-primary")?.textContent).toBe(
      "Continue"
    );
    // The frozen wide screen stays behind the scrim, and its target reads the 20 % hold.
    expect(screen.querySelector("sb-ride-graph")).not.toBeNull();
    expect(screen.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · Z3 · 20 % HOLD"
    );
    expect(screen.querySelector(".sb-stat-target__value")?.textContent).toBe("41 W");
    // The frozen L03 keeps its delta line (measured against the plan target,
    // not the 20 % hold): dropping it would shrink the power cell by 24 px
    // behind the scrim (DSN-14 backdrop, NFR-27 box stability).
    const delta = screen.querySelector<HTMLElement>(
      ".sb-screen-workout__wide-power .sb-stat-power__delta"
    );
    expect(delta?.hidden).toBe(false);
    expect(delta?.textContent).toBe("+15 W · effective FTP 225 W");
  });

  it("renders a free ride as the live graph of the ridden watts, without plan strip or target cell (WKT-26)", async () => {
    const dto = freeRideDto();
    const screen = await renderWideScreen(dto);

    // The normal chart composition: ChartPanel(Wide) + RideGraph, no plan
    // strip, no zones; the playhead runs with the ride time from 0:00 (WKT-26,
    // LIVE-02; operator reports 2026-12-20).
    expect(screen.querySelector("sb-chart-panel sb-ride-graph")).not.toBeNull();
    expect(screen.querySelector("sb-overview-strip")).toBeNull();
    expect(screen.querySelector(".sb-screen-workout__wide-target")).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-ride-topbar__scale")?.hidden).toBe(true);
    // The same topbar and stats column as a workout: `Free ride · Manual
    // resistance`, no target cell (no target yet), power, trio and the
    // CurrentBlock card (Q5/Q6, issue 348).
    expect(screen.querySelector("sb-ride-topbar h1")?.textContent).toBe(
      "Free ride · Manual resistance"
    );
    const stats = screen.querySelector(".sb-screen-workout__wide-stats");
    expect([...(stats?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-stat-power",
      "sb-stat-trio",
      "sb-current-block"
    ]);
    const current = screen.querySelector(".sb-screen-workout__wide-current");
    expect(current?.querySelector(".sb-current-block__name")?.textContent).toBe("Free ride");
    expect(current?.querySelector(".sb-current-block__sub")?.textContent).toBe("Manual resistance");
    expect(current?.querySelector<HTMLElement>(".sb-current-block__duration")?.hidden).toBe(true);
    expect(
      current?.querySelector<HTMLElement>(".sb-current-block__progress")?.hidden
    ).toBe(true);
    expect(current?.getAttribute("data-zone")).toBe("");
    // No target exists: the delta line stays empty instead of measuring
    // against a hidden target (issue 348, Befund A).
    expect(
      screen.querySelector(".sb-screen-workout__wide-power .sb-stat-power__delta")?.textContent
    ).toBe("");
    // No scale control in the footer on a free ride (the topbar's contract
    // slot is hidden above): the bar carries the shared Stepper (the SIM
    // resistance) beside the two slots and the mode switch.
    expect(screen.querySelector(".sb-screen-workout__wide-bar sb-scale-stepper")).toBeNull();
    expect(
      [...(screen.querySelector(".sb-screen-workout__wide-bar")?.children ?? [])].map((child) =>
        child.tagName.toLowerCase()
      )
    ).toEqual(["sb-bottom-bar-two-action", "sb-stepper", "sb-segmented-control"]);

    const graph = wideGraph(screen);
    expect(graph.free).toBe(true);
    expect(graph.hasAttribute("free")).toBe(true);
    expect(graph.plan).toEqual([]);
    expect(graph.samples).toHaveLength(3);
    expect(graph.elapsedMs).toBe(761_000);
    expect(graph.getAttribute("data-mode")).toBe("free");
    expect(graph.getAttribute("data-window")).toBe("off");
    expect(graph.querySelector<HTMLElement>(".sb-ride-graph__window")?.hidden).toBe(true);
    // The playhead stands at the ride time (12:41 in the 2:41 … 12:41 window).
    expect(graph.getAttribute("data-playhead")).toBe("100");
    // The reserved notice rail stays inside the free graph (NTC-02, NFR-27).
    const rail = graph.querySelector(".sb-screen-workout__rail");
    expect(rail).not.toBeNull();
    expect(graph.querySelector("sb-chart-panel")).toBeNull();

    const stepper = screen.querySelector<Stepper>(".sb-screen-workout__wide-bar sb-stepper");
    expect(stepper).not.toBeNull();
    expect(stepper?.label).toBe("");
    expect(stepper?.name).toBe("RESISTANCE");
    expect(stepper?.value).toBe(3);
    expect(stepper?.unit).toBe("/ 9");
    expect(stepper?.querySelector<HTMLElement>(".sb-stepper__label")?.hidden).toBe(true);
    // No bounds line under the resistance stepper (operator report 2026-12-20).
    expect(stepper?.bounds).toBe("");
    expect(stepper?.querySelector<HTMLElement>(".sb-stepper__bounds")?.hidden).toBe(true);
    expect(screen.textContent).not.toContain("0 – 100 %");
    expect(stepper?.decreaseName).toBe(WORKOUT_ACTIONS.resistanceDown);

    // Third cell in SIM: the elapsed ride time, from dto.elapsedMs — it ticks
    // with every poll like the planned ride's cells (operator report
    // 2026-12-20: the ride time was nowhere on the wide screen in SIM).
    const trio = screen.querySelector(".sb-screen-workout__wide-trio");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__label')?.textContent).toBe("ELAPSED");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__value')?.textContent).toBe("12:41");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__sub')?.textContent).toBe("min");
    expect(
      screen.querySelector(".sb-screen-workout__wide-stats")?.textContent
    ).toContain("ELAPSED");

    screen.dto = { ...dto, elapsedMs: 762_000 };
    await flush();
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__value')?.textContent).toBe("12:42");
  });

  it("renders the wide free ride in ERG with the target cell and the watt-target stepper (WKT-26)", async () => {
    const screen = await renderWideScreen(freeRideErgDto(230));

    // Stats column: power, target (the free ride's manual watt target in the
    // planned target position), trio and the CurrentBlock card (Q5, issue 348).
    const stats = screen.querySelector(".sb-screen-workout__wide-stats");
    expect([...(stats?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-stat-power",
      "sb-stat-target",
      "sb-stat-trio",
      "sb-current-block"
    ]);
    const target = screen.querySelector(".sb-screen-workout__wide-target");
    expect(target?.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · ENFORCED IN ERG"
    );
    expect(target?.querySelector(".sb-stat-target__value")?.textContent).toBe("230 W");
    expect(target?.querySelector<HTMLElement>(".sb-stat-target__zone")?.hidden).toBe(true);
    // The delta line reads against the manual target and drops the
    // effective-FTP suffix (a manual target, not the planned FTP) (issue 348).
    expect(
      screen.querySelector(".sb-screen-workout__wide-power .sb-stat-power__delta")?.textContent
    ).toBe("−12 W");
    const current = screen.querySelector(".sb-screen-workout__wide-current");
    expect(current?.querySelector(".sb-current-block__name")?.textContent).toBe("Free ride");
    expect(current?.querySelector(".sb-current-block__sub")?.textContent).toBe("Manual target");
    expect(screen.querySelector("sb-ride-topbar h1")?.textContent).toBe("Free ride · Manual target");

    // Third cell in ERG: the elapsed ride time (same cell as SIM now).
    const trio = screen.querySelector(".sb-screen-workout__wide-trio");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__label')?.textContent).toBe("ELAPSED");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__value')?.textContent).toBe("12:41");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__sub')?.textContent).toBe("min");

    // Footer: the same shared Stepper is the watt target now, step and value
    // from the DTO.
    const bar = screen.querySelector(".sb-screen-workout__wide-bar");
    expect([...(bar?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-bottom-bar-two-action",
      "sb-stepper",
      "sb-segmented-control"
    ]);
    const stepper = bar?.querySelector<Stepper>("sb-stepper");
    expect(stepper?.label).toBe("");
    expect(stepper?.value).toBe(230);
    expect(stepper?.unit).toBe("W");
    // No bounds line under the watt stepper (operator report 2026-12-20).
    expect(stepper?.bounds).toBe("");
    expect(stepper?.querySelector<HTMLElement>(".sb-stepper__bounds")?.hidden).toBe(true);
    expect(screen.textContent).not.toContain("25 – 1500 W");
    expect(stepper?.min).toBe(25);
    expect(stepper?.max).toBe(1500);
    expect(stepper?.step).toBe(5);
    expect(stepper?.decreaseName).toBe(WORKOUT_ACTIONS.freeTargetDown);

    // The graph stays the plan-less live watt graph; the panel is the same.
    const graph = wideGraph(screen);
    expect(graph.free).toBe(true);
    expect(graph.getAttribute("data-playhead")).toBe("100");
    expect(screen.querySelector("sb-chart-panel sb-ride-graph")).toBe(graph);
    expect(screen.querySelector(".sb-screen-workout__wide-target")?.textContent).toContain("230 W");
  });

  it("renders the wide free ride in SIM with the kept reference target (gauge rule, StatTarget, delta) (issue 348)", async () => {
    const screen = await renderWideScreen(freeRideSimReferenceDto(230));

    // The same four cards as a workout: the reference target takes the
    // StatTarget cell with the NOT ENFORCED label, no zone word (a manual
    // target has no zone).
    const stats = screen.querySelector(".sb-screen-workout__wide-stats");
    expect([...(stats?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-stat-power",
      "sb-stat-target",
      "sb-stat-trio",
      "sb-current-block"
    ]);
    const target = screen.querySelector(".sb-screen-workout__wide-target");
    expect(target?.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · NOT ENFORCED"
    );
    expect(target?.querySelector(".sb-stat-target__value")?.textContent).toBe("230 W");
    expect(target?.querySelector<HTMLElement>(".sb-stat-target__zone")?.hidden).toBe(true);

    // The delta line reads against the reference target, plain watts.
    expect(
      screen.querySelector(".sb-screen-workout__wide-power .sb-stat-power__delta")?.textContent
    ).toBe("−12 W");

    const current = screen.querySelector(".sb-screen-workout__wide-current");
    expect(current?.querySelector(".sb-current-block__name")?.textContent).toBe("Free ride");
    expect(current?.querySelector(".sb-current-block__sub")?.textContent).toBe("Manual resistance");
    expect(screen.querySelector("sb-ride-topbar h1")?.textContent).toBe(
      "Free ride · Manual resistance"
    );

    // The footer stepper stays the SIM gear control (no dead watt stepper).
    const stepper = screen.querySelector<Stepper>(".sb-screen-workout__wide-bar sb-stepper");
    expect(stepper?.unit).toBe("/ 9");
    expect(stepper?.value).toBe(3);
    expect(stepper?.decreaseName).toBe(WORKOUT_ACTIONS.resistanceDown);
  });

  it("keeps ELAPSED in the trio and drops the footer stepper when the SIM resistance is missing", async () => {
    const dto = freeRideDto();
    if (dto.live !== null) dto.live = { ...dto.live, gearLevel: null };
    const screen = await renderWideScreen(dto);

    // The ride time does not depend on the resistance readout.
    const trio = screen.querySelector(".sb-screen-workout__wide-trio");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__label')?.textContent).toBe("ELAPSED");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__value')?.textContent).toBe("12:41");
    // No DTO value: no stepper in the footer, the bar keeps its two slots and
    // the mode switch.
    expect(screen.querySelector(".sb-screen-workout__wide-bar sb-stepper")).toBeNull();
    expect(
      [...(screen.querySelector(".sb-screen-workout__wide-bar")?.children ?? [])].map((child) =>
        child.tagName.toLowerCase()
      )
    ).toEqual(["sb-bottom-bar-two-action", "sb-segmented-control"]);
    // The live graph still carries the ridden watts.
    expect(screen.querySelector("sb-chart-panel sb-ride-graph")).not.toBeNull();
    expect(wideGraph(screen).free).toBe(true);
  });

  it("shows N.A. for an unusable elapsed time in the wide ERG free ride", async () => {
    const dto = freeRideErgDto(230);
    dto.elapsedMs = Number.NaN;
    const screen = await renderWideScreen(dto);

    const trio = screen.querySelector(".sb-screen-workout__wide-trio");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__label')?.textContent).toBe("ELAPSED");
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__value')?.textContent).toBe(
      t("common.notAvailable")
    );
    expect(trio?.querySelector('[data-cell="2"] .sb-stat-trio__sub')?.textContent).toBe("");
    // The graph falls back to 0 ms rather than handing uPlot a NaN range.
    expect(wideGraph(screen).elapsedMs).toBe(0);
  });

  it("opens the guarded leave from the topbar exit and forwards the scale actions", async () => {
    const screen = await renderWideScreen(fixtureDto());
    const own = listenOwn(screen);
    const all = listen(screen);

    click(screen.querySelector(".sb-ride-topbar__exit"));
    await flush();
    // The exit control never leaves or ends the ride itself (PLT-16): it opens
    // the DialogDanger and emits nothing from the screen to the shell.
    expect(screen.leaveOpen).toBe(true);
    expect(leaveShellOf(screen).hidden).toBe(false);
    expect(own).toEqual([]);
    // The raw exit action bubbles no further than the screen (the shell must
    // not receive it; stopPropagation keeps it there).
    expect(all.some((detail) => detail.name === WORKOUT_ACTIONS.exit)).toBe(true);
    // The scale stepper still bubbles its own action with its delta — from
    // its footer slot since v0.1.6.
    click(screen.querySelector(".sb-screen-workout__wide-bar .sb-scale-stepper__button-plus"));
    await flush();
    expect(all.filter((detail) => detail.name !== WORKOUT_ACTIONS.exit)).toEqual([
      { name: WORKOUT_ACTIONS.scaleUp, delta: 1 }
    ]);
  });

  it("returns to the compact 04 composition when the layout flag is cleared", async () => {
    const screen = await renderWideScreen(fixtureDto());
    screen.wide = false;
    await flush();

    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-ride-topbar")).toBeNull();
    expect(screen.querySelector("sb-chart-panel")).toBeNull();
    expect(screen.querySelector("sb-gauge")).not.toBeNull();
    expect(screen.querySelector("sb-ride-header h1")?.textContent).toBe("10 min at 90 %");
    // The one ScaleStepper travels back from the wide footer into the band
    // (no second stepper, and the band holds it again).
    expect(screen.querySelectorAll("sb-scale-stepper")).toHaveLength(1);
    const band = screen.querySelector(".sb-screen-workout__band");
    expect(band?.children[0]?.tagName.toLowerCase()).toBe("sb-scale-stepper");
    expect(band?.querySelector(".sb-scale-stepper__value")?.textContent).toBe("100");
    // No SCALE word in either layout (operator report 2026-12-20).
    expect(band?.querySelector<HTMLElement>(".sb-scale-stepper__label")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-workout__wide-bar")).toBeNull();
  });

  it("drops the SCALE label in the wide footer and disables Next there on the last block", async () => {
    const last = fixtureDto();
    last.blockIndex = (last.blockCount ?? 0) - 1;
    const screen = await renderWideScreen(last);

    const scale = screen.querySelector<ScaleStepper>(
      ".sb-screen-workout__wide-bar sb-scale-stepper"
    );
    expect(scale).not.toBeNull();
    const label = scale?.querySelector<HTMLElement>(".sb-scale-stepper__label");
    expect(label?.hidden).toBe(true);
    expect(label?.textContent).toBe("");
    expect(scale?.querySelector(".sb-scale-stepper__value")?.textContent).toBe("100");

    // The footer's Next is the disabled secondary slot, still visible.
    const bar = screen.querySelector<BottomBarTwoAction>(
      ".sb-screen-workout__wide-bar sb-bottom-bar-two-action"
    );
    const next = bar?.querySelector<HTMLButtonElement>(".sb-bottom-bar-two-action__slot-secondary");
    expect(next?.disabled).toBe(true);
    expect(next?.hidden).toBe(false);
    expect(next?.textContent).toBe("Next");
  });

  it("mounts the wide flag from the screen context", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn(), wide: true });
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout;
    expect(screen.wide).toBe(true);
    Workout.update(fixtureDto());
    await flush();
    expect(screen.querySelector("sb-ride-topbar")).not.toBeNull();
    expect(screen.querySelector("sb-chart-panel")).not.toBeNull();
    Workout.unmount();
  });

  it("keeps the wide L03 elements across a repeated update — the poll does not rebuild the layout", async () => {
    const screen = await renderWideScreen(fixtureDto());
    const topbar = screen.querySelector("sb-ride-topbar");
    const stats = screen.querySelector(".sb-screen-workout__wide-stats");
    const statsChildren = [...(stats?.children ?? [])];
    const chart = screen.querySelector(".sb-screen-workout__wide-chart");
    const chartChildren = [...(chart?.children ?? [])];
    const rail = screen.querySelector(".sb-screen-workout__rail");
    expect(statsChildren).toHaveLength(4);
    expect(chartChildren).toHaveLength(2);
    expect(rail).not.toBeNull();

    // The next poll delivers the same layout again: the children keep their
    // identities instead of being replaced, and the graph stays where the
    // first render put it (inside the chart panel's plot slot).
    screen.dto = fixtureDto();
    await flush();

    expect(screen.querySelector("sb-ride-topbar")).toBe(topbar);
    expect(screen.querySelector(".sb-screen-workout__wide-stats")).toBe(stats);
    expect([...(stats?.children ?? [])]).toEqual(statsChildren);
    expect([...(chart?.children ?? [])]).toEqual(chartChildren);
    expect(screen.querySelector(".sb-screen-workout__rail")).toBe(rail);
    expect(screen.querySelector("sb-chart-panel sb-ride-graph")).not.toBeNull();
    expect(screen.querySelectorAll("sb-ride-graph")).toHaveLength(1);
  });

  it("keeps the wide free-ride layout across a repeated update (WKT-26)", async () => {
    const screen = await renderWideScreen(freeRideDto());
    const stats = screen.querySelector(".sb-screen-workout__wide-stats");
    const statsChildren = [...(stats?.children ?? [])];
    const chartChildren = [
      ...(screen.querySelector(".sb-screen-workout__wide-chart")?.children ?? [])
    ];
    expect(statsChildren).toHaveLength(3);
    expect(chartChildren).toHaveLength(1);

    screen.dto = freeRideDto();
    await flush();

    expect([...(stats?.children ?? [])]).toEqual(statsChildren);
    expect([
      ...(screen.querySelector(".sb-screen-workout__wide-chart")?.children ?? [])
    ]).toEqual(chartChildren);
    expect(screen.querySelector("sb-chart-panel")).not.toBeNull();
    expect(screen.querySelector("sb-chart-panel sb-ride-graph")).not.toBeNull();
    expect(screen.querySelector("sb-overview-strip")).toBeNull();
    expect(wideGraph(screen).free).toBe(true);
  });

  it("keeps the wide bar and the chart rail in place when the first poll turns the empty screen into a free ride", async () => {
    // The shell mounts the screen before the first poll answers (`dto` null):
    // that render already lays out the wide planned composition, so the poll's
    // first free-ride DTO changes the stats, the chart and the footer's
    // stepper but must reuse the bar and leave the graph and its rail slot
    // where they are (no rebuild, no second graph).
    const screen = document.createElement("sb-screen-workout") as ScreenWorkout;
    screen.wide = true;
    document.body.appendChild(screen);
    await flush();
    const bar = screen.querySelector(".sb-screen-workout__wide-bar");
    const graph = screen.querySelector("sb-ride-graph");
    const rail = screen.querySelector(".sb-screen-workout__rail");
    expect([...(bar?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-bottom-bar-two-action",
      "sb-scale-stepper",
      "sb-segmented-control"
    ]);
    expect(graph).not.toBeNull();
    expect(rail).not.toBeNull();
    expect(graph?.contains(rail)).toBe(true);

    screen.dto = freeRideDto();
    await flush();

    expect(screen.querySelector(".sb-screen-workout__wide-bar")).toBe(bar);
    // The ScaleStepper left the footer for the unattached compact band; the
    // free ride's shared Stepper took its slot; the mode switch and the
    // action bar keep their identities.
    expect([...(bar?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
      "sb-bottom-bar-two-action",
      "sb-stepper",
      "sb-segmented-control"
    ]);
    // The one graph stays in the chart panel and its rail content stays
    // attached to it; the free ride draws the panel without an overview.
    expect(graph?.contains(rail)).toBe(true);
    expect(screen.querySelector("sb-chart-panel")?.contains(graph ?? null)).toBe(true);
    expect(screen.querySelector("sb-overview-strip")).toBeNull();
    expect(wideGraph(screen).free).toBe(true);
  });
});

// ---- defensive reads and guards (coverage of the fallback arms) ------------

describe("04 Workout screen — fallback arms", () => {
  it("falls back to the workout name and the bare interval when a block label is blank or missing", () => {
    const dto = fixtureDto();
    const plan = dto.plan as unknown as { blocks: Array<Record<string, unknown>> } | null;
    expect(plan).not.toBeNull();
    const blocks = (plan?.blocks ?? []).map((block, index) =>
      index === 0 ? { ...block, label: "   " } : index === 1 ? { ...block, label: undefined } : block
    );
    const blank = {
      ...dto,
      plan: { ...(plan as Record<string, unknown>), blocks },
      blockIndex: 0,
      blockCount: 7,
      name: "Plan B"
    } as unknown as SessionStateDto;
    expect(headerBlockName(blank)).toBe("Plan B");
    // No workout name either: the block name is empty and the pause line is
    // the bare interval.
    const unnamed = { ...blank, name: null } as unknown as SessionStateDto;
    expect(headerBlockName(unnamed)).toBe("");
    expect(pauseContext(unnamed)).toBe("interval 1 of 7");
    // A block whose label is missing reads the same way at interval 2.
    const missingLabel = { ...unnamed, blockIndex: 1 } as unknown as SessionStateDto;
    expect(headerBlockName(missingLabel)).toBe("");
    expect(pauseContext(missingLabel)).toBe("interval 2 of 7");
  });

  it("draws empty notice title and cause when a notice record carries none", async () => {
    const bare = (overrides: Partial<NoticeDto> = {}): NoticeDto =>
      ({ ...notice(overrides), title: undefined, body: undefined } as unknown as NoticeDto);

    // Compact: the standing row and the announcement dialog.
    const compact = await renderDto(withNotices([bare({ standing: true })], 2_250_000));
    const row = standingRowOf(compact);
    expect(row?.querySelector(".sb-notice__label")?.textContent).toBe("");
    expect(row?.querySelector(".sb-notice__cause")?.textContent).toBe("");
    const dialog = noticeDialogOf(compact);
    expect(dialog.querySelector(".sb-notice-dialog__title")?.textContent).toBe("");
    expect(dialog.querySelector(".sb-notice-dialog__body")?.textContent).toBe("");

    // Wide: the reserved rail draws a non-standing active notice when no
    // standing one exists, with the same empty guard.
    document.body.replaceChildren();
    const wide = await renderWideScreen(withLive({ notices: [bare()] }));
    const railRow = wide.querySelector(".sb-screen-workout__rail-notice");
    expect(railRow?.querySelector(".sb-notice__label")?.textContent).toBe("");
    expect(railRow?.querySelector(".sb-notice__cause")?.textContent).toBe("");
  });

  it("renders N.A. for an unusable elapsed time on the paused card", async () => {
    const dto = pausedDto();
    dto.elapsedMs = Number.NaN;
    const screen = await renderDto(dto);
    expect(pauseValue(screen)).toBe(t("common.notAvailable"));
  });

  it("answers module-level exit, mode-reject and mode-confirm requests with false when no screen is mounted", async () => {
    Workout.unmount();
    expect(Workout.requestExit()).toBe(false);
    expect(Workout.rejectMode(null)).toBe(false);
    expect(Workout.confirmMode()).toBe(false);
    expect(Workout.pollLost()).toBe(false);
    expect(Workout.pollRestored()).toBe(false);
    expect(Workout.confirmCommand()).toBe(false);
  });

  it("ends the optimistic mode override with confirmMode and ignores the active segment (v0.1.8)", async () => {
    // Operator report 2026-12-20, v0.1.8: a mode request the shell could not
    // run kept the override painted and the active segment swallowed every
    // further tap. confirmMode ends the override once the shell's answer is
    // in; a click on the already active segment sends nothing at all.
    const screen = await renderDto(fixtureDto());
    const mode = screen.querySelector("sb-segmented-control") as SegmentedControl;
    const own = listenOwn(screen);

    // The active segment is inert: no request, no override, no hint.
    click(mode.querySelector('[data-option="erg"]'));
    await flush();
    expect(own).toEqual([]);
    expect(screen.controlMode).toBe("erg");
    expect(screen.modeHint).toBeNull();

    // An idle segment is optimistic until the shell's answer arrives …
    click(mode.querySelector('[data-option="sim"]'));
    await flush();
    expect(screen.controlMode).toBe("sim");
    expect(mode.mode).toBe("sim");
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.mode, mode: "sim", controlMode: "sim" }]);

    // … and confirmMode ends the override: the switch follows the DTO again.
    screen.confirmMode();
    await flush();
    expect(screen.controlMode).toBe("erg");
    expect(mode.mode).toBe("erg");
    expect(screen.modeHint).toBeNull();

    // Without an override it is a no-op (no wrong mode, no hint).
    screen.confirmMode();
    await flush();
    expect(screen.controlMode).toBe("erg");
    expect(screen.modeHint).toBeNull();

    // The module-level helper reaches the mounted screen and reports it.
    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    Workout.update(fixtureDto());
    await flush();
    const mounted = root.querySelector("sb-screen-workout") as ScreenWorkout;
    click(
      mounted.querySelector('sb-segmented-control [data-option="sim"]') ?? null
    );
    await flush();
    expect(mounted.controlMode).toBe("sim");
    expect(Workout.confirmMode()).toBe(true);
    await flush();
    expect(mounted.controlMode).toBe("erg");
    Workout.unmount();
    root.remove();
  });

  it("ignores malformed and guard-only actions, and opens the guarded leave only once", async () => {
    const screen = await renderDto(withLive({ notices: [] }));
    const own = listenOwn(screen);
    const host = screen.querySelector(".sb-screen-workout__stats") as HTMLElement;
    const action = (detail: unknown): void => {
      host.dispatchEvent(new CustomEvent("sb-action", { detail, bubbles: true }));
    };

    // A CustomEvent without a detail reads null; a string detail is not an object.
    action(null);
    action("mode");
    // Guard-only actions without their precondition: no open leave dialog, no
    // mode hint, no standing notice to reopen.
    action({ name: WORKOUT_ACTIONS.stay });
    action({ name: WORKOUT_ACTIONS.dismissModeHint });
    action({ name: WORKOUT_ACTIONS.reopen });
    // A mode word outside erg / sim never switches the screen.
    action({ name: WORKOUT_ACTIONS.mode, mode: "bogus" });
    await flush();
    expect(own).toEqual([]);
    expect(screen.leaveOpen).toBe(false);
    expect(screen.querySelector(".sb-screen-workout__leave-shell")).toBeNull();
    expect(screen.controlMode).toBe("erg");

    // A second guarded-leave request while the dialog stands is a no-op.
    screen.requestExit();
    await flush();
    expect(screen.leaveOpen).toBe(true);
    screen.requestExit();
    await flush();
    expect(screen.leaveOpen).toBe(true);
    expect(screen.querySelectorAll(".sb-screen-workout__leave-shell")).toHaveLength(1);
  });

  it("returns to the empty planned composition when the DTO is cleared back to null", async () => {
    const screen = await renderDto(freeRideDto());
    expect(screen.getAttribute("data-ride")).toBe("free");
    screen.dto = null;
    await flush();
    expect(screen.getAttribute("data-ride")).toBe("plan");
    expect(screen.querySelector("sb-stepper")).toBeNull();
    expect(rowLabel(screen, "intervalLeft")).toBe(t("screens.workout.metric.intervalLeft"));
  });
});

describe("04 Workout — a warm-up ramp reads as a ramp (ISSUE-324)", () => {
  // The Over-Under 3 × 12 warm-up: 55 → 70 % over 10:00 at FTP 225 W
  // (124 → 158 W, mean 141 W / 625 ‰), 6:00 into the block, so the momentary
  // target in the gauge and StatTarget is 144 W — never the mean 141 W.
  function rampDto(): SessionStateDto {
    return structuredClone(rampFixture) as unknown as SessionStateDto;
  }

  it("names the range in the compact TARGET label and keeps the steady label as it was", () => {
    const dto = rampDto();
    expect(headerTargetLabel(dto, dto.live)).toBe("TARGET · 55–70 % · ENFORCED IN ERG");
    expect(headerTargetLabel({ ...dto, enforcing: false }, dto.live)).toBe(
      "TARGET · 55–70 % · NOT ENFORCED"
    );
    expect(headerTargetLabel({ ...dto, paused: true }, dto.live)).toBe(
      "TARGET · 55–70 % · 20 % HOLD"
    );
    // The steady fixture block (index 5, 90 %) keeps the plain label.
    const steady = fixtureDto();
    expect(headerTargetLabel(steady, steady.live)).toBe("TARGET · ENFORCED IN ERG");
    // Without a live readout there is no overview to read a ramp from.
    expect(headerTargetLabel(dto, null)).toBe("TARGET · ENFORCED IN ERG");
  });

  it("names the range after the zone in the wide StatTarget label", () => {
    const dto = rampDto();
    expect(wideTargetLabel(dto, dto.live)).toBe("TARGET · Z2 · 55–70 % · ENFORCED IN ERG");
    expect(wideTargetLabel({ ...dto, paused: true }, dto.live)).toBe(
      "TARGET · Z2 · 55–70 % · 20 % HOLD"
    );
    const steady = fixtureDto();
    expect(wideTargetLabel(steady, steady.live)).toBe("TARGET · Z3 · ENFORCED IN ERG");
  });

  it("prints the ramp's endpoints in the wide current-block line instead of the mean", () => {
    const dto = rampDto();
    expect(wideBlockSub(dto, dto.live)).toBe("124 → 158 W · 55–70 % FTP");
    // The steady fixture block is unchanged: `215 W · 90 % FTP`.
    const steady = fixtureDto();
    if (steady.live !== null) {
      steady.live.overview[5] = { ...steady.live.overview[5]!, targetW: 215 };
    }
    expect(wideBlockSub(steady, steady.live)).toBe("215 W · 90 % FTP");
  });

  it("shows the ramp on the compact screen: range label, momentary value and the steady figure below", async () => {
    const screen = await renderDto(rampDto());
    expect(screen.querySelector(".sb-screen-workout__target-label")?.textContent).toBe(
      "TARGET · 55–70 % · ENFORCED IN ERG"
    );
    // The gauge and the compact target read the momentary 144 W at 6:00 — not
    // the 141 W mean of the endpoints.
    expect(screen.querySelector(".sb-screen-workout__target-value")?.textContent).toBe("144 W");
    const gauge = screen.querySelector("sb-gauge") as Gauge;
    expect(gauge.targetW).toBe(144);
    expect(gauge.toleranceW).toBe(10);
  });

  it("shows the ramp on the wide screen: range in StatTarget, endpoints in the current block, slope in the graph", async () => {
    const dto = rampDto();
    const screen = await renderWideScreen(dto);

    // StatTarget: the momentary value with the range in its label.
    expect(screen.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · Z2 · 55–70 % · ENFORCED IN ERG"
    );
    expect(screen.querySelector(".sb-stat-target__value")?.textContent).toBe("144 W");

    // CurrentBlock: the endpoints, not the mean.
    expect(screen.querySelector(".sb-current-block__sub")?.textContent).toBe(
      "124 → 158 W · 55–70 % FTP"
    );

    // The graph's plan segments carry the ramp endpoints for the fill edge.
    const plan = wideGraph(screen).plan;
    expect(plan[0]).toMatchObject({
      tStartMs: 0,
      tEndMs: 600_000,
      targetW: 141,
      fromW: 124,
      toW: 158,
      zone: "z2"
    });
    expect(plan[1]).toMatchObject({ targetW: 203, fromW: 203, toW: 203 });
  });

  it("keeps the steady block's wide current-block line and TARGET label from the same fixture shape", async () => {
    const dto = fixtureDto();
    const screen = await renderWideScreen(dto);
    expect(screen.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · Z3 · ENFORCED IN ERG"
    );
    expect(screen.querySelector(".sb-stat-target__value")?.textContent).toBe("203 W");
    expect(screen.querySelector(".sb-current-block__sub")?.textContent).toBe(
      "203 W · 90 % FTP"
    );
  });
});

describe("04 Workout screen — the display awake flag (BE-102, PLT-22)", () => {
  afterEach(() => {
    setTransport(null);
    document.body.replaceChildren();
  });

  it("calls set_screen_awake(true) once on mount and set_screen_awake(false) once on unmount", async () => {
    const calls: Array<{ command: string; args?: Record<string, unknown> | undefined }> = [];
    setTransport(async (command, args) => {
      calls.push({ command, args });
      return null;
    });
    const awakeCalls = () => calls.filter((call) => call.command === "set_screen_awake");

    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    await flush();
    expect(awakeCalls()).toEqual([{ command: "set_screen_awake", args: { awake: true } }]);

    // Polls while the screen stays visible never repeat the call.
    Workout.update(fixtureDto());
    await flush();
    Workout.update(fixtureDto());
    await flush();
    expect(awakeCalls()).toHaveLength(1);

    // Leaving the route (Summary, History or ride end — the shell unmounts the
    // screen) clears the flag exactly once; a second unmount sends nothing.
    Workout.unmount();
    await flush();
    expect(awakeCalls()).toEqual([
      { command: "set_screen_awake", args: { awake: true } },
      { command: "set_screen_awake", args: { awake: false } }
    ]);
    Workout.unmount();
    await flush();
    expect(awakeCalls()).toHaveLength(2);
  });

  it("swallows a refused set_screen_awake and leaves the workout screen rendered", async () => {
    const calls: string[] = [];
    setTransport(async (command) => {
      calls.push(command);
      if (command === "set_screen_awake") {
        return Promise.reject({ message: "no activity window", retryable: false });
      }
      return null;
    });

    const root = document.createElement("div");
    document.body.append(root);
    Workout.mount(root, { route: "workout", navigate: vi.fn() });
    Workout.update(fixtureDto());
    await flush();

    // The refusal breaks nothing: the screen renders the ride and the flag
    // both ways stays swallowed.
    const screen = root.querySelector("sb-screen-workout") as ScreenWorkout | null;
    expect(screen).not.toBeNull();
    expect(screen?.querySelector("sb-ride-header h1")?.textContent).toBe("10 min at 90 %");
    expect(calls.filter((command) => command === "set_screen_awake")).toHaveLength(1);

    expect(() => Workout.unmount()).not.toThrow();
    await flush();
    expect(calls.filter((command) => command === "set_screen_awake")).toHaveLength(2);
  });
});
