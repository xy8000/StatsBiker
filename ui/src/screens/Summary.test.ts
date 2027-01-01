// <sb-screen-summary> DOM tests (UI-15; WKT-23, PLT-16, ANA-11): the summary
// read from the fixture transport, the six statistics one under another with
// `N.A.` for a missing source, the zone distribution (static bar with seven
// segments Z1 → Z7, the key, one ZoneRow per zone, the Sweet Spot "of which"
// line under the table and never a segment), the interval table's six named
// columns with no deviation column, Quit in the header and Done as the one
// primary only once the ride is finalised, both routing home, no export
// action anywhere, the helpers, and the read's error / retry / lifecycle path.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import summaryFixture from "../../tests/fixtures/summary.json";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport, type SummaryDto, type Transport, type ZoneShareDto } from "../ipc";
import {
  INTERVAL_COLUMNS,
  ScreenSummary,
  SUMMARY_ACTIONS,
  SUMMARY_GRAPH_FALLBACK_WIDTH,
  SUMMARY_GRAPH_HEIGHT,
  WIDE_ZONE_COLUMNS,
  WIDE_ZONE_PLAN_TOTAL,
  WIDE_HR_ZONE_COLUMNS,
  WIDE_HR_ZONE_PLAN_TOTAL,
  deviceChipLabel,
  hrZoneBandTitle,
  hrZoneBarSegments,
  hrZoneKey,
  hrZoneRowView,
  wideHrZoneCells,
  wideHrZoneColumnWidth,
  intervalCells,
  summaryDeviceRoleLabel,
  summaryGraphData,
  summaryGraphOptions,
  summaryGraphPresence,
  summaryGraphSamples,
  summaryGraphSpanText,
  summaryGraphTotalMs,
  summaryHeartRateRange,
  summaryStats,
  rideLogDestination,
  rideLogFacts,
  rideLogState,
  remoteDeleteAvailable,
  summaryRideLogRows,
  sweetSpotLine,
  uploadDestinationText,
  uploadRemoteText,
  uploadTimeText,
  wideZoneCells,
  wideZoneColumnWidth,
  zoneBarSegments,
  zoneRowView,
  zoneTitle
} from "./Summary";
import * as Summary from "./Summary";
import type { LaptopFooterAction, ScreenContext } from "./screen";
import { MENU_CLOSE_ACTION, SbMenu } from "../lib/menu";
import { setPlotDriver, type PlotData, type PlotOptions } from "../ride/uplot";
import { POWER_CURVE_WIDE_FALLBACK_WIDTH, POWER_CURVE_WIDE_HEIGHT } from "../ride/PowerCurve";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function fixtureDto(): SummaryDto {
  return structuredClone(summaryFixture) as unknown as SummaryDto;
}

function withDto(overrides: Partial<SummaryDto>): SummaryDto {
  return { ...fixtureDto(), ...overrides };
}

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

/** The first class of every child of `parent`, in document order. */
function blockClasses(parent: Element | null | undefined): string[] {
  return [...(parent?.children ?? [])].map((child) => child.className.split(/\s+/)[0] ?? "");
}

/** The compact body's blocks in order, without the shared class prefix. */
function bodyBlockOrder(screen: ScreenSummary): string[] {
  return blockClasses(screen.querySelector(".sb-screen-summary__body")).map((name) =>
    name.replace("sb-screen-summary__", "")
  );
}

interface Mounted {
  root: HTMLElement;
  screen: ScreenSummary;
  /** Every route-carrying sb-action the screen emitted (re-emitted on the host). */
  routed: Array<Record<string, unknown>>;
  /** Every sb-action re-emitted on the screen host itself. */
  own: Array<Record<string, unknown>>;
}

function mountScreen(): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = { route: "summary", navigate: vi.fn() };
  Summary.mount(root, ctx);
  const screen = root.querySelector("sb-screen-summary") as ScreenSummary;
  const routed: Array<Record<string, unknown>> = [];
  const own: Array<Record<string, unknown>> = [];
  root.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (detail === null || typeof detail !== "object") return;
    if ("route" in detail) routed.push({ ...detail, target: event.target });
    if (event.target === screen) own.push({ ...detail });
  });
  return { root, screen, routed, own };
}

async function renderDto(dto: SummaryDto): Promise<ScreenSummary> {
  const screen = document.createElement("sb-screen-summary") as ScreenSummary;
  document.body.append(screen);
  screen.dto = dto;
  await flush();
  return screen;
}

interface CapturedPlot {
  target: HTMLElement;
  options: PlotOptions;
  data: PlotData;
  setData: ReturnType<typeof vi.fn>;
  setSize: ReturnType<typeof vi.fn>;
  destroy: ReturnType<typeof vi.fn>;
}

let plots: CapturedPlot[] = [];

beforeEach(() => {
  plots = [];
  setPlotDriver({
    create(target, options, data) {
      const setData = vi.fn();
      const setSize = vi.fn();
      const destroy = vi.fn();
      plots.push({ target, options, data, setData, setSize, destroy });
      return { setData, setSize, destroy };
    }
  });
});

afterEach(() => {
  Summary.unmount();
  document.body.replaceChildren();
  setTransport(null);
  setPlotDriver(null);
});

describe("summary read", () => {
  it("fetches ride_summary once on mount and renders the statistics one under another", async () => {
    const fixture = createFixtureTransport("default");
    const calls: string[] = [];
    setTransport((command, args) => {
      calls.push(command);
      return fixture(command, args);
    });

    const { root, screen } = mountScreen();
    await flush();

    expect(calls.filter((command) => command === "ride_summary")).toHaveLength(1);
    expect(screen.getAttribute("data-route")).toBe("summary");
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe("Ride complete");
    expect(root.querySelector("sb-screen-header-phone h1")?.textContent).toBe("Ride complete");

    // Six statistic rows, one under another, in WKT-23 order.
    const stats = [...screen.querySelectorAll(".sb-screen-summary__stat")];
    expect(stats.map((stat) => stat.getAttribute("data-stat"))).toEqual([
      "duration",
      "avgPower",
      "maxPower",
      "work",
      "cadence",
      "heartRate"
    ]);
    expect(
      stats.map((stat) => stat.querySelector(".sb-screen-summary__stat-label")?.textContent)
    ).toEqual([
      t("screens.summary.stat.duration"),
      t("screens.summary.stat.avgPower"),
      t("screens.summary.stat.maxPower"),
      t("screens.summary.stat.work"),
      t("screens.summary.stat.cadence"),
      t("screens.summary.stat.heartRate")
    ]);
    expect(
      stats.map((stat) => stat.querySelector(".sb-screen-summary__stat-value")?.textContent)
    ).toEqual(["50:00", "171 W", "207 W", "512 kJ", "87 rpm", "142 bpm"]);
  });
});

describe("summary statistics (WKT-23)", () => {
  it("renders N.A. for every null statistic and never 0", async () => {
    const screen = await renderDto(
      withDto({
        avgPowerW: null,
        maxPowerW: null,
        workKj: null,
        avgCadenceRpm: null,
        avgHeartRateBpm: null
      })
    );
    const values = [...screen.querySelectorAll(".sb-screen-summary__stat-value")].map(
      (node) => node.textContent
    );
    expect(values).toEqual(["50:00", "N.A.", "N.A.", "N.A.", "N.A.", "N.A."]);
    expect(values.join(" ")).not.toContain("0 W");
    expect(values.join(" ")).not.toContain("0 rpm");
    expect(values.join(" ")).not.toContain("0 bpm");
    // All six rows are still there: a missing source never collapses a row.
    expect(screen.querySelectorAll(".sb-screen-summary__stat")).toHaveLength(6);
  });

  it("has no load, NP, IF, TSS or gap figure anywhere", async () => {
    const screen = await renderDto(fixtureDto());
    // The ANA-10 rule sentence is gone from the ride page (2026-12-29), so the
    // screen text carries no "normalised" anywhere.
    const text = screen.textContent ?? "";
    const words = text.toLowerCase().split(/\s+/);
    for (const word of ["load", "tss", "if", "np", "gap"]) {
      expect(words, word).not.toContain(word);
    }
    expect(text.toLowerCase()).not.toContain("normalised");
    expect(text.toLowerCase()).not.toContain("normalized");
  });
});

describe("summary zone distribution (ANA-11, WKT-23)", () => {
  it("draws the static bar with seven segments in Z1 → Z7 order and no completed overlay", async () => {
    const screen = await renderDto(fixtureDto());
    const bar = screen.querySelector("sb-screen-summary sb-zone-progress-bar");
    expect(bar).not.toBeNull();
    expect(bar?.hasAttribute("static")).toBe(true);
    expect(bar?.getAttribute("data-state")).toBe("static");

    const segments = [...(bar?.querySelectorAll(".sb-zone-progress-bar__segment") ?? [])];
    expect(segments.map((segment) => segment.getAttribute("data-zone"))).toEqual([
      "z1",
      "z2",
      "z3",
      "z4",
      "z5",
      "z6",
      "z7"
    ]);
    expect(segments.map((segment) => segment.getAttribute("data-index"))).toEqual([
      "0",
      "1",
      "2",
      "3",
      "4",
      "5",
      "6"
    ]);
    // A distribution has no whitened completed sheet.
    expect(bar?.querySelectorAll(".sb-zone-progress-bar__completed")).toHaveLength(0);
    // The segments stay time-proportional; the stylesheet's 2 px floor and the
    // 2 px gap are asserted at class level in tests/summary-screen-css.test.ts.
    expect(
      segments.map((segment) => (segment as HTMLElement).style.getPropertyValue("flex-grow"))
    ).toEqual(["360", "840", "1620", "120", "48", "9", "3"]);
  });

  it("renders the legend key with one ZoneLegendItem per zone in Z1 → Z7 order", async () => {
    const screen = await renderDto(fixtureDto());
    const items = [...screen.querySelectorAll("sb-screen-summary sb-zone-legend-item")];
    expect(items).toHaveLength(7);
    expect(items.map((item) => item.getAttribute("data-zone"))).toEqual([
      "z1",
      "z2",
      "z3",
      "z4",
      "z5",
      "z6",
      "z7"
    ]);
    expect(
      items.map((item) => item.querySelector(".sb-zone-legend-item__label")?.textContent)
    ).toEqual([
      "Z1 Active recovery",
      "Z2 Endurance",
      "Z3 Tempo",
      "Z4 Threshold",
      "Z5 VO₂max",
      "Z6 Anaerobic",
      "Z7 Neuromuscular"
    ]);
  });

  it("renders the zone · time · share table with one ZoneRow per zone, in order", async () => {
    const screen = await renderDto(fixtureDto());
    const rows = [...screen.querySelectorAll("sb-screen-summary sb-zone-row")];
    expect(rows).toHaveLength(7);
    expect(rows.map((row) => row.getAttribute("data-zone"))).toEqual([
      "z1",
      "z2",
      "z3",
      "z4",
      "z5",
      "z6",
      "z7"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-zone-row__name")?.textContent)).toEqual([
      "Z1 Active recovery",
      "Z2 Endurance",
      "Z3 Tempo",
      "Z4 Threshold",
      "Z5 VO₂max",
      "Z6 Anaerobic",
      "Z7 Neuromuscular"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-zone-row__time")?.textContent)).toEqual([
      "06:00",
      "14:00",
      "27:00",
      "02:00",
      "00:48",
      "00:09",
      "00:03"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-zone-row__pct")?.textContent)).toEqual([
      "12 %",
      "28 %",
      "54 %",
      "4 %",
      "2 %",
      "0 %",
      "0 %"
    ]);
    expect(rows.map((row) => row.getAttribute("share-permille"))).toEqual([
      "120",
      "280",
      "540",
      "40",
      "16",
      "3",
      "1"
    ]);
  });

  it("renders the Sweet Spot of-which line under the table, never as an eighth segment", async () => {
    const screen = await renderDto(fixtureDto());
    const zones = screen.querySelector(".sb-screen-summary__zones");
    const children = [...(zones?.children ?? [])].map((child) =>
      child.classList.contains("sb-screen-summary__zone-table")
        ? "zone-table"
        : child.className || child.tagName.toLowerCase()
    );
    expect(children[children.length - 1]).toBe("sb-screen-summary__sweet-spot");
    expect(children.indexOf("zone-table")).toBeLessThan(
      children.indexOf("sb-screen-summary__sweet-spot")
    );
    const line = screen.querySelector(".sb-screen-summary__sweet-spot");
    expect(line?.textContent).toBe("of which SS · 20:30 · 41 %");
    // Never an eighth segment.
    expect(screen.querySelectorAll(".sb-zone-progress-bar__segment")).toHaveLength(7);
    expect(screen.querySelectorAll("sb-zone-row")).toHaveLength(7);
    // The dashed key is decorative; the words carry the meaning.
    expect(
      line?.querySelector(".sb-screen-summary__sweet-spot-key")?.getAttribute("aria-hidden")
    ).toBe("true");
  });

  it("attaches no Sweet Spot line when the ride had no power to zone", async () => {
    const screen = await renderDto(withDto({ sweetSpot: null }));
    expect(screen.querySelector(".sb-screen-summary__sweet-spot")).toBeNull();
    expect(screen.querySelectorAll(".sb-zone-row")).toHaveLength(7);
    expect(screen.textContent).not.toContain("of which");
  });
});

describe("summary interval table (WKT-23)", () => {
  it("keeps the phone header neutral — no accent band on the thead (issue 347)", async () => {
    const screen = await renderDto(fixtureDto());
    const thead = screen.querySelector("sb-screen-summary .sb-screen-summary__interval-table thead");
    expect(thead).not.toBeNull();
    expect(thead?.classList.contains("sb-table-band")).toBe(false);
  });

  it("has exactly the six named columns and no deviation column", async () => {
    const screen = await renderDto(fixtureDto());
    const table = screen.querySelector("sb-screen-summary .sb-screen-summary__interval-table");
    expect(table).not.toBeNull();
    // The phone table is the shared rounded card surface, lg like the L04 panel column.
    expect(table?.classList.contains("sb-table-surface")).toBe(true);
    expect(table?.classList.contains("sb-table-surface-lg")).toBe(true);

    const headers = [...(table?.querySelectorAll("thead th") ?? [])];
    expect(headers).toHaveLength(6);
    expect(headers.map((header) => header.getAttribute("data-column"))).toEqual(
      INTERVAL_COLUMNS.map((column) => column.key)
    );
    // The visible header is the DSN-05 Blocks-sheet label; the full WKT-23
    // column name is the header's accessible name.
    expect(headers.map((header) => header.textContent)).toEqual([
      "Block",
      "Dur",
      "Target",
      "Avg W",
      "Cad",
      "HR"
    ]);
    expect(headers.map((header) => header.getAttribute("aria-label"))).toEqual([
      "Block",
      "Duration",
      "Target W",
      "Avg W",
      "Avg cadence",
      "Avg HR"
    ]);
    expect(headers.map((header) => header.getAttribute("scope"))).toEqual([
      "col",
      "col",
      "col",
      "col",
      "col",
      "col"
    ]);

    // The colgroup gives the six columns their shares of the table width.
    const columns = [...(table?.querySelectorAll("colgroup col") ?? [])];
    expect(columns).toHaveLength(6);
    expect(
      columns.map((col) => (col as HTMLElement).style.getPropertyValue("width"))
    ).toEqual(["26.5%", "15%", "18.5%", "16.5%", "12%", "11.5%"]);

    for (const header of headers) {
      expect(header.textContent?.toLowerCase()).not.toContain("deviation");
      expect(header.textContent?.toLowerCase()).not.toContain("delta");
      expect(header.getAttribute("aria-label")?.toLowerCase()).not.toContain("deviation");
    }
    const text = (table?.textContent ?? "").toLowerCase();
    expect(text).not.toContain("deviation");
    expect(text).not.toContain("delta");
  });

  it("renders one row per interval with block, duration, target and the averages", async () => {
    const screen = await renderDto(fixtureDto());
    const rows = [...screen.querySelectorAll(".sb-screen-summary__interval-row")];
    expect(rows).toHaveLength(7);
    expect(rows.map((row) => row.getAttribute("data-interval"))).toEqual([
      "0",
      "1",
      "2",
      "3",
      "4",
      "5",
      "6"
    ]);

    const cellsOf = (row: Element | undefined): Array<string | null> =>
      [...(row?.querySelectorAll("th, td") ?? [])].map((cell) => cell.textContent);

    // Every row carries exactly the six columns, in the header's order.
    for (const row of rows) {
      expect([...row.children].map((cell) => cell.getAttribute("data-column"))).toEqual(
        INTERVAL_COLUMNS.map((column) => column.key)
      );
    }
    expect(cellsOf(rows[0])).toEqual(["Warm-up", "10:00", "149", "150", "84", "128"]);
    expect(cellsOf(rows[1])).toEqual(["10 min at 90 %", "10:00", "203", "204", "90", "146"]);
    expect(cellsOf(rows[6])).toEqual(["Cool-down", "06:00", "113", "112", "80", "134"]);
    // The block cell is the row's header cell.
    expect(rows[0]?.querySelector("th[data-column=\"block\"]")?.getAttribute("scope")).toBe("row");
  });

  it("renders N.A. in an interval cell whose average was null", async () => {
    const dto = fixtureDto();
    const interval = dto.intervals[1];
    if (interval === undefined) throw new Error("fixture interval missing");
    interval.avgPowerW = null;
    interval.avgCadenceRpm = null;
    interval.avgHeartRateBpm = null;
    const screen = await renderDto(dto);
    const row = screen.querySelector('.sb-screen-summary__interval-row[data-interval="1"]');
    expect([...(row?.querySelectorAll("th, td") ?? [])].map((cell) => cell.textContent)).toEqual([
      "10 min at 90 %",
      "10:00",
      "203",
      "N.A.",
      "N.A.",
      "N.A."
    ]);
  });

  it("attaches no interval block on a free ride (no intervals)", async () => {
    const screen = await renderDto(withDto({ intervals: [] }));
    expect(screen.querySelector(".sb-screen-summary__intervals")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__interval-table")).toBeNull();
    // The rest of the summary is still there.
    expect(screen.querySelectorAll(".sb-screen-summary__stat")).toHaveLength(6);
    expect(screen.querySelectorAll("sb-zone-row")).toHaveLength(7);
  });

  it("closes the phone body with the interval (laps) table (operator finding 6, issue 552)", async () => {
    const screen = await renderDto(fixtureDto());
    // The laps sit at the bottom of the page, under the devices and sync rows
    // (operator finding 6, v0.1.25, 2026-12-29), in live and historical mode;
    // the power curve sits directly under the ride graph (issue 551).
    expect(bodyBlockOrder(screen)).toEqual([
      "stats",
      "zones",
      "graph",
      "power-curve",
      "details",
      "ride-log",
      "intervals"
    ]);
    const body = screen.querySelector(".sb-screen-summary__body");
    expect(body?.lastElementChild?.className).toBe("sb-screen-summary__intervals");
  });

  it("keeps the sync block last on a free ride (no interval block without intervals)", async () => {
    const screen = await renderDto(withDto({ freeRide: true, zones: [], sweetSpot: null, intervals: [] }));
    expect(bodyBlockOrder(screen)).toEqual([
      "stats",
      "graph",
      "power-curve",
      "details",
      "ride-log"
    ]);
  });

  it("attaches neither the zone distribution nor the interval table on a free ride (WKT-26, BE-22)", async () => {
    const dto: SummaryDto = {
      ...withDto({ freeRide: true, zones: [], sweetSpot: null, intervals: [] })
    };
    const screen = await renderDto(dto);
    expect(screen.querySelector(".sb-screen-summary__zones")).toBeNull();
    expect(screen.querySelector("sb-zone-progress-bar")).toBeNull();
    expect(screen.querySelectorAll("sb-zone-row")).toHaveLength(0);
    expect(screen.querySelector("sb-zone-legend-item")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__sweet-spot")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__intervals")).toBeNull();
    // The stats, graph, devices and sync blocks still render.
    expect(screen.querySelectorAll(".sb-screen-summary__stat")).toHaveLength(6);
    expect(screen.querySelector(".sb-screen-summary__graph")).not.toBeNull();
  });
});

describe("summary ride graph (UI-16, WKT-23, style-guide §13)", () => {
  it("configures two y-axes: Power (W) from 0 W and Heart rate (bpm) over the observed range", async () => {
    const screen = await renderDto(fixtureDto());
    // The graph mounts first; the power curve (issue 551) is the second plot.
    expect(plots).toHaveLength(2);
    const plot = plots[0];
    if (plot === undefined) throw new Error("plot was not created");

    const axes = plot.options.axes ?? [];
    // x axis + exactly two y axes (no third axis).
    expect(axes).toHaveLength(3);
    const yAxes = axes.filter((axis) => axis.side === 1 || axis.side === 3);
    expect(yAxes).toHaveLength(2);

    const powerAxis = axes.find((axis) => axis.scale === "power");
    expect(powerAxis?.side).toBe(3);
    expect(powerAxis?.label).toBe("Power (W)");
    // Horizontal gridlines on the power axis only (style-guide §10 rule 3).
    expect(powerAxis?.grid?.show).toBe(true);

    const hrAxis = axes.find((axis) => axis.scale === "hr");
    expect(hrAxis?.side).toBe(1);
    expect(hrAxis?.label).toBe("Heart rate (bpm)");
    expect(hrAxis?.grid?.show).toBe(false);

    // Left axis starts at 0 W; right axis spans the observed HR range.
    expect(plot.options.scales?.power?.range).toEqual([0, null]);
    expect(plot.options.scales?.hr?.range).toEqual([121, 152]);

    // x = ride seconds, then the power and heart-rate columns.
    expect(plot.options.series).toHaveLength(3);
    expect(plot.options.series.map((series) => series.scale)).toEqual([
      undefined,
      "power",
      "hr"
    ]);
    expect(plot.data).toHaveLength(3);
    expect(plot.data[0]).toEqual([0, 300, 600, 900, 1200, 1500, 1800, 2100, 2400, 2700, 3000]);
    expect(plot.data[1]).toEqual([142, 176, 204, 201, 158, 207, 198, 162, 205, 131, 108]);
    expect(plot.data[2]).toEqual([121, 134, 146, 149, 141, 151, 150, 145, 152, 138, 133]);

    // No cadence trace and no cadence axis anywhere in the chart config.
    for (const series of plot.options.series) {
      expect(`${series.label ?? ""} ${series.scale ?? ""}`.toLowerCase()).not.toContain(
        "cadence"
      );
    }
    for (const axis of axes) {
      expect(`${String(axis.label ?? "")} ${axis.scale ?? ""}`.toLowerCase()).not.toContain(
        "cadence"
      );
    }

    expect(plot.options.width).toBe(SUMMARY_GRAPH_FALLBACK_WIDTH);
    expect(plot.options.height).toBe(SUMMARY_GRAPH_HEIGHT);
    const container = screen.querySelector(".sb-screen-summary__plot");
    expect(container?.getAttribute("role")).toBe("img");
    expect(container?.getAttribute("data-series")).toBe("power hr");
    expect(plot.target).toBe(container);
  });

  it("draws the heart-rate line through a staggered ride's points (issue 323)", async () => {
    const dto = fixtureDto();
    dto.graph = {
      points: [
        { tMs: 0, powerW: 100, heartRateBpm: null },
        { tMs: 1_000, powerW: null, heartRateBpm: 140 },
        { tMs: 2_000, powerW: 200, heartRateBpm: null },
        { tMs: 3_000, powerW: null, heartRateBpm: 150 },
        { tMs: 4_000, powerW: 300, heartRateBpm: null },
        { tMs: 5_000, powerW: null, heartRateBpm: 160 }
      ],
      minPowerW: 100,
      maxPowerW: 300,
      minHeartRateBpm: 140,
      maxHeartRateBpm: 160
    };

    const screen = await renderDto(dto);
    expect(plots).toHaveLength(2);
    const plot = plots[0];
    if (plot === undefined) throw new Error("plot was not created");

    // A has-heart-rate ride keeps both axes and both series traces.
    expect((plot.options.axes ?? []).map((axis) => axis.scale)).toEqual(["x", "power", "hr"]);
    expect(plot.options.series.map((series) => series.scale)).toEqual([
      undefined,
      "power",
      "hr"
    ]);
    expect(plot.options.scales?.hr?.range).toEqual([140, 160]);
    expect(plot.data[0]).toEqual([0, 1, 2, 3, 4, 5]);
    expect(plot.data[1]).toEqual([100, 150, 200, 250, 300, null]);
    expect(plot.data[2]).toEqual([null, 140, 145, 150, 155, 160]);
    expect(screen.querySelector(".sb-screen-summary__plot")?.getAttribute("data-series")).toBe(
      "power hr"
    );
  });

  it("renders the power trace only when the heart-rate series is null", async () => {
    const dto = fixtureDto();
    dto.graph.points = dto.graph.points.map((point) => ({ ...point, heartRateBpm: null }));
    dto.graph.minHeartRateBpm = null;
    dto.graph.maxHeartRateBpm = null;

    const screen = await renderDto(dto);
    expect(plots).toHaveLength(2);
    const plot = plots[0];
    if (plot === undefined) throw new Error("plot was not created");

    const yAxes = (plot.options.axes ?? []).filter(
      (axis) => axis.side === 1 || axis.side === 3
    );
    expect(yAxes.map((axis) => axis.scale)).toEqual(["power"]);
    expect(yAxes.map((axis) => axis.label)).toEqual(["Power (W)"]);
    expect(plot.options.series.map((series) => series.scale)).toEqual([undefined, "power"]);
    expect(plot.options.scales?.hr).toBeUndefined();
    expect(plot.data).toHaveLength(2);
    expect(screen.querySelector(".sb-screen-summary__plot")?.getAttribute("data-series")).toBe(
      "power"
    );
  });

  it("attaches no graph block when the graph has no samples", async () => {
    const dto = fixtureDto();
    dto.graph = {
      points: [],
      minPowerW: null,
      maxPowerW: null,
      minHeartRateBpm: null,
      maxHeartRateBpm: null
    };
    // No graph and no curve: neither block is attached, no plot is mounted.
    dto.powerCurve = [];
    const screen = await renderDto(dto);
    expect(screen.querySelector(".sb-screen-summary__graph")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__plot")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__power-curve")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__power-plot")).toBeNull();
    expect(plots).toHaveLength(0);
    // The rest of the summary is still there.
    expect(screen.querySelectorAll(".sb-screen-summary__stat")).toHaveLength(6);
  });

  it("resizes the plot when its container reports a new width through ResizeObserver", async () => {
    const callbacks: Array<() => void> = [];
    class StubResizeObserver {
      constructor(callback: () => void) {
        callbacks.push(callback);
      }
      observe(): void {}
      unobserve(): void {}
      disconnect(): void {}
    }
    vi.stubGlobal("ResizeObserver", StubResizeObserver);
    try {
      const screen = await renderDto(fixtureDto());
      const plot = plots[0];
      const observer = callbacks[0];
      if (plot === undefined || observer === undefined) {
        throw new Error("missing plot or observer");
      }
      Object.defineProperty(plot.target, "clientWidth", { configurable: true, value: 360 });
      observer();
      expect(plot.setSize).toHaveBeenCalledWith(360, SUMMARY_GRAPH_HEIGHT);
      Object.defineProperty(plot.target, "clientWidth", { configurable: true, value: 0 });
      observer();
      expect(plot.setSize).toHaveBeenCalledTimes(1);
      expect(screen.querySelector(".sb-screen-summary__plot")).not.toBeNull();
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("destroys the plot on re-render and when the screen leaves the DOM", async () => {
    const screen = await renderDto(fixtureDto());
    // One graph plot and one power-curve plot per render (issue 551).
    expect(plots).toHaveLength(2);
    const firstGraph = plots[0];
    const firstCurve = plots[1];
    screen.dto = withDto({ rideId: "ride-02" });
    await flush();
    expect(firstGraph?.destroy).toHaveBeenCalledTimes(1);
    expect(firstCurve?.destroy).toHaveBeenCalledTimes(1);
    expect(plots).toHaveLength(4);

    const secondGraph = plots[2];
    const secondCurve = plots[3];
    screen.remove();
    expect(secondGraph?.destroy).toHaveBeenCalledTimes(1);
    expect(secondCurve?.destroy).toHaveBeenCalledTimes(1);
  });
});

describe("summary power curve card (issue 551, DATA-15, design comment 2026-12-29)", () => {
  it("renders the Power curve overline and raised card directly under the Ride graph card", async () => {
    const screen = await renderDto(fixtureDto());
    const body = screen.querySelector(".sb-screen-summary__body");
    const children = [...(body?.children ?? [])];
    const graphIndex = children.findIndex((child) =>
      child.classList.contains("sb-screen-summary__graph")
    );
    const block = screen.querySelector(".sb-screen-summary__power-curve");
    expect(block).not.toBeNull();
    // Directly under the ride graph; the two power charts read as a pair.
    expect(children[graphIndex + 1]).toBe(block);

    // The ride graph card gained the same overline in the same pass.
    const graphBlock = screen.querySelector(".sb-screen-summary__graph");
    expect(graphBlock?.querySelector("sb-section-label h2")?.textContent).toBe("Ride graph");
    expect(
      graphBlock?.querySelector(".sb-screen-summary__graph-card .sb-screen-summary__plot")
    ).not.toBeNull();

    // The power curve: overline, raised card and the plot inside it.
    expect(block?.getAttribute("aria-label")).toBe("Power curve");
    expect(block?.querySelector("sb-section-label h2")?.textContent).toBe("Power curve");
    const card = block?.querySelector(".sb-screen-summary__power-curve-card");
    expect(card).not.toBeNull();
    const plotEl = card?.querySelector(".sb-screen-summary__power-plot");
    expect(plotEl?.getAttribute("role")).toBe("img");
    expect(plotEl?.getAttribute("aria-label")).toBe("Power curve");
    expect(plotEl?.getAttribute("data-series")).toBe("power");
  });

  it("plots the DTO points as returned on the fixed log duration axis with Power (W) as the y title", async () => {
    const fixture = fixtureDto();
    const screen = await renderDto(fixture);
    // The graph plot first, the power curve second (issue 551).
    expect(plots).toHaveLength(2);
    const plot = plots[1];
    if (plot === undefined) throw new Error("power curve plot not created");

    const axes = plot.options.axes ?? [];
    expect(axes.map((axis) => axis.scale)).toEqual(["x", "power"]);
    expect(axes[0]?.label).toBe("Duration");
    expect(axes[1]?.label).toBe("Power (W)");

    // x logarithmic over the data-derived 1 s … 6 h domain (the Max curve
    // reaches 21 600 s), ticked at the six family durations.
    expect(plot.options.scales?.x).toEqual({ time: false, distr: 3, log: 10, range: [1, 21600] });
    expect(axes[0]?.splits).toEqual([1, 10, 60, 600, 3600, 21600]);
    // y linear from 0 W to the 100 W step ceiling (Max peak 320 W ⇒ 400 W).
    expect(plot.options.scales?.power?.range).toEqual([0, 400]);
    expect(axes[1]?.splits).toEqual([0, 100, 200, 300, 400]);
    expect(axes[1]?.grid?.show).toBe(true);
    expect(axes[0]?.grid?.show).toBe(false);

    // Ride + Max: series.power (2 px, 3 px markers) and series.aux (1.5 px,
    // 8-3 dash, no markers), no fill, no cursor, no uPlot legend.
    expect(plot.options.series.map((series) => series.scale)).toEqual([
      undefined,
      "power",
      "power"
    ]);
    expect(plot.options.series[1]?.width).toBe(2);
    expect(plot.options.series[1]?.points).toMatchObject({ show: true, size: 3 });
    expect(plot.options.series[1]?.fill).toBeUndefined();
    expect(plot.options.series[2]?.width).toBe(1.5);
    expect(plot.options.series[2]?.dash).toEqual([8, 3]);
    expect(plot.options.series[2]?.points).toMatchObject({ show: false });
    expect(plot.options.cursor?.show).toBe(false);
    expect(plot.options.legend?.show).toBe(false);

    // The plotted columns equal the DTO points: the ride's 16 durations plus
    // the Max curve's longer ladder, null past the ride's own end.
    expect(plot.data[0]).toEqual(fixture.powerCurveMax.map((point) => point.durationS));
    expect(plot.data[1]).toEqual([
      ...fixture.powerCurve.map((point) => point.bestPowerW),
      ...Array(fixture.powerCurveMax.length - fixture.powerCurve.length).fill(null)
    ]);
    expect(plot.data[2]).toEqual(fixture.powerCurveMax.map((point) => point.bestPowerW));
    expect(plot.data[0]).toHaveLength(23);
    expect(plot.data[0]?.[22]).toBe(21600);

    expect(plot.options.width).toBe(SUMMARY_GRAPH_FALLBACK_WIDTH);
    expect(plot.options.height).toBe(SUMMARY_GRAPH_HEIGHT);
    expect(plot.target).toBe(screen.querySelector(".sb-screen-summary__power-plot"));
  });

  it("attaches no overline, no card and no axes for an empty curve", async () => {
    const screen = await renderDto(withDto({ powerCurve: [] }));
    expect(screen.querySelector(".sb-screen-summary__power-curve")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__power-curve-card")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__power-plot")).toBeNull();
    // The ride graph is still there; only the curve's plot is missing.
    expect(screen.querySelector(".sb-screen-summary__graph")).not.toBeNull();
    expect(plots).toHaveLength(1);
  });

  it("attaches nothing for a single-point curve and mounts the card from two points", async () => {
    const one = await renderDto(withDto({ powerCurve: [{ durationS: 60, bestPowerW: 185 }] }));
    expect(one.querySelector(".sb-screen-summary__power-curve")).toBeNull();
    expect(plots).toHaveLength(1);

    const two = await renderDto(
      withDto({
        powerCurve: [
          { durationS: 60, bestPowerW: 185 },
          { durationS: 120, bestPowerW: 182 }
        ],
        powerCurveMax: []
      })
    );
    expect(two.querySelector(".sb-screen-summary__power-curve")).not.toBeNull();
    expect(plots).toHaveLength(3);
    const curve = plots[2];
    if (curve === undefined) throw new Error("two-point curve plot not created");
    expect(curve.data[0]).toEqual([60, 120]);
    expect(curve.data[1]).toEqual([185, 182]);
    expect(curve.data).toHaveLength(2);
    expect(curve.options.scales?.power?.range).toEqual([0, 200]);
    // No Max curve: no legend row in the card.
    expect(two.querySelector(".sb-screen-summary__power-legend")).toBeNull();
  });

  it("puts the Ride / Max legend above the plot and the mean-max caption under it", async () => {
    const screen = await renderDto(fixtureDto());
    const card = screen.querySelector(".sb-screen-summary__power-curve-card");
    const children = [...(card?.children ?? [])];
    expect(children.map((child) => child.className)).toEqual([
      "sb-screen-summary__power-legend",
      "sb-screen-summary__power-plot",
      "sb-screen-summary__power-caption"
    ]);
    const legend = children[0] as HTMLUListElement;
    expect(legend.tagName).toBe("UL");
    const items = [...legend.querySelectorAll("li.sb-screen-summary__power-legend-item")];
    expect(items).toHaveLength(2);
    expect(items.map((item) => item.textContent)).toEqual(["Ride", "Max"]);
    const swatches = [...legend.querySelectorAll(".sb-screen-summary__power-legend-swatch")];
    expect(swatches.map((swatch) => swatch.getAttribute("data-series"))).toEqual(["ride", "max"]);
    expect(swatches.every((swatch) => swatch.getAttribute("aria-hidden") === "true")).toBe(true);
    const caption = children[2] as HTMLParagraphElement;
    expect(caption.tagName).toBe("P");
    expect(caption.textContent).toBe(t("screens.summary.powerCurve.caption"));
    expect(caption.textContent).toContain("Best average power per duration");
  });

  it("omits the legend when the Max curve is empty or the field is absent, keeping the caption", async () => {
    const empty = await renderDto(withDto({ powerCurveMax: [] }));
    const emptyCard = empty.querySelector(".sb-screen-summary__power-curve-card");
    expect([...(emptyCard?.children ?? [])].map((child) => child.className)).toEqual([
      "sb-screen-summary__power-plot",
      "sb-screen-summary__power-caption"
    ]);
    expect(empty.querySelector(".sb-screen-summary__power-legend")).toBeNull();
    expect(plots[1]?.data).toHaveLength(2);

    const missing = fixtureDto();
    delete (missing as Partial<SummaryDto>).powerCurveMax;
    const bare = await renderDto(missing);
    expect(bare.querySelector(".sb-screen-summary__power-legend")).toBeNull();
    expect(bare.querySelector(".sb-screen-summary__power-caption")).not.toBeNull();
    expect(plots[1]?.data).toHaveLength(2);
  });

  it("mounts the power curve as a ChartPanel (Wide) directly under the graph panel with the covered span as meta", async () => {
    const screen = document.createElement("sb-screen-summary") as ScreenSummary;
    screen.wide = true;
    document.body.append(screen);
    screen.dto = fixtureDto();
    await flush();

    const main = screen.querySelector(".sb-screen-summary__wide-main");
    const sections = [...(main?.children ?? [])].map(
      (child) => child.className.split(/\s+/)[0] ?? ""
    );
    expect(sections.slice(0, 2)).toEqual([
      "sb-screen-summary__wide-chart",
      "sb-screen-summary__wide-power-curve"
    ]);
    // The graph's ChartPanel keeps its single ride graph child.
    expect(screen.querySelectorAll(".sb-screen-summary__wide-chart sb-chart-panel")).toHaveLength(1);
    expect(screen.querySelectorAll("sb-ride-graph")).toHaveLength(1);

    const panels = [...screen.querySelectorAll("sb-chart-panel")];
    expect(panels).toHaveLength(2);
    const panel = panels[1];
    expect(panel?.getAttribute("data-bp")).toBe("wide");
    expect(panel?.querySelector(".sb-chart-panel__label")?.textContent).toBe("Power curve");
    expect(panel?.querySelector(".sb-chart-panel__meta")?.textContent).toBe("1 s – 6 h");
    expect(panel?.querySelector(".sb-chart-panel__axis-unit")?.textContent).toBe("Power (W)");
    const plotEl = panel?.querySelector(".sb-screen-summary__power-plot");
    expect(plotEl?.getAttribute("data-series")).toBe("power");
    expect(plotEl?.getAttribute("aria-label")).toBe("Power curve");

    // The wide section holds the legend, the panel and the caption in order.
    const section = screen.querySelector(".sb-screen-summary__wide-power-curve");
    expect([...(section?.children ?? [])].map((child) => child.className || child.tagName)).toEqual([
      "sb-screen-summary__power-legend",
      "sb-screen-summary__wide-power-panel sb-chart-panel",
      "sb-screen-summary__power-caption"
    ]);

    // The wide plot: 726 x 260 (half the graph's 520), 23 DTO points.
    expect(plots).toHaveLength(2);
    const curve = plots.find((plot) => plot.options.height === POWER_CURVE_WIDE_HEIGHT);
    if (curve === undefined) throw new Error("no wide power curve plot");
    expect(curve.options.width).toBe(POWER_CURVE_WIDE_FALLBACK_WIDTH);
    expect(curve.target).toBe(plotEl);
    expect(curve.data[0]).toHaveLength(23);
    expect(curve.data[0]?.[22]).toBe(21600);
  });

  it("omits the wide legend when the Max curve is empty, keeping the caption and the ride span", async () => {
    const screen = document.createElement("sb-screen-summary") as ScreenSummary;
    screen.wide = true;
    document.body.append(screen);
    screen.dto = withDto({ powerCurveMax: [] });
    await flush();
    const section = screen.querySelector(".sb-screen-summary__wide-power-curve");
    expect([...(section?.children ?? [])].map((child) => child.className || child.tagName)).toEqual([
      "sb-screen-summary__wide-power-panel sb-chart-panel",
      "sb-screen-summary__power-caption"
    ]);
    expect(screen.querySelector(".sb-screen-summary__power-legend")).toBeNull();
    const panel = screen.querySelector(".sb-screen-summary__wide-power-panel");
    expect(panel?.querySelector(".sb-chart-panel__meta")?.textContent).toBe("1 s – 50:00");
    const curve = plots.find((plot) => plot.options.height === POWER_CURVE_WIDE_HEIGHT);
    expect(curve?.data).toHaveLength(2);
  });

  it("attaches no power-curve panel on the laptop for an empty curve", async () => {
    const screen = document.createElement("sb-screen-summary") as ScreenSummary;
    screen.wide = true;
    document.body.append(screen);
    screen.dto = withDto({ powerCurve: [] });
    await flush();
    expect(screen.querySelector(".sb-screen-summary__wide-power-curve")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__wide-chart")).not.toBeNull();
    expect(screen.querySelectorAll("sb-chart-panel")).toHaveLength(1);
    expect(plots).toHaveLength(1);
  });

  it("resizes the power-curve plot when its container reports a new width", async () => {
    const callbacks: Array<() => void> = [];
    class StubResizeObserver {
      constructor(callback: () => void) {
        callbacks.push(callback);
      }
      observe(): void {}
      unobserve(): void {}
      disconnect(): void {}
    }
    vi.stubGlobal("ResizeObserver", StubResizeObserver);
    try {
      const screen = await renderDto(fixtureDto());
      const curve = plots[1];
      const observer = callbacks[1];
      if (curve === undefined || observer === undefined) {
        throw new Error("missing power-curve plot or observer");
      }
      Object.defineProperty(curve.target, "clientWidth", { configurable: true, value: 360 });
      observer();
      expect(curve.setSize).toHaveBeenCalledWith(360, SUMMARY_GRAPH_HEIGHT);
      Object.defineProperty(curve.target, "clientWidth", { configurable: true, value: 0 });
      observer();
      expect(curve.setSize).toHaveBeenCalledTimes(1);
      expect(screen.querySelector(".sb-screen-summary__power-plot")).not.toBeNull();
    } finally {
      vi.unstubAllGlobals();
    }
  });
});

describe("summary ride log — the devices & sync section (issue 550)", () => {
  it("shows one section with a Devices & sync overline, the device chips and one row per destination", async () => {
    const screen = await renderDto(fixtureDto());
    const sections = [...screen.querySelectorAll(".sb-screen-summary__ride-log")];
    expect(sections).toHaveLength(1);
    const section = sections[0] as HTMLElement;

    // The overline is the contract SectionLabel (its h2, uppercased by CSS).
    expect(section.querySelector("sb-section-label h2")?.textContent).toBe("Devices & sync");

    // The device line: one contract DeviceChip per device; the list carries
    // the `Devices used` accessible name.
    const chips = [...section.querySelectorAll("sb-device-chip")];
    expect(chips).toHaveLength(2);
    expect(
      chips.map((chip) => chip.querySelector(".sb-device-chip__label")?.textContent)
    ).toEqual(["Trainer · Wahoo Kickr", "Heart rate · Garmin HRM"]);
    const items = [...section.querySelectorAll(".sb-screen-summary__device")];
    expect(items.map((item) => item.getAttribute("data-role"))).toEqual(["control", "heartRate"]);
    expect(items.map((item) => item.getAttribute("data-device"))).toEqual([
      "ble:aa:bb:cc:dd:ee:ff",
      "ble:11:22:33:44:55:66"
    ]);
    expect(
      section.querySelector(".sb-screen-summary__device-list")?.getAttribute("aria-label")
    ).toBe("Devices used");

    // One destination row: the destination prints once (the old second line
    // is gone); the state is the contract SyncStateChip on the DTO word.
    const rows = [...section.querySelectorAll(".sb-screen-summary__ride-log-row")];
    expect(rows).toHaveLength(1);
    expect(rows[0]?.getAttribute("data-destination")).toBe("Intervals.icu");
    expect(rows[0]?.getAttribute("data-state")).toBe("notConfigured");
    expect(
      rows[0]?.querySelector(".sb-screen-summary__ride-log-destination")?.textContent
    ).toBe("Intervals.icu");
    expect(section.textContent?.split("Intervals.icu").length).toBe(2);
    // The neutral status chip is gone from the summary.
    expect(screen.querySelector("sb-status-chip")).toBeNull();
  });

  it("omits the device line when the ride lists no device and keeps the destination rows", async () => {
    const screen = await renderDto(withDto({ devices: [] }));
    expect(screen.querySelector(".sb-screen-summary__ride-log")).not.toBeNull();
    expect(screen.querySelector(".sb-screen-summary__device-list")).toBeNull();
    expect(screen.querySelectorAll("sb-device-chip")).toHaveLength(0);
    expect(screen.querySelectorAll(".sb-screen-summary__ride-log-row")).toHaveLength(1);
    expect(screen.querySelectorAll(".sb-screen-summary__stat")).toHaveLength(6);
  });

  it("attaches no devices & sync section when the ride has no device, sync entry or upload", async () => {
    const screen = await renderDto(withDto({ devices: [], sync: [], uploads: [] }));
    expect(screen.querySelector(".sb-screen-summary__ride-log")).toBeNull();
    expect(screen.querySelector("sb-device-chip")).toBeNull();
    expect(screen.querySelector("sb-sync-state-chip")).toBeNull();
  });

  it("labels a role with the catalogue word, keeps an unknown role and drops an empty name", () => {
    expect(summaryDeviceRoleLabel("control")).toBe("Trainer");
    expect(summaryDeviceRoleLabel("heartRate")).toBe("Heart rate");
    expect(summaryDeviceRoleLabel("source")).toBe("source");
    expect(deviceChipLabel({ role: "control", name: "Kickr" })).toBe("Trainer · Kickr");
    expect(deviceChipLabel({ role: "control", name: "  " })).toBe("Trainer");
    expect(deviceChipLabel({ role: "source", name: "Zwift" })).toBe("source · Zwift");
  });
});

describe("summary ride log states (issue 550 states table, WKT-23, SYNC-07)", () => {
  const words: Array<[string, string]> = [
    ["notConfigured", "Not configured"],
    ["localOnly", "Local only"],
    ["pending", "Pending"],
    ["queued", "Queued"],
    ["uploading", "Uploading"],
    ["synced", "Synced"],
    ["conflict", "Conflict"],
    ["failed", "Failed"]
  ];

  for (const [word, label] of words) {
    it(`renders the ${word} state on the contract SyncStateChip with the word ${label}`, async () => {
      const screen = await renderDto(
        withDto({
          sync: [{ destination: "Intervals.icu", state: word, nextAttemptAtEpochMs: null }],
          uploads: []
        })
      );
      const row = screen.querySelector(".sb-screen-summary__ride-log-row");
      expect(row?.getAttribute("data-state")).toBe(word);
      const chip = row?.querySelector("sb-sync-state-chip");
      expect(chip).not.toBeNull();
      expect(chip?.getAttribute("data-state")).toBe(word);
      expect(chip?.querySelector(".sb-sync-state-chip__label")?.textContent).toBe(label);
      expect(screen.querySelector("sb-status-chip")).toBeNull();
    });
  }

  it("prints not configured for a never-configured destination, never an error", async () => {
    const screen = await renderDto(fixtureDto());
    const text = (screen.querySelector(".sb-screen-summary__ride-log")?.textContent ?? "").toLowerCase();
    expect(text).toContain("not configured");
    expect(text).not.toContain("error");
    expect(text).not.toContain("failed");
    expect(text).not.toContain("conflict");
  });

  it("renders one row per destination in the summary's order", async () => {
    const screen = await renderDto(
      withDto({
        sync: [
          { destination: "Intervals.icu", state: "notConfigured", nextAttemptAtEpochMs: null },
          { destination: "Strava", state: "notConfigured", nextAttemptAtEpochMs: null }
        ],
        uploads: []
      })
    );
    const rows = [...screen.querySelectorAll(".sb-screen-summary__ride-log-row")];
    expect(rows.map((row) => row.getAttribute("data-destination"))).toEqual([
      "Intervals.icu",
      "Strava"
    ]);
    expect(
      rows.map((row) => row.querySelector(".sb-sync-state-chip__label")?.textContent)
    ).toEqual(["Not configured", "Not configured"]);
  });

  // V17-5 (Operator finding 5, 2026-12-25): an old ride finished before
  // Intervals.icu was set up is not `Not configured` once the key is saved —
  // the DTO carries the ride's own word and the row prints it.
  it("prints the ride's own word, never not configured, once the destination is configured", async () => {
    const localOnly = await renderDto(
      withDto({
        sync: [{ destination: "Intervals.icu", state: "localOnly", nextAttemptAtEpochMs: null }],
        uploads: []
      })
    );
    const localRows = [...localOnly.querySelectorAll(".sb-screen-summary__ride-log-row")];
    expect(localRows).toHaveLength(1);
    expect(localRows[0]?.getAttribute("data-state")).toBe("localOnly");
    expect(
      localRows[0]?.querySelector("sb-sync-state-chip .sb-sync-state-chip__label")?.textContent
    ).toBe("Local only");
    const localText = localOnly.querySelector(".sb-screen-summary__ride-log")?.textContent ?? "";
    expect(localText).not.toContain("Not configured");
    expect(localText.toLowerCase()).not.toContain("not configured");

    const pending = await renderDto(
      withDto({
        sync: [
          { destination: "Intervals.icu", state: "pending", nextAttemptAtEpochMs: 1_797_451_200_000 }
        ],
        uploads: []
      })
    );
    const pendingRow = pending.querySelector(".sb-screen-summary__ride-log-row");
    expect(pendingRow?.getAttribute("data-state")).toBe("pending");
    expect(
      pendingRow?.querySelector("sb-sync-state-chip .sb-sync-state-chip__label")?.textContent
    ).toBe("Pending");
    const pendingText = pending.querySelector(".sb-screen-summary__ride-log")?.textContent ?? "";
    expect(pendingText).not.toContain("Not configured");
  });
});

describe("summary ride log facts and audit link (issue 550, UI-39, SYNC-01)", () => {
  const upload = {
    destination: "intervals",
    externalId: "statsbiker:ride-7f3a",
    remoteId: "8f3c2a1",
    uploadedAtEpochMs: 1797345900000
  };

  it("unions sync and uploads into one row per destination and prints the facts line once", async () => {
    const screen = await renderDto(
      withDto({
        sync: [{ destination: "Intervals.icu", state: "conflict", nextAttemptAtEpochMs: null }],
        uploads: [upload]
      })
    );
    const rows = [...screen.querySelectorAll(".sb-screen-summary__ride-log-row")];
    expect(rows).toHaveLength(1);
    const row = rows[0] as HTMLElement;
    expect(row.getAttribute("data-destination")).toBe("Intervals.icu");
    expect(row.getAttribute("data-state")).toBe("conflict");
    expect(row.querySelector(".sb-screen-summary__ride-log-destination")?.textContent).toBe(
      "Intervals.icu"
    );
    const facts = row.querySelector(".sb-screen-summary__ride-log-facts");
    expect(facts?.textContent).toBe(`remote 8f3c2a1 · ${uploadTimeText(upload)}`);
    expect(facts?.textContent).toMatch(/^remote 8f3c2a1 · \d{1,2} [A-Z][a-z]{2} · \d{2}:\d{2}$/);

    // The per-ride audit link sits in the trailing cell, its accessible name
    // carries the destination and the click emits the routed action.
    const link = row.querySelector<HTMLButtonElement>(".sb-screen-summary__ride-log-audit");
    expect(link?.textContent).toBe("Audit log ›");
    expect(link?.getAttribute("aria-label")).toBe("Audit log for this ride · Intervals.icu");
    const routed: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object") routed.push({ ...detail });
    });
    click(link);
    expect(routed).toEqual([
      { name: SUMMARY_ACTIONS.auditLog, route: "audit", rideId: fixtureDto().rideId }
    ]);
  });

  it("prints not uploaded yet without an upload entry and attaches no audit link", async () => {
    const screen = await renderDto(
      withDto({
        sync: [{ destination: "Intervals.icu", state: "pending", nextAttemptAtEpochMs: null }],
        uploads: []
      })
    );
    const row = screen.querySelector(".sb-screen-summary__ride-log-row");
    expect(row?.querySelector(".sb-screen-summary__ride-log-facts")?.textContent).toBe(
      "not uploaded yet"
    );
    expect(row?.querySelector(".sb-screen-summary__ride-log-audit")).toBeNull();
  });

  it("prints not uploaded yet beside the upload time when the upload carries no remote id", async () => {
    const screen = await renderDto(withDto({ uploads: [{ ...upload, remoteId: null }] }));
    const facts = screen.querySelector(".sb-screen-summary__ride-log-facts");
    expect(facts?.textContent).toBe(`not uploaded yet · ${uploadTimeText(upload)}`);
    expect(uploadRemoteText({ remoteId: "  " })).toBe("not uploaded yet");
    expect(uploadDestinationText({ destination: "intervals" })).toBe("Intervals.icu");
    expect(uploadTimeText({ uploadedAtEpochMs: null })).toBe("");
  });

  it("attaches the section for uploads alone: the upload's own state and the audit link", async () => {
    const screen = await renderDto(withDto({ sync: [], uploads: [upload] }));
    const rows = [...screen.querySelectorAll(".sb-screen-summary__ride-log-row")];
    expect(rows).toHaveLength(1);
    expect(rows[0]?.getAttribute("data-state")).toBe("synced");
    expect(rows[0]?.querySelector(".sb-sync-state-chip__label")?.textContent).toBe("Synced");
    expect(rows[0]?.querySelector(".sb-screen-summary__ride-log-audit")).not.toBeNull();
  });

  it("gives every destination its own audit link accessible name", async () => {
    const stravaUpload = { ...upload, destination: "strava", remoteId: "9a1b2c3" };
    const screen = await renderDto(withDto({ sync: [], uploads: [upload, stravaUpload] }));
    const links = [
      ...screen.querySelectorAll<HTMLButtonElement>(".sb-screen-summary__ride-log-audit")
    ];
    expect(links.map((link) => link.getAttribute("aria-label"))).toEqual([
      "Audit log for this ride · Intervals.icu",
      "Audit log for this ride · Strava"
    ]);
  });

  it("shows the ride log in the wide side column card too", async () => {
    const screen = await renderDto(withDto({ uploads: [upload] }));
    screen.wide = true;
    await flush();
    const side = screen.querySelector(".sb-screen-summary__wide-side");
    expect(side?.querySelectorAll(".sb-screen-summary__ride-log")).toHaveLength(1);
    expect(side?.querySelectorAll(".sb-screen-summary__ride-log-row")).toHaveLength(1);
    expect(side?.querySelector(".sb-screen-summary__ride-log-audit")?.textContent).toBe(
      "Audit log ›"
    );
  });

  it("maps the ride-log helpers: destination key, facts line, state and the destination union", () => {
    expect(rideLogDestination("intervals")).toBe("Intervals.icu");
    expect(rideLogDestination("Intervals.icu")).toBe("Intervals.icu");
    expect(rideLogDestination("mystery")).toBe("mystery");
    expect(rideLogFacts(null)).toBe("not uploaded yet");
    expect(rideLogFacts({ remoteId: "8f3c2a1", uploadedAtEpochMs: null })).toBe("remote 8f3c2a1");
    expect(rideLogState(null, null)).toBe("pending");
    expect(rideLogState(null, upload)).toBe("synced");
    expect(rideLogState(null, { ...upload, remoteId: "  " })).toBe("pending");
    expect(
      rideLogState(
        { destination: "Intervals.icu", state: "conflict", nextAttemptAtEpochMs: null },
        upload
      )
    ).toBe("conflict");

    const rows = summaryRideLogRows(
      withDto({
        sync: [
          { destination: "Intervals.icu", state: "conflict", nextAttemptAtEpochMs: null },
          { destination: "Intervals.icu", state: "failed", nextAttemptAtEpochMs: null }
        ],
        uploads: [
          upload,
          { ...upload, remoteId: "second" },
          { ...upload, destination: "strava" }
        ]
      })
    );
    expect(rows.map((row) => row.destination)).toEqual(["Intervals.icu", "Strava"]);
    expect(rows[0]?.state).toBe("conflict");
    expect(rows[0]?.upload?.remoteId).toBe("8f3c2a1");
    expect(rows[1]?.state).toBe("synced");
    expect(
      summaryRideLogRows(
        withDto({ sync: null as unknown as [], uploads: null as unknown as [] })
      )
    ).toEqual([]);
  });
});

describe("summary Quit and Done (PLT-16, DATA-02, WKT-23)", () => {
  it("shows Quit in the header and Done as the one primary once finalised", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen } = mountScreen();
    await flush();

    const header = screen.querySelector("sb-screen-header-phone");
    const action = header?.querySelector<HTMLButtonElement>(".sb-screen-header-phone__action");
    expect(action?.hidden).toBe(false);
    expect(action?.getAttribute("aria-label")).toBe("Quit");
    expect(header?.querySelector(".sb-screen-header-phone__action-glyph")?.textContent).toBe(
      "Quit"
    );
    // No back control on 05 Summary.
    expect(
      header?.querySelector<HTMLButtonElement>(".sb-screen-header-phone__back")?.hidden
    ).toBe(true);

    // One primary, labelled Done.
    const primaries = [...screen.querySelectorAll("sb-button-primary")];
    expect(primaries).toHaveLength(1);
    expect(primaries[0]?.textContent?.trim()).toBe("Done");
    expect(screen.querySelectorAll("sb-button-secondary")).toHaveLength(0);
  });

  it("routes both Done and Quit to home without discarding anything", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen, routed } = mountScreen();
    await flush();

    click(screen.querySelector("sb-button-primary"));
    await flush();
    expect(routed).toEqual([{ name: SUMMARY_ACTIONS.done, route: "home", target: screen }]);

    click(screen.querySelector("sb-screen-header-phone .sb-screen-header-phone__action"));
    await flush();
    expect(routed).toEqual([
      { name: SUMMARY_ACTIONS.done, route: "home", target: screen },
      { name: SUMMARY_ACTIONS.quit, route: "home", target: screen }
    ]);
    // The screen never dropped its content: the ride summary is still on
    // screen until the shell navigates (nothing is discarded).
    expect(screen.querySelectorAll(".sb-screen-summary__stat")).toHaveLength(6);
    expect(screen.querySelector("sb-button-primary")?.textContent?.trim()).toBe("Done");
  });

  it("shows no Done and no Quit before the ride is finalised", async () => {
    const screen = await renderDto(withDto({ finalised: false }));

    expect(screen.querySelector("sb-button-primary")).toBeNull();
    expect(screen.querySelectorAll("sb-button-primary")).toHaveLength(0);
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__footer")?.hidden).toBe(true);
    const action = screen.querySelector<HTMLButtonElement>(
      "sb-screen-header-phone .sb-screen-header-phone__action"
    );
    expect(action?.hidden).toBe(true);
    expect(screen.textContent).not.toContain("Quit");
    expect(screen.textContent).not.toContain("Done");

    // And a stray done / quit action is not routed before finalise.
    const routed: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && "route" in detail) routed.push({ ...detail });
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SUMMARY_ACTIONS.done }, bubbles: true })
    );
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SUMMARY_ACTIONS.quit }, bubbles: true })
    );
    await flush();
    expect(routed).toEqual([]);

    // Once the DTO turns finalised the actions appear.
    screen.dto = withDto({ finalised: true });
    await flush();
    expect(screen.querySelector("sb-button-primary")?.textContent?.trim()).toBe("Done");
    expect(
      screen.querySelector<HTMLButtonElement>(
        "sb-screen-header-phone .sb-screen-header-phone__action"
      )?.hidden
    ).toBe(false);
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__footer")?.hidden).toBe(false);
  });

  it("offers no export on any band: the header ⋯ is the one entry and its menu starts closed (UI-28)", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen } = mountScreen();
    await flush();

    // No export affordance is rendered on the screen while the menu is closed.
    const text = (screen.textContent ?? "").toLowerCase();
    expect(text).not.toContain("export");
    expect(screen.querySelectorAll("[data-action=\"export\"]")).toHaveLength(0);
    // The only actions on the screen are the header Quit and the one primary
    // Done (the hidden error state's Retry is not rendered).
    const visibleButtons = [...screen.querySelectorAll("button")].filter(
      (button) => !(button as HTMLButtonElement).hidden
    );
    expect(visibleButtons).toHaveLength(1);
    expect(screen.querySelectorAll("sb-button-primary")).toHaveLength(1);

    // The ⋯ sits in the header row right of the ScreenHeaderPhone (UI-28).
    const trigger = screen.querySelector(".sb-screen-summary__header > sb-menu-button");
    expect(trigger).not.toBeNull();
    expect(trigger?.getAttribute("aria-label")).toBe(t("screens.summary.menu.label"));
    expect(screen.querySelector("sb-menu")?.hasAttribute("open")).toBe(false);
  });
});

describe("phone overflow menu (UI-28, menu-overlay.md, DATA-05 entry)", () => {
  it("opens from the ⋯ with the one row Export ride · FIT and emits export with the ride id", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen, own } = mountScreen();
    await flush();

    const trigger = screen.querySelector<HTMLElement>(".sb-screen-summary__header > sb-menu-button");
    const menu = screen.querySelector("sb-menu") as SbMenu;
    if (trigger === null || menu === null) throw new Error("menu trigger missing");
    expect(menu.open).toBe(false);

    click(trigger);
    await flush();
    expect(menu.open).toBe(true);
    expect(screen.menuOpen).toBe(true);
    const rows = [...screen.querySelectorAll(".sb-menu__row")];
    expect(rows).toHaveLength(1);
    expect(rows[0]?.textContent).toBe("Export ride · FIT");
    expect(rows[0]?.getAttribute("data-action")).toBe(SUMMARY_ACTIONS.export);
    expect(rows[0]?.getAttribute("role")).toBe("menuitem");
    expect(menu.querySelector(".sb-menu__card")?.getAttribute("aria-label")).toBe(
      t("screens.summary.menu.label")
    );

    click(rows[0]);
    await flush();
    expect(menu.open).toBe(false);
    expect(screen.menuOpen).toBe(false);
    const exports = own.filter((action) => action.name === SUMMARY_ACTIONS.export);
    expect(exports).toEqual([
      { name: SUMMARY_ACTIONS.export, rideId: fixtureDto().rideId }
    ]);
  });

  it("opens the export flow as the phone bottom sheet from the ⋯ row and closes it on Cancel (UI-29)", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen, own } = mountScreen();
    await flush();

    click(screen.querySelector(".sb-screen-summary__header > sb-menu-button"));
    await flush();
    click(screen.querySelector(".sb-menu__row"));
    await flush();

    expect(own.filter((action) => action.name === SUMMARY_ACTIONS.export)).toEqual([
      { name: SUMMARY_ACTIONS.export, rideId: fixtureDto().rideId }
    ]);
    const flow = screen.querySelector("sb-export-flow");
    expect(flow).not.toBeNull();
    expect(flow?.getAttribute("data-layout")).toBe("sheet");
    expect(flow?.querySelector(".sb-export-flow__contents")?.textContent).toBe(
      "50:00 · 2,997 samples · 6 laps · FTP 225 W · HR max 185"
    );
    expect(flow?.querySelector(".sb-export-flow__submit")?.textContent).toBe("Export FIT");

    click(flow?.querySelector(".sb-export-flow__header-cancel"));
    await flush();
    expect(screen.querySelector("sb-export-flow")).toBeNull();
  });

  it("closes on the scrim tap and on Escape without emitting export", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen, own } = mountScreen();
    await flush();

    const trigger = screen.querySelector<HTMLElement>(".sb-screen-summary__header > sb-menu-button");
    const menu = screen.querySelector("sb-menu") as SbMenu;
    if (trigger === null || menu === null) throw new Error("menu trigger missing");

    click(trigger);
    await flush();
    expect(menu.open).toBe(true);
    click(menu.querySelector(".sb-menu__scrim"));
    await flush();
    expect(menu.open).toBe(false);
    expect(screen.querySelectorAll(".sb-menu__row")).toHaveLength(0);

    click(trigger);
    await flush();
    expect(menu.open).toBe(true);
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(menu.open).toBe(false);

    expect(own.filter((action) => action.name === SUMMARY_ACTIONS.export)).toEqual([]);
  });

  it("hides the ⋯ on an unfinished ride and ignores stray menu and export actions", async () => {
    const screen = await renderDto(withDto({ finalised: false }));

    const trigger = screen.querySelector<HTMLElement>(".sb-screen-summary__header > sb-menu-button");
    expect(trigger?.hidden).toBe(true);
    const menu = screen.querySelector("sb-menu") as SbMenu;
    expect(menu.open).toBe(false);

    const own: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object" && event.target === screen) {
        own.push({ ...detail });
      }
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SUMMARY_ACTIONS.menu }, bubbles: true })
    );
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SUMMARY_ACTIONS.export }, bubbles: true })
    );
    await flush();
    expect(menu.open).toBe(false);
    // No re-emitted export with a ride id (the dispatched ones carry none).
    expect(
      own.filter((action) => action.name === SUMMARY_ACTIONS.export && "rideId" in action)
    ).toEqual([]);
  });

  it("keeps the ⋯ menu off the wide L04 Summary (UI-21: Quit, Delete…, Export and Done only)", async () => {
    const screen = document.createElement("sb-screen-summary") as ScreenSummary;
    screen.setHeaderAction = vi.fn();
    screen.wide = true;
    document.body.append(screen);
    screen.dto = fixtureDto();
    await flush();

    expect(screen.querySelector("sb-menu-button")).toBeNull();
    expect(screen.querySelector("sb-menu")).toBeNull();
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SUMMARY_ACTIONS.menu }, bubbles: true })
    );
    await flush();
    expect(screen.menuOpen).toBe(false);
    expect(screen.querySelectorAll(".sb-menu__row")).toHaveLength(0);
  });
});

describe("historical summary — 05 Summary as a past ride (UI-28, DATA-03/04)", () => {
  interface HistoricalMount {
    root: HTMLElement;
    screen: ScreenSummary;
    routed: Array<Record<string, unknown>>;
    own: Array<Record<string, unknown>>;
    calls: Array<{ command: string; args: unknown }>;
  }

  function mountHistorical(rideId = "ride-7f3a"): HistoricalMount {
    const root = document.createElement("div");
    document.body.append(root);
    const calls: Array<{ command: string; args: unknown }> = [];
    const fixture = createFixtureTransport("default");
    setTransport((command, args) => {
      calls.push({ command, args });
      return fixture(command, args);
    });
    const ctx: ScreenContext = { route: "summary", navigate: vi.fn(), rideId };
    Summary.mount(root, ctx);
    const screen = root.querySelector("sb-screen-summary") as ScreenSummary;
    const routed: Array<Record<string, unknown>> = [];
    const own: Array<Record<string, unknown>> = [];
    root.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail === null || typeof detail !== "object") return;
      if ("route" in detail) routed.push({ ...detail, target: event.target });
      if (event.target === screen) own.push({ ...detail });
    });
    return { root, screen, routed, own, calls };
  }

  it("reads ride_detail for the requested ride id and renders the same summary blocks as Ride details", async () => {
    const { screen, calls } = mountHistorical();
    await flush();

    const details = calls.filter((call) => call.command === "ride_detail");
    expect(details).toHaveLength(1);
    expect(details[0]?.args).toEqual({ rideId: "ride-7f3a" });
    expect(calls.filter((call) => call.command === "ride_summary")).toHaveLength(0);

    expect(screen.historical).toBe(true);
    expect(screen.getAttribute("data-mode")).toBe("historical");
    expect(screen.getAttribute("data-ride-id")).toBe("ride-7f3a");
    expect(screen.getAttribute("data-route")).toBe("summary");
    // The one ride screen: opened from History it is titled `Ride details`.
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.rideDetail.title")
    );
    // The phone header keeps the title alone; the meta is the laptop header's.
    expect(screen.querySelector(".sb-screen-header-phone__subtitle")?.textContent ?? "").toBe("");

    // The same blocks read-only: six stats, seven zones, the interval table,
    // the graph, the devices, the sync row and the ride-details block.
    expect(
      [...screen.querySelectorAll(".sb-screen-summary__stat-value")].map((node) => node.textContent)
    ).toEqual(["50:00", "171 W", "207 W", "512 kJ", "87 rpm", "142 bpm"]);
    expect(screen.querySelectorAll(".sb-screen-summary__zones sb-zone-row")).toHaveLength(7);
    // The heart-rate block uses the same ZoneRow component: five bands.
    expect(screen.querySelectorAll(".sb-screen-summary__hr-zones sb-zone-row")).toHaveLength(5);
    expect(screen.querySelectorAll(".sb-screen-summary__interval-row")).toHaveLength(7);
    expect(screen.querySelectorAll(".sb-screen-summary__plot")).toHaveLength(1);
    expect(plots).toHaveLength(2);
    expect(
      [...screen.querySelectorAll("sb-device-chip .sb-device-chip__label")].map(
        (node) => node.textContent
      )
    ).toEqual(["Trainer · Wahoo Kickr", "Heart rate · Garmin HRM"]);
    expect(screen.querySelectorAll(".sb-screen-summary__ride-log-row")).toHaveLength(1);
    // The past ride closes on the interval (laps) table too (finding 6, issue
    // 552) and the HR block sits directly after the power zones (issue 548).
    expect(bodyBlockOrder(screen)).toEqual([
      "stats",
      "zones",
      "hr-zones",
      "graph",
      "power-curve",
      "details",
      "ride-log",
      "intervals"
    ]);
    // The snapshot line and the ANA-10 rule sentence are gone from the ride
    // page (operator finding 4, v0.1.25, 2026-12-29).
    expect(screen.querySelector(".sb-screen-summary__snapshot")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__rule")).toBeNull();
    expect(screen.textContent ?? "").not.toContain("Snapshot in this ride");
    expect(screen.textContent ?? "").not.toContain("computed from this snapshot");
    expect(screen.querySelectorAll(".sb-screen-summary__hr-zones sb-zone-row")).toHaveLength(5);
  });

  it("shows Back as the one control — no Quit, no Done — and routes it to History", async () => {
    const { screen, routed } = mountHistorical();
    await flush();

    // The header action slot stays empty: no Quit in historical mode.
    const action = screen.querySelector<HTMLButtonElement>(
      "sb-screen-header-phone .sb-screen-header-phone__action"
    );
    expect(action?.hidden).toBe(true);
    expect(screen.textContent).not.toContain("Quit");

    // Done is gone; Back is the one control in the footer band.
    expect(screen.querySelectorAll("sb-button-primary")).toHaveLength(0);
    const backs = [...screen.querySelectorAll("sb-button-secondary")];
    expect(backs).toHaveLength(1);
    expect(backs[0]?.textContent?.trim()).toBe("Back");
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__footer")?.hidden).toBe(false);
    expect(screen.textContent).not.toContain("Done");

    click(backs[0]);
    await flush();
    expect(routed).toEqual([
      { name: SUMMARY_ACTIONS.back, route: "history", target: screen }
    ]);

    // Quit/Done/delete mean nothing in historical mode even on a finalised ride.
    for (const name of [SUMMARY_ACTIONS.done, SUMMARY_ACTIONS.quit, SUMMARY_ACTIONS.delete]) {
      screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name }, bubbles: true }));
    }
    await flush();
    expect(routed).toHaveLength(1);
  });

  it("emits export with the requested ride id from the ⋯ menu", async () => {
    const { screen, own } = mountHistorical("ride-from-history");
    await flush();

    expect(screen.getAttribute("data-ride-id")).toBe("ride-from-history");
    const trigger = screen.querySelector<HTMLElement>(".sb-screen-summary__header > sb-menu-button");
    if (trigger === null) throw new Error("menu trigger missing");
    expect(trigger.hidden).toBe(false);
    click(trigger);
    await flush();
    const rows = [...screen.querySelectorAll(".sb-menu__row")];
    expect(rows).toHaveLength(1);
    expect(rows[0]?.textContent).toBe("Export ride · FIT");

    click(rows[0]);
    await flush();
    expect(own.filter((action) => action.name === SUMMARY_ACTIONS.export)).toEqual([
      { name: SUMMARY_ACTIONS.export, rideId: "ride-from-history" }
    ]);
  });

  it("renders the heart-rate zone block with the power block's anatomy (issue 548)", async () => {
    const { screen } = mountHistorical();
    await flush();

    const block = screen.querySelector(".sb-screen-summary__hr-zones");
    expect(block).not.toBeNull();
    // The one shared block class with the power zones.
    expect(block?.classList.contains("sb-screen-summary__zone-block")).toBe(true);
    expect(screen.querySelector(".sb-screen-summary__zones")?.className ?? "").toContain(
      "sb-screen-summary__zone-block"
    );
    // 1. Overline, the existing catalogue key.
    expect(block?.querySelector("sb-section-label")?.textContent?.trim()).toBe(
      "Time in heart-rate zones"
    );
    // 2. Static stacked bar on the band words h1 … h5, time-proportional.
    const bar = block?.querySelector("sb-zone-progress-bar");
    expect(bar?.hasAttribute("static")).toBe(true);
    const segments = [...(bar?.querySelectorAll(".sb-zone-progress-bar__segment") ?? [])];
    expect(segments.map((node) => node.getAttribute("data-zone"))).toEqual([
      "h1",
      "h2",
      "h3",
      "h4",
      "h5"
    ]);
    expect(
      segments.map((node) => (node as HTMLElement).style.getPropertyValue("flex-grow"))
    ).toEqual(["120", "300", "420", "240", "60"]);
    // 3. Legend key: band tag + percent range, one ZoneLegendItem per band.
    const legends = [...(block?.querySelectorAll("sb-zone-legend-item") ?? [])];
    expect(legends.map((node) => node.getAttribute("data-zone"))).toEqual([
      "h1",
      "h2",
      "h3",
      "h4",
      "h5"
    ]);
    expect(legends.map((node) => node.querySelector(".sb-zone-legend-item__label")?.textContent)).toEqual([
      "Z1 50–60 %",
      "Z2 60–70 %",
      "Z3 70–80 %",
      "Z4 80–90 %",
      "Z5 90–100 %"
    ]);
    // 4. The phone table: the same ZoneRow contract, band variant — two-line
    //    label, share track and share text from the DTO's sharePermille.
    const rows = [...(block?.querySelectorAll("sb-zone-row") ?? [])];
    expect(rows).toHaveLength(5);
    expect(rows.map((node) => node.getAttribute("data-zone"))).toEqual([
      "h1",
      "h2",
      "h3",
      "h4",
      "h5"
    ]);
    expect(rows.map((node) => node.querySelector(".sb-zone-row__name")?.textContent)).toEqual([
      "Z1 50–60 %",
      "Z2 60–70 %",
      "Z3 70–80 %",
      "Z4 80–90 %",
      "Z5 90–100 %"
    ]);
    expect(rows.map((node) => node.querySelector(".sb-zone-row__range")?.textContent)).toEqual([
      "93–111 bpm",
      "111–130 bpm",
      "130–148 bpm",
      "148–167 bpm",
      "167–185 bpm"
    ]);
    expect(rows.map((node) => node.querySelector(".sb-zone-row__time")?.textContent)).toEqual([
      "02:00",
      "05:00",
      "07:00",
      "04:00",
      "01:00"
    ]);
    expect(rows.map((node) => node.querySelector(".sb-zone-row__pct")?.textContent)).toEqual([
      "11 %",
      "26 %",
      "37 %",
      "21 %",
      "5 %"
    ]);
    expect([
      ...rows.map((node) =>
        (node.querySelector(".sb-zone-row__share-fill") as HTMLElement | null)?.style.getPropertyValue(
          "width"
        )
      )
    ]).toEqual(["10.5%", "26.3%", "36.8%", "21.1%", "5.3%"]);
    // No bespoke neutral list row remains.
    expect(screen.querySelector(".sb-screen-summary__hr-zone")).toBeNull();
    // The live summary read carries no bands: the block is not attached there.
    const liveScreen = await renderDto(fixtureDto());
    expect(liveScreen.querySelector(".sb-screen-summary__hr-zones")).toBeNull();
    expect(liveScreen.querySelector("[data-zone-index]")).toBeNull();
  });

  it("keeps a zero-duration HR band in the static bar and reads sharePermille from the DTO (issue 548)", async () => {
    const compact = document.createElement("sb-screen-summary") as ScreenSummary;
    document.body.append(compact);
    compact.historical = true;
    // Band 1 holds no time; band 2 holds 10 minutes. The DTO's sharePermille
    // (0 / 400 / …) deliberately disagrees with the duration ratio, so the
    // share text and the share track prove they read the DTO, not the time.
    compact.dto = withDto({
      hrZoneTimes: [
        {
          index: 1,
          lowPercent: 50,
          highPercent: 60,
          lowBpm: 93,
          highBpm: 111,
          durationMs: 0,
          sharePermille: 0
        },
        {
          index: 2,
          lowPercent: 60,
          highPercent: 70,
          lowBpm: 111,
          highBpm: 130,
          durationMs: 600000,
          sharePermille: 400
        },
        {
          index: 3,
          lowPercent: 70,
          highPercent: 80,
          lowBpm: 130,
          highBpm: 148,
          durationMs: 600000,
          sharePermille: 600
        }
      ]
    });
    await flush();

    const block = compact.querySelector(".sb-screen-summary__hr-zones");
    const segments = [...(block?.querySelectorAll(".sb-zone-progress-bar__segment") ?? [])];
    // The zero-duration band keeps its segment node (the stylesheet's static
    // 2 px floor, style-guide §13 rule 4, keeps it visible at 390).
    expect(segments.map((node) => node.getAttribute("data-zone"))).toEqual(["h1", "h2", "h3"]);
    expect(segments.map((node) => (node as HTMLElement).style.getPropertyValue("flex-grow"))).toEqual([
      "0",
      "600",
      "600"
    ]);
    expect(block?.querySelector("sb-zone-progress-bar")?.hasAttribute("static")).toBe(true);
    const rows = [...(block?.querySelectorAll("sb-zone-row") ?? [])];
    expect(rows.map((node) => node.querySelector(".sb-zone-row__pct")?.textContent)).toEqual([
      "0 %",
      "40 %",
      "60 %"
    ]);
    expect(
      rows.map((node) =>
        (node.querySelector(".sb-zone-row__share-fill") as HTMLElement | null)?.style.getPropertyValue(
          "width"
        )
      )
    ).toEqual(["0%", "40%", "60%"]);
    expect(rows.map((node) => node.querySelector(".sb-zone-row__time")?.textContent)).toEqual([
      "00:00",
      "10:00",
      "10:00"
    ]);
  });

  it("renders the error state and retries ride_detail from its Retry action", async () => {
    const fixture = createFixtureTransport("default");
    let calls = 0;
    const transport: Transport = (command, args) => {
      if (command === "ride_detail") {
        calls += 1;
        if (calls === 1) {
          return Promise.reject({ message: "detail read failed", retryable: true });
        }
      }
      return fixture(command, args);
    };
    setTransport(transport);

    const root = document.createElement("div");
    document.body.append(root);
    Summary.mount(root, { route: "summary", navigate: vi.fn(), rideId: "ride-7f3a" });
    await flush();
    const screen = root.querySelector("sb-screen-summary") as ScreenSummary;

    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__body")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__footer")?.hidden).toBe(true);
    const errorView = root.querySelector("sb-empty-state");
    expect(errorView?.textContent).toContain("detail read failed");

    click(root.querySelector(".sb-empty-state__action"));
    await flush();
    expect(calls).toBe(2);
    expect(screen.querySelector(".sb-screen-summary__stat-value")?.textContent).toBe("50:00");
    expect(screen.querySelector("sb-button-secondary")?.textContent?.trim()).toBe("Back");
  });
});

describe("summary helpers", () => {
  it("builds the HR band key, label, bar segments and row view from the DTO only (issue 548)", () => {
    const bands = [
      { index: 1, lowPercent: 50, highPercent: 60, lowBpm: 93, highBpm: 111, durationMs: 120000, sharePermille: 105 },
      { index: 2, lowPercent: 60, highPercent: 70, lowBpm: 111, highBpm: 130, durationMs: 300000, sharePermille: 263 },
      { index: 3, lowPercent: 70, highPercent: 80, lowBpm: 130, highBpm: 148, durationMs: 420000, sharePermille: 368 },
      { index: 4, lowPercent: 80, highPercent: 90, lowBpm: 148, highBpm: 167, durationMs: 240000, sharePermille: 211 },
      { index: 5, lowPercent: 90, highPercent: 100, lowBpm: 167, highBpm: 185, durationMs: 60000, sharePermille: 53 }
    ];
    const band = bands[2];
    if (band === undefined) throw new Error("band missing");
    expect(hrZoneKey(band)).toBe("h3");
    expect(hrZoneBandTitle(band)).toBe("Z3 70–80 %");
    expect(hrZoneBarSegments(bands).map((segment) => segment.zone)).toEqual([
      "h1",
      "h2",
      "h3",
      "h4",
      "h5"
    ]);
    expect(hrZoneBarSegments(bands)[2]?.durationS).toBe(420);
    expect(hrZoneRowView(band)).toEqual({
      zone: "h3",
      name: "Z3 70–80 %",
      range: "130–148 bpm",
      time: "07:00",
      pct: "37 %",
      sharePermille: 368
    });
  });

  it("builds the four wide HR columns on the 380 / 240 / 200 / 180 plan (issue 548)", () => {
    expect(WIDE_HR_ZONE_COLUMNS.map((column) => column.key)).toEqual([
      "band",
      "bpm",
      "time",
      "share"
    ]);
    expect(WIDE_HR_ZONE_PLAN_TOTAL).toBe(1000);
    expect(WIDE_HR_ZONE_COLUMNS.map((column) => wideHrZoneColumnWidth(column.plan))).toEqual([
      "38.0000%",
      "24.0000%",
      "20.0000%",
      "18.0000%"
    ]);
    const band = {
      index: 5,
      lowPercent: 90,
      highPercent: 100,
      lowBpm: 167,
      highBpm: 185,
      durationMs: 60000,
      sharePermille: 53
    };
    expect(wideHrZoneCells(band)).toEqual({
      band: "Z5 90–100 %",
      bpm: "167–185 bpm",
      time: "01:00",
      share: "5 %"
    });
  });

  it("builds the six statistics in WKT-23 order and formats nulls as N.A.", () => {
    const stats = summaryStats(fixtureDto());
    expect(stats.map((stat) => stat.key)).toEqual([
      "duration",
      "avgPower",
      "maxPower",
      "work",
      "cadence",
      "heartRate"
    ]);
    expect(stats.map((stat) => stat.value)).toEqual([
      "50:00",
      "171 W",
      "207 W",
      "512 kJ",
      "87 rpm",
      "142 bpm"
    ]);
    expect(
      summaryStats({
        durationMs: 3000000,
        avgPowerW: null,
        maxPowerW: null,
        workKj: null,
        avgCadenceRpm: null,
        avgHeartRateBpm: null
      }).map((stat) => stat.value)
    ).toEqual(["50:00", "N.A.", "N.A.", "N.A.", "N.A.", "N.A."]);
  });

  it("titles a zone with its number and name, keeping an unknown word and an empty name", () => {
    expect(zoneTitle({ zone: "z3", name: "Tempo" })).toBe("Z3 Tempo");
    expect(zoneTitle({ zone: "z7", name: "" })).toBe("Z7");
    expect(zoneTitle({ zone: "z9", name: "Custom" })).toBe("z9 Custom");
  });

  it("builds a zone row view from the DTO share", () => {
    const zone: ZoneShareDto = {
      zone: "z3",
      name: "Tempo",
      seconds: 1620,
      sharePermille: 540,
      avgPowerW: 198,
      avgHeartRateBpm: 147
    };
    expect(zoneRowView(zone)).toEqual({
      zone: "z3",
      name: "Z3 Tempo",
      time: "27:00",
      pct: "54 %",
      sharePermille: 540
    });
  });

  it("builds the wide L04 zone row's five cells with bare averages and N.A. on null", () => {
    const zone: ZoneShareDto = {
      zone: "z3",
      name: "Tempo",
      seconds: 1620,
      sharePermille: 540,
      avgPowerW: 198,
      avgHeartRateBpm: 147
    };
    expect(wideZoneCells(zone)).toEqual({
      zone: "Z3 Tempo",
      time: "27:00",
      share: "54 %",
      avgW: "198",
      avgHr: "147"
    });
    // A missing source or an unentered zone prints N.A., never 0.
    expect(wideZoneCells({ ...zone, avgPowerW: null, avgHeartRateBpm: null })).toEqual({
      zone: "Z3 Tempo",
      time: "27:00",
      share: "54 %",
      avgW: "N.A.",
      avgHr: "N.A."
    });
    expect(
      wideZoneCells({ ...zone, avgPowerW: 0, avgHeartRateBpm: 0 })
    ).toMatchObject({ avgW: "0", avgHr: "0" });
  });

  it("names the five L04 zone columns and keeps the 380 / 200 / 180 / 200 / 160 plan", () => {
    expect(WIDE_ZONE_COLUMNS.map((column) => column.key)).toEqual([
      "zone",
      "time",
      "share",
      "avgW",
      "avgHr"
    ]);
    expect(WIDE_ZONE_COLUMNS.map((column) => column.plan)).toEqual([380, 200, 180, 200, 160]);
    expect(WIDE_ZONE_PLAN_TOTAL).toBe(1120);
    expect(WIDE_ZONE_COLUMNS.map((column) => wideZoneColumnWidth(column.plan))).toEqual([
      "33.9286%",
      "17.8571%",
      "16.0714%",
      "17.8571%",
      "14.2857%"
    ]);
  });

  it("turns the seven zones into the bar's segments, in order", () => {
    expect(zoneBarSegments(fixtureDto().zones)).toEqual([
      { zone: "z1", durationS: 360 },
      { zone: "z2", durationS: 840 },
      { zone: "z3", durationS: 1620 },
      { zone: "z4", durationS: 120 },
      { zone: "z5", durationS: 48 },
      { zone: "z6", durationS: 9 },
      { zone: "z7", durationS: 3 }
    ]);
  });

  it("prints the Sweet Spot line as `of which SS · mm:ss · nn %`", () => {
    expect(sweetSpotLine({ seconds: 1230, sharePermille: 410 })).toBe(
      "of which SS · 20:30 · 41 %"
    );
    expect(sweetSpotLine({ seconds: 750, sharePermille: 250 })).toBe(
      "of which SS · 12:30 · 25 %"
    );
    expect(sweetSpotLine({ seconds: 0, sharePermille: 0 })).toBe("of which SS · 00:00 · 0 %");
  });

  it("formats the six interval cells and renders N.A. for a missing average", () => {
    const cells = intervalCells({
      index: 1,
      label: "10 min at 90 %",
      durationS: 600,
      targetW: 203,
      avgPowerW: 204,
      avgCadenceRpm: 90,
      avgHeartRateBpm: 146
    });
    // Bare numbers like the DSN-05 Blocks sheet; the unit is in the column name.
    expect(cells).toEqual({
      block: "10 min at 90 %",
      duration: "10:00",
      targetW: "203",
      avgW: "204",
      avgCadence: "90",
      avgHr: "146"
    });
    expect(
      intervalCells({
        index: 2,
        label: "2 min at 60 %",
        durationS: 120,
        targetW: 135,
        avgPowerW: null,
        avgCadenceRpm: null,
        avgHeartRateBpm: null
      })
    ).toEqual({
      block: "2 min at 60 %",
      duration: "02:00",
      targetW: "135",
      avgW: "N.A.",
      avgCadence: "N.A.",
      avgHr: "N.A."
    });
  });

  it("names the six interval columns in WKT-23 order", () => {
    expect(INTERVAL_COLUMNS.map((column) => column.key)).toEqual([
      "block",
      "duration",
      "targetW",
      "avgW",
      "avgCadence",
      "avgHr"
    ]);
  });
});

describe("summary graph helpers (UI-16)", () => {
  it("reports which traces the graph carries", () => {
    expect(summaryGraphPresence(fixtureDto().graph)).toEqual({ power: true, heartRate: true });
    expect(
      summaryGraphPresence({
        points: [{ tMs: 0, powerW: 120, heartRateBpm: null }],
        minPowerW: 120,
        maxPowerW: 120,
        minHeartRateBpm: null,
        maxHeartRateBpm: null
      })
    ).toEqual({ power: true, heartRate: false });
    expect(
      summaryGraphPresence({
        points: [{ tMs: 0, powerW: null, heartRateBpm: null }],
        minPowerW: null,
        maxPowerW: null,
        minHeartRateBpm: null,
        maxHeartRateBpm: null
      })
    ).toEqual({ power: false, heartRate: false });
  });

  it("turns the graph points into aligned ride-relative seconds plus trace columns", () => {
    const data = summaryGraphData(fixtureDto().graph);
    expect(data).toHaveLength(3);
    expect(data[0]).toEqual([0, 300, 600, 900, 1200, 1500, 1800, 2100, 2400, 2700, 3000]);
    expect(data[1]).toEqual([142, 176, 204, 201, 158, 207, 198, 162, 205, 131, 108]);
    expect(data[2]).toEqual([121, 134, 146, 149, 141, 151, 150, 145, 152, 138, 133]);

    const powerOnly = summaryGraphData({
      points: [
        { tMs: 0, powerW: 100, heartRateBpm: null },
        { tMs: 1000, powerW: null, heartRateBpm: null }
      ],
      minPowerW: 100,
      maxPowerW: 100,
      minHeartRateBpm: null,
      maxHeartRateBpm: null
    });
    expect(powerOnly).toEqual([[0, 1], [100, null]]);
  });

  it("turns staggered power and heart-rate points into two continuous traces", () => {
    // The DTO a staggered 1 Hz pair produces: one channel per second, never
    // both at the same time. Both traces must run through the ≤ 2 s holes.
    const staggered = summaryGraphData({
      points: [
        { tMs: 0, powerW: 100, heartRateBpm: null },
        { tMs: 1_000, powerW: null, heartRateBpm: 140 },
        { tMs: 2_000, powerW: 200, heartRateBpm: null },
        { tMs: 3_000, powerW: null, heartRateBpm: 150 },
        { tMs: 4_000, powerW: 300, heartRateBpm: null },
        { tMs: 5_000, powerW: null, heartRateBpm: 160 },
        { tMs: 6_000, powerW: 400, heartRateBpm: null },
        { tMs: 7_000, powerW: null, heartRateBpm: 170 }
      ],
      minPowerW: 100,
      maxPowerW: 400,
      minHeartRateBpm: 140,
      maxHeartRateBpm: 170
    });
    expect(staggered[0]).toEqual([0, 1, 2, 3, 4, 5, 6, 7]);
    expect(staggered[1]).toEqual([100, 150, 200, 250, 300, 350, 400, null]);
    expect(staggered[2]).toEqual([null, 140, 145, 150, 155, 160, 165, 170]);
  });

  it("spans the right axis over the observed HR range and widens a flat range", () => {
    expect(summaryHeartRateRange(fixtureDto().graph)).toEqual([121, 152]);
    expect(
      summaryHeartRateRange({
        points: [{ tMs: 0, powerW: 100, heartRateBpm: 140 }],
        minPowerW: 100,
        maxPowerW: 100,
        minHeartRateBpm: null,
        maxHeartRateBpm: null
      })
    ).toEqual([139, 141]);
    // Flat observed range (140..140) is widened by one bpm on each side.
    expect(
      summaryHeartRateRange({
        points: [{ tMs: 0, powerW: 100, heartRateBpm: 140 }],
        minPowerW: 100,
        maxPowerW: 100,
        minHeartRateBpm: 140,
        maxHeartRateBpm: 140
      })
    ).toEqual([139, 141]);
  });

  it("returns null options for a graph with no sample and drops the HR axis when HR is null", () => {
    expect(
      summaryGraphOptions(
        {
          points: [],
          minPowerW: null,
          maxPowerW: null,
          minHeartRateBpm: null,
          maxHeartRateBpm: null
        },
        342
      )
    ).toBeNull();

    const options = summaryGraphOptions(
      {
        points: [
          { tMs: 0, powerW: 100, heartRateBpm: null },
          { tMs: 60000, powerW: 200, heartRateBpm: null }
        ],
        minPowerW: 100,
        maxPowerW: 200,
        minHeartRateBpm: null,
        maxHeartRateBpm: null
      },
      320
    );
    if (options === null) throw new Error("expected plot options");
    expect(options.width).toBe(320);
    expect(options.height).toBe(SUMMARY_GRAPH_HEIGHT);
    expect(options.series.map((series) => series.scale)).toEqual([undefined, "power"]);
    expect((options.axes ?? []).map((axis) => axis.scale)).toEqual(["x", "power"]);
    expect(options.scales?.power?.range).toEqual([0, null]);
  });

  it("leaves the canvas padding to uPlot's auto top so the phone card keeps its breathing room (ISSUE-327)", () => {
    const options = summaryGraphOptions(fixtureDto().graph, 342);
    expect(options).not.toBeNull();
    // The compact summary never draws the 56 px notice rail and its uPlot top
    // padding is the library's own `round(xAxis.size / 3)`: the shared ride
    // graph inset must not leak into it.
    expect(options?.padding).toBeUndefined();
  });

  it("formats the x axis tick values as mm:ss", () => {
    const options = summaryGraphOptions(fixtureDto().graph, 342);
    const xAxis = (options?.axes ?? []).find((axis) => axis.scale === "x");
    const values = xAxis?.values;
    expect(typeof values).toBe("function");
    if (typeof values !== "function") throw new Error("x axis values formatter missing");
    // DynamicValues signature: (u, splits, axisIdx, foundSpace, foundIncr).
    const formatted = (values as unknown as (u: unknown, splits: number[]) => unknown[])(
      null,
      [0, 600, 3000]
    );
    expect(formatted).toEqual(["00:00", "10:00", "50:00"]);
  });
});

describe("wide L04 Summary (UI-21)", () => {
  interface FooterWrite {
    label: string;
    actionName: string;
    disabled: boolean;
    leading: readonly LaptopFooterAction[];
  }

  const FOOTER_LEADING: readonly LaptopFooterAction[] = [
    {
      label: "Delete…",
      action: SUMMARY_ACTIONS.footerDelete,
      variant: "danger",
      className: "sb-screen-summary__delete"
    },
    {
      label: "Export",
      action: SUMMARY_ACTIONS.footerExport,
      variant: "secondary",
      className: "sb-screen-summary__export"
    }
  ];

  interface WideMount {
    screen: ScreenSummary;
    routed: Array<Record<string, unknown>>;
    headerActions: Array<[string, string]>;
    headers: Array<[string, string]>;
    footerWrites: FooterWrite[];
  }

  function recordFooter(writes: FooterWrite[]) {
    return (
      label: string,
      actionName: string,
      disabled?: boolean,
      leading?: readonly LaptopFooterAction[]
    ): void => {
      writes.push({
        label,
        actionName,
        disabled: disabled === true,
        leading: leading ?? []
      });
    };
  }

  function mountWide(): WideMount {
    const root = document.createElement("div");
    document.body.append(root);
    const headerActions: Array<[string, string]> = [];
    const headers: Array<[string, string]> = [];
    const footerWrites: FooterWrite[] = [];
    const ctx: ScreenContext = {
      route: "summary",
      navigate: vi.fn(),
      wide: true,
      setHeader: (title, subtitle) => headers.push([title, subtitle]),
      setHeaderAction: (label, actionName) => headerActions.push([label, actionName]),
      setFooterAction: recordFooter(footerWrites)
    };
    Summary.mount(root, ctx);
    const screen = root.querySelector("sb-screen-summary") as ScreenSummary;
    const routed: Array<Record<string, unknown>> = [];
    root.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail === null || typeof detail !== "object") return;
      if ("route" in detail) routed.push({ ...detail, target: event.target });
    });
    return { screen, routed, headerActions, headers, footerWrites };
  }

  async function renderWideDto(
    dto: SummaryDto
  ): Promise<{
    screen: ScreenSummary;
    routed: Array<Record<string, unknown>>;
    headerActions: Array<[string, string]>;
    headers: Array<[string, string]>;
    footerWrites: FooterWrite[];
  }> {
    const screen = document.createElement("sb-screen-summary") as ScreenSummary;
    const headerActions: Array<[string, string]> = [];
    const headers: Array<[string, string]> = [];
    const footerWrites: FooterWrite[] = [];
    screen.setHeader = (title, subtitle) => headers.push([title, subtitle]);
    screen.setHeaderAction = (label, actionName) => headerActions.push([label, actionName]);
    screen.setFooterAction = recordFooter(footerWrites);
    screen.wide = true;
    document.body.append(screen);
    const routed: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object" && "route" in detail) {
        routed.push({ ...detail });
      }
    });
    screen.dto = dto;
    await flush();
    return { screen, routed, headerActions, headers, footerWrites };
  }

  /** Deliver a wide chrome action the way app.ts forwards a footer click. */
  function forward(screen: ScreenSummary, name: string): void {
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name }, bubbles: true }));
  }

  it("draws the two-column L04 composition with every SummaryDto field exactly once", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen } = mountWide();
    await flush();

    expect(screen.wide).toBe(true);
    expect(screen.getAttribute("data-layout")).toBe("wide");
    // The phone header and the compact bodies are gone, not duplicated.
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__plot")).toBeNull();

    const side = screen.querySelector(".sb-screen-summary__wide-side");
    const main = screen.querySelector(".sb-screen-summary__wide-main");
    expect(side).not.toBeNull();
    expect(main).not.toBeNull();

    // Stats column: six stat tiles, then the devices and sync rows.
    expect(side?.querySelectorAll(".sb-screen-summary__stat")).toHaveLength(6);
    expect([...(side?.querySelectorAll(".sb-screen-summary__stat-value") ?? [])].map((node) => node.textContent)).toEqual([
      "50:00",
      "171 W",
      "207 W",
      "512 kJ",
      "87 rpm",
      "142 bpm"
    ]);
    expect(side?.querySelectorAll("sb-device-chip")).toHaveLength(2);
    expect(side?.querySelectorAll(".sb-screen-summary__ride-log-row")).toHaveLength(1);

    // Content column: the wide graph in ChartPanel (Wide) in its detail face
    // (UI-27), the ride-details block, the zone block and the interval table.
    const panel = main?.querySelector("sb-chart-panel");
    expect(panel?.getAttribute("data-bp")).toBe("wide");
    expect(panel?.querySelector(".sb-chart-panel__label")?.textContent).toBe("Ride graph");
    expect(panel?.querySelector(".sb-chart-panel__meta")?.textContent).toBe(
      "WHOLE RIDE · 00:00 – 50:00"
    );
    expect(panel?.querySelector(".sb-chart-panel__axis-unit")?.textContent).toBe("Power (W)");
    const graph = panel?.querySelector("sb-ride-graph") as HTMLElement | null;
    expect(graph?.getAttribute("data-variant")).toBe("detail");
    expect(graph?.querySelector(".sb-ride-graph__band")).toBeNull();
    expect(graph?.querySelectorAll(".sb-ride-graph__window-button")).toHaveLength(0);

    // The ride-details block travels with the summary blocks (L11, UI-27); the
    // snapshot line and the ANA-10 rule are gone (2026-12-29).
    expect(main?.querySelector(".sb-screen-summary__details")).not.toBeNull();
    expect(main?.querySelector(".sb-screen-summary__snapshot")).toBeNull();
    expect(main?.querySelector(".sb-screen-summary__rule")).toBeNull();

    expect(main?.querySelectorAll("sb-zone-row")).toHaveLength(0);
    expect(main?.querySelectorAll(".sb-screen-summary__wide-zone-row")).toHaveLength(7);
    expect(main?.querySelector(".sb-screen-summary__wide-zone-table")).not.toBeNull();
    // The live summary read carries no HR bands: no HR block is attached.
    expect(main?.querySelector(".sb-screen-summary__hr-zones")).toBeNull();
    expect(main?.querySelectorAll(".sb-screen-summary__sweet-spot")).toHaveLength(1);
    expect(main?.querySelectorAll(".sb-screen-summary__interval-row")).toHaveLength(7);
    // The wide content column ends with the interval table — the phone body
    // follows the same order (operator finding 6, issue 552) — with the zone
    // distribution before the ride details (issue 548 page order).
    expect(blockClasses(main)).toEqual([
      "sb-screen-summary__wide-chart",
      "sb-screen-summary__wide-power-curve",
      "sb-screen-summary__zones",
      "sb-screen-summary__details",
      "sb-screen-summary__intervals"
    ]);
    expect(blockClasses(side)).toEqual([
      "sb-screen-summary__stats",
      "sb-screen-summary__ride-log"
    ]);

    // One block per DTO field: no second stat list, bar, table or graph.
    expect(screen.querySelectorAll(".sb-screen-summary__stats")).toHaveLength(1);
    expect(screen.querySelectorAll("sb-zone-progress-bar")).toHaveLength(1);
    expect(screen.querySelectorAll(".sb-screen-summary__interval-table")).toHaveLength(1);
    expect(screen.querySelectorAll("sb-ride-graph")).toHaveLength(1);
    expect(screen.querySelectorAll(".sb-screen-summary__stat")).toHaveLength(6);
    // Two plots on the laptop: the wide RideGraph's detail plot (three axes)
    // and the power curve's own plot (two axes, 260 px high, issue 551); the
    // compact graph plot never mounted.
    expect(plots).toHaveLength(2);
    const detailPlot = plots.find((plot) => (plot.options.axes ?? []).length === 3);
    const curvePlot = plots.find((plot) => (plot.options.axes ?? []).length === 2);
    expect(
      detailPlot?.options.axes?.map((axis: { scale?: string }) => axis.scale)
    ).toEqual(["x", "power", "hr"]);
    expect(curvePlot?.options.height).toBe(POWER_CURVE_WIDE_HEIGHT);
    expect(curvePlot?.options.axes?.map((axis: { scale?: string }) => axis.scale)).toEqual([
      "x",
      "power"
    ]);
  });

  it("reports Done and the leading Delete… · Export to the wide shell footer and routes Done / Quit home (issue 416)", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen, routed, headerActions, headers, footerWrites } = mountWide();
    await flush();

    // The wide header carries the live title and the ride meta subtitle, and
    // reports Quit to the shell (LaptopShell's ScreenHeader).
    expect(headers[headers.length - 1]).toEqual([
      "Ride complete",
      "15 Dec 2026 · Sweet Spot 3 × 10"
    ]);
    expect(headerActions[headerActions.length - 1]).toEqual(["Quit", "quit"]);

    // The shared shell footer carries Delete… · Export before the one primary
    // Done; the screen body carries no action row any more.
    expect(screen.querySelector(".sb-screen-summary__wide-actions")).toBeNull();
    expect(screen.querySelector("sb-button-primary")).toBeNull();
    expect(screen.querySelector("sb-button-secondary")).toBeNull();
    const last = footerWrites[footerWrites.length - 1];
    expect(last).toEqual({
      label: "Done",
      actionName: SUMMARY_ACTIONS.done,
      disabled: false,
      leading: FOOTER_LEADING
    });

    // The shell forwards the footer primary's `done` to the screen element.
    forward(screen, SUMMARY_ACTIONS.done);
    await flush();
    expect(routed).toEqual([{ name: SUMMARY_ACTIONS.done, route: "home", target: screen }]);

    // The shell hands the header's Quit action to the screen element.
    forward(screen, SUMMARY_ACTIONS.quit);
    await flush();
    expect(routed).toEqual([
      { name: SUMMARY_ACTIONS.done, route: "home", target: screen },
      { name: SUMMARY_ACTIONS.quit, route: "home", target: screen }
    ]);
  });

  it("opens the delete dialog and the export dialog from the wide footer actions (issue 416)", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen, routed } = mountWide();
    await flush();
    const own: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object") own.push({ ...detail });
    });

    // Footer `Delete…`: the confirmation opens over the ride and the outward
    // `delete` action carries the ride id; Cancel closes it again.
    forward(screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    expect(screen.querySelector("sb-dialog-danger")?.textContent).toContain(
      "Deletes this ride and its samples on this device."
    );
    expect(own.map((event) => event.name)).toContain(SUMMARY_ACTIONS.delete);
    expect(own.find((event) => event.name === SUMMARY_ACTIONS.delete)?.rideId).toBe(
      screen.dto?.rideId
    );
    click(screen.querySelector("sb-dialog-danger .sb-button-secondary"));
    await flush();
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();

    // Footer `Export`: the shared flow opens as the laptop dialog.
    forward(screen, SUMMARY_ACTIONS.footerExport);
    await flush();
    await flush();
    const flow = screen.querySelector("sb-export-flow");
    expect(flow?.getAttribute("data-layout")).toBe("dialog");
    expect(flow?.querySelector(".sb-export-flow__title")?.textContent).toBe("Export ride");
    click(flow?.querySelector(".sb-export-flow__cancel"));
    await flush();
    expect(screen.querySelector("sb-export-flow")).toBeNull();
    expect(routed).toEqual([]);
  });

  it("shows no Done and reports no header Quit before the ride is finalised", async () => {
    const { screen, routed, headerActions, headers, footerWrites } = await renderWideDto(
      withDto({ finalised: false })
    );

    expect(headerActions[headerActions.length - 1]).toEqual(["", ""]);
    expect(headers[headers.length - 1]).toEqual([
      "Ride complete",
      "15 Dec 2026 · Sweet Spot 3 × 10"
    ]);
    expect(screen.querySelector("sb-button-primary")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__wide-actions")).toBeNull();
    // The L11 actions (Delete…, Export) are live/finalised only too: the shell
    // footer is cleared (no label, no leading action).
    expect(footerWrites[footerWrites.length - 1]).toEqual({
      label: "",
      actionName: "",
      disabled: false,
      leading: []
    });
    // The wide composition draws no screen-owned footer at all (issue 416).
    expect(screen.querySelector(".sb-screen-summary__footer")).toBeNull();

    // A forwarded Quit is ignored before finalise (PLT-16, DATA-02).
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SUMMARY_ACTIONS.quit }, bubbles: true })
    );
    await flush();
    expect(routed).toEqual([]);
  });

  it("moves the shared blocks between the wide and compact compositions without a copy", async () => {
    const { screen } = await renderWideDto(fixtureDto());
    expect(screen.querySelector(".sb-screen-summary__wide-side .sb-screen-summary__stat")).not.toBeNull();
    expect(screen.querySelectorAll(".sb-screen-summary__stat")).toHaveLength(6);
    expect(screen.querySelectorAll(".sb-screen-summary__wide-zone-row")).toHaveLength(7);

    screen.wide = false;
    await flush();

    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector(".sb-screen-summary__wide-grid")).toBeNull();
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();
    // The wide five-column table is gone; the phone's zone rows are back.
    expect(screen.querySelector(".sb-screen-summary__wide-zone-table")).toBeNull();
    // The same six stats live in the compact body again; there is no copy.
    expect(screen.querySelectorAll(".sb-screen-summary__stat")).toHaveLength(6);
    expect(screen.querySelectorAll("sb-zone-row")).toHaveLength(7);
    expect(screen.querySelectorAll(".sb-screen-summary__plot")).toHaveLength(1);
    expect(screen.querySelector("sb-ride-graph")).toBeNull();
  });

  it("puts the shared accent band on the wide zone and interval headers and drops it live on compact (issue 347)", async () => {
    const { screen } = await renderWideDto(fixtureDto());
    const zoneThead = screen.querySelector(".sb-screen-summary__wide-zone-table thead");
    const intervalThead = screen.querySelector(".sb-screen-summary__interval-table thead");
    expect(zoneThead?.classList.contains("sb-table-band")).toBe(true);
    expect(intervalThead?.classList.contains("sb-table-band")).toBe(true);
    // Both tables carry the shared rounded surface (lg, the ChartPanel column).
    const zoneTable = screen.querySelector(".sb-screen-summary__wide-zone-table");
    const intervalTable = screen.querySelector(".sb-screen-summary__interval-table");
    expect(zoneTable?.classList.contains("sb-table-surface")).toBe(true);
    expect(zoneTable?.classList.contains("sb-table-surface-lg")).toBe(true);
    expect(intervalTable?.classList.contains("sb-table-surface")).toBe(true);
    expect(intervalTable?.classList.contains("sb-table-surface-lg")).toBe(true);
    // ONE table in both compositions: the band class rides on the same thead.
    expect(screen.querySelectorAll(".sb-screen-summary__interval-table")).toHaveLength(1);

    screen.wide = false;
    await flush();
    const compactThead = screen.querySelector(".sb-screen-summary__interval-table thead");
    expect(compactThead).not.toBeNull();
    expect(compactThead?.classList.contains("sb-table-band")).toBe(false);
  });

  it("draws the wide L04 zone table with the five columns, plan widths and bare averages", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen } = mountWide();
    await flush();

    const table = screen.querySelector(".sb-screen-summary__wide-zone-table") as HTMLTableElement | null;
    expect(table).not.toBeNull();
    if (table === null) return;

    const headers = [...table.querySelectorAll("thead th")];
    expect(headers.map((th) => th.getAttribute("data-column"))).toEqual([
      "zone",
      "time",
      "share",
      "avgW",
      "avgHr"
    ]);
    expect(headers.map((th) => th.textContent)).toEqual([
      t("screens.summary.zoneColumn.zone"),
      t("screens.summary.zoneColumn.time"),
      t("screens.summary.zoneColumn.share"),
      t("screens.summary.zoneColumn.avgW"),
      t("screens.summary.zoneColumn.avgHr")
    ]);
    expect(headers.every((th) => th.getAttribute("scope") === "col")).toBe(true);

    // The colgroup carries the L04 plan 380 / 200 / 180 / 200 / 160.
    const columns = [...table.querySelectorAll("colgroup col")].map((col) =>
      (col as HTMLElement).style.getPropertyValue("width")
    );
    expect(columns).toEqual(["33.9286%", "17.8571%", "16.0714%", "17.8571%", "14.2857%"]);

    // Seven rows in Z1 → Z7 order, the zone as the row header, cells in order.
    const rows = [...table.querySelectorAll("tbody tr")];
    expect(rows.map((row) => row.getAttribute("data-zone"))).toEqual([
      "z1",
      "z2",
      "z3",
      "z4",
      "z5",
      "z6",
      "z7"
    ]);
    expect(rows.every((row) => row.children.length === 5)).toBe(true);
    const z3 = rows[2];
    expect(z3?.querySelector('th[scope="row"]')?.textContent).toBe("Z3 Tempo");
    expect(
      [...(z3?.querySelectorAll("td, th") ?? [])].map((cell) => cell.textContent)
    ).toEqual(["Z3 Tempo", "27:00", "54 %", "198", "147"]);
    // The numeric columns are data cells; the zone column is the row header.
    expect([...(z3?.querySelectorAll("td") ?? [])].map((td) => td.getAttribute("data-column"))).toEqual([
      "time",
      "share",
      "avgW",
      "avgHr"
    ]);
    // One title per DTO row and no ZoneRow component in the wide composition.
    expect(screen.querySelectorAll("sb-zone-row")).toHaveLength(0);
    expect(screen.querySelectorAll(".sb-screen-summary__zone-table")).toHaveLength(0);
  });

  it("prints N.A. in the wide zone table when a zone average is null", async () => {
    const dto = fixtureDto();
    dto.zones = dto.zones.map((zone) =>
      zone.zone === "z3" ? { ...zone, avgPowerW: null, avgHeartRateBpm: null } : zone
    );
    const { screen } = await renderWideDto(dto);
    const row = screen.querySelector('.sb-screen-summary__wide-zone-row[data-zone="z3"]');
    expect(row?.querySelector('td[data-column="avgW"]')?.textContent).toBe("N.A.");
    expect(row?.querySelector('td[data-column="avgHr"]')?.textContent).toBe("N.A.");
    // The zone's time and share are untouched by the missing averages.
    expect(row?.querySelector('td[data-column="time"]')?.textContent).toBe("27:00");
    expect(row?.querySelector('td[data-column="share"]')?.textContent).toBe("54 %");
  });

  it("builds the wide graph's samples, span and chart meta from the DTO points", () => {
    const dto = fixtureDto();
    const graph = dto.graph;
    if (graph === null || graph === undefined) throw new Error("fixture graph missing");

    const samples = summaryGraphSamples(graph);
    expect(samples).toHaveLength(graph.points.length);
    expect(samples[0]).toEqual({ tMs: 0, planTMs: null, powerW: 142, heartRateBpm: 121 });
    expect(samples[samples.length - 1]).toEqual({
      tMs: 3000000,
      planTMs: null,
      powerW: 108,
      heartRateBpm: 133
    });
    // Cadence never enters the graph's sample shape; the saved ride graph
    // stays on the ride clock (ISSUE-274: planTMs is always null here).
    for (const sample of samples) {
      expect(Object.keys(sample).sort()).toEqual(["heartRateBpm", "planTMs", "powerW", "tMs"]);
      expect(sample.planTMs).toBeNull();
    }

    expect(summaryGraphTotalMs(graph, dto.durationMs)).toBe(3000000);
    // The last point widens a shorter duration; absent values never go negative.
    expect(summaryGraphTotalMs({ ...graph, points: [{ tMs: 4200000, powerW: 1, heartRateBpm: null }] }, 3000000)).toBe(4200000);
    expect(summaryGraphTotalMs(graph, 0)).toBe(3000000);
    expect(summaryGraphTotalMs(null, -5)).toBe(0);

    expect(summaryGraphSpanText(3000000)).toBe("WHOLE RIDE · 00:00 – 50:00");
    expect(summaryGraphSpanText(0)).toBe("WHOLE RIDE · 00:00 – 00:00");
  });

  it("reports the mode's title and the ride meta to the wide header — Ride details from History, no Details link", async () => {
    setTransport(createFixtureTransport("default"));
    const root = document.createElement("div");
    document.body.append(root);
    const headers: Array<[string, string]> = [];
    const headerActions: Array<[string, string]> = [];
    const footerWrites: FooterWrite[] = [];
    const ctx: ScreenContext = {
      route: "summary",
      navigate: vi.fn(),
      wide: true,
      rideId: "ride-7f3a",
      mergedFrom: ["ride-0b0e"],
      setHeader: (title, subtitle) => headers.push([title, subtitle]),
      setHeaderAction: (label, actionName) => headerActions.push([label, actionName]),
      setFooterAction: recordFooter(footerWrites)
    };
    Summary.mount(root, ctx);
    await flush();
    const screen = root.querySelector("sb-screen-summary") as ScreenSummary;

    // The wide stored ride: titled `Ride details`, the meta as subtitle, no
    // Quit and no Details link (the screen IS the details now).
    expect(screen.historical).toBe(true);
    expect(headers[headers.length - 1]).toEqual([
      t("screens.rideDetail.title"),
      "15 Dec 2026 · Sweet Spot 3 × 10"
    ]);
    expect(headerActions[headerActions.length - 1]).toEqual(["", ""]);
    expect("details" in SUMMARY_ACTIONS).toBe(false);
    // No Quit / Done on the historical wide screen: the shell footer carries
    // Delete… · Export alone (no primary — the header chevron is the way back).
    expect(screen.querySelector("sb-button-primary")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__wide-actions")).toBeNull();
    expect(footerWrites[footerWrites.length - 1]).toEqual({
      label: "",
      actionName: "",
      disabled: false,
      leading: FOOTER_LEADING
    });
    // The merged row names both sources on the one ride screen (Q36 = b).
    const sources = screen.querySelector<HTMLElement>(".sb-screen-summary__sources");
    expect(sources?.hidden).toBe(false);
    expect(sources?.textContent).toBe(
      "Sources · ride-7f3a + ride-0b0e · both raw logs kept, nothing resampled"
    );

    // The delete confirmation and Export work from the wide stored ride too.
    const own: Array<Record<string, unknown>> = [];
    root.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object") own.push({ ...detail });
    });
    forward(screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    expect(screen.querySelector("sb-dialog-danger")?.textContent).toContain(
      "Deletes this ride and its samples on this device."
    );
    click(screen.querySelector("sb-dialog-danger .sb-button-secondary"));
    await flush();
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
    expect(own.map((event) => event.name)).toContain(SUMMARY_ACTIONS.delete);
  });

  // Q48 = c (issue 417) + issue 418: the delete confirmation states the
  // consequence and, only for a ride synced at Intervals.icu with a remote id,
  // adds the opt-in row `Also delete in Intervals.icu` — off by default, so the
  // default confirm sends no `remote` list and makes no remote call.
  it("offers `Also delete in Intervals.icu` only for a synced ride, off by default, and sends the destination when ticked (Q48 = c, issue 417)", async () => {
    const calls: Array<{ command: string; args: Record<string, unknown> | undefined }> = [];
    const fixture = createFixtureTransport("default");
    setTransport((command, args) => {
      calls.push({ command, args });
      return fixture(command, args);
    });
    const deletes = () => calls.filter((call) => call.command === "delete_ride");

    // The default ride is not synced: no question row and no `remote` list.
    const plain = await renderWideDto(fixtureDto());
    forward(plain.screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    const plainDialog = plain.screen.querySelector("sb-dialog-danger");
    expect(plainDialog?.querySelector(".sb-dialog-danger__body")?.textContent).toBe(
      "Deletes this ride and its samples on this device."
    );
    expect(plainDialog?.querySelector(".sb-delete-remote-option")).toBeNull();
    expect(plainDialog?.querySelector(".sb-dialog-danger__slot")?.children.length).toBe(0);
    click(plainDialog?.querySelector("sb-button-primary"));
    await flush();
    expect(deletes()).toEqual([
      { command: "delete_ride", args: { rideId: "ride-01", confirmed: true } }
    ]);

    // Synced at Intervals.icu with a remote id: the row is drawn in the
    // dialog's question slot, unchecked.
    const syncedDto = withDto({
      sync: [{ destination: "intervals", state: "synced", nextAttemptAtEpochMs: null }],
      uploads: [
        {
          destination: "intervals",
          externalId: "statsbiker:ride-7f3a",
          remoteId: "i227916947",
          uploadedAtEpochMs: 1797345900000
        }
      ]
    });
    const synced = await renderWideDto(syncedDto);
    forward(synced.screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    const dialog = synced.screen.querySelector("sb-dialog-danger");
    const row = dialog?.querySelector(".sb-dialog-danger__slot .sb-delete-remote-option");
    expect(row).not.toBeNull();
    expect(row?.textContent).toBe("Also delete in Intervals.icu");
    const box = row?.querySelector<HTMLInputElement>(".sb-delete-remote-option__input");
    expect(box?.type).toBe("checkbox");
    expect(box?.checked).toBe(false);

    // Unticked: still the default local delete.
    click(dialog?.querySelector("sb-button-primary"));
    await flush();
    expect(deletes()[1]).toEqual({
      command: "delete_ride",
      args: { rideId: "ride-01", confirmed: true }
    });

    // Reopening starts off again; ticking it names the destination.
    forward(synced.screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    const reopenedDialog = synced.screen.querySelector("sb-dialog-danger");
    const reopenedBox = reopenedDialog?.querySelector<HTMLInputElement>(
      ".sb-delete-remote-option__input"
    );
    expect(reopenedBox?.checked).toBe(false);
    if (reopenedBox === null || reopenedBox === undefined) throw new Error("checkbox missing");
    reopenedBox.checked = true;
    reopenedBox.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    click(reopenedDialog?.querySelector("sb-button-primary"));
    await flush();
    expect(deletes()[2]).toEqual({
      command: "delete_ride",
      args: { rideId: "ride-01", confirmed: true, remote: ["intervals"] }
    });
    // Cancel also resets the box for the next open.
    forward(synced.screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    const third = synced.screen.querySelector("sb-dialog-danger");
    const thirdBox = third?.querySelector<HTMLInputElement>(".sb-delete-remote-option__input");
    if (thirdBox === null || thirdBox === undefined) throw new Error("checkbox missing");
    thirdBox.checked = true;
    thirdBox.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    click(third?.querySelector("sb-button-secondary"));
    await flush();
    forward(synced.screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    expect(
      synced.screen.querySelector<HTMLInputElement>(".sb-delete-remote-option__input")?.checked
    ).toBe(false);
  });

  it("keeps the dialog open with the reason and the ticked box when the remote delete fails (Q48 = c)", async () => {
    const calls: Array<{ command: string; args: Record<string, unknown> | undefined }> = [];
    setTransport((command, args) => {
      calls.push({ command, args });
      if (command === "delete_ride") {
        return Promise.reject({
          message: "The remote delete at Intervals.icu failed",
          retryable: true
        });
      }
      return Promise.resolve({});
    });

    const syncedDto = withDto({
      sync: [{ destination: "intervals", state: "synced", nextAttemptAtEpochMs: null }],
      uploads: [
        {
          destination: "intervals",
          externalId: "statsbiker:ride-7f3a",
          remoteId: "i227916947",
          uploadedAtEpochMs: 1797345900000
        }
      ]
    });
    const synced = await renderWideDto(syncedDto);
    forward(synced.screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    const box = synced.screen.querySelector<HTMLInputElement>(".sb-delete-remote-option__input");
    if (box === null || box === undefined) throw new Error("checkbox missing");
    box.checked = true;
    box.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    click(synced.screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();

    const dialog = synced.screen.querySelector("sb-dialog-danger");
    expect(dialog).not.toBeNull();
    expect(synced.screen.querySelector(".sb-screen-summary__delete-error")?.textContent).toBe(
      "The remote delete at Intervals.icu failed"
    );
    // The ticked box survives the failure so the athlete can retry.
    expect(
      synced.screen.querySelector<HTMLInputElement>(".sb-delete-remote-option__input")?.checked
    ).toBe(true);
    expect(calls.filter((call) => call.command === "delete_ride")[0]?.args).toEqual({
      rideId: "ride-01",
      confirmed: true,
      remote: ["intervals"]
    });
  });

  it("derives the opt-in from the read's own sync word and remote id", () => {
    const syncRow = (state: string) => [{ destination: "Intervals.icu", state, nextAttemptAtEpochMs: null }];
    const upload = (remoteId: string | null) => [
      {
        destination: "intervals",
        externalId: "statsbiker:ride-7f3a",
        remoteId,
        uploadedAtEpochMs: 1797345900000
      }
    ];
    expect(remoteDeleteAvailable(fixtureDto())).toBe(false);
    expect(remoteDeleteAvailable({ sync: syncRow("synced"), uploads: upload("8f3c2a1") })).toBe(true);
    // The DTO's own word `intervals` works as well as the fixture's label.
    expect(
      remoteDeleteAvailable({
        sync: [{ destination: "intervals", state: "synced", nextAttemptAtEpochMs: null }],
        uploads: upload("8f3c2a1")
      })
    ).toBe(true);
    // Synced without a remote id, or without an upload row: nothing to delete remotely.
    expect(remoteDeleteAvailable({ sync: syncRow("synced"), uploads: upload(null) })).toBe(false);
    expect(remoteDeleteAvailable({ sync: syncRow("synced"), uploads: [] })).toBe(false);
    // Any other word or destination asks nothing.
    expect(remoteDeleteAvailable({ sync: syncRow("pending"), uploads: upload("8f3c2a1") })).toBe(
      false
    );
    expect(remoteDeleteAvailable({ sync: syncRow("conflict"), uploads: upload("8f3c2a1") })).toBe(
      false
    );
    expect(
      remoteDeleteAvailable({
        sync: [{ destination: "strava", state: "synced", nextAttemptAtEpochMs: null }],
        uploads: upload("8f3c2a1")
      })
    ).toBe(false);
    // A malformed read (no arrays, no destination word) offers nothing.
    expect(
      remoteDeleteAvailable({
        sync: null as unknown as SummaryDto["sync"],
        uploads: null as unknown as SummaryDto["uploads"]
      })
    ).toBe(false);
    expect(
      remoteDeleteAvailable({
        sync: [
          {
            destination: null,
            state: "synced",
            nextAttemptAtEpochMs: null
          } as unknown as SummaryDto["sync"][number]
        ],
        uploads: upload("8f3c2a1")
      })
    ).toBe(false);
    expect(
      remoteDeleteAvailable({
        sync: syncRow("synced"),
        uploads: [
          {
            destination: null,
            externalId: "statsbiker:ride-01",
            remoteId: "8f3c2a1",
            uploadedAtEpochMs: 1797345900000
          } as unknown as SummaryDto["uploads"][number]
        ]
      })
    ).toBe(false);
  });

  it("renders the wide heart-rate table BAND / BPM / TIME / SHARE with no AVG columns (issue 548)", async () => {
    setTransport(createFixtureTransport("default"));
    const root = document.createElement("div");
    document.body.append(root);
    Summary.mount(root, { route: "summary", navigate: vi.fn(), wide: true, rideId: "ride-7f3a" });
    await flush();
    const wide = root.querySelector("sb-screen-summary") as ScreenSummary;

    const block = wide.querySelector(".sb-screen-summary__hr-zones");
    expect(block?.classList.contains("sb-screen-summary__zone-block")).toBe(true);
    // The wide composition swaps the ZoneRow list for the table, like the power zones.
    expect(block?.querySelectorAll("sb-zone-row")).toHaveLength(0);
    expect(block?.querySelector("sb-zone-progress-bar")?.querySelectorAll(".sb-zone-progress-bar__segment")).toHaveLength(5);
    expect(block?.querySelectorAll("sb-zone-legend-item")).toHaveLength(5);

    const table = block?.querySelector(".sb-screen-summary__wide-hr-zone-table") as HTMLTableElement | null;
    expect(table).not.toBeNull();
    if (table === null) return;
    expect(table.classList.contains("sb-screen-summary__wide-zone-table")).toBe(true);
    expect(table.classList.contains("sb-table-surface")).toBe(true);
    expect(table.classList.contains("sb-table-surface-lg")).toBe(true);
    const headers = [...table.querySelectorAll("thead th")];
    expect(headers.map((th) => th.getAttribute("data-column"))).toEqual([
      "band",
      "bpm",
      "time",
      "share"
    ]);
    expect(headers.map((th) => th.textContent)).toEqual([
      t("screens.summary.hrZoneColumn.band"),
      t("screens.summary.hrZoneColumn.bpm"),
      t("screens.summary.hrZoneColumn.time"),
      t("screens.summary.hrZoneColumn.share")
    ]);
    expect(headers.every((th) => th.getAttribute("scope") === "col")).toBe(true);
    // No AVG W / AVG HR columns: the DTO carries no per-band averages.
    expect(headers.map((th) => th.getAttribute("data-column"))).not.toContain("avgW");
    expect(headers.map((th) => th.getAttribute("data-column"))).not.toContain("avgHr");
    // The colgroup carries the 380 / 240 / 200 / 180 plan.
    expect(
      [...table.querySelectorAll("colgroup col")].map((col) =>
        (col as HTMLElement).style.getPropertyValue("width")
      )
    ).toEqual(["38.0000%", "24.0000%", "20.0000%", "18.0000%"]);
    const rows = [...table.querySelectorAll("tbody tr")];
    expect(rows.map((row) => row.getAttribute("data-zone"))).toEqual([
      "h1",
      "h2",
      "h3",
      "h4",
      "h5"
    ]);
    expect(rows.every((row) => row.children.length === 4)).toBe(true);
    const h3 = rows[2];
    expect(h3?.querySelector('th[scope="row"]')?.textContent).toBe("Z3 70–80 %");
    expect([...(h3?.querySelectorAll("td, th") ?? [])].map((cell) => cell.textContent)).toEqual([
      "Z3 70–80 %",
      "130–148 bpm",
      "07:00",
      "37 %"
    ]);
    expect([...(h3?.querySelectorAll("td") ?? [])].map((td) => td.getAttribute("data-column"))).toEqual([
      "bpm",
      "time",
      "share"
    ]);

    // The live wide composition reads no bands: its HR block is not attached.
    const { screen } = await renderWideDto(withDto({ hrZoneTimes: [] }));
    expect(screen.querySelector(".sb-screen-summary__hr-zones")).toBeNull();
    expect(screen.querySelector("[data-zone-index]")).toBeNull();

    // Compact in both modes: the block follows the same rule.
    const compact = document.createElement("sb-screen-summary") as ScreenSummary;
    document.body.append(compact);
    compact.dto = fixtureDto();
    await flush();
    expect(compact.querySelector(".sb-screen-summary__hr-zones")).toBeNull();
    compact.historical = true;
    compact.dto = withDto({
      hrZoneTimes: [
        {
          index: 1,
          lowPercent: 50,
          highPercent: 60,
          lowBpm: 93,
          highBpm: 111,
          durationMs: 120000,
          sharePermille: 105
        }
      ]
    });
    await flush();
    expect(compact.querySelectorAll(".sb-screen-summary__hr-zones sb-zone-row")).toHaveLength(1);
    expect(compact.textContent).toContain("93–111 bpm");
    // A stored ride whose list is empty reads `HR max not set` — overline and
    // line only, no bar, no key, no table (issue 548).
    compact.dto = withDto({ hrZoneTimes: [] });
    await flush();
    const emptyBlock = compact.querySelector(".sb-screen-summary__hr-zones");
    expect(emptyBlock?.querySelectorAll("sb-zone-row")).toHaveLength(0);
    expect(emptyBlock?.querySelector("sb-zone-progress-bar")).toBeNull();
    expect(emptyBlock?.querySelector("sb-zone-legend-item")).toBeNull();
    expect(emptyBlock?.querySelector("table")).toBeNull();
    expect(emptyBlock?.querySelector("sb-section-label")?.textContent?.trim()).toBe(
      "Time in heart-rate zones"
    );
    const empty = compact.querySelector<HTMLElement>(".sb-screen-summary__hr-empty");
    expect(empty?.hidden).toBe(false);
    expect(empty?.textContent).toBe("HR max not set");
  });
});

describe("summary read failure", () => {
  it("renders the error state and retries the read from its action", async () => {
    const fixture = createFixtureTransport("default");
    let calls = 0;
    const transport: Transport = (command, args) => {
      if (command === "ride_summary") {
        calls += 1;
        if (calls === 1) {
          return Promise.reject({ message: "summary read failed", retryable: true });
        }
      }
      return fixture(command, args);
    };
    setTransport(transport);

    const { root, screen } = mountScreen();
    await flush();

    const errorView = root.querySelector("sb-empty-state");
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__body")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__footer")?.hidden).toBe(true);
    expect(errorView?.textContent).toContain("summary read failed");
    expect(errorView?.querySelector<HTMLButtonElement>(".sb-empty-state__action")?.hidden).toBe(
      false
    );

    click(root.querySelector(".sb-empty-state__action"));
    await flush();

    expect(calls).toBe(2);
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__body")?.hidden).toBe(false);
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__footer")?.hidden).toBe(false);
    expect(root.querySelector<HTMLElement>("sb-empty-state")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-summary__stat-value")?.textContent).toBe("50:00");
  });
});

describe("summary screen-module lifecycle", () => {
  it("ignores a late ride_summary answer after unmount", async () => {
    const deferred: { resolve?: (dto: SummaryDto) => void } = {};
    const transport: Transport = (command) => {
      if (command === "ride_summary") {
        return new Promise<SummaryDto>((res) => {
          deferred.resolve = res;
        });
      }
      return Promise.resolve({});
    };
    setTransport(transport);

    const root = document.createElement("div");
    document.body.append(root);
    Summary.mount(root, { route: "summary", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-summary") as ScreenSummary;

    Summary.unmount();
    expect(root.querySelector("sb-screen-summary")).toBeNull();

    deferred.resolve?.(fixtureDto());
    await flush();
    expect(screen.dto).toBeNull();
    expect(screen.error).toBeNull();
  });

  it("accepts a delivered SummaryDto through update() and re-renders", async () => {
    setTransport(() => new Promise<never>(() => undefined));
    const root = document.createElement("div");
    document.body.append(root);
    Summary.mount(root, { route: "summary", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-summary") as ScreenSummary;
    await flush();

    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__body")?.hidden).toBe(true);

    Summary.update(fixtureDto());
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__body")?.hidden).toBe(false);
    expect(screen.querySelector(".sb-screen-summary__stat-value")?.textContent).toBe("50:00");
  });
});

describe("summary screen — edge paths", () => {
  const act = (screen: ScreenSummary, detail: unknown): void => {
    screen.dispatchEvent(new CustomEvent("sb-action", { detail, bubbles: true }));
  };
  /** An action as a child control emits it (the screen's own re-emits carry a route). */
  const send = (screen: ScreenSummary, detail: unknown): void => {
    const child =
      screen.querySelector(".sb-screen-summary__header") ??
      screen.querySelector("button") ??
      screen.firstElementChild ??
      screen;
    child.dispatchEvent(new CustomEvent("sb-action", { detail, bubbles: true }));
  };

  it("degrades missing zone names, device roles and a missing graph point list", () => {
    expect(zoneTitle({ zone: "z1", name: null as unknown as string })).toBe("Z1");
    expect(deviceChipLabel({ role: null as unknown as string, name: "Kickr" })).toBe("Kickr");
    expect(deviceChipLabel({ role: "control", name: null as unknown as string })).toBe("Trainer");
    const graph = { ...(fixtureDto().graph as unknown as Record<string, unknown>) };
    graph.points = null;
    const data = summaryGraphData(graph as unknown as SummaryDto["graph"]);
    expect(Array.isArray(data)).toBe(true);
  });

  it("renders a ride whose graph has no traces and a ride without a ride id", async () => {
    const dto = withDto({
      rideId: null as unknown as string,
      graph: { points: [], hasPower: false, hasHeartRate: false } as unknown as SummaryDto["graph"]
    });
    const screen = await renderDto(dto);
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__body")?.hidden).toBe(false);
    // No export flow opens twice and no delete runs without a ride id.
    send(screen, { name: SUMMARY_ACTIONS.delete });
    send(screen, { name: SUMMARY_ACTIONS.deleteConfirm });
    send(screen, { name: SUMMARY_ACTIONS.export });
    send(screen, { name: SUMMARY_ACTIONS.export });
    await flush();
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
  });

  it("ignores actions before the first render and the historical setter keeps a closed menu", async () => {
    const screen = document.createElement("sb-screen-summary") as ScreenSummary;
    act(screen, { name: SUMMARY_ACTIONS.menu });
    act(screen, { name: SUMMARY_ACTIONS.delete });
    act(screen, { name: SUMMARY_ACTIONS.backControl });
    document.body.append(screen);
    screen.historical = false;
    screen.dto = fixtureDto();
    await flush();
    expect(screen.historical).toBe(false);
  });

  it("renders malformed destination entries without crashing and ignores the phone-only actions in wide mode", async () => {
    const dto = withDto({
      sync: [
        { destination: null, state: "notConfigured", nextAttemptAtEpochMs: null } as unknown as SummaryDto["sync"][number]
      ],
      uploads: [
        { ...(fixtureDto().uploads?.[0] ?? {}), rideId: 42 }
      ] as unknown as SummaryDto["uploads"]
    });
    const screen = await renderDto(dto);
    const section = screen.querySelector(".sb-screen-summary__ride-log");
    expect(section).not.toBeNull();
    const rows = [...screen.querySelectorAll(".sb-screen-summary__ride-log-row")];
    expect(rows).toHaveLength(1);
    expect(rows[0]?.getAttribute("data-destination")).toBe("");
    expect(rows[0]?.getAttribute("data-state")).toBe("notConfigured");
    expect(rows[0]?.querySelector(".sb-screen-summary__ride-log-facts")?.textContent).toBe(
      "not uploaded yet"
    );

    const wide = document.createElement("sb-screen-summary") as ScreenSummary;
    wide.wide = true;
    document.body.append(wide);
    wide.dto = fixtureDto();
    await flush();
    send(wide, { name: SUMMARY_ACTIONS.menu });
    await flush();
    expect(wide.menuOpen).toBe(false);
    send(wide, { name: MENU_CLOSE_ACTION });
    send(wide, { name: SUMMARY_ACTIONS.backControl });
    await flush();
    expect(wide.menuOpen).toBe(false);
  });

  it("switches wide → compact → wide without re-parenting the graph and renders without ResizeObserver", async () => {
    const saved = globalThis.ResizeObserver;
    (globalThis as unknown as { ResizeObserver?: unknown }).ResizeObserver = undefined;
    try {
      const screen = document.createElement("sb-screen-summary") as ScreenSummary;
      screen.wide = true;
      document.body.append(screen);
      screen.dto = fixtureDto();
      await flush();
      screen.wide = false;
      await flush();
      screen.wide = true;
      await flush();
      expect(screen.querySelector("sb-ride-graph")).not.toBeNull();
    } finally {
      (globalThis as unknown as { ResizeObserver?: unknown }).ResizeObserver = saved;
    }
  });

  it("ignores a non-finalised ride's menu export and a back control outside historical mode", async () => {
    const dto = withDto({ finalised: false });
    const screen = await renderDto(dto);
    send(screen, { name: SUMMARY_ACTIONS.menu });
    await flush();
    expect(screen.menuOpen).toBe(false);
    send(screen, { name: SUMMARY_ACTIONS.export });
    await flush();
    expect(screen.querySelector("sb-export-flow")).toBeNull();
    send(screen, { name: SUMMARY_ACTIONS.backControl });
    await flush();
  });

  it("keeps the export flow single while one is open and re-appends it after a layout switch", async () => {
    setTransport(createFixtureTransport("default"));
    const screen = await renderDto(fixtureDto());
    send(screen, { name: SUMMARY_ACTIONS.export });
    await flush();
    expect(screen.querySelectorAll("sb-export-flow")).toHaveLength(1);
    send(screen, { name: SUMMARY_ACTIONS.export });
    await flush();
    expect(screen.querySelectorAll("sb-export-flow")).toHaveLength(1);
    screen.wide = true;
    await flush();
    screen.wide = false;
    await flush();
    expect(screen.querySelector("sb-export-flow")).not.toBeNull();
  });

  it("ignores a stray non-object action and an unknown action name", async () => {
    const screen = await renderDto(fixtureDto());
    act(screen, 5);
    act(screen, null);
    act(screen, { name: "noSuchAction" });
    await flush();
    expect(screen.isConnected).toBe(true);
  });
});
