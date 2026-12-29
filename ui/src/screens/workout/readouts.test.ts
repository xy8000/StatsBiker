// <sb-screen-workout> readout helper tests (ADR-0006, ISSUE-324, LIVE-06):
// the labels, figures and hints derived from the DTO.

import { afterEach, describe, expect, it, vi } from "vitest";
import rampFixture from "../../../tests/fixtures/session-state-ramp.json";
import { t } from "../../copy/strings";
import type { OverviewBlockDto, SessionStateDto } from "../../ipc";
import {
  LEAD_IN_SEGMENTS,
  leadInLit
} from "../../lib/leadInCountdown";
import { Gauge } from "../../ride/Gauge";
import {
  GEAR_MAX,
  GEAR_MIN,
  GEAR_STEP,
  freeRideElapsedText,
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
  rampEndpoints,
  resumeSeconds,
  targetReadoutW,
  wideBaseName,
  wideBlockSub,
  wideTargetLabel
} from "./readouts";
import * as Workout from "../Workout";
import {
  fixtureDto,
  freeRideDto,
  freeRideErgDto,
  renderDto,
  renderWideScreen,
  wideGraph
} from "../../../tests/workout-test-support";

describe("04 Workout screen — helpers", () => {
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
});

describe("04 Workout screen — helpers", () => {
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

afterEach(() => {
  Workout.unmount();
  document.body.replaceChildren();
  vi.useRealTimers();
});

describe("04 Workout screen — ramp, elapsed and base-name fallbacks", () => {
  const block: OverviewBlockDto = {
    label: "Warm-up",
    kind: "warmup",
    durationS: 600,
    zone: "z2",
    heightPermille: 625,
    fromPermille: 550,
    toPermille: 700,
    targetW: 140,
    fromW: 124,
    toW: 158
  };

  it("reads a ramp only from two finite per-mille endpoints that differ", () => {
    expect(rampEndpoints(block)).toEqual({
      fromPermille: 550,
      toPermille: 700,
      fromW: 124,
      toW: 158
    });
    expect(rampEndpoints(undefined)).toBeNull();
    expect(rampEndpoints({ ...block, fromPermille: Number.NaN })).toBeNull();
    expect(rampEndpoints({ ...block, toPermille: Number.NaN })).toBeNull();
    expect(rampEndpoints({ ...block, fromPermille: 700 })).toBeNull();
  });

  it("falls back to the block target when an endpoint watt is not finite", () => {
    expect(rampEndpoints({ ...block, fromW: Number.NaN })).toEqual({
      fromPermille: 550,
      toPermille: 700,
      fromW: 140,
      toW: 158
    });
    expect(rampEndpoints({ ...block, toW: Number.NaN })).toEqual({
      fromPermille: 550,
      toPermille: 700,
      fromW: 124,
      toW: 140
    });
  });

  it("reads the free ride's elapsed row as the not-available word without a time", () => {
    const dto = fixtureDto();
    expect(freeRideElapsedText(null)).toBe(t("common.notAvailable"));
    expect(
      freeRideElapsedText({ ...dto, elapsedMs: undefined } as unknown as SessionStateDto)
    ).toBe(t("common.notAvailable"));
    expect(freeRideElapsedText({ ...dto, elapsedMs: Number.NaN })).toBe(
      t("common.notAvailable")
    );
    expect(freeRideElapsedText(dto)).not.toBe(t("common.notAvailable"));
  });

  it("names the wide topbar after the block or the free ride word without a ride name", () => {
    const dto = fixtureDto();
    const unnamed = { ...dto, name: "" };
    expect(wideBaseName(unnamed, false)).toBe(headerBlockName(unnamed));
    expect(wideBaseName({ ...dto, name: "  Sweet spot  " }, false)).toBe("Sweet spot");
    expect(wideBaseName(null, true)).toBe(t("screens.workout.freeRide"));
    expect(wideBaseName(null, false)).toBe("");
  });
});
