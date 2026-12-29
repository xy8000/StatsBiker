// <sb-screen-workout> plan-clock helper tests (ISSUE-332, LIVE-10, WKT-12).

import { afterEach, describe, expect, it, vi } from "vitest";
import { planSegments } from "../../ride/RideGraph";
import {
  blockDurationMs,
  blockProgressPermille,
  planTotalMs,
  workoutClock
} from "./clock";
import * as Workout from "../Workout";
import {
  fixtureDto,
  freeRideDto
} from "../../../tests/workout-test-support";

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
});

describe("04 Workout screen — helpers", () => {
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
});

afterEach(() => {
  Workout.unmount();
  document.body.replaceChildren();
  vi.useRealTimers();
});
