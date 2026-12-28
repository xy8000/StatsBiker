// The defensive arms of the screens' pure DTO helpers (issue 507 PR).
//
// The boot deadline replaced the three silent early returns in `app.ts` and
// dropped `#fail`'s own stale-token guard, which cost two covered branches;
// these malformed/partial DTO cases cover the existing fallback arms of the
// pure formatting helpers instead of relaxing a threshold.

import { describe, expect, it } from "vitest";

import { t } from "./copy/strings";
import type {
  DeviceReadingsDto,
  DeviceRowDto,
  DiagnosticsReportDto,
  HistoryDto,
  HistoryRideDto
} from "./ipc";
import {
  deviceIsLive,
  ergRegulatesOnDeviceId,
  liveCellState,
  liveUnitText,
  liveValueText,
  metricReadingOf,
  readingRowOf,
  secondaryPowerText,
  targetModeText,
  targetUnitText,
  valueEntryOf,
  valueTileState,
  valueTypeLabel
} from "./screens/Devices";
import {
  errorReportKindLabel,
  errorReportMessage,
  errorReportTimeText,
  errorReportsExportName,
  errorReportsWrittenText
} from "./screens/ErrorReports";
import {
  formatHistoryMergedMarker,
  formatHistoryMonth,
  formatHistorySheetLine,
  formatHistorySubtitle,
  formatHistoryWideDate,
  formatHistoryWhen,
  historySyncWord
} from "./screens/History";

const readings = (over: Record<string, unknown>): DeviceReadingsDto =>
  ({ devices: [], values: [], ergRegulatesOn: null, ...over }) as unknown as DeviceReadingsDto;

describe("Devices helpers tolerate a partial DTO", () => {
  it("prints an unknown value type as its own word and an unknown metric without a unit", () => {
    expect(valueTypeLabel("bogus")).toBe("bogus");
    expect(liveUnitText("bogus")).toBe("");
    expect(liveValueText("bogus", 205)).toBe("205");
    expect(liveValueText("power", null)).toBe(t("screens.devices.live.absent"));
    expect(targetUnitText(null)).toBe("");
    expect(targetModeText(null)).toBe("");
    expect(deviceIsLive("offline")).toBe(false);
  });

  it("answers null for a missing row, metric or value entry", () => {
    expect(readingRowOf(null, "dev-1")).toBeNull();
    expect(readingRowOf(readings({ devices: null }), "dev-1")).toBeNull();
    expect(metricReadingOf(null, "dev-1", "power")).toBeNull();
    expect(metricReadingOf(readings({ devices: [{ deviceId: "dev-1", readings: [] }] }), "dev-1", "power")).toBeNull();
    expect(valueEntryOf(null, "power")).toBeNull();
    expect(valueEntryOf(readings({ values: "none" }), "power")).toBeNull();
    expect(valueEntryOf(readings({}), "power")).toBeNull();
  });

  it("reads the cell and tile states without a sample", () => {
    expect(liveCellState(null, "dev-1", "offline")).toBe("offline");
    expect(liveCellState(readings({}), "dev-1", "ready")).toBe("absent");
    expect(
      liveCellState(
        readings({ devices: [{ deviceId: "dev-1", readings: [{ metric: "power", value: null, stale: true }] }] }),
        "dev-1",
        "ready"
      )
    ).toBe("stale");
    expect(
      liveCellState(
        readings({ devices: [{ deviceId: "dev-1", readings: [{ metric: "power", value: null, stale: false }] }] }),
        "dev-1",
        "ready"
      )
    ).toBe("absent");
    expect(valueTileState(null)).toBe("absent");
    expect(valueTileState({ valueType: "power", value: null, stale: false } as never)).toBe("absent");
    expect(valueTileState({ valueType: "power", value: 205, stale: true } as never)).toBe("stale");
  });

  it("reads the ERG control device id and the secondary power line", () => {
    expect(ergRegulatesOnDeviceId(null)).toBeNull();
    expect(ergRegulatesOnDeviceId(readings({ ergRegulatesOn: null }))).toBeNull();
    expect(ergRegulatesOnDeviceId(readings({ ergRegulatesOn: ":power" }))).toBeNull();
    expect(ergRegulatesOnDeviceId(readings({ ergRegulatesOn: "dev-1:power" }))).toBe("dev-1");
    expect(secondaryPowerText(null, [])).toBe("");
    const control = readings({ ergRegulatesOn: "dev-1:power" });
    expect(secondaryPowerText(control, [])).toBe("");
    const fresh = { valueType: "power", value: 205, stale: false, deviceId: "dev-2" };
    expect(secondaryPowerText(readings({ ergRegulatesOn: "dev-1:power", values: [{ ...fresh, stale: true }] }), [])).toBe("");
    expect(secondaryPowerText(readings({ ergRegulatesOn: "dev-1:power", values: [{ ...fresh, value: null }] }), [])).toBe("");
    expect(secondaryPowerText(readings({ ergRegulatesOn: "dev-1:power", values: [{ ...fresh, deviceId: "dev-1" }] }), [])).toBe("");
    expect(secondaryPowerText(readings({ ergRegulatesOn: "dev-1:power", values: [fresh] }), [])).toBe("");
    const both = readings({
      ergRegulatesOn: "dev-1:power",
      values: [fresh],
      devices: [{ deviceId: "dev-1", readings: [{ metric: "power", value: 210, stale: false }] }]
    });
    expect(secondaryPowerText(both, [])).toBe("");
    expect(
      secondaryPowerText(both, [{ line: { id: "dev-1", name: "Kickr" } } as unknown as DeviceRowDto])
    ).toContain("Kickr");
  });
});

describe("History helpers tolerate a partial ride or DTO", () => {
  it("prints no marker, no date and the fallback words for missing fields", () => {
    expect(formatHistoryMergedMarker({ rideId: "r1", mergedFrom: undefined } as unknown as HistoryRideDto)).toBe("");
    expect(formatHistoryWideDate(Number.NaN)).toBe("");
    expect(formatHistoryWhen(Number.NaN)).toBe("");
    expect(formatHistoryMonth(Number.NaN)).toBe("");
    expect(historySyncWord("weird")).toBe("weird");
    expect(
      formatHistorySheetLine({
        startedAtEpochMs: Number.NaN,
        durationMs: 1000,
        workoutName: null
      } as unknown as HistoryRideDto)
    ).toContain(t("screens.history.noWorkout"));
    expect(
      formatHistorySubtitle({ matchedCount: Number.NaN, rides: undefined } as unknown as HistoryDto)
    ).toBe(`0 ${t("screens.history.wide.rideOther")}`);
    expect(
      formatHistorySubtitle({ matchedCount: 1, rides: "none" } as unknown as HistoryDto)
    ).toBe(`1 ${t("screens.history.wide.rideOne")}`);
  });
});

describe("ErrorReports helpers tolerate a partial report", () => {
  it("reads the message, the kind and the time from whatever the report carries", () => {
    expect(errorReportMessage(42 as unknown as string)).toBe("");
    expect(errorReportMessage("kind: launch")).toBe("kind: launch");
    expect(errorReportMessage("kind: launch\n\nfirst line")).toBe("first line");
    expect(errorReportTimeText(Number.NaN)).toBe(t("screens.errorReports.unknownTime"));
    expect(errorReportKindLabel("weird")).toBe(t("screens.errorReports.kind.report"));
    expect(errorReportsExportName(null, new Date(2026, 11, 26, 12, 32, 5))).toBe(
      "statsbiker-error-reports-20261226-123205.txt"
    );
    expect(
      errorReportsWrittenText({
        fileName: "f.txt",
        byteCount: 12,
        place: ""
      } as unknown as DiagnosticsReportDto).endsWith("12 B")
    ).toBe(true);
  });
});
