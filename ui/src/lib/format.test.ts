// format.ts unit tests (UI-03): display formatting only, locale-independent
// digits and separators (PLT-19, NFR-57), null -> N.A. from the catalogue.

import { describe, expect, it } from "vitest";
import {
  formatAge,
  formatCadence,
  formatClockTime,
  formatClockTimeMillis,
  formatClockTimeSeconds,
  formatDeltaWatts,
  formatDuration,
  formatHeartRate,
  formatKj,
  formatMetricValue,
  formatPercent,
  formatRampPercent,
  formatRampWatts,
  formatSharePercent,
  formatWatts,
  formatZoneLabel
} from "./format";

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

describe("formatCadence (UI-15)", () => {
  it("rounds to whole rpm with the unit", () => {
    expect(formatCadence(87)).toBe("87 rpm");
    expect(formatCadence(86.5)).toBe("87 rpm");
    expect(formatCadence(0)).toBe("0 rpm");
  });

  it("renders N.A. for a missing value", () => {
    expect(formatCadence(null)).toBe("N.A.");
    expect(formatCadence(undefined)).toBe("N.A.");
    expect(formatCadence(Number.NaN)).toBe("N.A.");
  });
});

describe("formatHeartRate (UI-15)", () => {
  it("rounds to whole bpm with the unit", () => {
    expect(formatHeartRate(142)).toBe("142 bpm");
    expect(formatHeartRate(141.6)).toBe("142 bpm");
    expect(formatHeartRate(0)).toBe("0 bpm");
  });

  it("renders N.A. for a missing value", () => {
    expect(formatHeartRate(null)).toBe("N.A.");
    expect(formatHeartRate(Number.NaN)).toBe("N.A.");
  });
});

describe("formatSharePercent (UI-15)", () => {
  it("turns a per-mille share into whole percent with the style guide's space", () => {
    expect(formatSharePercent(1000)).toBe("100 %");
    expect(formatSharePercent(120)).toBe("12 %");
    expect(formatSharePercent(540)).toBe("54 %");
    expect(formatSharePercent(0)).toBe("0 %");
  });

  it("rounds to whole percent, so a tiny share reads 0 %", () => {
    expect(formatSharePercent(3)).toBe("0 %");
    expect(formatSharePercent(16)).toBe("2 %");
    expect(formatSharePercent(455)).toBe("46 %");
  });

  it("renders N.A. for a missing share", () => {
    expect(formatSharePercent(null)).toBe("N.A.");
    expect(formatSharePercent(undefined)).toBe("N.A.");
    expect(formatSharePercent(Number.NaN)).toBe("N.A.");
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

describe("formatMetricValue (UI-12)", () => {
  it("prints a bare whole number without its unit", () => {
    expect(formatMetricValue(218)).toBe("218");
    expect(formatMetricValue(86.5)).toBe("87");
    expect(formatMetricValue(0)).toBe("0");
  });

  it("renders N.A. for a missing value, never 0", () => {
    expect(formatMetricValue(null)).toBe("N.A.");
    expect(formatMetricValue(undefined)).toBe("N.A.");
    expect(formatMetricValue(Number.NaN)).toBe("N.A.");
  });
});

describe("formatAge (LIVE-06)", () => {
  it("prints whole seconds under a minute, as the master reads `18 s`", () => {
    expect(formatAge(18_000)).toBe("18 s");
    expect(formatAge(18_900)).toBe("18 s");
    expect(formatAge(5_000)).toBe("5 s");
    expect(formatAge(0)).toBe("0 s");
  });

  it("switches to mm:ss min from one minute on", () => {
    expect(formatAge(60_000)).toBe("1:00 min");
    expect(formatAge(65_000)).toBe("1:05 min");
    expect(formatAge(125_000)).toBe("2:05 min");
  });

  it("renders 0 s for negative and non-finite input", () => {
    expect(formatAge(-1_000)).toBe("0 s");
    expect(formatAge(Number.NaN)).toBe("0 s");
    expect(formatAge(null)).toBe("0 s");
  });
});

describe("formatZoneLabel (ANA-11)", () => {
  it("uppercases the seven zone words", () => {
    expect(formatZoneLabel("z3")).toBe("Z3");
    expect(formatZoneLabel("Z1")).toBe("Z1");
    expect(formatZoneLabel("z7")).toBe("Z7");
  });

  it("keeps an unknown word and renders an empty word as empty", () => {
    expect(formatZoneLabel("z9")).toBe("z9");
    expect(formatZoneLabel(null)).toBe("");
    expect(formatZoneLabel("  ")).toBe("");
  });
});

describe("formatClockTime (UI-37)", () => {
  it("prints a 24-hour local HH:MM clock time with leading zeros", () => {
    const morning = new Date(2026, 11, 23, 9, 5, 0).getTime();
    expect(formatClockTime(morning)).toBe("09:05");
    const evening = new Date(2026, 11, 23, 15, 10, 0).getTime();
    expect(formatClockTime(evening)).toBe("15:10");
    const midnight = new Date(2026, 11, 23, 0, 0, 0).getTime();
    expect(formatClockTime(midnight)).toBe("00:00");
  });

  it("renders the empty string for a missing or malformed instant", () => {
    expect(formatClockTime(null)).toBe("");
    expect(formatClockTime(undefined)).toBe("");
    expect(formatClockTime(Number.NaN)).toBe("");
  });
});

describe("formatClockTimeSeconds / formatClockTimeMillis (CLU-23)", () => {
  it("prints a 24-hour local HH:MM:SS clock time with leading zeros", () => {
    const morning = new Date(2026, 11, 23, 9, 5, 7).getTime();
    expect(formatClockTimeSeconds(morning)).toBe("09:05:07");
    const midnight = new Date(2026, 11, 23, 0, 0, 0).getTime();
    expect(formatClockTimeSeconds(midnight)).toBe("00:00:00");
  });

  it("prints the HLC millisecond precision as HH:MM:SS.mmm", () => {
    const moment = new Date(2026, 11, 23, 10, 42, 7, 318).getTime();
    expect(formatClockTimeMillis(moment)).toBe("10:42:07.318");
    const whole = new Date(2026, 11, 23, 10, 42, 7, 5).getTime();
    expect(formatClockTimeMillis(whole)).toBe("10:42:07.005");
  });

  it("renders the empty string for a missing or malformed instant", () => {
    expect(formatClockTimeSeconds(null)).toBe("");
    expect(formatClockTimeSeconds(Number.NaN)).toBe("");
    expect(formatClockTimeMillis(null)).toBe("");
    expect(formatClockTimeMillis(Number.NaN)).toBe("");
  });
});

describe("formatRampPercent / formatRampWatts (ISSUE-324)", () => {
  it("prints a ramp's percent span from its per-mille endpoints without whole-percent rounding", () => {
    // 55 → 70 %: the old formatPercent(62.5) read `63 %`; the range must
    // keep both declared endpoints.
    expect(formatRampPercent(550, 700)).toBe("55–70 %");
    expect(formatRampPercent(600, 720)).toBe("60–72 %");
    // An absolute ramp's converted heights keep their decimal: 548 ‰ = 54.8 %.
    expect(formatRampPercent(548, 700)).toBe("54.8–70 %");
    // Descending ramps keep their direction.
    expect(formatRampPercent(700, 550)).toBe("70–55 %");
    expect(formatRampPercent(null, 700)).toBe("N.A.");
    expect(formatRampPercent(550, Number.NaN)).toBe("N.A.");
  });

  it("prints a ramp's resolved watt endpoints as a directed range with one unit", () => {
    expect(formatRampWatts(124, 158)).toBe("124 → 158 W");
    expect(formatRampWatts(158, 124)).toBe("158 → 124 W");
    expect(formatRampWatts(100, 100)).toBe("100 → 100 W");
    expect(formatRampWatts(null, 158)).toBe("N.A.");
    expect(formatRampWatts(124, undefined)).toBe("N.A.");
  });
});
