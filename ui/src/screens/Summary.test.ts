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

import { afterEach, describe, expect, it, vi } from "vitest";
import summaryFixture from "../../tests/fixtures/summary.json";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport, type SummaryDto, type Transport, type ZoneShareDto } from "../ipc";
import {
  INTERVAL_COLUMNS,
  ScreenSummary,
  SUMMARY_ACTIONS,
  intervalCells,
  sweetSpotLine,
  summaryStats,
  zoneBarSegments,
  zoneRowView,
  zoneTitle
} from "./Summary";
import * as Summary from "./Summary";
import type { ScreenContext } from "./screen";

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

afterEach(() => {
  Summary.unmount();
  document.body.replaceChildren();
  setTransport(null);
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
  it("has exactly the six named columns and no deviation column", async () => {
    const screen = await renderDto(fixtureDto());
    const table = screen.querySelector("sb-screen-summary .sb-screen-summary__interval-table");
    expect(table).not.toBeNull();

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
    ).toEqual(["35%", "13%", "17%", "15%", "10%", "10%"]);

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

  it("offers no export action anywhere on 05 (DATA-05 is v0.2)", async () => {
    setTransport(createFixtureTransport("default"));
    const { screen } = mountScreen();
    await flush();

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
  });
});

describe("summary helpers", () => {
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
      sharePermille: 540
    };
    expect(zoneRowView(zone)).toEqual({
      zone: "z3",
      name: "Z3 Tempo",
      time: "27:00",
      pct: "54 %",
      sharePermille: 540
    });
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
