// <sb-screen-summary> ride-details tests (UI-27, merged into the one ride
// screen: operator report 2026-12-19, v0.1.3 — "Ride complete = Ride
// details"): the stored ride opened from History reads `ride_detail`, is
// titled `Ride details`, carries the ride meta as its subtitle and renders
// the L11 blocks — the whole-ride detail graph with the hover cursor, the
// sources line of a merged ride, the five-band HR-zone time block (Q35 = b;
// the RC-05 snapshot line and the ANA-10 rule sentence were removed from the
// user view on 2026-12-29 — operator finding 4, v0.1.25), `Export` (200 x 44)
// and `Delete…` with the explicit destructive confirmation and its
// `delete_ride` call — plus the error / retry / lifecycle paths of the read.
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
  ScreenSummary,
  SUMMARY_ACTIONS,
  formatRideDetailMeta,
  formatRideDetailSources,
  hrZoneBandLabel,
  hrZoneBpmRange,
  hrZoneTime
} from "./Summary";
import * as Summary from "./Summary";
import type { LaptopFooterAction, ScreenContext } from "./screen";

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

/** Deliver a wide shell footer action the way app.ts forwards a footer click (issue 416). */
function footerAction(screen: ScreenSummary, name: string): void {
  screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name }, bubbles: true }));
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
  Summary.unmount();
  document.body.replaceChildren();
});

interface FooterWrite {
  label: string;
  actionName: string;
  disabled: boolean;
  leading: readonly LaptopFooterAction[];
}

interface Mounted {
  root: HTMLElement;
  screen: ScreenSummary;
  own: Array<Record<string, unknown>>;
  calls: Array<{ command: string; args: Record<string, unknown> | undefined }>;
  footerWrites: FooterWrite[];
}

function mountScreen(
  options: {
    wide?: boolean;
    rideId?: string;
    mergedFrom?: readonly string[];
    setHeader?: (title: string, subtitle: string) => void;
  } = {}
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
  const footerWrites: FooterWrite[] = [];
  const ctx: ScreenContext = {
    route: "summary",
    navigate: vi.fn(),
    wide: options.wide === true,
    ...(options.rideId === undefined ? {} : { rideId: options.rideId }),
    ...(options.mergedFrom === undefined ? {} : { mergedFrom: options.mergedFrom }),
    ...(options.setHeader === undefined ? {} : { setHeader: options.setHeader }),
    ...(options.wide === true
      ? {
          setFooterAction: (
            label: string,
            actionName: string,
            disabled?: boolean,
            leading?: readonly LaptopFooterAction[]
          ) => {
            footerWrites.push({ label, actionName, disabled: disabled === true, leading: leading ?? [] });
          }
        }
      : {})
  };
  Summary.mount(root, ctx);
  const screen = root.querySelector("sb-screen-summary") as ScreenSummary;
  const own: Mounted["own"] = [];
  root.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (detail === null || typeof detail !== "object") return;
    own.push({ ...detail, target: event.target });
  });
  return { root, screen, own, calls, footerWrites };
}

describe("ride-details formatting helpers (UI-27)", () => {
  it("builds the ride meta and sources lines", () => {
    const dto = fixtureDto();
    expect(formatRideDetailMeta(dto)).toBe("15 Dec 2026 · Sweet Spot 3 × 10");
    expect(formatRideDetailMeta({ ...dto, workoutName: null })).toBe("15 Dec 2026 · —");
    expect(formatRideDetailSources("r-2432", ["r-2431"])).toBe(
      "Sources · r-2432 + r-2431 · both raw logs kept, nothing resampled"
    );
    expect(formatRideDetailSources("r-2432", [])).toBe("");
    expect(formatRideDetailSources("r-2432", [""])).toBe("");
  });

  it("formats the HR bands from the DTO's own bounds and times", () => {
    const zone = fixtureDto().hrZoneTimes[0];
    if (zone === undefined) throw new Error("fixture misses hrZoneTimes");
    expect(hrZoneBandLabel(zone)).toBe("50–60 %");
    expect(hrZoneBpmRange(zone)).toBe("93–111 bpm");
    expect(hrZoneTime(zone)).toBe("02:00");
  });
});

describe("summary screen as Ride details (UI-27, one ride screen)", () => {
  it("renders every ride-details block from the stored ride read", async () => {
    const { screen } = mountScreen({ rideId: "ride-7f3a" });
    await flush();

    expect(screen.getAttribute("data-ride-id")).toBe("ride-7f3a");
    expect(screen.getAttribute("data-mode")).toBe("historical");
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.rideDetail.title")
    );
    // The phone header keeps the title alone; the meta is the laptop header's.
    expect(screen.querySelector(".sb-screen-header-phone__subtitle")?.textContent ?? "").toBe("");

    // The snapshot line and the ANA-10 rule sentence are gone from the ride
    // page (operator finding 4, v0.1.25, 2026-12-29).
    expect(screen.querySelector(".sb-screen-summary__snapshot")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__rule")).toBeNull();
    expect(screen.textContent ?? "").not.toContain("Snapshot in this ride");
    expect(screen.textContent ?? "").not.toContain("computed from this snapshot");
    // The sources line is attached only on a merged ride.
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__sources")?.hidden).toBe(true);

    // The heart-rate zone block (issue 548): the same ZoneRow contract and
    // static bar on the five bands h1 … h5, directly after the power zones.
    const hrBlock = screen.querySelector(".sb-screen-summary__hr-zones");
    expect(hrBlock).not.toBeNull();
    expect(hrBlock?.classList.contains("sb-screen-summary__zone-block")).toBe(true);
    const rows = screen.querySelectorAll(".sb-screen-summary__hr-zones sb-zone-row");
    expect(rows).toHaveLength(5);
    expect(
      [...screen.querySelectorAll(".sb-screen-summary__hr-zones .sb-zone-row__name")].map(
        (node) => node.textContent
      )
    ).toEqual(["Z1 50–60 %", "Z2 60–70 %", "Z3 70–80 %", "Z4 80–90 %", "Z5 90–100 %"]);
    expect(
      [...screen.querySelectorAll(".sb-screen-summary__hr-zones .sb-zone-row__range")].map(
        (node) => node.textContent
      )
    ).toEqual(["93–111 bpm", "111–130 bpm", "130–148 bpm", "148–167 bpm", "167–185 bpm"]);
    expect(
      [...screen.querySelectorAll(".sb-screen-summary__hr-zones .sb-zone-row__time")].map(
        (node) => node.textContent
      )
    ).toEqual(["02:00", "05:00", "07:00", "04:00", "01:00"]);
    expect(
      [...screen.querySelectorAll(".sb-screen-summary__hr-zones .sb-zone-row__pct")].map(
        (node) => node.textContent
      )
    ).toEqual(["11 %", "26 %", "37 %", "21 %", "5 %"]);
    expect(
      [...screen.querySelectorAll(".sb-screen-summary__hr-zones sb-zone-row")].map((node) =>
        node.getAttribute("data-zone")
      )
    ).toEqual(["h1", "h2", "h3", "h4", "h5"]);
    expect(
      screen.querySelectorAll(".sb-screen-summary__hr-zones .sb-zone-progress-bar__segment")
    ).toHaveLength(5);
    expect(screen.querySelectorAll(".sb-screen-summary__hr-zones sb-zone-legend-item")).toHaveLength(5);
    // The laps close the compact past-ride page (operator finding 6, issue 552):
    // stats → zones → hr-zones → graph → power-curve → details → ride-log → intervals.
    const body = screen.querySelector(".sb-screen-summary__body");
    expect(
      [...(body?.children ?? [])].map(
        (child) => child.className.split(/\s+/)[0]?.replace("sb-screen-summary__", "") ?? ""
      )
    ).toEqual([
      "stats",
      "zones",
      "hr-zones",
      "graph",
      "power-curve",
      "details",
      "ride-log",
      "intervals"
    ]);
  });

  it("draws the summary graph through the compact uPlot card and the wide detail graph with the hover cursor", async () => {
    const { screen } = mountScreen({ rideId: "ride-7f3a" });
    await flush();

    // Compact: the phone's own uPlot plot, axes x/power/hr, no cadence — the
    // power curve (issue 551) is the second plot.
    expect(plots).toHaveLength(2);
    const compact = plots[0]?.options;
    if (compact === undefined) throw new Error("no compact plot captured");
    expect((compact.axes ?? []).map((axis) => axis.scale)).toEqual(["x", "power", "hr"]);
    expect(compact.height).toBe(164);
    expect((compact.series ?? []).map((series) => (typeof series.label === "string" ? series.label : ""))).toEqual([
      "",
      "Power (W)",
      "Heart rate (bpm)"
    ]);
    expect(screen.querySelector<HTMLElement>(".sb-screen-summary__plot")?.getAttribute("data-series")).toBe(
      "power hr"
    );

    // Wide: the L11 detail variant (520 px, cursor on, no rail, no switch)
    // plus the power curve's own plot.
    const wide = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();
    const graph = wide.screen.querySelector("sb-ride-graph");
    expect(graph?.getAttribute("data-variant")).toBe("detail");
    expect(graph?.getAttribute("data-rail")).toBeNull();
    expect(graph?.querySelectorAll(".sb-ride-graph__window-button")).toHaveLength(0);
    expect(plots).toHaveLength(4);
    const widePlots = plots.slice(2).map((plot) => plot.options);
    const detail = widePlots.find((options) => options.height === 520);
    const curve = widePlots.find((options) => options.height === 260);
    if (detail === undefined || curve === undefined) throw new Error("no wide plot captured");
    expect(detail.cursor?.show).toBe(true);
    expect(detail.legend?.show).toBe(false);
    expect(detail.height).toBe(520);
    expect(Object.keys(detail.scales ?? {})).toEqual(["x", "power", "hr"]);
    expect((detail.axes ?? []).map((axis) => axis.scale)).toEqual(["x", "power", "hr"]);
    expect((detail.series ?? []).map((series) => (typeof series.label === "string" ? series.label : "")).join(" ")).not.toMatch(
      /cadence/i
    );
    expect(curve.cursor?.show).toBe(false);
    expect((curve.axes ?? []).map((axis) => axis.scale)).toEqual(["x", "power"]);
  });

  it("renders HR max not set and no HR rows when the stored ride carries no bands", async () => {
    const { screen } = mountScreen({ rideId: "ride-7f3a" });
    await flush();
    screen.dto = withDto({ hrZoneTimes: [], maxHrBpm: null, maxHrSource: null });
    await flush();

    expect(screen.querySelectorAll(".sb-screen-summary__hr-zone")).toHaveLength(0);
    const emptyLine = screen.querySelector<HTMLElement>(".sb-screen-summary__hr-empty");
    expect(emptyLine?.hidden).toBe(false);
    expect(emptyLine?.textContent).toBe("HR max not set");
  });

  it("names both sources on a merged ride opened from History", async () => {
    const { screen } = mountScreen({
      rideId: "ride-7f3a",
      mergedFrom: ["ride-0b0e"]
    });
    await flush();

    const sources = screen.querySelector<HTMLElement>(".sb-screen-summary__sources");
    expect(sources?.hidden).toBe(false);
    expect(sources?.textContent).toBe(
      "Sources · ride-7f3a + ride-0b0e · both raw logs kept, nothing resampled"
    );
  });

  it("emits Export with the ride id and opens the delete confirmation with its wording", async () => {
    const { screen, own, footerWrites } = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();

    // The stored ride hands Delete… and Export to the shared shell footer
    // (issue 416) and appends no action row to the body.
    expect(screen.querySelector(".sb-screen-summary__wide-actions")).toBeNull();
    expect(footerWrites[footerWrites.length - 1]).toEqual({
      label: "",
      actionName: "",
      disabled: false,
      leading: [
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
      ]
    });
    footerAction(screen, SUMMARY_ACTIONS.footerExport);
    await flush();
    expect(own.map((event) => event.name)).toContain(SUMMARY_ACTIONS.export);
    expect(own.find((event) => event.name === SUMMARY_ACTIONS.export)).toMatchObject({
      name: "export",
      rideId: "ride-7f3a"
    });
    // Close the export flow before the delete check.
    click(screen.querySelector("sb-export-flow .sb-export-flow__cancel"));
    await flush();

    // Nothing is deleted until the confirmation is accepted.
    footerAction(screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    expect(own.find((event) => event.name === SUMMARY_ACTIONS.delete)).toMatchObject({
      name: "delete",
      rideId: "ride-7f3a"
    });
    const dialog = screen.querySelector("sb-dialog-danger");
    expect(dialog).not.toBeNull();
    expect(dialog?.textContent).toContain("Deletes this ride and its samples on this device.");

    // Cancel closes the dialog and sends no command.
    click(dialog?.querySelector(".sb-button-secondary"));
    await flush();
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
  });

  it("opens the export flow dialog on the wide screen and closes it without writing (UI-29)", async () => {
    const { screen, calls } = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();

    footerAction(screen, SUMMARY_ACTIONS.footerExport);
    await flush();

    const flow = screen.querySelector("sb-export-flow");
    expect(flow).not.toBeNull();
    expect(flow?.getAttribute("data-layout")).toBe("dialog");
    expect(flow?.querySelector(".sb-export-flow__title")?.textContent).toBe("Export ride");
    expect(calls.find((call) => call.command === "export_preview")?.args).toEqual({
      rideId: "ride-7f3a",
      format: "fit"
    });

    click(flow?.querySelector(".sb-export-flow__cancel"));
    await flush();
    expect(screen.querySelector("sb-export-flow")).toBeNull();
    expect(calls.some((call) => call.command === "pick_export_destination")).toBe(false);

    // Re-opening appends a fresh flow.
    footerAction(screen, SUMMARY_ACTIONS.footerExport);
    await flush();
    expect(screen.querySelector("sb-export-flow")).not.toBeNull();
  });

  it("deletes only on the confirmation and routes back to History", async () => {
    const { screen, own, calls } = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();

    footerAction(screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    click(screen.querySelector("sb-dialog-danger .sb-button-primary"));
    await flush();

    expect(calls.map((call) => call.command)).toContain("delete_ride");
    expect(calls.find((call) => call.command === "delete_ride")?.args).toEqual({
      rideId: "ride-7f3a",
      confirmed: true
    });
    expect(own.find((event) => event.name === SUMMARY_ACTIONS.deleted)).toMatchObject({
      name: "deleted",
      route: "history"
    });
  });

  it("shows the error state with Retry when the stored ride read fails", async () => {
    const error = { message: "ride not found", retryable: false };
    setTransport(() => Promise.reject(error));
    const root = document.createElement("div");
    document.body.append(root);
    Summary.mount(root, { route: "summary", navigate: vi.fn(), rideId: "missing" });
    const screen = root.querySelector("sb-screen-summary") as ScreenSummary;
    await flush();

    expect(screen.error?.message).toBe("ride not found");
    const empty = screen.querySelector("sb-empty-state");
    expect(empty?.getAttribute("title")).toBe(t("app.error.title"));
    expect(empty?.getAttribute("action-label")).toBe(t("app.error.retry"));
  });

  it("renders the wide block without the phone header and reports the title and ride meta", async () => {
    const headers: Array<[string, string]> = [];
    const { screen } = mountScreen({
      wide: true,
      rideId: "ride-7f3a",
      setHeader: (title, subtitle) => headers.push([title, subtitle])
    });
    await flush();

    expect(screen.wide).toBe(true);
    expect(screen.historical).toBe(true);
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector(".sb-screen-summary__wide-layout")).not.toBeNull();
    expect(screen.querySelector("sb-ride-graph")?.getAttribute("data-variant")).toBe("detail");
    expect(headers[headers.length - 1]).toEqual([
      t("screens.rideDetail.title"),
      "15 Dec 2026 · Sweet Spot 3 × 10"
    ]);
  });

  it("re-reads the stored ride when the error state's Retry action fires", async () => {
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
    Summary.mount(root, { route: "summary", navigate: vi.fn(), rideId: "ride-7f3a" });
    const screen = root.querySelector("sb-screen-summary") as ScreenSummary;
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

    Summary.update(withDto({ rideId: "ride-7f3a", workoutName: "Updated plan" }));
    await flush();
    expect(screen.dto?.workoutName).toBe("Updated plan");

    Summary.update("not a dto");
    await flush();
    expect(screen.dto?.workoutName).toBe("Updated plan");

    Summary.unmount();
    Summary.update({ rideId: "ride-after-unmount" });
    await flush();
    expect(screen.dto?.rideId).toBe("ride-7f3a");
    expect(document.body.querySelector("sb-screen-summary")).toBeNull();
  });
});

function deferred<T>(): {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (reason: unknown) => void;
} {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe("summary screen as Ride details — edge paths (UI-27)", () => {
  it("formats the ride meta line with blank and missing fields", () => {
    const dto = fixtureDto();
    expect(formatRideDetailMeta({ ...dto, startedAtEpochMs: Number.NaN })).toBe(
      "Sweet Spot 3 × 10"
    );
    expect(formatRideDetailMeta({ ...dto, workoutName: "   " })).toBe("15 Dec 2026 · —");
  });

  it("exposes the element getters and tolerates nullish setters", () => {
    const screen = document.createElement("sb-screen-summary") as ScreenSummary;
    screen.rideId = null as unknown as string;
    expect(screen.rideId).toBe("");
    screen.mergedFrom = null;
    expect(screen.mergedFrom).toEqual([]);
    screen.dto = null;
    expect(screen.dto).toBeNull();
    screen.error = null;
    expect(screen.error).toBeNull();
    screen.wide = false;
    expect(screen.wide).toBe(false);
    screen.historical = false;
    expect(screen.historical).toBe(false);
  });

  it("keeps the dialog open with the error message when delete_ride fails", async () => {
    const { screen, own } = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();
    setTransport(() => Promise.reject({ message: "disk full", retryable: true }));

    footerAction(screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    click(screen.querySelector("sb-dialog-danger .sb-button-primary"));
    await flush();

    expect(screen.querySelector("sb-dialog-danger")).not.toBeNull();
    const error = screen.querySelector<HTMLElement>(".sb-screen-summary__delete-error");
    expect(error?.hidden).toBe(false);
    expect(error?.textContent).toBe("disk full");
    expect(own.map((event) => event.name)).not.toContain(SUMMARY_ACTIONS.deleted);
  });

  it("ignores malformed and unknown actions and guards empty-id controls", async () => {
    const { screen, calls } = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();
    const child = screen.querySelector(".sb-screen-summary__wide-layout") as HTMLElement;

    child.dispatchEvent(new CustomEvent("sb-action", { bubbles: true, detail: null }));
    child.dispatchEvent(new CustomEvent("sb-action", { bubbles: true, detail: { name: "mystery" } }));
    child.dispatchEvent(
      new CustomEvent("sb-action", { bubbles: true, detail: { name: SUMMARY_ACTIONS.deleteCancel } })
    );
    child.dispatchEvent(
      new CustomEvent("sb-action", { bubbles: true, detail: { name: SUMMARY_ACTIONS.deleteConfirm } })
    );
    await flush();
    expect(calls.map((call) => call.command)).not.toContain("delete_ride");
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();

    // A live screen whose dto carries no ride id: the controls still bubble
    // their own sb-action, but the screen never re-emits one of its own.
    const live = mountScreen({ wide: true });
    await flush();
    live.screen.dto = withDto({ rideId: "" });
    await flush();
    const ownBefore = live.own.length;
    footerAction(live.screen, SUMMARY_ACTIONS.footerExport);
    footerAction(live.screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    const emitted = live.own.slice(ownBefore).filter((event) => event.target === live.screen);
    expect(emitted.filter((event) => event.name === SUMMARY_ACTIONS.export)).toEqual([]);
    expect(emitted.filter((event) => event.name === SUMMARY_ACTIONS.delete)).toEqual([]);
    expect(live.screen.querySelector("sb-dialog-danger")).toBeNull();
  });

  it("ignores a delete answer that lands after the screen was detached", async () => {
    const { screen, own } = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();
    const pending = deferred<{ rideId: string; deletedAtEpochMs: number }>();
    setTransport((command) => {
      if (command === "delete_ride") return pending.promise;
      return Promise.reject({ message: `unexpected ${command}`, retryable: false });
    });

    footerAction(screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    click(screen.querySelector("sb-dialog-danger .sb-button-primary"));
    await flush();
    Summary.unmount();
    pending.resolve({ rideId: "ride-7f3a", deletedAtEpochMs: 0 });
    await flush();
    expect(own.map((event) => event.name)).not.toContain(SUMMARY_ACTIONS.deleted);

    // The same late failure keeps no dialog state behind.
    const failing = deferred<{ rideId: string; deletedAtEpochMs: number }>();
    const second = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();
    setTransport((command) => {
      if (command === "delete_ride") return failing.promise;
      return Promise.reject({ message: `unexpected ${command}`, retryable: false });
    });
    footerAction(second.screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    click(second.screen.querySelector("sb-dialog-danger .sb-button-primary"));
    await flush();
    Summary.unmount();
    failing.reject({ message: "late failure", retryable: false });
    await flush();
    expect(
      second.screen.querySelector(".sb-screen-summary__delete-error")?.textContent ?? ""
    ).toBe("");
  });
});

describe("summary screen edge paths after the snapshot removal (2026-12-29)", () => {
  const upload = {
    destination: "intervals",
    externalId: "statsbiker:ride-7f3a",
    remoteId: "8f3c2a1",
    uploadedAtEpochMs: 1797345900000
  };

  it("drops the upload audit link when the ride carries no string ride id", async () => {
    const { screen } = mountScreen({ rideId: "ride-7f3a" });
    await flush();
    screen.dto = withDto({ uploads: [upload], rideId: null as unknown as string });
    await flush();
    expect(screen.querySelectorAll(".sb-screen-summary__ride-log-row")).toHaveLength(1);
    expect(screen.querySelector(".sb-screen-summary__ride-log-audit")).toBeNull();
  });

  it("measures the compact plot width when the layout reports one", async () => {
    const proto = window.HTMLElement.prototype as unknown as { clientWidth?: number };
    const original = Object.getOwnPropertyDescriptor(window.HTMLElement.prototype, "clientWidth");
    Object.defineProperty(window.HTMLElement.prototype, "clientWidth", {
      configurable: true,
      get: () => 358
    });
    try {
      mountScreen({ rideId: "ride-7f3a" });
      await flush();
      // The graph and the power curve (issue 551) both measure the 358 px card.
      expect(plots).toHaveLength(2);
      expect(plots[0]?.options.width).toBe(358);
      expect(plots[1]?.options.width).toBe(358);
    } finally {
      if (original !== undefined) {
        Object.defineProperty(window.HTMLElement.prototype, "clientWidth", original);
      } else {
        delete proto.clientWidth;
      }
    }
  });

  it("keeps the detail graph mounted when the wide layout comes back", async () => {
    const { screen } = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();
    screen.wide = false;
    await flush();
    screen.wide = true;
    await flush();
    expect(screen.querySelectorAll("sb-ride-graph")).toHaveLength(1);
  });

  it("ignores Delete while no DTO is set and flips historical mode back", async () => {
    const { screen, own } = mountScreen({ rideId: "ride-7f3a", wide: true });
    await flush();
    screen.dto = null;
    await flush();
    footerAction(screen, SUMMARY_ACTIONS.footerDelete);
    await flush();
    expect(own.filter((event) => event.name === SUMMARY_ACTIONS.delete)).toEqual([]);
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
    screen.historical = true;
    expect(screen.historical).toBe(true);
    screen.historical = false;
    expect(screen.historical).toBe(false);
  });
});
