// <sb-screen-summary> edge paths of the merged ride screen (v0.1.3: Ride
// complete = Ride details): malformed DTO shapes, the layout switch with an
// open export flow, wide error states, the compact graph's trace subsets and
// the action guards — the defensive branches the happy paths never reach.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import summaryFixture from "../../tests/fixtures/summary.json";
import rideDetailFixture from "../../tests/fixtures/ride-detail.json";
import { createFixtureTransport } from "../../src/fixtures/transport";
import { setTransport, type SummaryDto, type Transport } from "../ipc";
import { setPlotDriver, type PlotData, type PlotOptions } from "../ride/uplot";
import {
  ScreenSummary,
  SUMMARY_ACTIONS,
  deviceChipLabel,
  summaryGraphData,
  summaryGraphOptions,
  summaryGraphPresence,
  summaryGraphSamples,
  summaryGraphTotalMs,
  summaryHeartRateRange,
  zoneTitle
} from "./Summary";
import * as Summary from "./Summary";
import type { LaptopFooterAction, ScreenContext } from "./screen";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function fixtureDto(): SummaryDto {
  return structuredClone(summaryFixture) as unknown as SummaryDto;
}

function detailDto(): SummaryDto {
  return structuredClone(rideDetailFixture) as unknown as SummaryDto;
}

function withDto(overrides: Partial<SummaryDto>): SummaryDto {
  return { ...fixtureDto(), ...overrides };
}

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

let plots: Array<{ options: PlotOptions; data: PlotData }> = [];

beforeEach(() => {
  plots = [];
  setPlotDriver({
    create(_target, options, data) {
      plots.push({ options, data });
      return { setData: vi.fn(), setSize: vi.fn(), destroy: vi.fn() };
    }
  });
});

afterEach(() => {
  Summary.unmount();
  document.body.replaceChildren();
  setTransport(null);
  setPlotDriver(null);
});

function footerAction(screen: ScreenSummary, name: string): void {
  screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name }, bubbles: true }));
}

function mountScreen(options: { wide?: boolean; rideId?: string; transport?: Transport } = {}): {
  root: HTMLElement;
  screen: ScreenSummary;
  own: Array<Record<string, unknown>>;
  footerWrites: Array<{ label: string; actionName: string; leading: readonly LaptopFooterAction[] }>;
} {
  const root = document.createElement("div");
  document.body.append(root);
  setTransport(options.transport ?? createFixtureTransport("default"));
  const footerWrites: Array<{
    label: string;
    actionName: string;
    leading: readonly LaptopFooterAction[];
  }> = [];
  const ctx: ScreenContext = {
    route: "summary",
    navigate: vi.fn(),
    wide: options.wide === true,
    ...(options.rideId === undefined ? {} : { rideId: options.rideId }),
    ...(options.wide === true
      ? {
          setFooterAction: (
            label: string,
            actionName: string,
            _disabled?: boolean,
            leading?: readonly LaptopFooterAction[]
          ) => {
            footerWrites.push({ label, actionName, leading: leading ?? [] });
          }
        }
      : {})
  };
  Summary.mount(root, ctx);
  const screen = root.querySelector("sb-screen-summary") as ScreenSummary;
  const own: Array<Record<string, unknown>> = [];
  root.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (detail !== null && typeof detail === "object") own.push({ ...detail, target: event.target });
  });
  return { root, screen, own, footerWrites };
}

describe("summary helper edge paths", () => {
  it("titles a zone whose word or name is empty", () => {
    expect(zoneTitle({ zone: "", name: "Tempo" })).toBe("Tempo");
    expect(zoneTitle({ zone: "", name: "   " })).toBe("");
    expect(zoneTitle({ zone: "z3", name: "" })).toBe("Z3");
  });

  it("labels a device whose role or name is empty", () => {
    expect(deviceChipLabel({ role: "", name: "Garmin" })).toBe("Garmin");
    expect(deviceChipLabel({ role: "", name: "   " })).toBe("");
    expect(deviceChipLabel({ role: "control", name: "" })).toBe("Trainer");
  });

  it("tolerates a graph without a points array", () => {
    const bare = { points: undefined } as unknown as SummaryDto["graph"];
    expect(summaryGraphSamples(bare)).toEqual([]);
    expect(summaryGraphPresence(bare)).toEqual({ power: false, heartRate: false });
    expect(summaryGraphTotalMs(bare, 1_500)).toBe(1_500);
    expect(summaryGraphTotalMs(null, undefined)).toBe(0);
    expect(summaryHeartRateRange(bare)).toEqual([0, 1]);
    expect(summaryGraphOptions(bare, 342)).toBeNull();
  });

  it("keeps a non-finite point time on the x axis at zero and widens a one-sided HR range", () => {
    const graph = {
      points: [
        { tMs: Number.NaN, powerW: null, heartRateBpm: 140 },
        { tMs: 1000, powerW: null, heartRateBpm: 150 },
        { tMs: 2000, powerW: null, heartRateBpm: null }
      ]
    } as unknown as SummaryDto["graph"];
    const data = summaryGraphData(graph);
    expect(data[0]).toEqual([0, 1, 2]);
    expect(data).toHaveLength(2);
    expect(data[1]).toEqual([140, 150, null]);
    // Bounds null: the range comes from the points alone.
    expect(summaryHeartRateRange(graph)).toEqual([140, 150]);
    // Only a lower bound: the loop fills the upper one, then the upper side
    // only (a value above an existing bound).
    expect(
      summaryHeartRateRange({
        ...graph,
        minHeartRateBpm: 130,
        maxHeartRateBpm: null
      } as unknown as SummaryDto["graph"])
    ).toEqual([130, 150]);
    expect(
      summaryHeartRateRange({
        ...graph,
        minHeartRateBpm: null,
        maxHeartRateBpm: 160
      } as unknown as SummaryDto["graph"])
    ).toEqual([140, 160]);
    // No HR point at all: the neutral positive range.
    expect(
      summaryHeartRateRange({
        points: [{ tMs: 0, powerW: 100, heartRateBpm: null }]
      } as unknown as SummaryDto["graph"])
    ).toEqual([0, 1]);
  });

  it("builds the compact options for a heart-rate-only graph without a power axis", () => {
    const graph = {
      points: [
        { tMs: 0, powerW: null, heartRateBpm: 140 },
        { tMs: 1000, powerW: null, heartRateBpm: 150 }
      ],
      minHeartRateBpm: 140,
      maxHeartRateBpm: 150
    } as unknown as SummaryDto["graph"];
    const options = summaryGraphOptions(graph, 300);
    expect(options).not.toBeNull();
    expect((options?.axes ?? []).map((axis) => axis.scale)).toEqual(["x", "hr"]);
    expect(options?.scales?.power).toBeUndefined();
  });
});

describe("summary element edge paths", () => {
  it("reflects the ride id, the wide flag and the menu for every setter order", async () => {
    const { screen } = mountScreen();
    await flush();
    expect(screen.rideId).toBe("");
    screen.rideId = "ride-x";
    await flush();
    expect(screen.getAttribute("data-ride-id")).toBe("ride-x");
    // Clearing the requested id falls back to the rendered ride's own id.
    screen.rideId = "";
    await flush();
    expect(screen.getAttribute("data-ride-id")).toBe("ride-01");

    // wide true -> false resets a menu that the wide flag had closed.
    screen.wide = true;
    await flush();
    screen.wide = false;
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("compact");
    screen.historical = true;
    await flush();
    expect(screen.getAttribute("data-mode")).toBe("historical");
  });

  it("re-attaches an open export flow after a layout switch", async () => {
    const { screen } = mountScreen({ rideId: "ride-7f3a" });
    await flush();
    screen.dto = detailDto();
    await flush();
    const trigger = screen.querySelector<HTMLElement>(".sb-screen-summary__header > sb-menu-button");
    click(trigger);
    await flush();
    click(screen.querySelector(".sb-menu__row"));
    await flush();
    const flow = screen.querySelector("sb-export-flow");
    expect(flow).not.toBeNull();

    screen.wide = true;
    await flush();
    expect(screen.querySelector("sb-export-flow")).toBe(flow);

    screen.wide = false;
    await flush();
    expect(screen.querySelector("sb-export-flow")).toBe(flow);
    expect(screen.querySelectorAll("sb-export-flow")).toHaveLength(1);
  });

  it("hides the wide layout while the read is in flight or failed", async () => {
    // A pending read: the wide layout exists but stays hidden.
    const pending = new Promise<SummaryDto>(() => {});
    const loading = mountScreen({
      wide: true,
      transport: (command) => (command === "ride_summary" ? pending : Promise.resolve({}))
    });
    await flush();
    expect(loading.screen.querySelector<HTMLElement>(".sb-screen-summary__wide-layout")?.hidden).toBe(
      true
    );
    // The wide composition draws no screen-owned footer and clears the shell
    // footer while the read is in flight (issue 416).
    expect(loading.screen.querySelector(".sb-screen-summary__footer")).toBeNull();
    expect(loading.footerWrites[loading.footerWrites.length - 1]).toEqual({
      label: "",
      actionName: "",
      leading: []
    });

    // A failing read: the error view replaces the headless wide block.
    const failing = mountScreen({
      wide: true,
      transport: () => Promise.reject({ message: "boom", retryable: true })
    });
    await flush();
    expect(failing.screen.querySelector<HTMLElement>(".sb-screen-summary__wide-layout")?.hidden).toBe(
      true
    );
    const empty = failing.screen.querySelector("sb-empty-state");
    expect(empty?.textContent).toContain("boom");
  });

  it("renders a malformed dto without a block and keeps the live footer hidden", async () => {
    const screen = document.createElement("sb-screen-summary") as ScreenSummary;
    document.body.append(screen);
    screen.dto = withDto({
      rideId: undefined,
      intervals: undefined,
      devices: undefined,
      sync: undefined,
      graph: undefined,
      hrZoneTimes: null,
      zones: undefined,
      powerCurve: undefined
    } as unknown as Partial<SummaryDto>);
    await flush();

    expect(screen.querySelector(".sb-screen-summary__activity")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__trace")).toBeNull();
    expect(screen.querySelectorAll(".sb-screen-summary__stat")).toHaveLength(6);
    expect(screen.querySelector(".sb-screen-summary__details")).not.toBeNull();
    expect(screen.querySelector(".sb-screen-summary__hr-zones")).toBeNull();
    // A read without a powerCurve array (issue 551) attaches no curve block.
    expect(screen.querySelector(".sb-screen-summary__power-curve")).toBeNull();
    expect(screen.querySelector("sb-button-primary")).not.toBeNull();

    // The wide composition tolerates the same shape; the one primary moved to
    // the shell footer, so the screen itself carries none (issue 416).
    screen.wide = true;
    await flush();
    expect(screen.querySelector(".sb-screen-summary__wide-grid")).not.toBeNull();
    expect(screen.querySelector(".sb-screen-summary__wide-power-curve")).toBeNull();
    expect(screen.querySelectorAll("sb-button-primary")).toHaveLength(0);
    expect(screen.querySelector(".sb-screen-summary__footer")).toBeNull();
  });

  it("draws a wide free ride without the zone or interval block", async () => {
    const screen = document.createElement("sb-screen-summary") as ScreenSummary;
    screen.wide = true;
    document.body.append(screen);
    screen.dto = withDto({ freeRide: true, intervals: [] });
    await flush();

    expect(screen.querySelector(".sb-screen-summary__wide-grid")).not.toBeNull();
    expect(screen.querySelector(".sb-screen-summary__wide-zone-table")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__wide-main .sb-screen-summary__intervals")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__wide-main .sb-screen-summary__zones")).toBeNull();

    // A day ride with no device and no destination keeps an empty side column.
    screen.dto = withDto({ devices: [], sync: [] });
    await flush();
    const side = screen.querySelector(".sb-screen-summary__wide-side");
    expect(side?.querySelectorAll("sb-device-chip")).toHaveLength(0);
    expect(side?.querySelectorAll(".sb-screen-summary__ride-log-row")).toHaveLength(0);
    expect(side?.querySelector(".sb-screen-summary__ride-log")).toBeNull();
  });

  it("re-uses the same graph node when the layout flips wide and back", async () => {
    const { screen } = mountScreen();
    await flush();
    screen.wide = true;
    await flush();
    const first = screen.querySelector("sb-ride-graph");
    expect(first).not.toBeNull();
    screen.wide = false;
    await flush();
    expect(screen.querySelector("sb-ride-graph")).toBeNull();
    screen.wide = true;
    await flush();
    expect(screen.querySelector("sb-ride-graph")).toBe(first);
    expect(screen.querySelectorAll("sb-ride-graph")).toHaveLength(1);
  });

  it("draws the compact graph for a heart-rate-only trace", async () => {
    const screen = document.createElement("sb-screen-summary") as ScreenSummary;
    document.body.append(screen);
    screen.dto = withDto({
      graph: {
        points: [
          { tMs: 0, powerW: null, heartRateBpm: 140 },
          { tMs: 60000, powerW: null, heartRateBpm: 150 }
        ],
        minPowerW: null,
        maxPowerW: null,
        minHeartRateBpm: 140,
        maxHeartRateBpm: 150
      }
    } as unknown as Partial<SummaryDto>);
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__plot")?.getAttribute("data-series")).toBe(
      "hr"
    );
    // The graph plot plus the power curve (issue 551) from the fixture.
    expect(plots).toHaveLength(2);
    screen.remove();
  });

  it("ignores stray actions on the merged screen: menu off wide / unfinalised, close when shut, export before finalise", async () => {
    const wide = mountScreen({ wide: true });
    await flush();
    wide.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SUMMARY_ACTIONS.menu }, bubbles: true })
    );
    wide.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SUMMARY_ACTIONS.export }, bubbles: true })
    );
    await flush();
    expect(wide.screen.menuOpen).toBe(false);
    // Only the dispatched actions themselves; the screen re-emits nothing.
    expect(wide.own.filter((event) => "rideId" in event)).toEqual([]);

    const compact = mountScreen();
    await flush();
    compact.screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: "exportFlowClose" },
        bubbles: true
      })
    );
    compact.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SUMMARY_ACTIONS.export }, bubbles: true })
    );
    await flush();
    expect(compact.screen.menuOpen).toBe(false);
    expect(compact.screen.querySelector("sb-export-flow")).toBeNull();

    // Unfinalised: the export action is ignored and the menu stays hidden.
    compact.screen.dto = withDto({ finalised: false });
    await flush();
    compact.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SUMMARY_ACTIONS.export }, bubbles: true })
    );
    compact.screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SUMMARY_ACTIONS.menu }, bubbles: true })
    );
    footerAction(compact.screen, SUMMARY_ACTIONS.footerExport);
    await flush();
    expect(compact.screen.querySelector("sb-export-flow")).toBeNull();
    expect(compact.screen.menuOpen).toBe(false);
    expect(compact.screen.querySelector<HTMLElement>("sb-menu-button")?.hidden).toBe(true);
  });

  it("ignores host-forwarded back, delete-confirm and delete-cancel actions without a dialog", async () => {
    const { screen, own } = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();
    screen.dto = detailDto();
    await flush();
    const before = own.length;
    for (const name of [
      SUMMARY_ACTIONS.backControl,
      SUMMARY_ACTIONS.deleteConfirm,
      SUMMARY_ACTIONS.deleteCancel
    ]) {
      screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name }, bubbles: true }));
    }
    await flush();
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
    expect(own.slice(before).filter((event) => "route" in event)).toEqual([]);
  });

  it("falls back to the dto ride id for export when the stored-ride id is empty", async () => {
    const { screen, own } = mountScreen({ wide: true });
    await flush();
    screen.historical = true;
    screen.rideId = "";
    screen.dto = withDto({ rideId: "ride-01" });
    await flush();
    footerAction(screen, SUMMARY_ACTIONS.footerExport);
    await flush();
    expect(own.find((event) => event.name === SUMMARY_ACTIONS.export)).toMatchObject({
      name: "export",
      rideId: "ride-01"
    });
    // Export stays a no-op when neither id is known.
    const bare = mountScreen({ wide: true });
    await flush();
    bare.screen.dto = withDto({ rideId: "" });
    await flush();
    const before = bare.own.length;
    footerAction(bare.screen, SUMMARY_ACTIONS.footerExport);
    footerAction(bare.screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    expect(
      bare.own
        .slice(before)
        .filter(
          (event) => event.name === SUMMARY_ACTIONS.export || event.name === SUMMARY_ACTIONS.delete
        )
    ).toEqual([]);
  });

  it("does not re-open a second export flow while one is open", async () => {
    const { screen } = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();
    screen.dto = detailDto();
    await flush();
    footerAction(screen, SUMMARY_ACTIONS.footerExport);
    await flush();
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: SUMMARY_ACTIONS.footerExport }, bubbles: true })
    );
    await flush();
    expect(screen.querySelectorAll("sb-export-flow")).toHaveLength(1);
  });

  it("drops a late failing answer after unmount and leaves no error behind", async () => {
    let rejectRead: ((reason: unknown) => void) | undefined;
    const transport: Transport = () =>
      new Promise<SummaryDto>((_resolve, reject) => {
        rejectRead = reject;
      });
    const { screen } = mountScreen({ rideId: "ride-7f3a", transport });
    await flush();
    Summary.unmount();
    rejectRead?.({ message: "late", retryable: false });
    await flush();
    expect(screen.error).toBeNull();
  });

  it("skips the graph block when the compact graph has no series", async () => {
    const screen = document.createElement("sb-screen-summary") as ScreenSummary;
    document.body.append(screen);
    screen.dto = withDto({
      graph: { points: [{ tMs: 0, powerW: null, heartRateBpm: null }] },
      powerCurve: []
    } as unknown as Partial<SummaryDto>);
    await flush();
    expect(screen.querySelector(".sb-screen-summary__graph")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__power-curve")).toBeNull();
    expect(plots).toHaveLength(0);
  });

  it("keeps the phone screens free of the wide parts when the read fails before a dto arrives", async () => {
    const error = { message: "summary read failed", retryable: false };
    const transport: Transport = (command) =>
      command === "ride_summary" ? Promise.reject(error) : Promise.resolve({});
    const { screen } = mountScreen({ transport });
    await flush();
    expect(screen.error?.message).toBe("summary read failed");
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__body")?.hidden).toBe(true);
    expect(screen.querySelector("sb-menu-button")?.hasAttribute("hidden")).toBe(true);
  });
});
