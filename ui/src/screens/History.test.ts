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
  type BatchDeleteResultDto,
  type DeleteRideResultDto,
  type ErrorDto,
  type HistoryDto,
  type HistoryQueryDto,
  type HistoryRideDto,
  type SyncRidesResultDto,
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
import { BottomBarTwoAction } from "../components/BottomBarTwoAction";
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
 * filters that matter here (a template filter drops the plan-less rides),
 * `delete_ride` with the tombstone — or a refusal when `refuseDelete` is set —
 * and the batch commands `delete_rides` / `sync_rides` (issue 419) with the
 * stub answers the caller installs.
 */
interface BatchStub {
  readonly delete?: (
    ids: string[]
  ) => BatchDeleteResultDto | { reject: ErrorDto } | Promise<BatchDeleteResultDto>;
  readonly sync?: (
    ids: string[]
  ) => SyncRidesResultDto | { reject: ErrorDto } | Promise<SyncRidesResultDto>;
}

function isRejection(value: unknown): value is { reject: ErrorDto } {
  return typeof value === "object" && value !== null && "reject" in value;
}

function historyTransport(
  base: HistoryDto,
  refuseDelete = false,
  batch: BatchStub = {}
): Stub {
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
    if (command === "delete_rides") {
      const payload = args as { rideIds?: string[] } | undefined;
      const ids = Array.isArray(payload?.rideIds) ? payload.rideIds : [];
      if (batch.delete !== undefined) {
        const answer = batch.delete(ids);
        if (answer instanceof Promise) return answer;
        return isRejection(answer)
          ? Promise.reject(answer.reject)
          : Promise.resolve(answer);
      }
      const deleted = ids.map((rideId) => ({
        rideId,
        deletedAtEpochMs: localEpoch(2026, 12, 19, 12, 0),
        remote: []
      }));
      return Promise.resolve({ deleted, failed: [] });
    }
    if (command === "sync_rides") {
      const payload = args as { rideIds?: string[] } | undefined;
      const ids = Array.isArray(payload?.rideIds) ? payload.rideIds : [];
      if (batch.sync !== undefined) {
        const answer = batch.sync(ids);
        if (answer instanceof Promise) return answer;
        return isRejection(answer)
          ? Promise.reject(answer.reject)
          : Promise.resolve(answer);
      }
      return Promise.resolve({ queued: ids.length, skipped: [], stop: null });
    }
    return Promise.reject({ message: `unexpected command ${command}`, retryable: false });
  };
  return { calls, transport };
}

interface FooterCall {
  readonly label: string;
  readonly action: string;
  readonly disabled: boolean | undefined;
  readonly leading: readonly { label: string; action: string; variant?: string; className?: string }[];
}

interface Mounted {
  root: HTMLElement;
  screen: ScreenHistory;
  /** Every sb-action the screen itself emitted (event.target === screen). */
  actions: Array<Record<string, unknown>>;
}

function mountHistory(
  options: {
    wide?: boolean;
    setHeader?: (title: string, subtitle: string) => void;
    setFooterAction?: (
      label: string,
      actionName: string,
      disabled?: boolean,
      leading?: readonly { label: string; action: string; variant?: string; className?: string }[]
    ) => void;
  } = {}
): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = {
    route: "history",
    navigate: vi.fn(),
    wide: options.wide === true,
    ...(options.setHeader === undefined ? {} : { setHeader: options.setHeader }),
    ...(options.setFooterAction === undefined ? {} : { setFooterAction: options.setFooterAction })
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
      expect(row.querySelectorAll("button")).toHaveLength(0);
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
    // The table block is the shared rounded surface (ui/src/lib/tableSurface.css).
    expect(
      screen?.querySelector(".sb-screen-history__wide-table")?.classList.contains("sb-table-surface")
    ).toBe(true);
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
    // The leading checkbox column (issue 419) carries the `Select all` control
    // instead of a caption, then the six named columns.
    expect(heads).toEqual(["", "DATE", "WORKOUT", "DURATION", "AVG W", "WORK", "SYNC"]);
    expect(
      screen.querySelector<HTMLInputElement>(".sb-screen-history__head-check")?.getAttribute("aria-label")
    ).toBe("Select all");
    expect(
      screen.querySelector<HTMLInputElement>(".sb-screen-history__head-check")?.getAttribute("type")
    ).toBe("checkbox");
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
      expect(row.querySelectorAll("button")).toHaveLength(0);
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

// ---------------------------------------------------------------------------
// Multi-select and batch actions (issue 419, review 2026-12-26): the leading
// checkbox column, the anchor / Shift range / Ctrl toggle / Ctrl+A keyboard
// model, the filter-applies-first invariant, the count line, the batch bar
// (compact BottomBarTwoAction / wide shell footer), the batch delete
// confirmation and the batch sync result line.

function clickWith(element: Element | null | undefined, init: MouseEventInit = {}): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, ...init }));
}

function pressKey(target: Element, key: string, init: KeyboardEventInit = {}): KeyboardEvent {
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(event);
  return event;
}

function itemBox(screen: Element, rideId: string): HTMLInputElement {
  const box = screen.querySelector<HTMLInputElement>(
    `.sb-screen-history__item[data-ride-id='${rideId}'] .sb-screen-history__check-input`
  );
  if (box === null) throw new Error(`missing checkbox for ${rideId}`);
  return box;
}

function compactItems(screen: Element): HTMLElement[] {
  return [...screen.querySelectorAll<HTMLElement>(".sb-screen-history__item")];
}

function wideBox(screen: Element, rideId: string): HTMLInputElement {
  const box = screen.querySelector<HTMLInputElement>(
    `.sb-screen-history__wide-row[data-ride-id='${rideId}'] .sb-screen-history__check-input`
  );
  if (box === null) throw new Error(`missing wide checkbox for ${rideId}`);
  return box;
}

function emitAction(target: Element, detail: Record<string, unknown>): void {
  target.dispatchEvent(new CustomEvent("sb-action", { detail, bubbles: true, cancelable: true }));
}

describe("history multi-select and batch actions (issue 419)", () => {
  it("renders a checkbox per compact row, the selection line and the compact batch bar", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen } = mountHistory();
    await flush();

    expect(compactItems(screen)).toHaveLength(3);
    expect(rows(screen).every((row) => row.getAttribute("data-checked") === "false")).toBe(true);
    const selection = screen.querySelector(".sb-screen-history__selection") as HTMLElement;
    const selectAll = screen.querySelector(".sb-screen-history__select-all") as HTMLButtonElement;
    const count = screen.querySelector(".sb-screen-history__count") as HTMLSpanElement;
    const clearSelection = screen.querySelector(
      ".sb-screen-history__clear-selection"
    ) as HTMLButtonElement;
    const batchBar = screen.querySelector("sb-bottom-bar-two-action") as BottomBarTwoAction;
    const tabBar = screen.querySelector("sb-tab-bar") as HTMLElement;

    // Rows exist, nothing is selected: Select all shows, the count / clear and
    // the batch bar stay hidden, the tab bar keeps its place.
    expect(selection.hidden).toBe(false);
    expect(selectAll.hidden).toBe(false);
    expect(count.hidden).toBe(true);
    expect(clearSelection.hidden).toBe(true);
    expect(batchBar.hidden).toBe(true);
    expect(tabBar.hidden).toBe(false);

    // Checking the first row: count, batch bar labels, tab bar hidden.
    click(itemBox(screen, "ride-dec-02"));
    expect(screen.checkedIds).toEqual(["ride-dec-02"]);
    expect(rows(screen)[0]?.getAttribute("data-checked")).toBe("true");
    expect(itemBox(screen, "ride-dec-02").checked).toBe(true);
    expect(count.hidden).toBe(false);
    expect(count.textContent).toBe("1 selected");
    expect(clearSelection.hidden).toBe(false);
    expect(batchBar.hidden).toBe(false);
    expect(tabBar.hidden).toBe(true);
    expect(batchBar.secondaryLabel).toBe("Delete 1");
    expect(batchBar.primaryLabel).toBe("Sync 1");
    expect(batchBar.primaryDisabled).toBe(false);

    // A second row: 2 selected.
    click(itemBox(screen, "ride-dec-01"));
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01"]);
    expect(count.textContent).toBe("2 selected");
    expect(batchBar.secondaryLabel).toBe("Delete 2");
    expect(batchBar.primaryLabel).toBe("Sync 2");

    // Clear selection empties it and brings the tab bar back.
    click(clearSelection);
    expect(screen.checkedIds).toEqual([]);
    expect(count.hidden).toBe(true);
    expect(batchBar.hidden).toBe(true);
    expect(tabBar.hidden).toBe(false);

    // Select all selects every filtered row; a second press clears them.
    click(selectAll);
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    expect(rows(screen).every((row) => row.getAttribute("data-checked") === "true")).toBe(true);
    click(selectAll);
    expect(screen.checkedIds).toEqual([]);

    // Ctrl+A (and Cmd+A) mark every filtered row while the focus is inside —
    // idempotent, unlike the checkbox toggle.
    pressKey(screen, "a", { ctrlKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    pressKey(screen, "a", { metaKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    click(clearSelection);
    expect(screen.checkedIds).toEqual([]);
  });

  it("applies the filter first: Ctrl+A and Select all only take the filtered rows, a filter drops hidden ids", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen } = mountHistory();
    await flush();

    click(screen.querySelector(".sb-screen-history__select-all"));
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);

    // Narrow to the threshold template: only ride-dec-01 survives.
    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    click(
      screen.querySelector(".sb-screen-history__template-option[data-workout-id='threshold-2x20']")
    );
    await flush();
    expect(rowIds(screen)).toEqual(["ride-dec-01"]);
    expect(screen.checkedIds).toEqual(["ride-dec-01"]);
    expect(screen.querySelector(".sb-screen-history__count")?.textContent).toBe("1 selected");

    // Clear filters does not resurrect the hidden ids.
    click(screen.querySelector(".sb-screen-history__clear"));
    await flush();
    expect(rowIds(screen)).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    expect(screen.checkedIds).toEqual(["ride-dec-01"]);

    // Ctrl+A on a filtered list checks only the visible rows; a further filter
    // that hides everything empties the selection.
    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    click(
      screen.querySelector(".sb-screen-history__template-option[data-workout-id='threshold-2x20']")
    );
    await flush();
    pressKey(screen, "a", { ctrlKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-01"]);

    // Ctrl+A stays inert while the template listbox is open. Escape clears the
    // selection first, the second Escape closes the listbox.
    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    pressKey(screen, "a", { ctrlKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-01"]);
    pressKey(screen, "Escape");
    expect(screen.checkedIds).toEqual([]);
    expect(screen.menuOpen).toBe(true);
    pressKey(screen, "Escape");
    expect(screen.menuOpen).toBe(false);
    // Escape with nothing selected and nothing open is inert.
    pressKey(screen, "Escape");
    expect(screen.checkedIds).toEqual([]);
  });

  it("toggles a compact row with Ctrl/Cmd-click and selects a range with Shift-click without opening it", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const { screen, actions } = mountHistory();
    await flush();

    const first = rows(screen)[0] as HTMLButtonElement;
    const second = rows(screen)[1] as HTMLButtonElement;
    const third = rows(screen)[2] as HTMLButtonElement;

    // Shift-click with no anchor yet selects the clicked row alone.
    clickWith(third, { shiftKey: true });
    expect(screen.checkedIds).toEqual(["ride-nov-28"]);
    click(screen.querySelector(".sb-screen-history__clear-selection"));
    expect(screen.checkedIds).toEqual([]);

    // Ctrl-click toggles the row without opening the ride.
    clickWith(first, { ctrlKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-02"]);
    expect(actions.filter((action) => action.name === HISTORY_ACTIONS.openRide)).toHaveLength(0);
    clickWith(first, { ctrlKey: true });
    expect(screen.checkedIds).toEqual([]);

    // Shift-click selects the range from the anchor in the current order.
    clickWith(first, { metaKey: true });
    clickWith(third, { shiftKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    expect(actions.filter((action) => action.name === HISTORY_ACTIONS.openRide)).toHaveLength(0);

    // Shift with Ctrl adds to the existing selection instead of replacing it.
    clickWith(second, { ctrlKey: true });
    clickWith(second, { ctrlKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    clickWith(second, { shiftKey: true, ctrlKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);

    // Space on a focused row toggles it; Enter still opens the ride.
    pressKey(second, " ");
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-nov-28"]);
    pressKey(second, " ");
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    // A space on a checkbox is the browser's own toggle (no double toggle).
    pressKey(itemBox(screen, "ride-dec-02"), " ");
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    // A space on a filter control or outside any row stays inert.
    pressKey(screen.querySelector(".sb-screen-history__chip") as Element, " ");
    pressKey(screen, " ");
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
  });

  it("reports the wide shell footer: Delete N… leading, Sync N primary, disabled on a synced-only selection", async () => {
    const dto = historyDto();
    const synced = ride({
      rideId: "ride-synced",
      syncState: "synced",
      remoteTargets: ["intervals"],
      startedAtEpochMs: localEpoch(2026, 12, 3, 8, 12)
    });
    dto.rides = [synced, ...dto.rides];
    dto.matchedCount = dto.rides.length;
    setTransport(historyTransport(dto).transport);
    const footer: FooterCall[] = [];
    const { root } = mountHistory({
      wide: true,
      setFooterAction: (label, action, disabled, leading) =>
        footer.push({ label, action, disabled, leading: leading ?? [] })
    });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    // No selection: the footer stays hidden.
    expect(footer.at(-1)).toEqual({ label: "", action: "", disabled: false, leading: [] });

    // One checked row: the leading `Delete N…` destructive text action and the
    // `Sync N` primary.
    click(wideBox(screen, "ride-dec-02"));
    expect(screen.checkedIds).toEqual(["ride-dec-02"]);
    expect(footer.at(-1)).toEqual({
      label: "Sync 1",
      action: HISTORY_ACTIONS.batchSync,
      disabled: false,
      leading: [
        {
          label: "Delete 1…",
          action: HISTORY_ACTIONS.batchDelete,
          variant: "danger",
          className: "sb-screen-history__batch-delete"
        }
      ]
    });

    // The wide count line right of Clear filters.
    const wideCount = screen.querySelector(".sb-screen-history__wide-selection") as HTMLElement;
    expect(wideCount.hidden).toBe(false);
    expect(wideCount.querySelector(".sb-screen-history__count")?.textContent).toBe("1 selected");

    // The header checkbox is indeterminate on a partial selection.
    const head = screen.querySelector(".sb-screen-history__head-check") as HTMLInputElement;
    expect(head.indeterminate).toBe(true);
    expect(head.checked).toBe(false);
    expect(screen.querySelector(".sb-screen-history__wide-row[data-ride-id='ride-dec-02']")?.getAttribute("data-checked")).toBe(
      "true"
    );

    // A synced-only selection disables Sync (nothing to queue) but keeps Delete.
    click(wideBox(screen, "ride-dec-02"));
    click(wideBox(screen, "ride-synced"));
    expect(footer.at(-1)?.label).toBe("Sync 1");
    expect(footer.at(-1)?.disabled).toBe(true);
    expect(footer.at(-1)?.leading[0]?.label).toBe("Delete 1…");

    // A synced ride plus a queueable one enables Sync again.
    click(wideBox(screen, "ride-dec-02"));
    expect(footer.at(-1)?.label).toBe("Sync 2");
    expect(footer.at(-1)?.disabled).toBe(false);

    // The header checkbox selects all filtered rows; a second press clears.
    click(head);
    expect(screen.checkedIds).toHaveLength(4);
    expect(head.checked).toBe(true);
    expect(head.indeterminate).toBe(false);
    expect(footer.at(-1)?.label).toBe("Sync 4");
    click(head);
    expect(screen.checkedIds).toEqual([]);
    expect(head.checked).toBe(false);
    expect(head.indeterminate).toBe(false);
    expect(footer.at(-1)).toEqual({ label: "", action: "", disabled: false, leading: [] });
    expect(wideCount.hidden).toBe(true);

    // Unmounting clears the footer.
    History.unmount();
    expect(footer.at(-1)).toEqual({ label: "", action: "", disabled: false, leading: [] });
  });

  it("walks the wide selection with Ctrl/Shift clicks, Shift+arrows, Space and keeps it across a sort", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { root, actions } = mountHistory({ wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    // Ctrl-click toggles without opening.
    clickWith(wideRows(screen)[0] ?? null, { ctrlKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-02"]);
    expect(actions.filter((action) => action.name === HISTORY_ACTIONS.openRide)).toHaveLength(0);

    // Shift-click selects the range from the anchor in the current order.
    clickWith(wideRows(screen)[2] ?? null, { shiftKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);

    // Ctrl-click removes the middle row again.
    clickWith(wideRows(screen)[1] ?? null, { ctrlKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-nov-28"]);

    // A sort keeps the set (and the rows stay checked after the rebuild).
    click(screen.querySelector(".sb-screen-history__sort-chip"));
    await flush();
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-nov-28"]);
    expect(
      wideRows(screen).map((row) => row.getAttribute("data-checked"))
    ).toEqual(["true", "false", "true"]);

    // Focus and selection are different states: a focused row keeps its rim
    // without being checked.
    const middle = wideRows(screen)[1] as HTMLTableRowElement;
    middle.focus();
    expect(middle.getAttribute("data-selected")).toBe("true");
    expect(middle.getAttribute("data-checked")).toBe("false");

    // Space toggles the focused row; Shift+↓ extends the selection and moves focus.
    click(screen.querySelector(".sb-screen-history__clear-selection"));
    expect(screen.checkedIds).toEqual([]);
    // Shift+↓ with no focused row starts at the first row and selects it.
    (wideRows(screen)[0] as HTMLTableRowElement).dispatchEvent(
      new FocusEvent("focusout", { bubbles: true })
    );
    pressKey(screen, "ArrowDown", { shiftKey: true });
    expect(screen.selectedRideId).toBe("ride-dec-02");
    expect(screen.checkedIds).toEqual(["ride-dec-02"]);
    // With the anchor set by a checkbox the same key keeps that anchor.
    click(screen.querySelector(".sb-screen-history__clear-selection"));
    click(wideBox(screen, "ride-dec-01"));
    (wideRows(screen)[0] as HTMLTableRowElement).dispatchEvent(
      new FocusEvent("focusout", { bubbles: true })
    );
    pressKey(screen, "ArrowDown", { shiftKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01"]);
    click(screen.querySelector(".sb-screen-history__clear-selection"));
    expect(screen.checkedIds).toEqual([]);
    (wideRows(screen)[0] as HTMLTableRowElement).focus();
    pressKey(wideRows(screen)[0] as HTMLTableRowElement, " ");
    expect(screen.checkedIds).toEqual(["ride-dec-02"]);
    pressKey(wideRows(screen)[0] as HTMLTableRowElement, " ");
    expect(screen.checkedIds).toEqual([]);
    pressKey(wideRows(screen)[0] as HTMLTableRowElement, "ArrowDown", { shiftKey: true });
    expect(screen.selectedRideId).toBe("ride-dec-01");
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01"]);
    // With no anchor yet, Shift+↓ focuses the next row and anchors there.
    click(screen.querySelector(".sb-screen-history__clear-selection"));
    (wideRows(screen)[0] as HTMLTableRowElement).focus();
    pressKey(wideRows(screen)[0] as HTMLTableRowElement, "ArrowDown", { shiftKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01"]);
    pressKey(wideRows(screen)[1] as HTMLTableRowElement, "ArrowDown", { shiftKey: true });
    expect(screen.selectedRideId).toBe("ride-nov-28");
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    // Shift+↑ with focus leaving the table clamps at the first row.
    pressKey(wideRows(screen)[2] as HTMLTableRowElement, "ArrowUp");
    pressKey(wideRows(screen)[1] as HTMLTableRowElement, "ArrowUp");
    expect(screen.selectedRideId).toBe("ride-dec-02");
    pressKey(wideRows(screen)[0] as HTMLTableRowElement, "ArrowUp");
    expect(screen.selectedRideId).toBe("ride-dec-02");

    // Ctrl+A selects every filtered id while the focus is in the table.
    pressKey(screen, "a", { ctrlKey: true });
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    // A Space on a wide filter control stays inert.
    pressKey(screen.querySelector(".sb-screen-history__sort-chip") as Element, " ");
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    // Ctrl+A is inert while a row confirmation is open; the focused row's Space
    // is inert too.
    emitAction(screen.querySelector(".sb-screen-history__sort-chip") ?? screen, {
      name: HISTORY_ACTIONS.batchDelete
    });
    await flush();
    expect(screen.batchDeleteOpen).toBe(true);
    pressKey(wideRows(screen)[0] as HTMLTableRowElement, " ");
    expect(screen.checkedIds).toEqual(["ride-dec-02", "ride-dec-01", "ride-nov-28"]);
    // Escape clears the selection first, the second Escape closes the dialog.
    pressKey(screen, "Escape");
    expect(screen.checkedIds).toEqual([]);
    expect(screen.batchDeleteOpen).toBe(true);
    pressKey(screen, "Escape");
    expect(screen.batchDeleteOpen).toBe(false);
  });

  it("deletes the selection through delete_rides and drops the rows the core answered", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    click(itemBox(screen, "ride-dec-02"));
    click(itemBox(screen, "ride-dec-01"));
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary"));
    await flush();

    const dialog = screen.querySelector("sb-dialog-danger") as HTMLElement;
    expect(dialog.querySelector(".sb-dialog-danger__title")?.textContent).toBe("Delete 2 rides?");
    expect(dialog.querySelector(".sb-dialog-danger__body")?.textContent).toBe(
      "Deletes 2 rides and their samples on this device."
    );
    expect(dialog.querySelector("sb-button-primary")?.textContent?.trim()).toBe("Delete 2");
    // No remote copy on a localOnly selection: no opt-in row.
    expect(screen.querySelector(".sb-delete-remote-option")).toBeNull();

    // Cancel deletes nothing.
    click(dialog.querySelector("sb-button-secondary"));
    await flush();
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
    expect(stub.calls.some((call) => call.command === "delete_rides")).toBe(false);

    // Confirming sends delete_rides for the selection in its order.
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary"));
    await flush();
    click(screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();

    expect(stub.calls.find((call) => call.command === "delete_rides")?.args).toEqual({
      rideIds: ["ride-dec-02", "ride-dec-01"],
      confirmed: true
    });
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
    expect(rowIds(screen)).toEqual(["ride-nov-28"]);
    expect(screen.checkedIds).toEqual([]);
    expect(screen.batchResult).toBeNull();
  });

  it("offers `Also delete in Intervals.icu (N of M synced)` on a synced selection and sends remote only when ticked", async () => {
    const dto = historyDto();
    dto.rides = [
      { ...(dto.rides[0] as HistoryRideDto), syncState: "synced", remoteTargets: ["intervals"] },
      dto.rides[1] as HistoryRideDto,
      dto.rides[2] as HistoryRideDto
    ];
    const stub = historyTransport(dto);
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    click(itemBox(screen, "ride-dec-02"));
    click(itemBox(screen, "ride-dec-01"));
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary"));
    await flush();

    const option = screen.querySelector(".sb-delete-remote-option") as HTMLElement;
    expect(option.textContent).toContain("Also delete in Intervals.icu (1 of 2 synced)");
    const box = option.querySelector("input[type='checkbox']") as HTMLInputElement;
    expect(box.checked).toBe(false);
    box.checked = true;
    box.dispatchEvent(new Event("change", { bubbles: true }));
    click(screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();
    expect(stub.calls.find((call) => call.command === "delete_rides")?.args).toEqual({
      rideIds: ["ride-dec-02", "ride-dec-01"],
      confirmed: true,
      remote: ["intervals"]
    });
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();

    // A single checked ride keeps the singular #417 confirmation.
    click(itemBox(screen, "ride-nov-28"));
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary"));
    await flush();
    const single = screen.querySelector("sb-dialog-danger") as HTMLElement;
    expect(single.querySelector(".sb-dialog-danger__title")?.textContent).toBe("Delete this ride?");
    expect(single.querySelector(".sb-dialog-danger__body")?.textContent).toBe(
      "Deletes this ride and its samples on this device."
    );
    expect(single.querySelector("sb-button-primary")?.textContent?.trim()).toBe("Delete");
    expect(screen.querySelector(".sb-delete-remote-option")).toBeNull();
  });

  it("keeps the failed rows checked, prints `1 of 2 failed: <reason>` and keeps the dialog open on a refusal", async () => {
    let refuse = false;
    const stub = historyTransport(historyDto(), false, {
      delete: (ids) =>
        refuse
          ? { reject: { message: "not confirmed", retryable: false } }
          : {
              deleted: ids
                .filter((id) => id !== "ride-dec-01")
                .map((rideId) => ({
                  rideId,
                  deletedAtEpochMs: localEpoch(2026, 12, 19, 12, 0),
                  remote: []
                })),
              failed: ids
                .filter((id) => id === "ride-dec-01")
                .map((rideId) => ({ rideId, message: "remote delete failed for intervals" }))
            }
    });
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    click(itemBox(screen, "ride-dec-02"));
    click(itemBox(screen, "ride-dec-01"));
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary"));
    await flush();
    click(screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();

    expect(rowIds(screen)).toEqual(["ride-dec-01", "ride-nov-28"]);
    expect(screen.checkedIds).toEqual(["ride-dec-01"]);
    const result = screen.querySelector(".sb-screen-history__result") as HTMLElement;
    expect(result.hidden).toBe(false);
    expect(result.textContent).toBe("1 of 2 failed: remote delete failed for intervals");
    expect(result.getAttribute("data-tone")).toBe("danger");

    // A whole-batch refusal keeps the dialog open with the core's message.
    click(itemBox(screen, "ride-dec-01"));
    click(itemBox(screen, "ride-nov-28"));
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary"));
    await flush();
    refuse = true;
    click(screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();
    expect(screen.querySelector("sb-dialog-danger")).not.toBeNull();
    expect(screen.querySelector(".sb-screen-history__delete-error")?.textContent).toBe(
      "not confirmed"
    );
    // Escape closes the dialog (the selection is cleared first).
    pressKey(screen, "Escape");
    pressKey(screen, "Escape");
    await flush();
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
  });

  it("syncs the selection through sync_rides: result line, selection cleared, re-read with the line kept", async () => {
    let answer: { queued: number; skipped: Array<{ rideId: string; reason: string }>; stop: string | null } = {
      queued: 0,
      skipped: [],
      stop: null
    };
    const stub = historyTransport(historyDto(), false, { sync: () => answer });
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    click(itemBox(screen, "ride-dec-02"));
    click(itemBox(screen, "ride-dec-01"));
    answer = { queued: 2, skipped: [], stop: null };
    const readsBefore = historyCalls(stub.calls).length;
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();

    expect(stub.calls.find((call) => call.command === "sync_rides")?.args).toEqual({
      rideIds: ["ride-dec-02", "ride-dec-01"]
    });
    expect(screen.checkedIds).toEqual([]);
    const result = screen.querySelector(".sb-screen-history__result") as HTMLElement;
    expect(result.hidden).toBe(false);
    expect(result.textContent).toBe("Queued 2 rides");
    expect(result.getAttribute("data-tone")).toBe("info");
    // The history was re-read and the result line survived the re-read.
    expect(historyCalls(stub.calls)).toHaveLength(readsBefore + 1);
    expect(result.hidden).toBe(false);

    // A filter change clears the result line.
    click(screen.querySelector(".sb-screen-history__chip"));
    await flush();
    click(
      screen.querySelector(".sb-screen-history__template-option[data-workout-id='threshold-2x20']")
    );
    await flush();
    expect(result.hidden).toBe(true);

    // A single queued ride reads `Queued 1 ride`.
    click(screen.querySelector(".sb-screen-history__clear"));
    await flush();
    click(itemBox(screen, "ride-dec-01"));
    answer = { queued: 1, skipped: [], stop: null };
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();
    expect(screen.querySelector(".sb-screen-history__result")?.textContent).toBe("Queued 1 ride");
  });

  it("words the skipped reasons, the stop words and a refused sync_rides", async () => {
    let answer:
      | { queued: number; skipped: Array<{ rideId: string; reason: string }>; stop: string | null }
      | { reject: ErrorDto } = { queued: 0, skipped: [], stop: null };
    const stub = historyTransport(historyDto(), false, {
      sync: () => answer as never
    });
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    click(itemBox(screen, "ride-dec-02"));
    answer = {
      queued: 2,
      skipped: [{ rideId: "ride-dec-01", reason: "alreadySynced" }],
      stop: null
    };
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();
    const result = () => screen.querySelector(".sb-screen-history__result") as HTMLElement;
    expect(result().textContent).toBe("2 queued · 1 already synced");

    // Every other skip word, grouped and in order.
    click(itemBox(screen, "ride-dec-02"));
    answer = {
      queued: 0,
      skipped: [
        { rideId: "a", reason: "conflict" },
        { rideId: "b", reason: "merged" },
        { rideId: "c", reason: "notFound" },
        { rideId: "d", reason: "notFound" },
        { rideId: "e", reason: "mystery" }
      ],
      stop: null
    };
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();
    expect(result().textContent).toBe("0 queued · 1 conflict · 1 merged · 2 not found · 1 mystery");

    // The two stop words.
    click(itemBox(screen, "ride-dec-02"));
    answer = { queued: 0, skipped: [], stop: "switchOff" };
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();
    expect(result().textContent).toBe("Nothing was queued: ride upload is off.");
    expect(result().getAttribute("data-tone")).toBe("danger");

    click(itemBox(screen, "ride-dec-02"));
    answer = { queued: 0, skipped: [], stop: "authRejected" };
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();
    expect(result().textContent).toBe("Nothing was queued: the Intervals.icu key was rejected.");

    // A refused command prints the core message and keeps the selection.
    click(itemBox(screen, "ride-dec-02"));
    answer = { reject: { message: "sync lane is closed", retryable: false } };
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();
    expect(result().textContent).toBe("sync lane is closed");
    expect(result().getAttribute("data-tone")).toBe("danger");
    expect(screen.checkedIds).toEqual(["ride-dec-02"]);
  });

  it("disables Sync on a synced-only selection and ignores the actions without a selection or a queueable ride", async () => {
    const dto = historyDto();
    dto.rides = dto.rides.map((entry) => ({ ...entry, syncState: "synced" }));
    const stub = historyTransport(dto);
    setTransport(stub.transport);
    const { root } = mountHistory({ wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    // No selection: the batch actions do nothing.
    emitAction(screen.querySelector(".sb-screen-history__sort-chip") ?? screen, {
      name: HISTORY_ACTIONS.batchDelete
    });
    emitAction(screen.querySelector(".sb-screen-history__sort-chip") ?? screen, {
      name: HISTORY_ACTIONS.batchSync
    });
    await flush();
    expect(screen.batchDeleteOpen).toBe(false);
    expect(stub.calls.some((call) => call.command === "sync_rides")).toBe(false);
    expect(stub.calls.some((call) => call.command === "delete_rides")).toBe(false);

    // A synced-only selection: Sync is disabled and never calls the command.
    click(wideBox(screen, "ride-dec-02"));
    expect(screen.checkedIds).toEqual(["ride-dec-02"]);
    emitAction(screen.querySelector(".sb-screen-history__sort-chip") ?? screen, {
      name: HISTORY_ACTIONS.batchSync
    });
    await flush();
    expect(stub.calls.some((call) => call.command === "sync_rides")).toBe(false);
  });

  it("keeps the Sync N primary live in the wide shell footer and drives the batch sync from there", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const footer: FooterCall[] = [];
    const { root } = mountHistory({
      wide: true,
      setFooterAction: (label, action, disabled, leading) =>
        footer.push({ label, action, disabled, leading: leading ?? [] })
    });
    await flush();
    const screen = root.querySelector("sb-screen-history") as ScreenHistory;

    click(wideBox(screen, "ride-dec-02"));
    const call = footer.at(-1);
    expect(call?.label).toBe("Sync 1");
    emitAction(screen.querySelector(".sb-screen-history__sort-chip") ?? screen, {
      name: call?.action ?? ""
    });
    await flush();

    expect(stub.calls.find((command) => command.command === "sync_rides")?.args).toEqual({
      rideIds: ["ride-dec-02"]
    });
    expect(screen.batchResult?.text).toBe("Queued 1 ride");
    expect(footer.at(-1)).toEqual({ label: "", action: "", disabled: false, leading: [] });
  });

  it("stays inert on a compact screen without a footer writer and keeps the sorter/controls intact", async () => {
    setTransport(historyTransport(historyDto()).transport);
    const footer: FooterCall[] = [];
    const { screen } = mountHistory({
      setFooterAction: (label, action, disabled, leading) =>
        footer.push({ label, action, disabled, leading: leading ?? [] })
    });
    await flush();
    click(itemBox(screen, "ride-dec-02"));
    expect(footer).toEqual([]);
    expect(screen.querySelector("sb-bottom-bar-two-action")?.hasAttribute("hidden")).toBe(false);
  });
});

describe("history multi-select guards (issue 419)", () => {
  it("guards a pending batch action and drops answers that land after unmount", async () => {
    let resolveDelete!: (value: BatchDeleteResultDto) => void;
    let rejectDelete!: (reason: unknown) => void;
    let rejectSync!: (reason: unknown) => void;
    let resolveSync!: (value: SyncRidesResultDto) => void;
    const stub = historyTransport(historyDto(), false, {
      delete: () =>
        new Promise<BatchDeleteResultDto>((resolve, reject) => {
          resolveDelete = resolve;
          rejectDelete = reject;
        }),
      sync: () =>
        new Promise<SyncRidesResultDto>((resolve, reject) => {
          resolveSync = resolve;
          rejectSync = reject;
        })
    });
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();

    click(itemBox(screen, "ride-dec-02"));
    click(itemBox(screen, "ride-dec-01"));
    click(screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary"));
    await flush();
    const dialog = screen.querySelector("sb-dialog-danger") as HTMLElement;
    click(dialog.querySelector("sb-button-primary"));
    await flush();
    // While delete_rides is in flight: a second confirm, Escape and the batch
    // actions do nothing; the dialog stays open.
    click(dialog.querySelector("sb-button-primary"));
    await flush();
    pressKey(screen, "Escape");
    await flush();
    pressKey(screen, "Escape");
    await flush();
    expect(screen.batchDeleteOpen).toBe(true);
    emitAction(screen.querySelector(".sb-screen-history__chip") ?? screen, {
      name: HISTORY_ACTIONS.batchDelete
    });
    emitAction(screen.querySelector(".sb-screen-history__chip") ?? screen, {
      name: HISTORY_ACTIONS.batchSync
    });
    await flush();
    expect(stub.calls.filter((call) => call.command === "delete_rides")).toHaveLength(1);
    expect(stub.calls.some((call) => call.command === "sync_rides")).toBe(false);

    // The answer resolves after unmount: nothing is applied.
    History.unmount();
    resolveDelete({ deleted: [], failed: [] });
    await flush();

    // A pending sync that resolves after unmount is dropped.
    const second = mountHistory();
    await flush();
    click(itemBox(second.screen, "ride-dec-02"));
    click(second.screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();
    History.unmount();
    resolveSync({ queued: 1, skipped: [], stop: null });
    await flush();
    expect(second.screen.batchResult).toBeNull();

    // A pending sync that rejects after unmount is dropped too.
    const third = mountHistory();
    await flush();
    click(itemBox(third.screen, "ride-dec-02"));
    click(third.screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"));
    await flush();
    History.unmount();
    rejectSync({ message: "boom", retryable: true });
    await flush();
    expect(third.screen.batchResult).toBeNull();

    // A pending delete that rejects after unmount is dropped too.
    const fourth = mountHistory();
    await flush();
    click(itemBox(fourth.screen, "ride-dec-02"));
    click(fourth.screen.querySelector("sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary"));
    await flush();
    click(fourth.screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();
    History.unmount();
    rejectDelete({ message: "boom", retryable: true });
    await flush();
    expect(fourth.screen.pendingDeleteRideId).toBeNull();
  });

  it("ignores Select all, Ctrl+A and the batch actions on an empty list and in the error state", async () => {
    const stub = historyTransport(historyDto());
    setTransport(stub.transport);
    const { screen } = mountHistory();
    await flush();
    History.update({ rides: [], workouts: [], matchedCount: 0 });
    await flush();

    click(screen.querySelector(".sb-screen-history__select-all"));
    pressKey(screen, "a", { ctrlKey: true });
    emitAction(screen.querySelector(".sb-screen-history__chip") ?? screen, {
      name: HISTORY_ACTIONS.batchDelete
    });
    emitAction(screen.querySelector(".sb-screen-history__chip") ?? screen, {
      name: HISTORY_ACTIONS.batchSync
    });
    await flush();
    expect(screen.checkedIds).toEqual([]);
    expect(screen.batchDeleteOpen).toBe(false);
    expect(stub.calls.some((call) => call.command === "sync_rides")).toBe(false);

    // Error state (no DTO): Ctrl+A stays inert and the screen renders the error.
    History.unmount();
    setTransport(() => Promise.reject({ message: "store locked", retryable: true }));
    const failing = mountHistory();
    await flush();
    pressKey(failing.screen, "a", { ctrlKey: true });
    expect(failing.screen.checkedIds).toEqual([]);
    expect(failing.screen.error?.message).toBe("store locked");
  });
});
