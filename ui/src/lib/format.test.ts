// format.ts unit tests (UI-03): display formatting only, locale-independent
// digits and separators (PLT-19, NFR-57), null -> N.A. from the catalogue.

import { describe, expect, it } from "vitest";
import { formatDeltaWatts, formatDuration, formatKj, formatPercent, formatWatts } from "./format";

describe("formatDuration", () => {
  it("formats mm:ss below one hour", () => {
    expect(formatDuration(0)).toBe("00:00");
    expect(formatDuration(1000)).toBe("00:01");
    expect(formatDuration(59_000)).toBe("00:59");
    expect(formatDuration(60_000)).toBe("01:00");
    expect(formatDuration(741_000)).toBe("12:21");
    expect(formatDuration(3599_000)).toBe("59:59");
  });

  it("floors milliseconds to whole seconds", () => {
    expect(formatDuration(1999)).toBe("00:01");
    expect(formatDuration(999)).toBe("00:00");
  });

  it("formats h:mm:ss from one hour on", () => {
    expect(formatDuration(3_600_000)).toBe("1:00:00");
    expect(formatDuration(3_846_000)).toBe("1:04:06");
    expect(formatDuration(4_440_000)).toBe("1:14:00");
    expect(formatDuration(36_000_000)).toBe("10:00:00");
  });

  it("renders 00:00 for zero, negative and non-finite input", () => {
    expect(formatDuration(-5_000)).toBe("00:00");
    expect(formatDuration(Number.NaN)).toBe("00:00");
    expect(formatDuration(Number.POSITIVE_INFINITY)).toBe("00:00");
  });
});

describe("formatWatts", () => {
  it("rounds to whole watts with the unit", () => {
    expect(formatWatts(0)).toBe("0 W");
    expect(formatWatts(218.4)).toBe("218 W");
    expect(formatWatts(218.5)).toBe("219 W");
  });

  it("keeps plain digits, no locale grouping", () => {
    expect(formatWatts(1234)).toBe("1234 W");
  });

  it("renders N.A. for a missing value", () => {
    expect(formatWatts(null)).toBe("N.A.");
    expect(formatWatts(undefined)).toBe("N.A.");
    expect(formatWatts(Number.NaN)).toBe("N.A.");
    expect(formatWatts(Number.POSITIVE_INFINITY)).toBe("N.A.");
  });
});

describe("formatKj", () => {
  it("formats whole kilojoules", () => {
    expect(formatKj(512)).toBe("512 kJ");
    expect(formatKj(512.4)).toBe("512 kJ");
    expect(formatKj(0)).toBe("0 kJ");
  });

  it("renders N.A. for a missing value", () => {
    expect(formatKj(null)).toBe("N.A.");
    expect(formatKj(Number.NaN)).toBe("N.A.");
  });
});

describe("formatDeltaWatts", () => {
  it("signs a difference in whole watts", () => {
    expect(formatDeltaWatts(15)).toBe("+15 W");
    expect(formatDeltaWatts(0)).toBe("+0 W");
    expect(formatDeltaWatts(-113)).toBe("−113 W");
    expect(formatDeltaWatts(14.6)).toBe("+15 W");
    expect(formatDeltaWatts(-187.4)).toBe("−187 W");
  });

  it("renders N.A. for a missing value", () => {
    expect(formatDeltaWatts(null)).toBe("N.A.");
    expect(formatDeltaWatts(undefined)).toBe("N.A.");
    expect(formatDeltaWatts(Number.NaN)).toBe("N.A.");
  });
});

describe("formatPercent", () => {
  it("formats whole percent with the style guide's space", () => {
    expect(formatPercent(100)).toBe("100 %");
    expect(formatPercent(50)).toBe("50 %");
    expect(formatPercent(87.6)).toBe("88 %");
  });

  it("renders N.A. for a missing value", () => {
    expect(formatPercent(null)).toBe("N.A.");
    expect(formatPercent(Number.NaN)).toBe("N.A.");
  });
});
