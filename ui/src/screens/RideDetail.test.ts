// <sb-screen-ride-detail> DOM tests (UI-27): L11 Ride details — the detail
// read (`ride_detail`), the whole-ride graph configured with exactly two
// axes/scales and the hover cursor enabled (no cadence series), the facts /
// devices / snapshot / rule lines rendering every DTO value with `N.A.` and
// `HR max not set` on null, the five-band HR-zone time block (neutral rows,
// empty state without max HR), the sources line of a merged ride, `Export`
// and `Delete…` with the explicit destructive confirmation and its
// `delete_ride` call, and the error / retry / lifecycle path.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import rideDetailFixture from "../../tests/fixtures/ride-detail.json";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport, type SummaryDto, type Transport } from "../ipc";
import { setPlotDriver, type PlotData, type PlotOptions } from "../ride/uplot";
import {
  RIDE_DETAIL_ACTIONS,
  ScreenRideDetail,
  formatRideDetailDevices,
  formatRideDetailFacts,
  formatRideDetailMeta,
  formatRideDetailSnapshot,
  formatRideDetailSources,
  hrZoneBandLabel,
  hrZoneBpmRange,
  hrZoneTime,
  maxHrSourceWord,
  rideDetailSyncWord
} from "./RideDetail";
import * as RideDetail from "./RideDetail";
import type { ScreenContext } from "./screen";

const flush = async (turns = 30): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function fixtureDto(): SummaryDto {
  return structuredClone(rideDetailFixture) as unknown as SummaryDto;
}

function withDto(overrides: Partial<SummaryDto>): SummaryDto {
  return { ...fixtureDto(), ...overrides };
}

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

interface CapturedPlot {
  readonly target: HTMLElement;
  readonly options: PlotOptions;
  readonly data: PlotData;
}

let plots: CapturedPlot[] = [];

beforeEach(() => {
  plots = [];
  setPlotDriver({
    create(target, options, data) {
      plots.push({ target, options, data });
      return { setData: vi.fn(), setSize: vi.fn(), destroy: vi.fn() };
    }
  });
});

afterEach(() => {
  setPlotDriver(null);
  setTransport(null);
  RideDetail.unmount();
  document.body.replaceChildren();
});

interface Mounted {
  root: HTMLElement;
  screen: ScreenRideDetail;
  own: Array<Record<string, unknown>>;
  calls: Array<{ command: string; args: Record<string, unknown> | undefined }>;
}

function mountScreen(
  options: { wide?: boolean; rideId?: string; mergedFrom?: readonly string[] } = {}
): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const calls: Mounted["calls"] = [];
  const inner = createFixtureTransport("default");
  const transport: Transport = (command, args) => {
    calls.push({ command, args });
    return inner(command, args);
  };
  setTransport(transport);
  const ctx: ScreenContext = {
    route: "detail",
    navigate: vi.fn(),
    wide: options.wide === true,
    ...(options.rideId === undefined ? {} : { rideId: options.rideId }),
    ...(options.mergedFrom === undefined ? {} : { mergedFrom: options.mergedFrom })
  };
  RideDetail.mount(root, ctx);
  const screen = root.querySelector("sb-screen-ride-detail") as ScreenRideDetail;
  const own: Mounted["own"] = [];
  root.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (detail === null || typeof detail !== "object") return;
    own.push({ ...detail, target: event.target });
  });
  return { root, screen, own, calls };
}

describe("RideDetail formatting helpers", () => {
  it("builds the ride meta, facts, devices, snapshot and sources lines", () => {
    const dto = fixtureDto();
    expect(formatRideDetailMeta(dto)).toBe("15 Dec 2026 · Sweet Spot 3 × 10");
    expect(formatRideDetailMeta({ ...dto, workoutName: null })).toBe("15 Dec 2026 · —");
    expect(formatRideDetailFacts(dto)).toBe(
      "50:00 · 171 W avg · 207 W max · 512 kJ · SS 20:30 · 87 rpm · 142 bpm"
    );
    expect(formatRideDetailDevices(dto)).toBe(
      "Trainer · Wahoo Kickr · Heart rate · Garmin HRM · Intervals.icu not configured"
    );
    expect(formatRideDetailDevices({ ...dto, devices: [], sync: [] })).toBe(
      "No devices recorded"
    );
    expect(formatRideDetailSnapshot(dto)).toBe(
      "Snapshot in this ride · FTP 225 W · scale 100 % (n = 0, d = 0) · effective 225 W · " +
        "HR max 185 (measured) · zones zone model Z1–Z7 v1 · " +
        "plan fnv1a64:0123456789abcdef · 2997 samples"
    );
    expect(formatRideDetailSources("r-2432", ["r-2431"])).toBe(
      "Sources · r-2432 + r-2431 · both raw logs kept, nothing resampled"
    );
    expect(formatRideDetailSources("r-2432", [])).toBe("");
  });

  it("prints N.A. for a null stat and HR max not set without a stored max HR", () => {
    const dto = withDto({
      avgPowerW: null,
      maxPowerW: null,
      workKj: null,
      avgCadenceRpm: null,
      avgHeartRateBpm: null,
      sweetSpot: null,
      maxHrBpm: null,
      maxHrSource: null,
      planChecksum: null
    });
    expect(formatRideDetailFacts(dto)).toBe(
      "50:00 · N.A. avg · N.A. max · N.A. · SS N.A. · N.A. · N.A."
    );
    expect(formatRideDetailSnapshot(dto)).toContain("HR max not set");
    expect(formatRideDetailSnapshot(dto)).not.toContain("HR max 185");
    expect(formatRideDetailSnapshot(dto)).not.toContain("plan ");
  });

  it("formats the HR bands from the DTO's own bounds and times", () => {
    const zone = fixtureDto().hrZoneTimes[0];
    if (zone === undefined) throw new Error("fixture misses hrZoneTimes");
    expect(hrZoneBandLabel(zone)).toBe("50–60 %");
    expect(hrZoneBpmRange(zone)).toBe("93–111 bpm");
    expect(hrZoneTime(zone)).toBe("02:00");
    expect(rideDetailSyncWord("notConfigured")).toBe("not configured");
    expect(rideDetailSyncWord("unknownState")).toBe("unknownState");
    expect(maxHrSourceWord("estimated")).toBe("estimated");
    expect(maxHrSourceWord(null)).toBe("");
  });
});

describe("RideDetail screen (UI-27)", () => {
  it("renders every L11 block from the ride detail read", async () => {
    const { screen } = mountScreen({ rideId: "ride-7f3a" });
    await flush();

    expect(screen.getAttribute("data-ride-id")).toBe("ride-7f3a");
    expect(
      screen.querySelector("sb-screen-header-phone h1")?.textContent
    ).toBe(t("screens.rideDetail.title"));
    expect(
      screen.querySelector(".sb-screen-header-phone__subtitle")?.textContent
    ).toBe("15 Dec 2026 · Sweet Spot 3 × 10");

    expect(screen.querySelector(".sb-screen-ride-detail__facts")?.textContent).toBe(
      "50:00 · 171 W avg · 207 W max · 512 kJ · SS 20:30 · 87 rpm · 142 bpm"
    );
    expect(screen.querySelector(".sb-screen-ride-detail__devices")?.textContent).toBe(
      "Trainer · Wahoo Kickr · Heart rate · Garmin HRM · Intervals.icu not configured"
    );
    expect(screen.querySelector(".sb-screen-ride-detail__snapshot")?.textContent).toContain(
      "Snapshot in this ride · FTP 225 W · scale 100 % (n = 0, d = 0) · effective 225 W"
    );
    expect(screen.querySelector(".sb-screen-ride-detail__snapshot")?.textContent).toContain(
      "HR max 185 (measured)"
    );
    expect(screen.querySelector(".sb-screen-ride-detail__snapshot")?.textContent).toContain(
      "2997 samples"
    );
    expect(screen.querySelector(".sb-screen-ride-detail__rule")?.textContent).toBe(
      t("screens.rideDetail.rule")
    );
    // The sources line is attached only on a merged ride.
    expect(screen.querySelector<HTMLElement>(".sb-screen-ride-detail__sources")?.hidden).toBe(true);

    // The five HR-zone rows: band label, bpm range and time, neutral chips.
    const rows = screen.querySelectorAll(".sb-screen-ride-detail__hr-zone");
    expect(rows).toHaveLength(5);
    expect(
      [...screen.querySelectorAll(".sb-screen-ride-detail__hr-name")].map((node) => node.textContent)
    ).toEqual(["50–60 %", "60–70 %", "70–80 %", "80–90 %", "90–100 %"]);
    expect(
      [...screen.querySelectorAll(".sb-screen-ride-detail__hr-range")].map((node) => node.textContent)
    ).toEqual(["93–111 bpm", "111–130 bpm", "130–148 bpm", "148–167 bpm", "167–185 bpm"]);
    expect(
      [...screen.querySelectorAll(".sb-screen-ride-detail__hr-time")].map((node) => node.textContent)
    ).toEqual(["02:00", "05:00", "07:00", "04:00", "01:00"]);
    expect(screen.querySelectorAll(".sb-screen-ride-detail__hr-chip")).toHaveLength(5);

    // No power-zone table and no interval table on L11 (the HR-zone block is
    // its only zone display).
    expect(screen.querySelectorAll("sb-zone-row")).toHaveLength(0);
    expect(screen.querySelectorAll("sb-zone-progress-bar")).toHaveLength(0);
    expect(screen.querySelectorAll("sb-zone-legend-item")).toHaveLength(0);
    expect(screen.querySelectorAll(".sb-screen-summary__interval-table")).toHaveLength(0);
    expect(screen.querySelectorAll("sb-zone-")).toHaveLength(0);
  });

  it("configures the detail graph with two axes/scales and the hover cursor, no cadence", async () => {
    const { screen } = mountScreen({ rideId: "ride-7f3a" });
    await flush();

    const graph = screen.querySelector("sb-ride-graph");
    expect(graph?.getAttribute("data-variant")).toBe("detail");
    expect(graph?.getAttribute("data-rail")).toBeNull();
    expect(graph?.querySelectorAll(".sb-ride-graph__window-button")).toHaveLength(0);
    expect(plots).toHaveLength(1);

    const plot = plots[0];
    if (plot === undefined) throw new Error("no plot captured");
    const options = plot.options;
    expect(options.cursor?.show).toBe(true);
    expect(options.legend?.show).toBe(false);
    expect(options.height).toBe(520);
    const scales = Object.keys(options.scales ?? {});
    expect(scales).toEqual(["x", "power", "hr"]);
    const axes = options.axes ?? [];
    expect(axes.map((axis) => axis.scale)).toEqual(["x", "power", "hr"]);
    expect(axes.find((axis) => axis.scale === "power")?.label).toBe("Power (W)");
    expect(axes.find((axis) => axis.scale === "hr")?.label).toBe("Heart rate (bpm)");
    const seriesLabels = (options.series ?? []).map((series) =>
      typeof series.label === "string" ? series.label : ""
    );
    expect(seriesLabels).toEqual(["", "Power (W)", "Heart rate (bpm)"]);
    expect(seriesLabels.join(" ")).not.toMatch(/cadence/i);
  });

  it("renders HR max not set and no HR rows when hrZoneTimes is empty", async () => {
    const { screen } = mountScreen({ rideId: "ride-7f3a" });
    await flush();
    screen.dto = withDto({ hrZoneTimes: [], maxHrBpm: null, maxHrSource: null });
    await flush();

    expect(screen.querySelectorAll(".sb-screen-ride-detail__hr-zone")).toHaveLength(0);
    const emptyLine = screen.querySelector<HTMLElement>(".sb-screen-ride-detail__hr-empty");
    expect(emptyLine?.hidden).toBe(false);
    expect(emptyLine?.textContent).toBe("HR max not set");
    expect(screen.querySelector(".sb-screen-ride-detail__snapshot")?.textContent).toContain(
      "HR max not set"
    );
  });

  it("names both sources on a merged ride opened from History", async () => {
    const { screen } = mountScreen({
      rideId: "ride-7f3a",
      mergedFrom: ["ride-0b0e"]
    });
    await flush();

    const sources = screen.querySelector<HTMLElement>(".sb-screen-ride-detail__sources");
    expect(sources?.hidden).toBe(false);
    expect(sources?.textContent).toBe(
      "Sources · ride-7f3a + ride-0b0e · both raw logs kept, nothing resampled"
    );
  });

  it("opens the newest ride when the route was mounted without a ride id", async () => {
    const { screen, calls } = mountScreen();
    await flush();

    expect(calls.map((call) => call.command)).toEqual(["ride_history", "ride_detail"]);
    expect(calls[0]?.args).toEqual({
      query: { range: "all", workoutId: null, sort: "newest" }
    });
    expect(calls[1]?.args).toEqual({ rideId: "ride-7f3a" });
    expect(screen.dto?.rideId).toBe("ride-7f3a");
  });

  it("emits Export with the ride id and opens the delete confirmation with its wording", async () => {
    const { screen, own } = mountScreen({ rideId: "ride-7f3a" });
    await flush();

    const exportButton = screen.querySelector(".sb-screen-ride-detail__export");
    expect(exportButton?.textContent?.trim()).toBe("Export");
    click(exportButton);
    await flush();
    expect(own.map((event) => event.name)).toContain(RIDE_DETAIL_ACTIONS.export);
    expect(own.find((event) => event.name === RIDE_DETAIL_ACTIONS.export)).toMatchObject({
      name: "export",
      rideId: "ride-7f3a"
    });

    // Nothing is deleted until the confirmation is accepted.
    click(screen.querySelector(".sb-screen-ride-detail__delete"));
    await flush();
    expect(own.find((event) => event.name === RIDE_DETAIL_ACTIONS.delete)).toMatchObject({
      name: "delete",
      rideId: "ride-7f3a"
    });
    const dialog = screen.querySelector("sb-dialog-danger");
    expect(dialog).not.toBeNull();
    expect(dialog?.textContent).toContain("export in the ride detail first");

    // Cancel closes the dialog and sends no command.
    click(dialog?.querySelector(".sb-button-secondary"));
    await flush();
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
  });

  it("opens the export flow dialog for the ride and closes it without writing (UI-29)", async () => {
    const { screen, calls } = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();

    click(screen.querySelector(".sb-screen-ride-detail__export"));
    await flush();

    const flow = screen.querySelector("sb-export-flow");
    expect(flow).not.toBeNull();
    expect(flow?.getAttribute("data-layout")).toBe("dialog");
    expect(flow?.querySelector(".sb-export-flow__title")?.textContent).toBe("Export ride");
    expect(flow?.querySelector(".sb-export-flow__contents")?.textContent).toBe(
      "50:00 · 2,997 samples · 6 laps · FTP 225 W · HR max 185"
    );
    expect(calls.find((call) => call.command === "export_preview")?.args).toEqual({
      rideId: "ride-7f3a",
      format: "fit"
    });

    click(flow?.querySelector(".sb-export-flow__cancel"));
    await flush();
    expect(screen.querySelector("sb-export-flow")).toBeNull();
    expect(calls.some((call) => call.command === "pick_export_destination")).toBe(false);

    // Re-opening appends a fresh flow.
    click(screen.querySelector(".sb-screen-ride-detail__export"));
    await flush();
    expect(screen.querySelector("sb-export-flow")).not.toBeNull();
  });

  it("deletes only on the confirmation and routes back to History", async () => {
    const { screen, own, calls } = mountScreen({ rideId: "ride-7f3a" });
    await flush();

    click(screen.querySelector(".sb-screen-ride-detail__delete"));
    await flush();
    click(screen.querySelector("sb-dialog-danger .sb-button-primary"));
    await flush();

    expect(calls.map((call) => call.command)).toContain("delete_ride");
    expect(calls.find((call) => call.command === "delete_ride")?.args).toEqual({
      rideId: "ride-7f3a",
      confirmed: true
    });
    expect(own.find((event) => event.name === RIDE_DETAIL_ACTIONS.deleted)).toMatchObject({
      name: "deleted",
      route: "history"
    });
  });

  it("shows the error state with Retry when the detail read fails", async () => {
    const error = { message: "ride not found", retryable: false };
    setTransport(() => Promise.reject(error));
    const root = document.createElement("div");
    document.body.append(root);
    RideDetail.mount(root, { route: "detail", navigate: vi.fn(), rideId: "missing" });
    const screen = root.querySelector("sb-screen-ride-detail") as ScreenRideDetail;
    await flush();

    expect(screen.error?.message).toBe("ride not found");
    const empty = screen.querySelector("sb-empty-state");
    expect(empty?.getAttribute("title")).toBe(t("app.error.title"));
    expect(empty?.getAttribute("action-label")).toBe(t("app.error.retry"));
  });

  it("renders the wide L11 block without the phone header and reports the header copy", async () => {
    const { screen } = mountScreen({ wide: true, rideId: "ride-7f3a" });
    await flush();

    expect(screen.wide).toBe(true);
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector(".sb-screen-ride-detail__body")).not.toBeNull();
    expect(screen.querySelector("sb-ride-graph")?.getAttribute("data-variant")).toBe("detail");
  });

  it("renders the no-rides empty state and the wide header when a direct mount finds no ride", async () => {
    const fixture = createFixtureTransport("default");
    setTransport((command, args) =>
      command === "ride_history" ? Promise.resolve({ rides: [] }) : fixture(command, args)
    );
    const root = document.createElement("div");
    document.body.append(root);
    const setHeader = vi.fn();
    RideDetail.mount(root, { route: "detail", navigate: vi.fn(), wide: true, setHeader });
    const screen = root.querySelector("sb-screen-ride-detail") as ScreenRideDetail;
    await flush();

    expect(screen.noRides).toBe(true);
    const empty = screen.querySelector("sb-empty-state");
    expect(empty?.getAttribute("title")).toBe(t("screens.rideDetail.empty.noRides.title"));
    expect(empty?.getAttribute("body")).toBe(t("screens.rideDetail.empty.noRides.body"));
    expect(empty?.querySelector<HTMLButtonElement>(".sb-empty-state__action")?.hidden).toBe(true);
    expect(setHeader).toHaveBeenCalledWith(t("screens.rideDetail.title"), "");
  });

  it("re-reads the ride when the error state's Retry action fires", async () => {
    const fixture = createFixtureTransport("default");
    let detailCalls = 0;
    const transport: Transport = (command, args) => {
      if (command === "ride_detail") {
        detailCalls += 1;
        if (detailCalls === 1) {
          return Promise.reject({ message: "ride not found", retryable: true });
        }
      }
      return fixture(command, args);
    };
    setTransport(transport);
    const root = document.createElement("div");
    document.body.append(root);
    RideDetail.mount(root, { route: "detail", navigate: vi.fn(), rideId: "ride-7f3a" });
    const screen = root.querySelector("sb-screen-ride-detail") as ScreenRideDetail;
    await flush();
    expect(screen.error?.message).toBe("ride not found");

    click(screen.querySelector(".sb-empty-state__action"));
    await flush();

    expect(detailCalls).toBe(2);
    expect(screen.error).toBeNull();
    expect(screen.dto?.rideId).toBe("ride-7f3a");
  });

  it("accepts a dto through update() and ignores one after unmount()", async () => {
    const { screen } = mountScreen({ rideId: "ride-7f3a" });
    await flush();

    RideDetail.update(withDto({ rideId: "ride-7f3a", workoutName: "Updated plan" }));
    await flush();
    expect(screen.dto?.workoutName).toBe("Updated plan");

    RideDetail.update("not a dto");
    await flush();
    expect(screen.dto?.workoutName).toBe("Updated plan");

    RideDetail.unmount();
    RideDetail.update({ rideId: "ride-after-unmount" });
    await flush();
    expect(screen.dto?.rideId).toBe("ride-7f3a");
    expect(document.body.querySelector("sb-screen-ride-detail")).toBeNull();
  });
});
