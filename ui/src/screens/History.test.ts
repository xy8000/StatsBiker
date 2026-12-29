// <sb-screen-history> DOM tests (UI-25): 13 History — the history read, the
// month header and the ride rows, the filter row (range + template chip) with
// the filter state kept across responses, `Clear filters`, the two empty
// states, the row tap to the ride, the row action sheet, the destructive
// confirmation and its `delete_ride` call, the error / retry path and the
// wide placeholder body (L12 is UI-26).
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../copy/strings";
import {
  setTransport,
  type DeleteRideResultDto,
  type HistoryDto,
  type HistoryQueryDto,
  type HistoryRideDto,
  type Transport
} from "../ipc";
import {
  HISTORY_ACTIONS,
  ScreenHistory,
  formatHistoryMonth,
  formatHistorySheetLine,
  formatHistoryWhen,
  formatHistoryDuration,
  formatHistoryMergedMarker,
  formatHistorySubtitle,
  formatHistoryWideDate,
  historyRemoteDeleteAvailable,
  historySyncWord
} from "./History";
import * as History from "./History";
import type { ScreenContext } from "./screen";

const flush = async (turns = 20): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

/** A local wall-clock epoch (the screen formats dates in local time). */
function localEpoch(year: number, month: number, day: number, hour: number, minute: number): number {
  return new Date(year, month - 1, day, hour, minute, 0, 0).getTime();
}

function ride(overrides: Partial<HistoryRideDto>): HistoryRideDto {
  return {
    rideId: "ride-default",
    startedAtEpochMs: localEpoch(2026, 12, 2, 8, 12),
    workoutId: "starter-sweet-spot-3x20",
    workoutName: "Sweet Spot 3 × 20",
    durationMs: 3_852_000,
    workKj: 512,
    avgPowerW: 171,
    syncState: "localOnly",
    freeRide: false,
    hasPlan: true,
    mergedFrom: [],
    remoteTargets: [],
    ...overrides
  };
}

/** The default three rides: two in December 2026, one plan-less in November. */
function historyDto(): HistoryDto {
  const rides = [
    ride({ rideId: "ride-dec-02" }),
    ride({
      rideId: "ride-dec-01",
      startedAtEpochMs: localEpoch(2026, 12, 1, 19, 20),
      workoutId: "threshold-2x20",
      workoutName: "Threshold 2 × 20",
      durationMs: 2_850_000,
      workKj: 260
    }),
    ride({
      rideId: "ride-nov-28",
      startedAtEpochMs: localEpoch(2026, 11, 28, 9, 15),
      workoutId: null,
      workoutName: null,
      durationMs: 120_000,
      workKj: null,
      avgPowerW: null,
      hasPlan: false
    })
  ];
  return {
    rides,
    workouts: [
      { workoutId: "starter-sweet-spot-3x20", workoutName: "Sweet Spot 3 × 20" },
      { workoutId: "threshold-2x20", workoutName: "Threshold 2 × 20" }
    ],
    matchedCount: rides.length
  };
}

interface Call {
  command: string;
  args: Record<string, unknown> | undefined;
}

interface Stub {
  calls: Call[];
  transport: Transport;
}

/**
 * A transport that answers `ride_history` the way the core does for the two
 * filters that matter here (a template filter drops the plan-less rides) and
 * `delete_ride` with the tombstone — or a refusal when `refuseDelete` is set.
 */
function historyTransport(base: HistoryDto, refuseDelete = false): Stub {
  const calls: Call[] = [];
  const transport: Transport = (command, args) => {
    calls.push({ command, args });
    if (command === "ride_history") {
      const query = (args as { query?: HistoryQueryDto } | undefined)?.query ?? {
        range: "30d",
        workoutId: null,
        sort: "newest"
      };
      const rides =
        query.workoutId === null
          ? base.rides
          : base.rides.filter((entry) => entry.workoutId === query.workoutId);
      const answer: HistoryDto = { ...base, rides, matchedCount: rides.length };
      return Promise.resolve(answer);
    }
    if (command === "delete_ride") {
      const payload = args as { rideId?: string; confirmed?: boolean } | undefined;
      if (refuseDelete) {
        return Promise.reject({ message: "no such ride", retryable: false });
      }
      const result: DeleteRideResultDto = {
        rideId: payload?.rideId ?? "",
        deletedAtEpochMs: localEpoch(2026, 12, 19, 12, 0),
        remote: []
      };
      return Promise.resolve(result);
    }
    return Promise.reject({ message: `unexpected command ${command}`, retryable: false });
  };
  return { calls, transport };
}

interface Mounted {
  root: HTMLElement;
  screen: ScreenHistory;
  /** Every sb-action the screen itself emitted (event.target === screen). */
  actions: Array<Record<string, unknown>>;
}

function mountHistory(
  options: { wide?: boolean; setHeader?: (title: string, subtitle: string) => void } = {}
): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = {
    route: "history",
    navigate: vi.fn(),
    wide: options.wide === true,
    ...(options.setHeader === undefined ? {} : { setHeader: options.setHeader })
  };
  History.mount(root, ctx);
  const screen = root.querySelector("sb-screen-history") as ScreenHistory;
  const actions: Array<Record<string, unknown>> = [];
  root.addEventListener("sb-action", (event) => {
    if (event.target !== screen) return;
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (detail !== null && typeof detail === "object") actions.push({ ...detail });
  });
  return { root, screen, actions };
}

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function rows(screen: Element): HTMLButtonElement[] {
  return [...screen.querySelectorAll<HTMLButtonElement>(".sb-screen-history__row")];
}

function rowIds(screen: Element): string[] {
  return rows(screen).map((row) => row.getAttribute("data-ride-id") ?? "");
}

function wideRows(screen: Element): HTMLTableRowElement[] {
  return [...screen.querySelectorAll<HTMLTableRowElement>(".sb-screen-history__wide-row")];
}

function wideCell(row: Element, column: string): HTMLTableCellElement | null {
  return row.querySelector<HTMLTableCellElement>(`td[data-column='${column}']`);
}

function wideIds(screen: Element): string[] {
  return wideRows(screen).map((row) => row.getAttribute("data-ride-id") ?? "");
}

function historyCalls(calls: readonly Call[]): Array<HistoryQueryDto | undefined> {
  return calls
    .filter((call) => call.command === "ride_history")
    .map((call) => (call.args as { query?: HistoryQueryDto } | undefined)?.query);
}

function clearButton(screen: Element): HTMLButtonElement {
  const button = screen.querySelector<HTMLButtonElement>(".sb-screen-history__clear");
  if (button === null) throw new Error("missing Clear filters control");
  return button;
}

/** Open the row action sheet through the row's context action. */
async function openSheet(screen: ScreenHistory, rideId: string): Promise<void> {
  const row = screen.querySelector(`.sb-screen-history__row[data-ride-id='${rideId}']`);
  if (row === null) throw new Error("missing row");
  row.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
  await flush();
}

afterEach(() => {
  History.unmount();
  document.body.replaceChildren();
  setTransport(null);
  vi.useRealTimers();
});

describe("history screen read", () => {
  it("reads ride_history on mount with the drawn default filters (30 days, newest)", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);

    const { screen } = mountHistory();
    await flush();

    expect(historyCalls(stub.calls)).toEqual([{ range: "30d", workoutId: null, sort: "newest" }]);
    expect(screen.getAttribute("data-route")).toBe("history");
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.history.title")
    );
  });

  it("renders one 72 px row per ride: date, duration · work, workout, sync word, chevron", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen } = mountHistory();
    await flush();

    expect(rowIds(screen)).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);

    const first = rows(screen)[0];
    expect(first?.querySelector(".sb-screen-history__when")?.textContent).toBe(
      formatHistoryWhen(localEpoch(2026, 12, 2, 8, 12))
    );
    expect(first?.querySelector(".sb-screen-history__when")?.textContent).toBe("2 Dec · 08:12");
    expect(first?.querySelector(".sb-screen-history__duration")?.textContent).toBe(
      "1:04:12 · 512 kJ"
    );
    expect(first?.querySelector(".sb-screen-history__workout")?.textContent).toBe(
      "Sweet Spot 3 × 20"
    );
    expect(first?.querySelector(".sb-screen-history__sync-word")?.textContent).toBe("local only");
    expect(first?.querySelector(".sb-screen-history__chevron")?.textContent).toBe("›");
    expect(first?.getAttribute("data-sync")).toBe("localOnly");

    // No row carries a highlight marker at rest: the hover/focus state lives
    // in the :hover / :focus-visible rules of the stylesheet only.
    for (const row of rows(screen)) {
      expect(row.hasAttribute("data-selected")).toBe(false);
      expect(row.className).toBe("sb-screen-history__row");
    }

    // The plan-less ride (Q31 = a): `—` for the workout and `N.A.` for work.
    const planless = rows(screen)[2];
    expect(planless?.querySelector(".sb-screen-history__workout")?.textContent).toBe("—");
    expect(planless?.querySelector(".sb-screen-history__duration")?.textContent).toBe("02:00 · N.A.");
  });

  it("groups the rows under a month header line (newest first)", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen } = mountHistory();
    await flush();

    const months = [...screen.querySelectorAll(".sb-screen-history__month")].map(
      (heading) => heading.textContent
    );
    expect(months).toEqual(["DECEMBER 2026", "NOVEMBER 2026"]);

    // The list order is month line, rows with dividers between them
    // (DECEMBER: 2 rows + 1 divider, NOVEMBER: 1 row).
    const list = screen.querySelector(".sb-screen-history__list");
    const kinds = [...(list?.children ?? [])].map((child) =>
      child.classList.contains("sb-screen-history__month-line")
        ? "month"
        : child.classList.contains("sb-screen-history__divider")
          ? "divider"
          : "row"
    );
    expect(kinds).toEqual(["month", "row", "divider", "row", "month", "row"]);
  });

  it("keeps header copy from the catalogue and the phone tab bar with History active", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen } = mountHistory();
    await flush();

    const bar = screen.querySelector("sb-tab-bar");
    expect(bar?.getAttribute("active")).toBe("history");
    expect(bar?.querySelectorAll(".sb-tab-bar__slot")).toHaveLength(4);
    expect(screen.querySelector(".sb-screen-header-phone__back")?.hasAttribute("hidden")).toBe(true);
  });

  it("opens the settings route from the header gear (Q27 = a)", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen, actions } = mountHistory();
    await flush();

    click(screen.querySelector("sb-screen-header-phone .sb-screen-header-phone__action"));
    await flush();

    expect(actions).toContainEqual({ name: "settings", route: "settings" });
  });
});

describe("history filters (Q33 = a)", () => {
  it("narrows through the template chip and drops the plan-less rides", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    const options = [...screen.querySelectorAll<HTMLButtonElement>(".sb-screen-history__template-option")];
    expect(options.map((option) => option.textContent)).toEqual([
      "ALL TEMPLATES",
      "Sweet Spot 3 × 20",
      "Threshold 2 × 20"
    ]);
    expect(options[0]?.getAttribute("aria-selected")).toBe("true");
    expect(screen.querySelector(".sb-screen-history__chip")?.getAttribute("aria-expanded")).toBe(
      "true"
    );

    click(options[1] ?? null);
    await flush();

    expect(historyCalls(stub.calls).at(-1)).toEqual({
      range: "30d",
      workoutId: "starter-sweet-spot-3x20",
      sort: "newest"
    });
    expect(rowIds(screen)).toEqual(["ride-dec-02"]);
    expect(screen.querySelector(".sb-screen-history__chip-label")?.textContent).toBe(
      "Sweet Spot 3 × 20"
    );
    expect(screen.querySelector(".sb-screen-history__template-menu")?.hasAttribute("hidden")).toBe(
      true
    );
  });

  it("keeps the template when the range changes and the range when the template changes", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    // Template first; range stays `30d`.
    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    click(
      screen.querySelector(".sb-screen-history__template-option[data-workout-id='threshold-2x20']")
    );
    await flush();
    expect(historyCalls(stub.calls).at(-1)).toEqual({
      range: "30d",
      workoutId: "threshold-2x20",
      sort: "newest"
    });

    // Then the range: `All` (the SegmentedControl's second segment).
    click(screen.querySelector(".sb-segmented-control__option-sim"));
    await flush();
    expect(historyCalls(stub.calls).at(-1)).toEqual({
      range: "all",
      workoutId: "threshold-2x20",
      sort: "newest"
    });
    expect(screen.querySelector(".sb-segmented-control")?.getAttribute("mode")).toBe("sim");
    expect(screen.querySelector(".sb-screen-history__chip-label")?.textContent).toBe(
      "Threshold 2 × 20"
    );

    // The template is still applied: widening the window does not drop it.
    expect(rowIds(screen)).toEqual(["ride-dec-01"]);

    // Changing the template again keeps the widened range.
    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    click(
      screen.querySelector(".sb-screen-history__template-option[data-workout-id='starter-sweet-spot-3x20']")
    );
    await flush();
    expect(historyCalls(stub.calls).at(-1)).toEqual({
      range: "all",
      workoutId: "starter-sweet-spot-3x20",
      sort: "newest"
    });

    // ISSUE-237 (L6): the `30 days` segment is a clicked control too — it
    // narrows the widened range back to `30d` and keeps the template.
    click(screen.querySelector(".sb-segmented-control__option-erg"));
    await flush();
    expect(historyCalls(stub.calls).at(-1)).toEqual({
      range: "30d",
      workoutId: "starter-sweet-spot-3x20",
      sort: "newest"
    });
    expect(screen.range).toBe("30d");
    expect(screen.querySelector(".sb-segmented-control")?.getAttribute("data-mode")).toBe("erg");
    expect(rowIds(screen)).toEqual(["ride-dec-02"]);
  });

  it("shows Clear filters only while a template narrows the set and clears both controls", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    expect(clearButton(screen).hidden).toBe(true);

    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    click(
      screen.querySelector(".sb-screen-history__template-option[data-workout-id='threshold-2x20']")
    );
    await flush();
    expect(clearButton(screen).hidden).toBe(false);

    // Clearing sends the widest query — all rides, every template — and hides.
    click(clearButton(screen));
    await flush();
    expect(historyCalls(stub.calls).at(-1)).toEqual({
      range: "all",
      workoutId: null,
      sort: "newest"
    });
    expect(clearButton(screen).hidden).toBe(true);
    expect(rowIds(screen)).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    expect(screen.querySelector(".sb-screen-history__chip-label")?.textContent).toBe(
      "ALL TEMPLATES"
    );
  });

  it("closes the template listbox on Escape without querying", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();
    const before = historyCalls(stub.calls).length;

    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    expect(screen.querySelector(".sb-screen-history__template-menu")?.hasAttribute("hidden")).toBe(
      false
    );

    screen.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(screen.querySelector(".sb-screen-history__template-menu")?.hasAttribute("hidden")).toBe(
      true
    );
    expect(historyCalls(stub.calls)).toHaveLength(before);
  });
});

describe("history empty states", () => {
  it("says No rides match with Clear filters when a filter hides every ride", async () => {
    const base = historyDto();
    base.rides = base.rides.filter((entry) => entry.workoutId !== "threshold-2x20");
    base.matchedCount = base.rides.length;
    const stub = historyTransport(base);
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    click(
      screen.querySelector(".sb-screen-history__template-option[data-workout-id='threshold-2x20']")
    );
    await flush();

    expect(rows(screen)).toHaveLength(0);
    const empty = screen.querySelector("sb-empty-state.sb-screen-history__empty");
    expect(empty?.hasAttribute("hidden")).toBe(false);
    expect(empty?.querySelector(".sb-empty-state__title")?.textContent).toBe("No rides match");
    expect(empty?.querySelector(".sb-empty-state__body")?.textContent).toBe(
      "No ride in this range used that template."
    );

    const action = empty?.querySelector<HTMLButtonElement>(".sb-empty-state__action");
    expect(action?.textContent).toBe("Clear filters");
    expect(action?.hidden).toBe(false);

    click(action);
    await flush();
    expect(historyCalls(stub.calls).at(-1)).toEqual({
      range: "all",
      workoutId: null,
      sort: "newest"
    });
    expect(rows(screen)).toHaveLength(2);
  });

  it("says No rides yet on an unfiltered read with nothing in it and offers no action", async () => {
    const stub = historyTransport({ rides: [], workouts: [], matchedCount: 0 });
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    // The 30-day default hides everything: that is a filter result, not an
    // empty store.
    const empty = screen.querySelector("sb-empty-state.sb-screen-history__empty");
    expect(empty?.querySelector(".sb-empty-state__title")?.textContent).toBe("No rides match");

    click(empty?.querySelector(".sb-empty-state__action"));
    await flush();

    expect(empty?.querySelector(".sb-empty-state__title")?.textContent).toBe("No rides yet");
    expect(empty?.querySelector(".sb-empty-state__body")?.textContent).toBe(
      "Finished rides appear here."
    );
    expect(empty?.querySelector<HTMLButtonElement>(".sb-empty-state__action")?.hidden).toBe(true);
  });
});

describe("history row tap and action sheet", () => {
  it("opens the past-ride summary route with the ride id on a phone row tap (UI-28)", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen, actions } = mountHistory();
    await flush();

    click(rows(screen)[1] ?? null);
    await flush();

    // The phone has no L11: a row opens 05 Summary in historical mode.
    expect(actions).toContainEqual({
      name: HISTORY_ACTIONS.openRide,
      route: "summary",
      rideId: "ride-dec-01"
    });
  });

  it("carries no export control on any row", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen } = mountHistory();
    await flush();

    for (const row of rows(screen)) {
      expect(row.querySelectorAll("button").length).toBe(0);
      expect(row.textContent ?? "").not.toContain("Export");
    }
    expect(screen.querySelector(".sb-screen-history__list")?.textContent ?? "").not.toContain(
      "Export"
    );
  });

  it("opens the row action sheet (This ride / Delete… only) on the row's context action", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen } = mountHistory();
    await flush();

    expect(screen.querySelector(".sb-screen-history__sheet-layer")).toBeNull();

    await openSheet(screen, "ride-dec-02");

    const layer = screen.querySelector(".sb-screen-history__sheet-layer");
    expect(layer).not.toBeNull();
    expect(layer?.querySelector(".sb-screen-history__sheet-title")?.textContent).toBe("This ride");
    expect(layer?.querySelector(".sb-screen-history__sheet-line")?.textContent).toBe(
      formatHistorySheetLine(historyDto().rides[0] as HistoryRideDto)
    );
    expect(layer?.querySelector(".sb-screen-history__sheet-line")?.textContent).toBe(
      "2 Dec 08:12 · Sweet Spot 3 × 20 · 1:04:12"
    );
    const sheetRows = [...(layer?.querySelectorAll(".sb-screen-history__sheet-row") ?? [])];
    expect(sheetRows).toHaveLength(1);
    expect(sheetRows[0]?.querySelector(".sb-screen-history__sheet-row-label")?.textContent).toBe(
      "Delete…"
    );
    expect(sheetRows[0]?.querySelector(".sb-screen-history__sheet-row-chevron")?.textContent).toBe(
      "›"
    );
  });

  it("closes the action sheet from its close control and from the scrim", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen } = mountHistory();
    await flush();

    await openSheet(screen, "ride-dec-02");
    click(screen.querySelector(".sb-screen-history__sheet-close"));
    await flush();
    expect(screen.querySelector(".sb-screen-history__sheet-layer")).toBeNull();

    await openSheet(screen, "ride-dec-02");
    click(screen.querySelector(".sb-screen-history__scrim"));
    await flush();
    expect(screen.querySelector(".sb-screen-history__sheet-layer")).toBeNull();
  });

  it("opens the action sheet after a 500 ms press held on a row", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen } = mountHistory();
    await flush();
    vi.useFakeTimers();

    const row = rows(screen)[0] as HTMLButtonElement;
    row.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    await vi.advanceTimersByTimeAsync(499);
    expect(screen.querySelector(".sb-screen-history__sheet-layer")).toBeNull();
    await vi.advanceTimersByTimeAsync(1);
    await flush();
    expect(screen.querySelector(".sb-screen-history__sheet-layer")).not.toBeNull();
    vi.useRealTimers();
  });
});

describe("history delete (Q29 = a, DATA-09)", () => {
  it("asks for an explicit confirmation with the requirement wording and calls nothing yet", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    await openSheet(screen, "ride-dec-02");
    click(screen.querySelector(".sb-screen-history__sheet-row"));
    await flush();

    expect(screen.querySelector(".sb-screen-history__sheet-layer")).toBeNull();
    const shell = screen.querySelector("sb-dialog-shell");
    expect(shell).not.toBeNull();
    const card = shell?.querySelector("sb-dialog-danger");
    expect(card?.querySelector(".sb-dialog-danger__title")?.textContent).toBe("Delete this ride?");
    expect(card?.querySelector(".sb-dialog-danger__body")?.textContent).toBe(
      "Deletes this ride and its samples on this device."
    );
    // The ride is `localOnly`: no opt-in row and no remote call.
    expect(card?.querySelector(".sb-delete-remote-option")).toBeNull();
    const buttons = [...(card?.querySelectorAll("sb-button-secondary, sb-button-primary") ?? [])];
    expect(buttons.map((button) => button.textContent)).toEqual(["Cancel", "Delete"]);
    expect(stub.calls.some((call) => call.command === "delete_ride")).toBe(false);
  });

  // Q48 = c (issue 417): a ride synced at Intervals.icu adds the opt-in row
  // `Also delete in Intervals.icu`; off by default, and only a ticked box
  // names the destination in the `delete_ride` payload.
  it("offers `Also delete in Intervals.icu` only on a synced ride and sends the destination when ticked", async () => {
    const synced = historyDto();
    const first = synced.rides[0] as HistoryRideDto;
    synced.rides = [{ ...first, syncState: "synced" }, ...synced.rides.slice(1)];
    const stub = historyTransport(synced);
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    await openSheet(screen, first.rideId);
    click(screen.querySelector(".sb-screen-history__sheet-row"));
    await flush();
    const card = screen.querySelector("sb-dialog-danger");
    const row = card?.querySelector(".sb-dialog-danger__slot .sb-delete-remote-option");
    expect(row).not.toBeNull();
    expect(row?.textContent).toBe("Also delete in Intervals.icu");
    const box = row?.querySelector<HTMLInputElement>(".sb-delete-remote-option__input");
    expect(box?.type).toBe("checkbox");
    expect(box?.checked).toBe(false);

    // Tick the box, then Cancel: nothing is sent and the next open is off.
    if (box === null || box === undefined) throw new Error("checkbox missing");
    box.checked = true;
    box.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    click(card?.querySelector("sb-button-secondary"));
    await flush();
    expect(stub.calls.some((call) => call.command === "delete_ride")).toBe(false);

    await openSheet(screen, first.rideId);
    click(screen.querySelector(".sb-screen-history__sheet-row"));
    await flush();
    const opened = screen.querySelector("sb-dialog-danger");
    const reopened = opened?.querySelector<HTMLInputElement>(".sb-delete-remote-option__input");
    expect(reopened?.checked).toBe(false);
    if (reopened === null || reopened === undefined) throw new Error("checkbox missing");
    reopened.checked = true;
    reopened.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    click(opened?.querySelector("sb-button-primary"));
    await flush();
    expect(stub.calls.find((call) => call.command === "delete_ride")?.args).toEqual({
      rideId: first.rideId,
      confirmed: true,
      remote: ["intervals"]
    });
    expect(rowIds(screen)).toEqual(["ride-dec-01", "ride-nov-28"]);
  });

  it("sends no `remote` list when the synced ride's box stays unticked", async () => {
    const synced = historyDto();
    const first = synced.rides[0] as HistoryRideDto;
    synced.rides = [{ ...first, syncState: "synced" }, ...synced.rides.slice(1)];
    const stub = historyTransport(synced);
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    await openSheet(screen, first.rideId);
    click(screen.querySelector(".sb-screen-history__sheet-row"));
    await flush();
    click(screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();
    expect(stub.calls.find((call) => call.command === "delete_ride")?.args).toEqual({
      rideId: first.rideId,
      confirmed: true
    });
  });

  it("asks nothing for a ride whose sync word is not `synced`", async () => {
    expect(historyRemoteDeleteAvailable(ride({ syncState: "synced" }))).toBe(true);
    expect(historyRemoteDeleteAvailable(ride({ syncState: "localOnly" }))).toBe(false);
    expect(historyRemoteDeleteAvailable(ride({ syncState: "pending" }))).toBe(false);
    expect(historyRemoteDeleteAvailable(ride({ syncState: "conflict" }))).toBe(false);
    expect(historyRemoteDeleteAvailable(ride({ syncState: "failed" }))).toBe(false);
    expect(historyRemoteDeleteAvailable(null)).toBe(false);
    expect(historyRemoteDeleteAvailable(undefined)).toBe(false);
  });

  it("deletes nothing on Cancel or a scrim tap and closes the dialog", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    await openSheet(screen, "ride-dec-02");
    click(screen.querySelector(".sb-screen-history__sheet-row"));
    await flush();
    click(screen.querySelector("sb-dialog-danger sb-button-secondary"));
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(stub.calls.some((call) => call.command === "delete_ride")).toBe(false);

    // A tap on the DialogShell scrim (the shell itself) cancels too.
    await openSheet(screen, "ride-dec-02");
    click(screen.querySelector(".sb-screen-history__sheet-row"));
    await flush();
    click(screen.querySelector("sb-dialog-shell"));
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(stub.calls.some((call) => call.command === "delete_ride")).toBe(false);
    expect(rowIds(screen)).toHaveLength(3);
  });

  it("calls delete_ride with confirmed: true and drops the row the tombstone answers", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    await openSheet(screen, "ride-dec-02");
    click(screen.querySelector(".sb-screen-history__sheet-row"));
    await flush();
    click(screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();

    const deleteCall = stub.calls.find((call) => call.command === "delete_ride");
    expect(deleteCall?.args).toEqual({ rideId: "ride-dec-02", confirmed: true });
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(rowIds(screen)).toEqual(["ride-dec-01", "ride-nov-28"]);
    expect(screen.dto?.matchedCount).toBe(2);
  });

  it("keeps the confirmation open and shows the core's message when delete_ride refuses", async () => {
    const stub = historyTransport(historyDto(), true);
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    await openSheet(screen, "ride-dec-02");
    click(screen.querySelector(".sb-screen-history__sheet-row"));
    await flush();
    click(screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();

    expect(screen.querySelector("sb-dialog-shell")).not.toBeNull();
    const error = screen.querySelector(".sb-screen-history__delete-error");
    expect(error?.hasAttribute("hidden")).toBe(false);
    expect(error?.textContent).toBe("no such ride");
    expect(rowIds(screen)).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);

    // Cancel closes the dialog and clears the message.
    click(screen.querySelector("sb-dialog-danger sb-button-secondary"));
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
  });
});

describe("history read states and wide placeholder", () => {
  it("shows the EmptyState with Retry when the read fails and retries on demand", async () => {
    let fail = true;
    const dto = historyDto();
    const calls: string[] = [];
    const transport: Transport = (command) => {
      calls.push(command);
      if (command === "ride_history") {
        if (fail) return Promise.reject({ message: "store locked", retryable: true });
        return Promise.resolve(dto);
      }
      return Promise.reject({ message: "unexpected", retryable: false });
    };
    setTransport(transport);
    const { screen } = mountHistory();
    await flush();

    const errorView = screen.querySelector("sb-empty-state.sb-screen-history__error");
    expect(errorView?.hasAttribute("hidden")).toBe(false);
    expect(errorView?.querySelector(".sb-empty-state__body")?.textContent).toBe(
      `${t("app.error.body")} (store locked)`
    );
    const retry = errorView?.querySelector<HTMLButtonElement>(".sb-empty-state__action");
    expect(retry?.textContent).toBe(t("app.error.retry"));

    fail = false;
    click(retry);
    await flush();
    expect(calls.filter((command) => command === "ride_history")).toHaveLength(2);
    expect(errorView?.hasAttribute("hidden")).toBe(true);
    expect(rowIds(screen)).toHaveLength(3);
  });

  it("accepts a delivered HistoryDto through the module update()", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen } = mountHistory();
    await flush();

    History.update({
      rides: [ride({ rideId: "ride-delivered" })],
      workouts: [{ workoutId: "starter-sweet-spot-3x20", workoutName: "Sweet Spot 3 × 20" }],
      matchedCount: 1
    });
    await flush();
    expect(rowIds(screen)).toEqual(["ride-delivered"]);
  });

  it("renders the L12 wide composition with the table instead of the phone chrome (UI-26)", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { root } = mountHistory({ wide: true });
    await flush();

    const screen = root.querySelector("sb-screen-history");
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(screen?.querySelector(".sb-screen-history__wide-layout")).not.toBeNull();
    expect(screen?.querySelector(".sb-screen-history__wide-table")).not.toBeNull();
    // No phone header, tab bar or action sheet in the laptop composition.
    expect(screen?.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen?.querySelector("sb-tab-bar")).toBeNull();
    expect(screen?.querySelector(".sb-screen-history__sheet-layer")).toBeNull();
  });

  it("ignores an update() delivered when no history screen is mounted", async () => {
    History.unmount();
    expect(() => History.update({ rides: [], workouts: [], matchedCount: 0 })).not.toThrow();
  });
});

describe("history interaction edges", () => {
  it("exposes the filter, sheet and confirmation state on the screen", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen } = mountHistory();
    await flush();

    expect(screen.error).toBeNull();
    expect(screen.range).toBe("30d");
    expect(screen.workoutId).toBeNull();
    expect(screen.menuOpen).toBe(false);
    expect(screen.sheetOpen).toBe(false);
    expect(screen.pendingDeleteRideId).toBeNull();
    expect(screen.narrowed).toBe(false);

    await openSheet(screen, "ride-dec-02");
    expect(screen.sheetOpen).toBe(true);

    click(screen.querySelector(".sb-screen-history__sheet-row"));
    await flush();
    expect(screen.sheetOpen).toBe(false);
    expect(screen.pendingDeleteRideId).toBe("ride-dec-02");
  });

  it("closes the template listbox without querying when the same template is chosen", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();
    const before = historyCalls(stub.calls).length;

    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    expect(screen.menuOpen).toBe(true);
    click(screen.querySelector(".sb-screen-history__template-option[data-workout-id='']"));
    await flush();

    expect(screen.menuOpen).toBe(false);
    expect(historyCalls(stub.calls)).toHaveLength(before);
  });

  it("cancels a long press released before the threshold and suppresses the click after one", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen, actions } = mountHistory();
    await flush();
    vi.useFakeTimers();

    const row = rows(screen)[0] as HTMLButtonElement;
    row.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    await vi.advanceTimersByTimeAsync(200);
    row.dispatchEvent(new Event("pointerup", { bubbles: true }));
    await vi.advanceTimersByTimeAsync(600);
    await flush();
    expect(screen.querySelector(".sb-screen-history__sheet-layer")).toBeNull();

    // A held press opens the sheet and the click that follows it does not
    // open the ride as well.
    row.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    await vi.advanceTimersByTimeAsync(500);
    await flush();
    expect(screen.querySelector(".sb-screen-history__sheet-layer")).not.toBeNull();
    click(rows(screen)[0]);
    await flush();
    expect(actions.filter((action) => action.name === HISTORY_ACTIONS.openRide)).toHaveLength(0);
    expect(screen.querySelector(".sb-screen-history__sheet-layer")).not.toBeNull();
    vi.useRealTimers();
  });

  it("closes the sheet and cancels the confirmation on Escape; other keys and events are inert", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();
    const queriesAtStart = historyCalls(stub.calls).length;

    await openSheet(screen, "ride-dec-02");
    screen.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await flush();
    expect(screen.sheetOpen).toBe(true);
    screen.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(screen.sheetOpen).toBe(false);

    await openSheet(screen, "ride-dec-02");
    click(screen.querySelector(".sb-screen-history__sheet-row"));
    await flush();
    screen.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();

    // A contextmenu and a pointerdown that do not land on a row do nothing.
    screen.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
    screen.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    // An sb-action from a child with no detail and an unknown action name
    // leaves the screen as it is.
    screen.querySelector("sb-segmented-control")?.dispatchEvent(
      new CustomEvent("sb-action", { bubbles: true })
    );
    screen.querySelector("sb-segmented-control")?.dispatchEvent(
      new CustomEvent("sb-action", { bubbles: true, detail: { name: "back" } })
    );
    await flush();
    expect(screen.sheetOpen).toBe(false);
    expect(historyCalls(stub.calls)).toHaveLength(queriesAtStart);
  });

  it("drops a late answer that lands after the screen was unmounted", async () => {
    const resolvers: Array<(value: HistoryDto) => void> = [];
    const transport: Transport = (command) => {
      if (command !== "ride_history") {
        return Promise.reject({ message: "unexpected", retryable: false });
      }
      return new Promise<HistoryDto>((resolve) => {
        resolvers.push(resolve);
      });
    };
    setTransport(transport);
    const { screen } = mountHistory();
    await flush();

    History.unmount();
    resolvers[0]?.(historyDto());
    await flush();
    expect(screen.isConnected).toBe(false);
    expect(screen.dto).toBeNull();
  });

  it("formats nothing for a non-finite epoch", () => {
    expect(formatHistoryWhen(Number.NaN)).toBe("");
    expect(formatHistoryMonth(Number.POSITIVE_INFINITY)).toBe("");
    expect(formatHistorySheetLine(ride({ startedAtEpochMs: Number.NaN }))).toBe(
      " · Sweet Spot 3 × 20 · 1:04:12"
    );
  });
});

describe("L12 History wide table (UI-26)", () => {
  it("reads ride_history on mount, reports History + count subtitle and the six columns", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const headers: Array<{ title: string; subtitle: string }> = [];
    const { root } = mountHistory({
      wide: true,
      setHeader: (title, subtitle) => headers.push({ title, subtitle })
    });
    await flush();

    const screen = root.querySelector("sb-screen-history") as ScreenHistory;
    expect(historyCalls(stub.calls)[0]).toEqual({ range: "30d", workoutId: null, sort: "newest" });
    expect(headers.at(-1)).toEqual({ title: "History", subtitle: "3 rides · local only" });

    const heads = [
      ...(screen.querySelectorAll(
        ".sb-screen-history__wide-table thead th:not([aria-hidden])"
      ) ?? [])
    ].map((heading) => heading.textContent);
    expect(heads).toEqual(["DATE", "WORKOUT", "DURATION", "AVG W", "WORK", "SYNC"]);
    expect(screen.querySelector(".sb-screen-history__wide-table")?.getAttribute("aria-label")).toBe(
      "Rides"
    );
  });

  it("highlights only the focused row: none on load, the focused row on focus, cleared on focusout", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { root, actions } = mountHistory({ wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    // Nothing selected at load; no row carries the highlight.
    expect(screen.selectedRideId).toBeNull();
    expect(wideRows(screen).map((row) => row.getAttribute("data-selected"))).toEqual([
      "false",
      "false",
      "false"
    ]);

    const key = (target: Element, name: string): void => {
      target.dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true }));
    };

    // Enter with no focused row opens nothing; an arrow starts the selection
    // at the first row.
    key(screen, "Enter");
    await flush();
    expect(actions).toHaveLength(0);
    key(screen, "ArrowDown");
    expect(screen.selectedRideId).toBe("ride-dec-02");
    expect(wideRows(screen)[0]?.getAttribute("data-selected")).toBe("true");

    // Focus is the selection: focusing row 2 highlights it.
    const second = wideRows(screen)[1] as HTMLTableRowElement;
    second.focus();
    expect(screen.selectedRideId).toBe("ride-dec-01");
    expect(wideRows(screen).map((row) => row.getAttribute("data-selected"))).toEqual([
      "false",
      "true",
      "false"
    ]);

    // ↑ / ↓ move both the selection and the keyboard focus.
    key(second, "ArrowDown");
    expect(screen.selectedRideId).toBe("ride-nov-28");
    expect(wideRows(screen)[2]?.getAttribute("data-selected")).toBe("true");
    expect(wideRows(screen)[1]?.getAttribute("data-selected")).toBe("false");

    // Enter opens the row that holds the focus.
    key(wideRows(screen)[1] as HTMLTableRowElement, "Enter");
    await flush();
    expect(actions).toContainEqual({
      name: HISTORY_ACTIONS.openRide,
      route: "summary",
      rideId: "ride-nov-28"
    });

    // Moving focus to a row carries the highlight along; leaving the table
    // for a filter clears it, and focusing a non-row control selects nothing.
    const first = wideRows(screen)[0] as HTMLTableRowElement;
    first.focus();
    expect(screen.selectedRideId).toBe("ride-dec-02");
    const sortChip = screen.querySelector(".sb-screen-history__sort-chip") as HTMLButtonElement;
    sortChip.focus();
    expect(screen.selectedRideId).toBeNull();
    expect(wideRows(screen).map((row) => row.getAttribute("data-selected"))).toEqual([
      "false",
      "false",
      "false"
    ]);

    // A focusout from a row with no selection is a no-op.
    first.dispatchEvent(new FocusEvent("focusout", { bubbles: true }));
    expect(screen.selectedRideId).toBeNull();

    // A rebuilt table (sort toggle) starts unhighlighted even when a row held
    // the focus before.
    first.focus();
    expect(screen.selectedRideId).toBe("ride-dec-02");
    click(sortChip);
    await flush();
    expect(screen.selectedRideId).toBeNull();
    expect(wideRows(screen).map((row) => row.getAttribute("data-selected"))).toEqual([
      "false",
      "false",
      "false"
    ]);
  });

  it("renders every column from HistoryDto, N.A. for null avgPowerW / workKj, no row highlighted on load", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { root } = mountHistory({ wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    const rows = wideRows(screen);
    expect(rows.map((row) => row.getAttribute("data-ride-id"))).toEqual([
      "ride-dec-02",
      "ride-dec-01",
      "ride-nov-28"
    ]);
    // No row is highlighted until it is actually hovered or focused (operator
    // report 2026-12-20, v0.1.5: the first row's selection at load read as a
    // stuck hover/focus style).
    expect(rows.map((row) => row.getAttribute("data-selected"))).toEqual([
      "false",
      "false",
      "false"
    ]);
    expect(screen.selectedRideId).toBeNull();
    expect(rows.map((row) => row.getAttribute("data-sync"))).toEqual([
      "localOnly",
      "localOnly",
      "localOnly"
    ]);

    const first = rows[0] as HTMLTableRowElement;
    expect(wideCell(first, "date")?.textContent).toBe("02 Dec 2026");
    expect(wideCell(first, "workout")?.textContent).toBe("Sweet Spot 3 × 20");
    expect(wideCell(first, "duration")?.textContent).toBe("1:04:12");
    expect(wideCell(first, "avgPower")?.textContent).toBe("171 W");
    expect(wideCell(first, "work")?.textContent).toBe("512 kJ");
    expect(wideCell(first, "sync")?.textContent).toBe("local only");
    expect(wideCell(first, "chevron")?.textContent).toBe("›");

    // The plan-less ride with no power source prints `—` and `N.A.` in the
    // same columns its values would have taken (Q31 = a).
    const planless = rows[2] as HTMLTableRowElement;
    expect(wideCell(planless, "workout")?.textContent).toBe("—");
    expect(wideCell(planless, "avgPower")?.textContent).toBe("N.A.");
    expect(wideCell(planless, "work")?.textContent).toBe("N.A.");

    // No export control on any row (DATA-05 lives on the ride detail).
    for (const row of rows) {
      expect(row.querySelectorAll("button").length).toBe(0);
    }
    expect(screen.querySelector(".sb-screen-history__wide-table")?.textContent ?? "").not.toContain(
      "Export"
    );
  });

  it("toggles the sort chip newest ↔ oldest and re-queries with the other filters kept", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { root } = mountHistory({ wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    const sortChip = screen.querySelector<HTMLButtonElement>(".sb-screen-history__sort-chip");
    expect(sortChip?.textContent).toBe("SORT: NEWEST");
    expect(sortChip?.getAttribute("data-sort")).toBe("newest");

    // Keep a template filter across the sort toggle: the range + template stay.
    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    click(
      screen.querySelector(".sb-screen-history__template-option[data-workout-id='threshold-2x20']")
    );
    await flush();
    expect(historyCalls(stub.calls).at(-1)).toEqual({
      range: "30d",
      workoutId: "threshold-2x20",
      sort: "newest"
    });

    click(sortChip);
    await flush();
    expect(historyCalls(stub.calls).at(-1)).toEqual({
      range: "30d",
      workoutId: "threshold-2x20",
      sort: "oldest"
    });
    expect(screen.querySelector(".sb-screen-history__sort-chip")?.textContent).toBe("SORT: OLDEST");
    expect(screen.sort).toBe("oldest");

    click(screen.querySelector(".sb-screen-history__sort-chip"));
    await flush();
    expect(historyCalls(stub.calls).at(-1)).toEqual({
      range: "30d",
      workoutId: "threshold-2x20",
      sort: "newest"
    });
    expect(screen.querySelector(".sb-screen-history__sort-chip")?.textContent).toBe("SORT: NEWEST");
  });

  it("narrows through the wide filter row, keeps the other filter and shows Clear filters only while narrowed", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { root } = mountHistory({ wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    const clear = () => screen.querySelector<HTMLButtonElement>(".sb-screen-history__clear");
    expect(clear()?.hidden).toBe(true);

    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    expect(screen.querySelector(".sb-screen-history__template-option")).not.toBeNull();
    expect(screen.querySelector(".sb-screen-history__template-menu")?.hasAttribute("hidden")).toBe(
      false
    );
    click(
      screen.querySelector(".sb-screen-history__template-option[data-workout-id='threshold-2x20']")
    );
    await flush();
    expect(clear()?.hidden).toBe(false);
    expect(wideIds(screen)).toEqual(["ride-dec-01"]);

    // Widening the range keeps the template and Clear filters stays visible.
    click(screen.querySelector(".sb-segmented-control__option-sim"));
    await flush();
    expect(historyCalls(stub.calls).at(-1)).toEqual({
      range: "all",
      workoutId: "threshold-2x20",
      sort: "newest"
    });
    expect(clear()?.hidden).toBe(false);
    expect(screen.querySelector(".sb-segmented-control")?.getAttribute("data-mode")).toBe("sim");

    // Clear filters resets both controls to All + every template.
    click(clear());
    await flush();
    expect(historyCalls(stub.calls).at(-1)).toEqual({
      range: "all",
      workoutId: null,
      sort: "newest"
    });
    expect(clear()?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-history__chip-label")?.textContent).toBe(
      "ALL TEMPLATES"
    );
    expect(wideIds(screen)).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
  });

  it("opens a ride on row click and with ↑ / ↓ + Enter, the keyboard reaching every row", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { root, actions } = mountHistory({ wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    // A row click emits the summary route with the ride id.
    click(wideRows(screen)[1] ?? null);
    await flush();
    expect(actions).toContainEqual({
      name: HISTORY_ACTIONS.openRide,
      route: "summary",
      rideId: "ride-dec-01"
    });
    expect(screen.selectedRideId).toBe("ride-dec-01");
    expect(wideRows(screen)[1]?.getAttribute("data-selected")).toBe("true");

    // Every row is focusable, so Tab reaches all of them.
    for (const row of wideRows(screen)) expect(row.getAttribute("tabindex")).toBe("0");

    // Start from the first row: ArrowUp clamps, ArrowDown walks to the end.
    const first = wideRows(screen)[0] as HTMLTableRowElement;
    first.focus();
    const key = (target: Element, name: string): void => {
      target.dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true }));
    };
    key(wideRows(screen)[0] as HTMLTableRowElement, "ArrowUp");
    expect(wideRows(screen)[0]?.getAttribute("data-selected")).toBe("true");
    key(wideRows(screen)[0] as HTMLTableRowElement, "ArrowDown");
    expect(screen.selectedRideId).toBe("ride-dec-01");
    key(wideRows(screen)[1] as HTMLTableRowElement, "ArrowDown");
    expect(screen.selectedRideId).toBe("ride-nov-28");
    key(wideRows(screen)[2] as HTMLTableRowElement, "ArrowDown");
    expect(screen.selectedRideId).toBe("ride-nov-28");
    key(wideRows(screen)[2] as HTMLTableRowElement, "ArrowUp");
    expect(screen.selectedRideId).toBe("ride-dec-01");

    // Enter opens the selected row; the arrow keys inside the filter row do
    // not navigate the table and Enter on a filter never opens a ride.
    const before = actions.filter((action) => action.name === HISTORY_ACTIONS.openRide).length;
    key(screen.querySelector(".sb-screen-history__sort-chip") as Element, "Enter");
    await flush();
    expect(actions.filter((action) => action.name === HISTORY_ACTIONS.openRide)).toHaveLength(
      before
    );

    key(wideRows(screen)[1] as HTMLTableRowElement, "Enter");
    await flush();
    expect(actions).toContainEqual({
      name: HISTORY_ACTIONS.openRide,
      route: "summary",
      rideId: "ride-dec-01"
    });
  });

  it("names both sources on a merged row and opens the primary ride with no duplicate dialog", async () => {
    const dto = historyDto();
    const merged = dto.rides[0] as HistoryRideDto;
    merged.mergedFrom = ["ride-dup-2"];
    setTransport(historyTransport(dto).transport);
    const { root, actions } = mountHistory({ wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    const first = wideRows(screen)[0] as HTMLTableRowElement;
    const marker = first.querySelector(".sb-screen-history__merged");
    expect(marker?.textContent).toBe("merged from ride-dec-02 + ride-dup-2");
    expect(marker?.textContent ?? "").toContain("merged from");
    expect(marker?.textContent ?? "").toContain("ride-dec-02");
    expect(marker?.textContent ?? "").toContain("ride-dup-2");

    // The other rows carry no merged marker.
    expect(wideRows(screen)[1]?.querySelector(".sb-screen-history__merged")).toBeNull();

    // Clicking the merged row opens the primary ride (the row's own id).
    click(first);
    await flush();
    expect(actions).toContainEqual({
      name: HISTORY_ACTIONS.openRide,
      route: "summary",
      rideId: "ride-dec-02",
      // The duplicate ids travel on to the ride screen so a merged ride names both sources (Q36 = b).
      mergedFrom: ["ride-dup-2"]
    });

    // Q36 = b: no duplicate dialog and none of its actions exist in v0.2.
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(screen.querySelector("dialog")).toBeNull();
    const text = screen.textContent ?? "";
    expect(text).not.toContain("Duplicate ride");
    expect(text).not.toContain("Keep both");
    expect(text).not.toContain("Merge into one");
  });

  it("shows the EmptyState with Clear filters when the wide read matches nothing", async () => {
    const base = historyDto();
    base.rides = base.rides.filter((entry) => entry.workoutId !== "threshold-2x20");
    base.matchedCount = base.rides.length;
    const stub = historyTransport(base);
    setTransport(stub.transport);
    const { root } = mountHistory({ wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    click(
      screen.querySelector(".sb-screen-history__template-option[data-workout-id='threshold-2x20']")
    );
    await flush();

    expect(wideRows(screen)).toHaveLength(0);
    const empty = screen.querySelector("sb-empty-state.sb-screen-history__empty");
    expect(empty?.hasAttribute("hidden")).toBe(false);
    expect(empty?.querySelector(".sb-empty-state__title")?.textContent).toBe("No rides match");
    expect(empty?.querySelector(".sb-empty-state__body")?.textContent).toBe(
      "No ride in this range used that template."
    );
    const action = empty?.querySelector<HTMLButtonElement>(".sb-empty-state__action");
    expect(action?.textContent).toBe("Clear filters");
    expect(action?.hidden).toBe(false);

    click(action);
    await flush();
    expect(wideIds(screen)).toEqual(["ride-dec-02", "ride-nov-28"]);
    expect(wideRows(screen)).toHaveLength(2);
  });

  it("shows the error EmptyState with Retry in the wide composition and retries on demand", async () => {
    let fail = true;
    const dto = historyDto();
    const calls: string[] = [];
    const transport: Transport = (command) => {
      calls.push(command);
      if (command === "ride_history") {
        if (fail) return Promise.reject({ message: "store locked", retryable: true });
        return Promise.resolve(dto);
      }
      return Promise.reject({ message: "unexpected", retryable: false });
    };
    setTransport(transport);
    const { root } = mountHistory({ wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    const errorView = screen.querySelector("sb-empty-state.sb-screen-history__error");
    expect(errorView?.hasAttribute("hidden")).toBe(false);
    expect(errorView?.querySelector(".sb-empty-state__body")?.textContent).toBe(
      `${t("app.error.body")} (store locked)`
    );
    expect(screen.querySelector(".sb-screen-history__wide-table")).toBeNull();

    fail = false;
    click(errorView?.querySelector<HTMLButtonElement>(".sb-empty-state__action"));
    await flush();
    expect(calls.filter((command) => command === "ride_history")).toHaveLength(2);
    expect(errorView?.hasAttribute("hidden")).toBe(true);
    expect(wideRows(screen)).toHaveLength(3);
  });

  it("accepts a delivered HistoryDto in the wide composition through update()", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { root } = mountHistory({ wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    History.update({
      rides: [ride({ rideId: "ride-delivered", mergedFrom: [] })],
      workouts: [{ workoutId: "starter-sweet-spot-3x20", workoutName: "Sweet Spot 3 × 20" }],
      matchedCount: 1
    });
    await flush();
    expect(wideIds(screen)).toEqual(["ride-delivered"]);
  });
});

describe("history formatting helpers", () => {
  it("formats the L12 date column, the merged marker and the header subtitle", () => {
    expect(formatHistoryWideDate(localEpoch(2026, 12, 2, 8, 12))).toBe("02 Dec 2026");
    expect(formatHistoryWideDate(Number.NaN)).toBe("");
    expect(formatHistoryMergedMarker(ride({ mergedFrom: [] }))).toBe("");
    expect(formatHistoryMergedMarker(ride({ rideId: "r-2", mergedFrom: ["r-1", "r-0"] }))).toBe(
      "merged from r-2 + r-1 + r-0"
    );

    const synced = historyDto();
    for (const entry of synced.rides) entry.syncState = "synced";
    expect(formatHistorySubtitle(synced)).toBe("3 rides · all synced");

    const local = historyDto();
    local.rides = [ride({ rideId: "r-1", syncState: "localOnly" })];
    local.matchedCount = 1;
    expect(formatHistorySubtitle(local)).toBe("1 ride · local only");

    const mixed = historyDto();
    mixed.rides[0]!.syncState = "synced";
    expect(formatHistorySubtitle(mixed)).toBe("3 rides");
    expect(formatHistorySubtitle({ rides: [], workouts: [], matchedCount: Number.NaN })).toBe(
      "0 rides"
    );
  });
  it("formats the date line, the month header and the sheet identity line", () => {
    expect(formatHistoryWhen(localEpoch(2026, 12, 2, 8, 12))).toBe("2 Dec · 08:12");
    expect(formatHistoryWhen(localEpoch(2026, 1, 9, 7, 5))).toBe("9 Jan · 07:05");
    expect(formatHistoryMonth(localEpoch(2026, 12, 2, 8, 12))).toBe("DECEMBER 2026");
    expect(formatHistoryMonth(localEpoch(2027, 6, 30, 23, 59))).toBe("JUNE 2027");
    expect(formatHistorySheetLine(ride({}))).toBe("2 Dec 08:12 · Sweet Spot 3 × 20 · 1:04:12");
    expect(formatHistoryDuration(ride({ workKj: null }))).toBe("1:04:12 · N.A.");
  });

  it("maps the ride sync state to the drawn word and prints an unknown word as-is", () => {
    expect(historySyncWord("localOnly")).toBe("local only");
    expect(historySyncWord("pending")).toBe("pending");
    expect(historySyncWord("synced")).toBe("synced");
    expect(historySyncWord("conflict")).toBe("conflict");
    expect(historySyncWord("failed")).toBe("failed");
    expect(historySyncWord("notSynced")).toBe("not synced");
    expect(historySyncWord("mystery")).toBe("mystery");
  });

  it("renders a row with each of the five sync words (UI-39, SYNC-07)", async () => {
    const words = ["localOnly", "pending", "synced", "conflict", "failed"] as const;
    const dto = historyDto();
    dto.rides = words.map((word, index) =>
      ride({ rideId: `ride-${index}`, syncState: word, startedAtEpochMs: localEpoch(2026, 12, 2 - index, 8, 12) })
    );
    dto.matchedCount = words.length;
    setTransport(historyTransport(dto).transport);
    const { screen } = mountHistory();
    await flush();
    const rendered = rows(screen);
    expect(rendered.map((row) => row.getAttribute("data-sync"))).toEqual([...words]);
    expect(rendered.map((row) => row.querySelector(".sb-screen-history__sync-word")?.textContent)).toEqual([
      "local only",
      "pending",
      "synced",
      "conflict",
      "failed"
    ]);
  });
});
