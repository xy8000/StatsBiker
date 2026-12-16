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

import { afterEach, describe, expect, it, vi } from "vitest";
import sessionFixture from "../../tests/fixtures/session-state.json";
import { BottomBarTwoAction } from "../components/BottomBarTwoAction";
import { DialogForm } from "../components/DialogForm";
import { NoticeBadge } from "../components/NoticeBadge";
import { ScaleStepper } from "../components/ScaleStepper";
import { SegmentedControl } from "../components/SegmentedControl";
import { t } from "../copy/strings";
import type { NoticeDto, SessionStateDto } from "../ipc";
import { Gauge } from "../ride/Gauge";
import { RideHeader } from "../ride/RideHeader";
import { ZoneProgressBar } from "../ride/ZoneProgressBar";
import * as Workout from "./Workout";
import {
  LEAD_IN_SEGMENTS,
  ScreenWorkout,
  WORKOUT_ACTIONS,
  gaugeToleranceW,
  headerBlockName,
  headerTargetLabel,
  isActiveNotice,
  isFreeRide,
  leadInLit,
  liveToleranceW,
  metricLabel,
  modeOf,
  noticeSummary,
  noticeTone,
  pauseContext,
  resumeSeconds,
  targetReadoutW
} from "./Workout";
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
  dto.elapsedMs = 761_000;
  if (dto.live !== null) {
    dto.live = {
      ...dto.live,
      freeRide: true,
      targetZone: null,
      overview: [],
      progressPermille: 0,
      resistanceLevel: 42
    };
  }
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

function pauseValue(screen: ScreenWorkout): string {
  return screen.querySelector(".sb-screen-workout__paused-value")?.textContent ?? "";
}

function pauseLine(screen: ScreenWorkout): string {
  return screen.querySelector(".sb-screen-workout__paused-context")?.textContent ?? "";
}

function leadInSegments(screen: ScreenWorkout): string[] {
  return [...screen.querySelectorAll(".sb-screen-workout__lead-in-segment")].map(
    (segment) => segment.getAttribute("data-lit") ?? ""
  );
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
    expect(gauge.toleranceW).toBeCloseTo(10.15, 6);
    expect(gauge.greyed).toBe(false);

    // The zone progress bar is fed from live.overview and live.progressPermille.
    const bar = screen.querySelector("sb-zone-progress-bar") as ZoneProgressBar;
    expect(bar.progressPermille).toBe(750);
    expect(bar.freeRide).toBe(false);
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

    // The core reports the switch (enforcing false) — no reset of the state.
    screen.dto = { ...fixtureDto(), enforcing: false };
    await flush();
    expect(screen.controlMode).toBe("sim");
    expect(mode.mode).toBe("sim");

    // The core switches back to ERG: the override clears and follows the core.
    screen.dto = fixtureDto();
    await flush();
    expect(screen.controlMode).toBe("erg");
    expect(mode.mode).toBe("erg");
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
    expect(scale.querySelector(".sb-scale-stepper__label")?.textContent).toBe(
      t("components.scaleStepper.label")
    );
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
    // The bar is anchored at the bottom edge of the screen.
    expect(screen.lastElementChild?.className).toBe("sb-screen-workout__scrim");
  });

  it("emits next and pause from the action bar", async () => {
    const screen = await renderDto(fixtureDto());
    const events = listen(screen);

    click(screen.querySelector(".sb-bottom-bar-two-action__slot-secondary"));
    click(screen.querySelector(".sb-bottom-bar-two-action__slot-primary"));
    expect(events).toEqual([{ name: WORKOUT_ACTIONS.next }, { name: WORKOUT_ACTIONS.pause }]);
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

    expect(card.querySelector(".sb-screen-workout__paused-caption")?.textContent).toBe("ELAPSED");
    expect(pauseValue(screen)).toBe("37:30");
    expect(pauseLine(screen)).toBe("10 min at 90 % · interval 6 of 7");

    const secondary = card.querySelector("sb-button-secondary");
    const primary = card.querySelector<HTMLElement>("sb-button-primary");
    expect(secondary?.textContent).toBe("End workout");
    expect(primary?.textContent).toBe("Continue");
    expect(primary?.hidden).toBe(false);
    expect(card.hasSecondary).toBe(true);
    // The paused card carries no countdown track: the lead-in is not running.
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__lead-in")?.hidden).toBe(true);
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

  it("emits end in one action, no confirmation, and lands on the summary", async () => {
    const screen = await renderDto(pausedDto());
    const own = listenOwn(screen);

    click(screen.querySelector("sb-dialog-form sb-button-secondary"));
    await flush();

    expect(own).toEqual([{ name: WORKOUT_ACTIONS.end, route: "summary" }]);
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

describe("04 Workout screen — the DSN-14 resuming state (LIVE-12)", () => {
  it("draws the lead-in countdown with one disabled slot and no cancel control", async () => {
    const screen = await renderDto(resumingDto(3000));

    expect(scrim(screen).hidden).toBe(false);
    const card = dialog(screen);
    expect(card.querySelector(".sb-dialog-form__title")?.textContent).toBe("Paused");
    expect(pauseValue(screen)).toBe("37:30");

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
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__lead-in")?.hidden).toBe(false);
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

  it("keeps the elapsed figure frozen for the whole lead-in while the countdown runs", async () => {
    const screen = await renderDto(resumingDto(5000));
    expect(pauseValue(screen)).toBe("37:30");
    expect(dialog(screen).querySelector("sb-button-primary")?.textContent).toBe("Resuming in 5");
    expect(leadInSegments(screen)).toEqual(["true", "true", "true", "true", "true"]);

    for (const [remaining, seconds] of [
      [4000, 4],
      [2000, 2],
      [100, 1]
    ] as const) {
      screen.dto = resumingDto(remaining);
      await flush();
      expect(pauseValue(screen)).toBe("37:30");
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
    expect(screen.querySelector<HTMLElement>(".sb-screen-workout__lead-in")?.hidden).toBe(true);
  });
});

describe("04 Workout screen — the WKT-26 free-ride variant", () => {
  it("drops the zone bar, the control band and the target readout", async () => {
    const screen = await renderDto(freeRideDto());

    expect(screen.querySelector("sb-zone-progress-bar")).toBeNull();
    expect(screen.querySelector("sb-scale-stepper")).toBeNull();
    expect(screen.querySelector(".sb-screen-workout__band")).toBeNull();
    expect(screen.querySelector(".sb-screen-workout__target")).toBeNull();
    expect(screen.querySelector("sb-overview-strip")).toBeNull();
    // No plan zones anywhere in the live tree (the greyed gauge draws no
    // zone colours and no element carries a data-zone segment).
    expect(screen.querySelector("[data-zone]")).toBeNull();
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
    expect(timeValue(screen, "workoutLeft")).toBe("42");
    expect(row(screen, "workoutLeft").querySelector(".sb-screen-workout__unit")?.textContent).toBe(
      "%"
    );
    // The three metric rows keep their place.
    expect(currentValue(screen, "power")).toBe("218");
    expect(currentValue(screen, "heartRate")).toBe("142");
    expect(currentValue(screen, "cadence")).toBe("87");
  });

  it("renders N.A. for a missing resistance and names the ride in the header", async () => {
    const dto = freeRideDto();
    if (dto.live !== null) dto.live = { ...dto.live, resistanceLevel: null };
    const screen = await renderDto(dto);

    expect(timeValue(screen, "workoutLeft")).toBe(t("common.notAvailable"));
    expect(row(screen, "workoutLeft").querySelector<HTMLElement>(".sb-screen-workout__unit")?.hidden).toBe(
      true
    );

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

  it("restores the plan blocks when the poll leaves the free ride", async () => {
    const screen = await renderDto(freeRideDto());
    expect(screen.querySelector("sb-zone-progress-bar")).toBeNull();

    screen.dto = fixtureDto();
    await flush();
    expect(screen.querySelector("sb-zone-progress-bar")).not.toBeNull();
    expect(screen.querySelector("sb-scale-stepper")).not.toBeNull();
    expect(screen.querySelector<HTMLElement>("sb-segmented-control")?.getAttribute("data-mode")).toBe(
      "erg"
    );
  });
});

describe("04 Workout screen — gauge inputs and variants", () => {
  it("prefers a tolerance figure on the live DTO when the read contract carries one", async () => {
    const screen = await renderDto(withLive({ toleranceW: 12 }));
    const gauge = screen.querySelector("sb-gauge") as Gauge;
    expect(gauge.toleranceW).toBe(12);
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

    // The only SVGs on the screen are the gauge instrument and its notice badge.
    const svgs = [...screen.querySelectorAll("svg")];
    expect(svgs.length).toBeGreaterThan(0);
    expect(svgs.every((svg) => svg.closest("sb-gauge") !== null || svg.closest("sb-notice-badge") !== null)).toBe(true);
  });
});

describe("04 Workout screen — helpers", () => {
  it("computes the ERG-02 tolerance stand-in only for a positive target", () => {
    expect(gaugeToleranceW(203)).toBeCloseTo(10.15, 6);
    expect(gaugeToleranceW(100)).toBe(10);
    expect(gaugeToleranceW(400)).toBe(20);
    expect(gaugeToleranceW(0)).toBeNull();
    expect(gaugeToleranceW(null)).toBeNull();
    expect(gaugeToleranceW(Number.NaN)).toBeNull();
  });

  it("reads a tolerance figure on the live DTO at runtime and rejects any other value", () => {
    const dto = fixtureDto();
    expect(liveToleranceW(dto.live)).toBeNull();
    expect(liveToleranceW(null)).toBeNull();
    expect(liveToleranceW({ toleranceW: 12 } as unknown as SessionStateDto["live"])).toBe(12);
    expect(liveToleranceW({ toleranceW: 0 } as unknown as SessionStateDto["live"])).toBeNull();
    expect(liveToleranceW({ toleranceW: "12" } as unknown as SessionStateDto["live"])).toBeNull();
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

  it("derives the mode from the DTO's enforcing flag", () => {
    expect(modeOf(fixtureDto())).toBe("erg");
    expect(modeOf({ ...fixtureDto(), enforcing: false })).toBe("sim");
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
    expect(pauseContext(null)).toBe("");
    // Without a block index the line still names the ride.
    expect(pauseContext({ ...fixtureDto(), blockIndex: null })).toBe("Sweet Spot 3 × 10");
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

  it("summarises the active notices: severity tone, standing first, count", () => {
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
    expect(
      noticeSummary([
        notice({ id: "a", severity: "danger", state: "raised" }),
        notice({ id: "b", severity: "info", state: "raised", standing: true })
      ])
    ).toEqual({ tone: "info", count: 2 });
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
