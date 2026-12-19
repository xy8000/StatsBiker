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
        deletedAtEpochMs: localEpoch(2026, 12, 19, 12, 0)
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

function mountHistory(options: { wide?: boolean } = {}): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = { route: "history", navigate: vi.fn(), wide: options.wide === true };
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
  it("opens the detail route with the ride id on a row tap", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen, actions } = mountHistory();
    await flush();

    click(rows(screen)[1] ?? null);
    await flush();

    expect(actions).toContainEqual({
      name: HISTORY_ACTIONS.openRide,
      route: "detail",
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
      "export in the ride detail first"
    );
    const buttons = [...(card?.querySelectorAll("sb-button-secondary, sb-button-primary") ?? [])];
    expect(buttons.map((button) => button.textContent)).toEqual(["Cancel", "Delete"]);
    expect(stub.calls.some((call) => call.command === "delete_ride")).toBe(false);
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

  it("keeps the empty wide placeholder body for L12 History (UI-26)", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { root } = mountHistory({ wide: true });
    await flush();

    const screen = root.querySelector("sb-screen-history");
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(screen?.querySelector(".sb-screen-history__wide-placeholder")).not.toBeNull();
    // No phone header and no tab bar in the laptop composition.
    expect(screen?.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen?.querySelector("sb-tab-bar")).toBeNull();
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

describe("history formatting helpers", () => {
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
    expect(historySyncWord("synced")).toBe("synced");
    expect(historySyncWord("notSynced")).toBe("not synced");
    expect(historySyncWord("pending")).toBe("pending");
  });
});
