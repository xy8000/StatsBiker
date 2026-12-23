import { describe, expect, it } from "vitest";
import { RIDE_TRACE_FILL_GAP_MS, fillRideGaps } from "../src/ride/traceAlign";

describe("fillRideGaps", () => {
  it("bridges a short hole linearly, keeps a longer gap and the outer span null", () => {
    const xs = [0, 1_000, 2_000, 3_000, 4_000, 5_000, 10_000, 11_000, 12_000];
    const values = [null, 120, null, 140, null, 160, null, null, 170];
    expect(fillRideGaps(xs, values)).toEqual([
      null,
      120,
      130,
      140,
      150,
      160,
      null,
      null,
      170
    ]);
  });

  it("bridges exactly the 2 s boundary and honours a custom gap", () => {
    expect(RIDE_TRACE_FILL_GAP_MS).toBe(2_000);
    expect(fillRideGaps([0, 1_000, 2_000], [null, 100, 200])).toEqual([null, 100, 200]);
    // Gap 0 → 2 s with the own sample at 2 s: the 1 s point is interpolated.
    expect(fillRideGaps([0, 1_000, 2_000], [100, null, 200])).toEqual([100, 150, 200]);
    // A custom 500 ms window leaves the 1 s / 2 s hole open.
    expect(fillRideGaps([0, 1_000, 2_000], [100, null, 200], 500)).toEqual([100, null, 200]);
  });

  it("sorts an unsorted grid, skips duplicate x, and ignores non-finite entries", () => {
    expect(fillRideGaps([2_000, 0, 1_000, 2_000], [300, 100, null, 400])).toEqual([
      300,
      100,
      200,
      400
    ]);
    expect(
      fillRideGaps([0, Number.NaN, 1_000, 2_000], [100, 999, null, Number.POSITIVE_INFINITY])
    ).toEqual([100, 999, null, null]);
    expect(fillRideGaps([], [])).toEqual([]);
    expect(fillRideGaps([0, 1_000], [undefined, null])).toEqual([null, null]);
  });
});
