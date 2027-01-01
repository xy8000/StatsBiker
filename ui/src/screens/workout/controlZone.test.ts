// <sb-screen-workout> control-zone tests (UI-13, WKT-26, WKT-29): the scale
// stepper, the free-ride and gear steppers, the target readout and the bar.

import { afterEach, describe, expect, it, vi } from "vitest";
import { SegmentedControl } from "../../components/SegmentedControl";
import { Stepper } from "../../components/Stepper";
import { t } from "../../copy/strings";
import type { SessionStateDto } from "../../ipc";
import { Gauge } from "../../ride/Gauge";
import { RideHeader } from "../../ride/RideHeader";
import {
  WORKOUT_ACTIONS,
  nextAvailable
} from "../Workout";
import { isLastBlock } from "./clock";
import {
  GEAR_MAX,
  GEAR_MIN,
  GEAR_STEP
} from "./readouts";
import * as Workout from "../Workout";
import {
  flush,
  fixtureDto,
  freeRideDto,
  ergToleranceW,
  freeRideErgDto,
  freeRideSimReferenceDto,
  notice,
  renderDto,
  row,
  currentValue,
  timeValue,
  rowLabel,
  click,
  listen,
  listenOwn,
  scaleStepper,
  actionBar,
  pauseLine,
  withNotices,
  standingRowOf,
  renderWideScreen
} from "../../../tests/workout-test-support";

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
    expect(bar.querySelectorAll(".sb-bottom-bar__slot:not([hidden])")).toHaveLength(1);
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
      "div",
      "div"
    ]);
    const barEnd = footer?.querySelector(".sb-screen-workout__wide-bar-end");
    expect([...(barEnd?.children ?? [])].map((child) => child.tagName.toLowerCase())).toEqual([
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
      "div",
      "div"
    ]);
    expect(
      [...(footer?.querySelector(".sb-screen-workout__wide-bar-end")?.children ?? [])].map((child) =>
        child.tagName.toLowerCase()
      )
    ).toEqual(["sb-segmented-control"]);
    expect(footer?.querySelector("sb-stepper")).toBeNull();
    expect(footer?.querySelector("sb-scale-stepper")).toBeNull();
    const target = screen.querySelector(".sb-screen-workout__wide-target");
    expect(target?.querySelector(".sb-stat-target__label")?.textContent).toBe(
      "TARGET · Z3 · NOT ENFORCED"
    );
  });
});

afterEach(() => {
  Workout.unmount();
  document.body.replaceChildren();
  vi.useRealTimers();
});
