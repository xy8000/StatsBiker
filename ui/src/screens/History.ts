// <sb-screen-history> — 13 History, the phone history list (plan §3 order 21,
// UI-25; DATA-03, DATA-09; Q27 = a, Q29 = a, Q31 = a, Q33 = a).
//
// Compact/medium composition of the `history` route, drawn after `13 History`
// and its state frames (`DSN-06 · Rides filtered — phone`, `DSN-06 · No rides
// match — phone`, `DSN-06 · Ride actions — phone`):
//   - the contract ScreenHeaderPhone `History` — no back control (the route is
//     a root tab), its trailing gear opens the `settings` route (Q27 = a; the
//     2026-12-19 design pass wires 13 History's step into the minimal settings
//     frame). The drawn overflow `⋯` (`cmp / menu`) shares that trailing slot
//     and opens `menu / Overflow — phone`; its surface (`ui/src/lib/menu.ts`)
//     lands with UI-28 and none of its three rows applies to a ride-less list
//     in v0.2, so this card carries the gear and no dead control;
//   - the filter row: the contract SegmentedControl `30 days | All` (a text
//     override of `cmp / segmented`, 13/600) and the template chip
//     (`cmp / interval-chip` + its caret) which opens a listbox of every
//     template the read offers plus `ALL TEMPLATES`;
//   - the month header line (`DECEMBER 2026`, type.caption) and — only while a
//     template filter narrows the set — the `Clear filters` text action at
//     its right end;
//   - one row per ride (`cmp / history-row`, 358 x 72): the date line
//     (`2 Dec · 08:12`), `duration · work kJ`, the workout name or `—` on a
//     plan-less ride (Q31 = a), the sync dot + word and the trailing chevron;
//   - the two empty states: `No rides match` + `Clear filters` when a filter
//     hides every ride, `No rides yet` when the unfiltered read (`All`, no
//     template) is empty;
//   - the row tap opens the ride on the one ride screen: `sb-action { name:
//     "openRide", route: "summary", rideId }` — the shell keeps the ride id
//     and the summary reads `ride_detail` and shows it as `Ride details`
//     (UI-27/UI-28; operator report 2026-12-19, v0.1.3: no separate detail
//     route) on the phone and on the laptop; a merged row carries its
//     duplicate ids too (Q36 = b);
//   - the row action sheet (`DSN-06 · Ride actions — phone`, `cmp / sheet`:
//     `This ride`, the ride's identity line, `Delete…` as its one row) and,
//     behind it, the explicit destructive `DialogDanger` confirmation whose
//     body states the consequence `Deletes this ride and its samples on this
//     device.` (issue 418) and which asks `Also delete in Intervals.icu`
//     while the ride is synced there with a remote id (Q48 = c, issue 417) —
//     confirming calls `delete_ride { rideId, confirmed: true, remote? }` and
//     drops the row the tombstone answers;
//   - the loading / error states: the body stays empty until the first read
//     lands, and a failed read is the contract EmptyState with `Retry`.
//
// The screen owns its filter state (`#range`, `#workoutId`) across responses:
// every change re-sends the whole HistoryQueryDto with the other filter
// untouched and the core applies range, template and sort (Q33 = a, ADR-0006).
// The phone has no sort control — the read is always `newest`. A late answer
// of an abandoned query is dropped by its token.
//
// `Clear filters` visibility: the range preset is the base window (the drawn
// default is `30 days`), the template chip is the narrowing filter. `Clear
// filters` appears while a template is chosen and clears both controls —
// `All` + every template — rather than restoring the 30-day default (the
// design note of 2026-12-12).
//
// The row carries no export control (DATA-05 puts the export on the ride
// detail; Q29 = a points the delete path there). The action sheet is opened by
// the row's context action — `contextmenu` (right-click, the keyboard menu
// key and the platform long-press) and a 500 ms press held on the row — because
// the drawn sheet has no dedicated trigger on the 13 History frame.
//
// The date lines are formatted here without a locale formatter (PLT-19,
// NFR-57): the month names come from the string catalogue.
//
// Wide (≥ 1200 px) is L12 History (UI-26): the same route and DTO drawn as
// the laptop table inside the LaptopShell — the filter row (range control,
// template chip, `SORT: NEWEST` chip toggling newest↔oldest per Q33 = a and
// the hidden-until-narrowed `Clear filters`), the six-column table
// `DATE / WORKOUT / DURATION / AVG W / WORK / SYNC` (40 px header band, 56 px
// rows, 1 px dividers, the selected row in a square 1 px brand outline), the
// empty and error states, `↑/↓` + Enter keyboard navigation and the row
// click/Enter opening `detail` with the ride id. A merged row names both
// sources (`merged from <primary> + <duplicate>`) and opens the primary ride;
// Q36 = b draws no duplicate dialog.
//
// Multi-select (DATA-03, DATA-09 batch delete, SYNC-08 §6 batch sync; issue
// 419, the 2026-12-26 review): both compositions carry the same leading
// checkbox column (a 44 × 44 hit per row, header `Select all` with the
// indeterminate state on a partial selection), a count line (`3 selected` +
// `Clear selection`) and the batch actions `Delete N…` / `Sync N` — in the
// shared wide shell footer (`.sb-wide-action-bar`, issue 416: the destructive
// text action left, `Sync N` the one primary right) and in the compact
// `BottomBarTwoAction`. The selection is `#checkedIds` with `#anchorId` for
// the Shift range; **the filter applies first**: the selection is pruned to
// the ids of the current read on every render, select-all only ever selects
// the filtered rows, a filter change drops the hidden ids, a sort change
// keeps the set (the range follows the new order) and the result line above
// the list clears on the next read or filter change. Focus (`data-selected`,
// the 1 px brand rim) and selection (`data-checked`, `color.bg.subtle`) are
// two different states.

import "./History.css";
import "../lib/tableBand.css";
import { BottomBarTwoAction } from "../components/BottomBarTwoAction";
import { DialogDanger } from "../components/DialogDanger";
import { DialogShell } from "../components/DialogShell";
import { EmptyState } from "../components/EmptyState";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SegmentedControl } from "../components/SegmentedControl";
import { t, type StringKey } from "../copy/strings";
import {
  deleteRide,
  deleteRides,
  rideHistory,
  syncRides,
  toErrorDto,
  type ErrorDto,
  type HistoryDto,
  type HistoryQueryDto,
  type HistoryRideDto,
  type HistoryWorkoutDto,
  type SyncRidesResultDto
} from "../ipc";
import {
  DELETE_REMOTE_DESTINATION,
  createDeleteRemoteOption,
  type DeleteRemoteOption
} from "../lib/deleteRemoteOption";
import { SbElement } from "../lib/element";
import { formatDuration, formatKj, formatWatts } from "../lib/format";
import { SbTabBar } from "../lib/tabBar";
import type { LaptopFooterAction, ScreenContext } from "./screen";

/** The sb-action names the history screen handles (and the shell may observe). */
export const HISTORY_ACTIONS = {
  /** SegmentedControl change (detail carries `mode`: erg = 30 days, sim = all). */
  range: "range",
  clear: "clearFilters",
  openRide: "openRide",
  retry: "retry",
  deleteConfirm: "deleteConfirm",
  deleteCancel: "deleteCancel",
  /** The batch actions of the selection (issue 419): `Delete N…` / `Sync N`. */
  batchDelete: "batchDelete",
  batchSync: "batchSync"
} as const;

const SETTINGS_ACTION = "settings";
const RANGE_30D = "30d";
const RANGE_ALL = "all";
const SORT_NEWEST = "newest";
const SORT_OLDEST = "oldest";
/** The segment the range control starts on (the drawn 13 History state). */
const DEFAULT_RANGE = RANGE_30D;
/** How long a press on a row is held before the action sheet opens. */
const LONG_PRESS_MS = 500;

type RangeWord = typeof RANGE_30D | typeof RANGE_ALL;
type SortWord = typeof SORT_NEWEST | typeof SORT_OLDEST;

/** One column of the L12 table (L12 History): six named columns + spacer + chevron. */
interface WideColumn {
  readonly key: string;
  /** The frame's column plan over the 1152 table (responsive.md L12). */
  readonly plan: number;
  /** Catalogue key of the header label; null on the spacer / chevron columns. */
  readonly labelKey: StringKey | null;
}

/**
 * The L12 History column plan over the 1152-wide table (issue 419, the
 * 2026-12-26 review): the leading checkbox column 48, DATE 152, WORKOUT 356,
 * DURATION 152, AVG W 132, WORK 116, an 18 px spacer, SYNC 140 and the 38 px
 * chevron cell (20 px glyph + 16 px trailing inset, ISSUE-259) — the sum is
 * 1152. The colgroup widths are set inline from this plan (percentages of the
 * table), like the wide L04 zone table.
 */
const WIDE_COLUMNS: readonly WideColumn[] = [
  { key: "checkbox", plan: 48, labelKey: null },
  { key: "date", plan: 152, labelKey: "screens.history.wide.columns.date" },
  { key: "workout", plan: 356, labelKey: "screens.history.wide.columns.workout" },
  { key: "duration", plan: 152, labelKey: "screens.history.wide.columns.duration" },
  { key: "avgPower", plan: 132, labelKey: "screens.history.wide.columns.avgPower" },
  { key: "work", plan: 116, labelKey: "screens.history.wide.columns.work" },
  { key: "spacer", plan: 18, labelKey: null },
  { key: "sync", plan: 140, labelKey: "screens.history.wide.columns.sync" },
  { key: "chevron", plan: 38, labelKey: null }
];

/** The 1152 px table width the column plan is drawn against. */
const WIDE_TABLE_PLAN_PX = 1152;

/**
 * The ride sync words the batch `Sync N` action can queue or repair
 * (SYNC-08 §6, issue 419): `localOnly` is queued, `failed` is reset for
 * repair, `pending` is already queued (the core counts it, no duplicate).
 * `synced`, `conflict` and `merged` rows are skipped, so a selection made of
 * them alone disables the sync action.
 */
const SYNCABLE_STATES: readonly string[] = ["localOnly", "pending", "failed"];

/** One word of the batch result line above the list (`data-tone` picks its colour). */
interface BatchResult {
  readonly text: string;
  readonly tone: "info" | "danger";
}

/** The twelve month entries of the catalogue, in calendar order (0 = January). */
const MONTHS: readonly {
  readonly month: number;
  readonly short: StringKey;
  readonly long: StringKey;
}[] = [
  { month: 0, short: "screens.history.months.short.jan", long: "screens.history.months.long.january" },
  { month: 1, short: "screens.history.months.short.feb", long: "screens.history.months.long.february" },
  { month: 2, short: "screens.history.months.short.mar", long: "screens.history.months.long.march" },
  { month: 3, short: "screens.history.months.short.apr", long: "screens.history.months.long.april" },
  { month: 4, short: "screens.history.months.short.may", long: "screens.history.months.long.may" },
  { month: 5, short: "screens.history.months.short.jun", long: "screens.history.months.long.june" },
  { month: 6, short: "screens.history.months.short.jul", long: "screens.history.months.long.july" },
  { month: 7, short: "screens.history.months.short.aug", long: "screens.history.months.long.august" },
  { month: 8, short: "screens.history.months.short.sep", long: "screens.history.months.long.september" },
  { month: 9, short: "screens.history.months.short.oct", long: "screens.history.months.long.october" },
  { month: 10, short: "screens.history.months.short.nov", long: "screens.history.months.long.november" },
  { month: 11, short: "screens.history.months.short.dec", long: "screens.history.months.long.december" }
];

interface MonthEntry {
  readonly short: StringKey;
  readonly long: StringKey;
}

/** The catalogue pair of one calendar month (0 = January); January on a bad index. */
function monthEntry(month: number): MonthEntry {
  const entry = MONTHS.find((candidate) => candidate.month === month);
  if (entry !== undefined) return { short: entry.short, long: entry.long };
  return { short: "screens.history.months.short.jan", long: "screens.history.months.long.january" };
}

const SYNC_WORD_KEYS: Readonly<Record<string, StringKey>> = {
  localOnly: "screens.history.sync.localOnly",
  pending: "screens.history.sync.pending",
  synced: "screens.history.sync.synced",
  conflict: "screens.history.sync.conflict",
  failed: "screens.history.sync.failed",
  notSynced: "screens.history.sync.notSynced"
};

const pad2 = (value: number): string => String(value).padStart(2, "0");

/** A finite epoch in milliseconds, or null (a malformed DTO never throws here). */
function dateOf(epochMs: number): Date | null {
  if (!Number.isFinite(epochMs)) return null;
  return new Date(epochMs);
}

/**
 * The date line of a history row: `2 Dec · 08:12` (13 History). Day without
 * leading zero, the catalogue's short month, a 24-hour clock with leading
 * zeros — no locale formatter (PLT-19, NFR-57).
 */
export function formatHistoryWhen(epochMs: number): string {
  const date = dateOf(epochMs);
  if (date === null) return "";
  const month = t(monthEntry(date.getMonth()).short);
  return `${date.getDate()} ${month} · ${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
}

/** The L12 DATE column: `02 Dec 2026` (day with leading zero, short month, year). */
export function formatHistoryWideDate(epochMs: number): string {
  const date = dateOf(epochMs);
  if (date === null) return "";
  const month = t(monthEntry(date.getMonth()).short);
  return `${pad2(date.getDate())} ${month} ${date.getFullYear()}`;
}

/**
 * The merged-row marker of a history row (DATA-07, Q36 = b): `merged from
 * <primary> + <duplicate>…` — both sources are named, the primary first. An
 * unmerged row returns "" (no marker).
 */
export function formatHistoryMergedMarker(ride: HistoryRideDto): string {
  const merged = Array.isArray(ride.mergedFrom) ? ride.mergedFrom : [];
  if (merged.length === 0) return "";
  return `${t("screens.history.wide.mergedFrom")} ${[ride.rideId, ...merged].join(" + ")}`;
}

/**
 * The L12 header subtitle: `<n> rides · all synced` when every ride is synced
 * (the drawn `6 rides · all synced`), `<n> rides · local only` when the read
 * is all local (v0.2's state), otherwise the plain count.
 */
export function formatHistorySubtitle(dto: HistoryDto): string {
  const count = Number.isFinite(dto.matchedCount) ? Math.max(0, Math.round(dto.matchedCount)) : 0;
  const rides = `${count} ${t(count === 1 ? "screens.history.wide.rideOne" : "screens.history.wide.rideOther")}`;
  const states = Array.isArray(dto.rides) ? dto.rides.map((ride) => ride.syncState) : [];
  if (states.length > 0 && states.every((state) => state === "synced")) {
    return `${rides} · ${t("screens.history.wide.allSynced")}`;
  }
  if (states.length > 0 && states.every((state) => state === "localOnly")) {
    return `${rides} · ${t("screens.history.sync.localOnly")}`;
  }
  return rides;
}

/** The month header line: `DECEMBER 2026`. */
export function formatHistoryMonth(epochMs: number): string {
  const date = dateOf(epochMs);
  if (date === null) return "";
  const month = t(monthEntry(date.getMonth()).long);
  return `${month} ${date.getFullYear()}`.toUpperCase();
}

/** The identity line of the action sheet: `2 Dec 08:12 · Sweet Spot 3 × 10 · 1:04:12`. */
export function formatHistorySheetLine(ride: HistoryRideDto): string {
  const date = dateOf(ride.startedAtEpochMs);
  const when =
    date === null
      ? ""
      : `${date.getDate()} ${t(monthEntry(date.getMonth()).short)} ${pad2(date.getHours())}:${pad2(
          date.getMinutes()
        )}`;
  const workout = ride.workoutName ?? t("screens.history.noWorkout");
  return `${when} · ${workout} · ${formatDuration(ride.durationMs)}`;
}

/** The row's `duration · work kJ` line; a missing work figure reads `N.A.`. */
export function formatHistoryDuration(ride: HistoryRideDto): string {
  return `${formatDuration(ride.durationMs)} · ${formatKj(ride.workKj)}`;
}

/** The catalogue word of a ride's sync state; an unknown word prints as-is. */
export function historySyncWord(syncState: string): string {
  const key = SYNC_WORD_KEYS[syncState];
  return key === undefined ? syncState : t(key);
}

/**
 * Whether the delete confirmation offers the opt-in row `Also delete in
 * Intervals.icu` (Q48 = c, DATA-09, issue 417): the row's own sync word is
 * `synced` — the projected ride state at Intervals.icu, the one destination a
 * remote delete can be sent to (SYNC-13). `pending`, `conflict`, `failed` and
 * `localOnly` rows ask nothing: there is no uploaded copy to delete there.
 */
export function historyRemoteDeleteAvailable(
  ride: Pick<HistoryRideDto, "syncState"> | null | undefined
): boolean {
  return ride?.syncState === "synced";
}

/** The local-time month bucket a ride belongs to (`2026-11` for grouping). */
function monthBucket(epochMs: number): string {
  const date = dateOf(epochMs);
  if (date === null) return "";
  return `${date.getFullYear()}-${date.getMonth()}`;
}

interface HistoryParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  range: SegmentedControl;
  chip: HTMLButtonElement;
  chipLabel: HTMLSpanElement;
  templateMenu: HTMLDivElement;
  /** The compact selection line under the filters (`Select all` + `N selected` + `Clear selection`). */
  selection: HTMLDivElement;
  selectAll: HTMLButtonElement;
  count: HTMLSpanElement;
  clearSelection: HTMLButtonElement;
  /** The batch result line above the list (`Queued 3 rides` · `1 of 3 failed: …`). */
  result: HTMLParagraphElement;
  list: HTMLDivElement;
  empty: EmptyState;
  errorView: EmptyState;
  /** The compact batch bar (`Delete N` | `Sync N`): replaces the tab bar while a selection is active. */
  batchBar: BottomBarTwoAction;
  tabBar: SbTabBar;
  sheetLayer: HTMLDivElement;
  sheetLine: HTMLParagraphElement;
  deleteShell: DialogShell;
  deleteDialog: DialogDanger;
  deleteError: HTMLParagraphElement;
  /** The opt-in row `Also delete in Intervals.icu` (Q48 = c): attached to the
   * dialog's question slot only while the ride is synced there. */
  deleteRemoteOption: DeleteRemoteOption;
  /** The caption span of the opt-in row (re-labelled with the `N of M synced`
   * count for a multi-selection, issue 419). */
  deleteRemoteLabel: HTMLSpanElement;
}

/** The wide L12 History elements (UI-26) inside the LaptopShell content slot. */
interface WideParts {
  layout: HTMLDivElement;
  filters: HTMLDivElement;
  range: SegmentedControl;
  chip: HTMLButtonElement;
  chipLabel: HTMLSpanElement;
  templateMenu: HTMLDivElement;
  sortChip: HTMLButtonElement;
  clear: HTMLButtonElement;
  /** The wide selection line right of `Clear filters` (`N selected` + `Clear selection`). */
  selection: HTMLDivElement;
  count: HTMLSpanElement;
  clearSelection: HTMLButtonElement;
  /** The batch result line above the table. */
  result: HTMLParagraphElement;
  content: HTMLDivElement;
  empty: EmptyState;
  errorView: EmptyState;
}

export class ScreenHistory extends SbElement {
  #dto: HistoryDto | null = null;
  #error: ErrorDto | null = null;
  #parts: HistoryParts | null = null;
  #wideParts: WideParts | null = null;

  // Filter state: kept in the screen across responses (Q33 = a).
  #range: RangeWord = DEFAULT_RANGE;
  #workoutId: string | null = null;
  #sort: SortWord = SORT_NEWEST;
  #workouts: HistoryWorkoutDto[] = [];
  #menuOpen = false;
  #selectedRideId: string | null = null;

  /** The wide shell header writer (mount passes ScreenContext.setHeader). */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  // Row action sheet and the destructive confirmation.
  #sheetRideId: string | null = null;
  #deleteRideId: string | null = null;
  /** The batch delete confirmation's ride ids in current order, or null (issue 419). */
  #batchDeleteIds: string[] | null = null;
  #deleteError: string | null = null;
  #deleteBusy = false;
  /** The opt-in `Also delete in Intervals.icu` box (Q48 = c): off by default,
   * reset to off on every dialog open. */
  #deleteRemoteChecked = false;
  /** Whether the ride of the open sheet is synced at Intervals.icu — read in
   * renderSheet, copied to `#deleteRemoteAvailable` when the delete dialog
   * opens (the sheet closes and would reset it otherwise). */
  #sheetRemoteDelete = false;
  /** Whether the ride of the open delete dialog is synced at Intervals.icu
   * (Q48 = c): the confirmation asks `Also delete in Intervals.icu` only then. */
  #deleteRemoteAvailable = false;

  /** The checked ride ids (issue 419). Pruned to the current read's ids on
   * every render — the filter applies first. */
  #checkedIds = new Set<string>();
  /** The last toggled / clicked ride id: the Shift range starts here. */
  #anchorId: string | null = null;
  /** The batch result line above the list; cleared on the next read or filter change. */
  #result: BatchResult | null = null;

  #loadToken = 0;
  #longPressTimer: ReturnType<typeof setTimeout> | null = null;
  #suppressClick = false;

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
    this.addEventListener("focusin", this.onFocusIn);
    this.addEventListener("focusout", this.onFocusOut);
    this.addEventListener("contextmenu", this.onContextMenu);
    this.addEventListener("pointerdown", this.onPointerDown);
    this.addEventListener("pointerup", this.cancelLongPress);
    this.addEventListener("pointercancel", this.cancelLongPress);
    this.addEventListener("keydown", this.onKeyDown);
    this.addEventListener("sb-action", this.onAction);
  }

  /** The HistoryDto the screen renders, or null while the read is in flight. */
  get dto(): HistoryDto | null {
    return this.#dto;
  }

  set dto(value: HistoryDto | null) {
    this.#dto = value;
    if (value !== null) this.#error = null;
    this.requestRender();
  }

  /** The failed history read, or null. */
  get error(): ErrorDto | null {
    return this.#error;
  }

  set error(value: ErrorDto | null) {
    this.#error = value;
    this.requestRender();
  }

  /** The date range the screen queries with (`30d` default, `all`). */
  get range(): RangeWord {
    return this.#range;
  }

  /** The chosen template filter, or null for every template. */
  get workoutId(): string | null {
    return this.#workoutId;
  }

  /** The query's sort word (`newest` default; the laptop chip toggles it). */
  get sort(): SortWord {
    return this.#sort;
  }

  /**
   * The ride id of the laptop row that currently has keyboard focus, or null
   * while no row is focused (nothing is highlighted on load — operator
   * report 2026-12-20, v0.1.5).
   */
  get selectedRideId(): string | null {
    return this.#selectedRideId;
  }

  /** True when the wide (laptop) composition is in force. */
  get wideMode(): boolean {
    return this.getAttribute("data-layout") === "wide";
  }

  /** True while the template listbox is open. */
  get menuOpen(): boolean {
    return this.#menuOpen;
  }

  /** True while the row action sheet is open. */
  get sheetOpen(): boolean {
    return this.#sheetRideId !== null;
  }

  /** The ride id the delete confirmation is open for, or null. */
  get pendingDeleteRideId(): string | null {
    return this.#deleteRideId;
  }

  /** True while a template filter narrows the set (`Clear filters` shows). */
  get narrowed(): boolean {
    return this.#workoutId !== null;
  }

  /** The checked ride ids in the order of the current read (issue 419). */
  get checkedIds(): string[] {
    return this.selectedIds();
  }

  /** The result line above the list, or null while none is shown. */
  get batchResult(): BatchResult | null {
    return this.#result;
  }

  /** True while the batch delete confirmation is open. */
  get batchDeleteOpen(): boolean {
    return this.#batchDeleteIds !== null;
  }

  /**
   * Report the wide shell footer (issue 416; set by mount from
   * ScreenContext.setFooterAction; null in compact): empty without a
   * selection, then the leading `Delete N…` destructive text action and `Sync
   * N` as the one primary (issue 419).
   */
  public setFooterAction:
    | ((
        label: string,
        actionName: string,
        disabled?: boolean,
        leading?: readonly LaptopFooterAction[]
      ) => void)
    | null = null;

  /** Re-read the history with the filter state in force. */
  reload(keepResult = false): void {
    if (!keepResult) this.#result = null;
    const token = ++this.#loadToken;
    const query: HistoryQueryDto = {
      range: this.#range,
      workoutId: this.#workoutId,
      sort: this.#sort
    };
    rideHistory(query).then(
      (dto) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        if (dto.workouts.length > 0) this.#workouts = dto.workouts;
        this.dto = dto;
      },
      (error: unknown) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.error = toErrorDto(error);
      }
    );
  }

  /** Drop listeners and pending timers (module unmount). */
  destroy(): void {
    this.cancelLongPress();
    this.#loadToken += 1;
  }

  // ---- render ------------------------------------------------------------

  protected render(): void {
    this.classList.add("sb-screen-history");
    // The filter applies first: the selection only ever holds ids of the
    // current read (issue 419).
    this.pruneSelection();
    if (this.getAttribute("data-layout") === "wide") {
      this.renderWide();
      return;
    }
    const parts = this.ensureParts();

    this.renderSheet(parts);
    this.renderDeleteDialog(parts);

    if (this.#error !== null) {
      parts.body.hidden = true;
      parts.errorView.hidden = false;
      parts.errorView.applyProps({
        title: t("app.error.title"),
        body: `${t("app.error.body")} (${this.#error.message})`,
        actionLabel: t("app.error.retry"),
        actionName: HISTORY_ACTIONS.retry
      });
      this.syncBatchChrome();
      return;
    }

    parts.errorView.hidden = true;
    const dto = this.#dto;
    if (dto === null) {
      parts.body.hidden = true;
      this.syncBatchChrome();
      return;
    }
    parts.body.hidden = false;
    this.renderBody(parts, dto);
    this.syncBatchChrome();
  }

  // ---- wide L12 History composition (UI-26) --------------------------------

  private renderWide(): void {
    const wide = this.ensureWideParts();
    if (wide.layout.parentElement !== this) this.replaceChildren(wide.layout);

    const dto = this.#dto;
    this.setHeader?.(
      t("screens.history.title"),
      dto === null ? "" : formatHistorySubtitle(dto)
    );

    if (this.#error !== null) {
      wide.filters.hidden = true;
      wide.content.hidden = true;
      wide.empty.hidden = true;
      wide.errorView.hidden = false;
      wide.errorView.applyProps({
        title: t("app.error.title"),
        body: `${t("app.error.body")} (${this.#error.message})`,
        actionLabel: t("app.error.retry"),
        actionName: HISTORY_ACTIONS.retry
      });
      this.renderResultInto(wide.result);
      this.syncBatchChrome();
      return;
    }

    wide.errorView.hidden = true;
    if (dto === null) {
      wide.filters.hidden = true;
      wide.content.hidden = true;
      wide.empty.hidden = true;
      this.renderResultInto(wide.result);
      this.syncBatchChrome();
      return;
    }

    wide.filters.hidden = false;
    this.renderWideControls(wide);
    this.renderResultInto(wide.result);

    if (dto.rides.length === 0) {
      wide.content.hidden = true;
      wide.content.replaceChildren();
      wide.empty.hidden = false;
      this.renderEmptyInto(wide.empty);
      this.syncBatchChrome();
      return;
    }

    wide.empty.hidden = true;
    wide.content.hidden = false;
    // A rebuilt table starts unhighlighted: the highlight belongs to the row
    // the pointer hovers or the keyboard actually focuses (operator report
    // 2026-12-20, v0.1.5).
    this.#selectedRideId = null;
    wide.content.replaceChildren(this.buildWideTable(dto.rides));
    this.syncBatchChrome();
  }

  private renderWideControls(wide: WideParts): void {
    wide.range.mode = this.#range === RANGE_30D ? "erg" : "sim";
    wide.chipLabel.textContent = this.chipLabel();
    wide.chip.setAttribute("aria-expanded", this.#menuOpen ? "true" : "false");
    this.renderTemplateMenuInto(wide.templateMenu);
    wide.sortChip.textContent = t(
      this.#sort === SORT_NEWEST
        ? "screens.history.wide.sortNewest"
        : "screens.history.wide.sortOldest"
    );
    wide.sortChip.setAttribute("data-sort", this.#sort);
    wide.clear.hidden = !this.narrowed;
  }

  private ensureWideParts(): WideParts {
    if (this.#wideParts !== null) return this.#wideParts;

    const layout = document.createElement("div");
    layout.className = "sb-screen-history__wide-layout";

    const filters = document.createElement("div");
    filters.className = "sb-screen-history__filters sb-screen-history__wide-filters";

    const range = document.createElement("sb-segmented-control") as SegmentedControl;
    range.classList.add("sb-screen-history__range");
    range.applyProps({
      mode: DEFAULT_RANGE === RANGE_30D ? "erg" : "sim",
      ergLabel: t("screens.history.filters.range30d"),
      simLabel: t("screens.history.filters.rangeAll"),
      action: HISTORY_ACTIONS.range,
      label: t("screens.history.filters.range")
    });

    const template = document.createElement("div");
    template.className = "sb-screen-history__template";

    const chip = document.createElement("button");
    chip.type = "button";
    chip.className = "sb-screen-history__chip";
    chip.setAttribute("aria-haspopup", "listbox");
    chip.setAttribute("aria-expanded", "false");
    chip.setAttribute("aria-label", t("screens.history.filters.template"));

    const chipLabel = document.createElement("span");
    chipLabel.className = "sb-screen-history__chip-label";
    chipLabel.textContent = t("screens.history.filters.allTemplates");

    const caret = document.createElement("span");
    caret.className = "sb-screen-history__chip-caret";
    caret.setAttribute("aria-hidden", "true");
    caret.textContent = t("screens.history.filters.caret");
    chip.append(chipLabel, caret);

    const templateMenu = document.createElement("div");
    templateMenu.className = "sb-screen-history__template-menu";
    templateMenu.setAttribute("role", "listbox");
    templateMenu.setAttribute("aria-label", t("screens.history.filters.template"));
    templateMenu.hidden = true;
    template.append(chip, templateMenu);

    const sortChip = document.createElement("button");
    sortChip.type = "button";
    sortChip.className = "sb-screen-history__sort-chip";
    sortChip.setAttribute("data-sort", SORT_NEWEST);
    sortChip.textContent = t("screens.history.wide.sortNewest");

    const clear = document.createElement("button");
    clear.type = "button";
    clear.className = "sb-screen-history__clear";
    clear.setAttribute("data-role", "clear");
    clear.textContent = t("screens.history.clearFilters");
    clear.hidden = true;

    // The wide selection line (issue 419): right of `Clear filters`, shown
    // only while a selection is active.
    const selection = document.createElement("div");
    selection.className = "sb-screen-history__wide-selection";
    const count = document.createElement("span");
    count.className = "sb-screen-history__count";
    const clearSelection = document.createElement("button");
    clearSelection.type = "button";
    clearSelection.className = "sb-screen-history__clear-selection";
    clearSelection.setAttribute("data-role", "clear-selection");
    clearSelection.textContent = t("screens.history.selection.clear");
    selection.append(count, clearSelection);
    selection.hidden = true;

    filters.append(range, template, sortChip, clear, selection);

    const result = document.createElement("p");
    result.className = "sb-screen-history__result";
    result.setAttribute("role", "status");
    result.hidden = true;

    const content = document.createElement("div");
    content.className = "sb-screen-history__wide-content";

    const empty = document.createElement("sb-empty-state") as EmptyState;
    empty.classList.add("sb-screen-history__empty");
    empty.hidden = true;

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-history__error");
    errorView.hidden = true;

    layout.append(filters, result, content, empty, errorView);
    this.#wideParts = {
      layout,
      filters,
      range,
      chip,
      chipLabel,
      templateMenu,
      sortChip,
      clear,
      selection,
      count,
      clearSelection,
      result,
      content,
      empty,
      errorView
    };
    return this.#wideParts;
  }

  /** Move the selected row (and keyboard focus when the arrows asked for it). */
  private selectWideRide(rideId: string, moveFocus: boolean): void {
    this.#selectedRideId = rideId;
    const rows = this.querySelectorAll<HTMLTableRowElement>(".sb-screen-history__wide-row");
    for (const row of rows) {
      const selected = row.getAttribute("data-ride-id") === rideId;
      row.setAttribute("data-selected", selected ? "true" : "false");
      if (selected && moveFocus) row.focus();
    }
  }

  /** A wide row that takes keyboard focus becomes the selected (highlighted) row. */
  private readonly onFocusIn = (event: Event): void => {
    const row = (event.target as Element).closest<HTMLTableRowElement>(
      ".sb-screen-history__wide-row"
    );
    if (row === null) return;
    const rideId = row.getAttribute("data-ride-id") as string;
    if (rideId !== this.#selectedRideId) this.selectWideRide(rideId, false);
  };

  /** Leaving the row clears the highlight, so no row looks selected at rest. */
  private readonly onFocusOut = (event: Event): void => {
    const row = (event.target as Element).closest<HTMLTableRowElement>(
      ".sb-screen-history__wide-row"
    );
    if (row === null) return;
    this.clearWideSelection();
  };

  private clearWideSelection(): void {
    if (this.#selectedRideId === null) return;
    this.#selectedRideId = null;
    for (const row of this.querySelectorAll<HTMLTableRowElement>(".sb-screen-history__wide-row")) {
      row.setAttribute("data-selected", "false");
    }
  }

  private openWideRide(rideId: string): void {
    // Every L12 row opens the ride on the summary screen as `Ride details`
    // (operator report 2026-12-19, v0.1.3: no separate detail route), like
    // the phone row below.
    this.selectWideRide(rideId, false);
    const ride = this.#dto?.rides.find((entry) => entry.rideId === rideId) ?? null;
    const mergedFrom = Array.isArray(ride?.mergedFrom) ? ride.mergedFrom : [];
    this.emit("sb-action", {
      name: HISTORY_ACTIONS.openRide,
      route: "summary",
      rideId,
      // A merged row names both sources on the opened ride (Q36 = b).
      ...(mergedFrom.length === 0 ? {} : { mergedFrom })
    });
  }

  private toggleSort(): void {
    this.#sort = this.#sort === SORT_NEWEST ? SORT_OLDEST : SORT_NEWEST;
    this.#menuOpen = false;
    this.reload();
    this.requestRender();
  }

  private buildWideTable(rides: readonly HistoryRideDto[]): HTMLTableElement {
    const table = document.createElement("table");
    table.className = "sb-screen-history__wide-table";
    table.setAttribute("aria-label", t("screens.history.wide.tableLabel"));

    const colgroup = document.createElement("colgroup");
    for (const column of WIDE_COLUMNS) {
      const col = document.createElement("col");
      col.className = `sb-screen-history__wide-col-${column.key}`;
      col.style.setProperty("width", `${(column.plan / WIDE_TABLE_PLAN_PX) * 100}%`);
      colgroup.append(col);
    }
    table.append(colgroup);

    const head = document.createElement("thead");
    // The 40 px accent header band is the shared `.sb-table-band`
    // (ui/src/lib/tableBand.css); this sheet adds only the table layout.
    head.className = "sb-table-band";
    const headRow = document.createElement("tr");
    for (const column of WIDE_COLUMNS) {
      const th = document.createElement("th");
      th.scope = "col";
      th.setAttribute("data-column", column.key);
      if (column.key === "checkbox") {
        // The header checkbox `Select all` (issue 419): checked when every
        // filtered ride is checked, indeterminate on a partial selection.
        th.append(this.createCheckInput("select-all", t("screens.history.selection.selectAll")));
      } else if (column.labelKey === null) {
        th.setAttribute("aria-hidden", "true");
      } else {
        th.textContent = t(column.labelKey);
      }
      headRow.append(th);
    }
    head.append(headRow);
    table.append(head);

    const body = document.createElement("tbody");
    for (const ride of rides) {
      const row = document.createElement("tr");
      row.className = "sb-screen-history__wide-row";
      row.setAttribute("tabindex", "0");
      row.setAttribute("data-ride-id", ride.rideId);
      row.setAttribute("data-sync", ride.syncState);
      // Focus (`data-selected`, the 1 px brand rim) and selection
      // (`data-checked`, color.bg.subtle) are two different states (issue 419).
      row.setAttribute("data-selected", "false");
      const checked = this.#checkedIds.has(ride.rideId);
      row.setAttribute("data-checked", checked ? "true" : "false");

      const checkCell = document.createElement("td");
      checkCell.className = "sb-screen-history__wide-cell sb-screen-history__wide-check";
      checkCell.setAttribute("data-column", "checkbox");
      const box = this.createCheckInput("row-check", t("screens.history.selection.selectRide"));
      box.checked = checked;
      checkCell.append(box);
      row.append(checkCell);

      row.append(this.createWideTextCell("date", formatHistoryWideDate(ride.startedAtEpochMs)));
      row.append(this.createWideWorkoutCell(ride));
      row.append(this.createWideTextCell("duration", formatDuration(ride.durationMs)));
      row.append(this.createWideTextCell("avgPower", formatWatts(ride.avgPowerW)));
      row.append(this.createWideTextCell("work", formatKj(ride.workKj)));

      const spacer = document.createElement("td");
      spacer.className = "sb-screen-history__wide-cell sb-screen-history__wide-spacer";
      spacer.setAttribute("data-column", "spacer");
      spacer.setAttribute("aria-hidden", "true");
      row.append(spacer);

      row.append(this.createWideSyncCell(ride));

      const chevron = document.createElement("td");
      chevron.className = "sb-screen-history__wide-cell sb-screen-history__wide-chevron";
      chevron.setAttribute("data-column", "chevron");
      chevron.setAttribute("aria-hidden", "true");
      chevron.textContent = t("screens.history.chevron");
      row.append(chevron);

      body.append(row);
    }
    table.append(body);
    return table;
  }

  private createWideTextCell(
    column: "date" | "duration" | "avgPower" | "work",
    text: string
  ): HTMLTableCellElement {
    const cell = document.createElement("td");
    cell.className = "sb-screen-history__wide-cell";
    cell.setAttribute("data-column", column);
    cell.textContent = text;
    return cell;
  }

  private createWideWorkoutCell(ride: HistoryRideDto): HTMLTableCellElement {
    const cell = document.createElement("td");
    cell.className = "sb-screen-history__wide-cell";
    cell.setAttribute("data-column", "workout");

    const name = document.createElement("span");
    name.className = "sb-screen-history__wide-workout";
    name.textContent = ride.workoutName ?? t("screens.history.noWorkout");
    cell.append(name);

    const marker = formatHistoryMergedMarker(ride);
    if (marker !== "") {
      const merged = document.createElement("span");
      merged.className = "sb-screen-history__merged";
      merged.textContent = marker;
      cell.append(merged);
    }
    return cell;
  }

  private createWideSyncCell(ride: HistoryRideDto): HTMLTableCellElement {
    const cell = document.createElement("td");
    cell.className = "sb-screen-history__wide-cell";
    cell.setAttribute("data-column", "sync");

    const wrap = document.createElement("span");
    wrap.className = "sb-screen-history__wide-sync";

    const dot = document.createElement("span");
    dot.className = "sb-screen-history__wide-sync-dot";
    dot.setAttribute("aria-hidden", "true");

    const word = document.createElement("span");
    word.className = "sb-screen-history__wide-sync-word";
    word.textContent = historySyncWord(ride.syncState);

    wrap.append(dot, word);
    cell.append(wrap);
    return cell;
  }

  private renderBody(parts: HistoryParts, dto: HistoryDto): void {
    // The range control is the contract SegmentedControl with the two drawn
    // labels: ERG stays the first (active) segment and carries `30 days`.
    parts.range.mode = this.#range === RANGE_30D ? "erg" : "sim";

    parts.chipLabel.textContent = this.chipLabel();
    parts.chip.setAttribute("aria-expanded", this.#menuOpen ? "true" : "false");
    this.renderTemplateMenuInto(parts.templateMenu);
    this.renderResultInto(parts.result);

    if (dto.rides.length === 0) {
      parts.list.hidden = true;
      parts.list.replaceChildren();
      parts.empty.hidden = false;
      this.renderEmptyInto(parts.empty);
      return;
    }

    parts.empty.hidden = true;
    parts.list.hidden = false;
    parts.list.replaceChildren(...this.buildList(dto.rides));
  }

  private renderEmptyInto(empty: EmptyState): void {
    // `No rides yet` is the unfiltered read with nothing in it (`All`, every
    // template); every other empty answer is a filter hiding the rides.
    if (this.#range === RANGE_ALL && this.#workoutId === null) {
      empty.applyProps({
        title: t("screens.history.empty.noRides.title"),
        body: t("screens.history.empty.noRides.body"),
        actionLabel: ""
      });
      return;
    }
    empty.applyProps({
      title: t("screens.history.empty.noMatch.title"),
      body: t("screens.history.empty.noMatch.body"),
      actionLabel: t("screens.history.clearFilters"),
      actionName: HISTORY_ACTIONS.clear
    });
  }

  private renderTemplateMenuInto(menu: HTMLDivElement): void {
    menu.hidden = !this.#menuOpen;
    if (!this.#menuOpen) {
      menu.replaceChildren();
      return;
    }
    const all = this.createTemplateOption(null, t("screens.history.filters.allTemplates"));
    const options = this.#workouts.map((workout) =>
      this.createTemplateOption(workout.workoutId, workout.workoutName)
    );
    menu.replaceChildren(all, ...options);
  }

  private createTemplateOption(workoutId: string | null, label: string): HTMLButtonElement {
    const option = document.createElement("button");
    option.type = "button";
    option.className = "sb-screen-history__template-option";
    option.setAttribute("role", "option");
    option.setAttribute("data-workout-id", workoutId ?? "");
    option.setAttribute("aria-selected", workoutId === this.#workoutId ? "true" : "false");
    option.textContent = label;
    return option;
  }

  private buildList(rides: readonly HistoryRideDto[]): HTMLElement[] {
    const nodes: HTMLElement[] = [];
    let bucket = "";

    rides.forEach((ride, index) => {
      const next = monthBucket(ride.startedAtEpochMs);
      if (next !== bucket) {
        bucket = next;
        nodes.push(this.createMonthLine(ride.startedAtEpochMs, index === 0));
      } else if (index > 0) {
        nodes.push(this.createDivider());
      }
      nodes.push(this.createRow(ride));
    });

    return nodes;
  }

  private createMonthLine(epochMs: number, first: boolean): HTMLDivElement {
    const line = document.createElement("div");
    line.className = "sb-screen-history__month-line";

    const month = document.createElement("h2");
    month.className = "sb-screen-history__month";
    month.textContent = formatHistoryMonth(epochMs);
    line.append(month);

    if (first) {
      const clear = document.createElement("button");
      clear.type = "button";
      clear.className = "sb-screen-history__clear";
      clear.setAttribute("data-role", "clear");
      clear.textContent = t("screens.history.clearFilters");
      clear.hidden = !this.narrowed;
      line.append(clear);
    }
    return line;
  }

  private createDivider(): HTMLDivElement {
    const divider = document.createElement("div");
    divider.className = "sb-screen-history__divider";
    divider.setAttribute("aria-hidden", "true");
    return divider;
  }

  private createRow(ride: HistoryRideDto): HTMLElement {
    // The leading checkbox sits beside the row button (a button cannot hold
    // an input): the 44 × 44 hit in the 358 px row leaves the 314 px text
    // column the review measured (issue 419).
    const item = document.createElement("div");
    item.className = "sb-screen-history__item";
    item.setAttribute("data-ride-id", ride.rideId);

    const box = this.createCheckInput("row-check", t("screens.history.selection.selectRide"));
    box.checked = this.#checkedIds.has(ride.rideId);

    const row = document.createElement("button");
    row.type = "button";
    row.className = "sb-screen-history__row";
    row.setAttribute("data-ride-id", ride.rideId);
    row.setAttribute("data-sync", ride.syncState);
    row.setAttribute("data-checked", this.#checkedIds.has(ride.rideId) ? "true" : "false");

    const when = document.createElement("span");
    when.className = "sb-screen-history__when";
    when.textContent = formatHistoryWhen(ride.startedAtEpochMs);

    const duration = document.createElement("span");
    duration.className = "sb-screen-history__duration";
    duration.textContent = formatHistoryDuration(ride);

    const workout = document.createElement("span");
    workout.className = "sb-screen-history__workout";
    workout.textContent = ride.workoutName ?? t("screens.history.noWorkout");

    const sync = document.createElement("span");
    sync.className = "sb-screen-history__sync";
    const dot = document.createElement("span");
    dot.className = "sb-screen-history__sync-dot";
    dot.setAttribute("aria-hidden", "true");
    const word = document.createElement("span");
    word.className = "sb-screen-history__sync-word";
    word.textContent = historySyncWord(ride.syncState);
    sync.append(dot, word);

    const chevron = document.createElement("span");
    chevron.className = "sb-screen-history__chevron";
    chevron.setAttribute("aria-hidden", "true");
    chevron.textContent = t("screens.history.chevron");

    row.append(when, duration, workout, sync, chevron);
    item.append(box, row);
    return item;
  }

  /** One native checkbox input drawn by the stylesheet (20 px box, 44 px hit). */
  private createCheckInput(role: "row-check" | "select-all", label: string): HTMLInputElement {
    const input = document.createElement("input");
    input.type = "checkbox";
    input.className =
      role === "select-all"
        ? "sb-screen-history__check-input sb-screen-history__head-check"
        : "sb-screen-history__check-input";
    input.setAttribute("data-role", role);
    input.setAttribute("aria-label", label);
    return input;
  }

  private renderSheet(parts: HistoryParts): void {
    const rideId = this.#sheetRideId;
    const ride =
      rideId === null ? null : (this.#dto?.rides.find((entry) => entry.rideId === rideId) ?? null);
    if (ride === null) {
      this.#sheetRemoteDelete = false;
      parts.sheetLayer.remove();
      return;
    }
    parts.sheetLine.textContent = formatHistorySheetLine(ride);
    // Q48 = c (issue 417): the sheet's ride decides whether the delete
    // confirmation asks `Also delete in Intervals.icu` — read here, carried
    // over when requestDelete opens the dialog and closes the sheet.
    this.#sheetRemoteDelete = historyRemoteDeleteAvailable(ride);
    if (parts.sheetLayer.parentElement !== this) this.append(parts.sheetLayer);
  }

  private renderDeleteDialog(parts: HistoryParts): void {
    const batch = this.#batchDeleteIds;
    const single = this.#deleteRideId;
    if (batch === null && single === null) {
      parts.deleteShell.remove();
      return;
    }
    const ids = batch ?? [single as string];
    const many = ids.length > 1;
    // The single confirmation keeps the #417 wording; a multi-selection speaks
    // the plural (`Delete 3 rides?` / `Delete 3`, issue 419).
    parts.deleteDialog.applyProps({
      title: many
        ? `${t("screens.history.batch.delete")} ${ids.length} ${this.rideWord(ids.length)}?`
        : t("screens.history.delete.title"),
      body: many
        ? `${t("screens.history.batch.deletes")} ${ids.length} ${this.rideWord(ids.length)} ${t(
            "screens.history.batch.andSamples"
          )}`
        : t("screens.history.delete.body"),
      primaryLabel: many
        ? `${t("screens.history.batch.delete")} ${ids.length}`
        : t("screens.history.delete.primary"),
      primaryName: HISTORY_ACTIONS.deleteConfirm,
      secondaryLabel: t("screens.history.delete.secondary"),
      secondaryName: HISTORY_ACTIONS.deleteCancel
    });
    // The opt-in row exists only while the ride (or at least one ride of the
    // selection) is synced at Intervals.icu with a remote id (Q48 = c, DATA-09,
    // DATA-09 batch + `HistoryRideDto.remoteTargets` issue 419): attached to
    // the dialog's question slot, never merely hidden.
    const slot = parts.deleteDialog.bodySlot;
    const rides = (this.#dto as HistoryDto).rides;
    const syncedAt =
      batch === null
        ? this.#deleteRemoteAvailable
          ? 1
          : 0
        : rides.filter(
            (ride) => ids.includes(ride.rideId) && ride.remoteTargets.includes("intervals")
          ).length;
    const optionLabel =
      batch !== null && ids.length > 1
        ? `${t("screens.history.delete.remoteOption")} (${syncedAt} ${t(
            "screens.history.batch.of"
          )} ${ids.length} ${t("screens.history.sync.synced")})`
        : t("screens.history.delete.remoteOption");
    if (syncedAt > 0) {
      parts.deleteRemoteLabel.textContent = optionLabel;
      if (parts.deleteRemoteOption.row.parentElement !== slot) {
        slot.replaceChildren(parts.deleteRemoteOption.row);
      }
      parts.deleteRemoteOption.input.checked = this.#deleteRemoteChecked;
    } else {
      parts.deleteRemoteOption.row.remove();
      this.#deleteRemoteChecked = false;
    }
    parts.deleteError.hidden = this.#deleteError === null;
    parts.deleteError.textContent = this.#deleteError ?? "";
    if (parts.deleteShell.parentElement !== this) this.append(parts.deleteShell);
  }

  private chipLabel(): string {
    if (this.#workoutId === null) return t("screens.history.filters.allTemplates");
    const chosen = this.#workouts.find((entry) => entry.workoutId === this.#workoutId);
    return chosen?.workoutName ?? this.#workoutId;
  }

  private ensureParts(): HistoryParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-history__header");
    header.applyProps({
      title: t("screens.history.title"),
      back: false,
      actionLabel: t("screens.history.settings"),
      actionName: SETTINGS_ACTION
    });

    const body = document.createElement("div");
    body.className = "sb-screen-history__body";

    const filters = document.createElement("div");
    filters.className = "sb-screen-history__filters";

    const range = document.createElement("sb-segmented-control") as SegmentedControl;
    range.classList.add("sb-screen-history__range");
    range.applyProps({
      mode: DEFAULT_RANGE === RANGE_30D ? "erg" : "sim",
      ergLabel: t("screens.history.filters.range30d"),
      simLabel: t("screens.history.filters.rangeAll"),
      action: HISTORY_ACTIONS.range,
      label: t("screens.history.filters.range")
    });

    const template = document.createElement("div");
    template.className = "sb-screen-history__template";

    const chip = document.createElement("button");
    chip.type = "button";
    chip.className = "sb-screen-history__chip";
    chip.setAttribute("aria-haspopup", "listbox");
    chip.setAttribute("aria-expanded", "false");
    chip.setAttribute("aria-label", t("screens.history.filters.template"));

    const chipLabel = document.createElement("span");
    chipLabel.className = "sb-screen-history__chip-label";
    chipLabel.textContent = t("screens.history.filters.allTemplates");

    const caret = document.createElement("span");
    caret.className = "sb-screen-history__chip-caret";
    caret.setAttribute("aria-hidden", "true");
    caret.textContent = t("screens.history.filters.caret");

    chip.append(chipLabel, caret);

    const templateMenu = document.createElement("div");
    templateMenu.className = "sb-screen-history__template-menu";
    templateMenu.setAttribute("role", "listbox");
    templateMenu.setAttribute("aria-label", t("screens.history.filters.template"));
    templateMenu.hidden = true;

    template.append(chip, templateMenu);
    filters.append(range, template);

    // The compact selection line (issue 419): `Select all` always while the
    // list has rows, then `N selected` + `Clear selection` only on a selection.
    const selection = document.createElement("div");
    selection.className = "sb-screen-history__selection";
    const selectAll = document.createElement("button");
    selectAll.type = "button";
    selectAll.className = "sb-screen-history__select-all";
    selectAll.setAttribute("data-role", "select-all");
    selectAll.textContent = t("screens.history.selection.selectAll");
    const count = document.createElement("span");
    count.className = "sb-screen-history__count";
    const clearSelection = document.createElement("button");
    clearSelection.type = "button";
    clearSelection.className = "sb-screen-history__clear-selection";
    clearSelection.setAttribute("data-role", "clear-selection");
    clearSelection.textContent = t("screens.history.selection.clear");
    selection.append(selectAll, count, clearSelection);
    selection.hidden = true;

    const result = document.createElement("p");
    result.className = "sb-screen-history__result";
    result.setAttribute("role", "status");
    result.hidden = true;

    const list = document.createElement("div");
    list.className = "sb-screen-history__list";

    const empty = document.createElement("sb-empty-state") as EmptyState;
    empty.classList.add("sb-screen-history__empty");
    empty.hidden = true;

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-history__error");
    errorView.hidden = true;

    body.append(filters, selection, result, list, empty);

    // The compact batch bar (issue 419): the contract BottomBarTwoAction with
    // `Delete N` (destructive secondary) and `Sync N` (primary), pinned by the
    // shared `.sb-compact-footer-bar`; it replaces the tab bar while a
    // selection is active.
    const batchBar = document.createElement("sb-bottom-bar-two-action") as BottomBarTwoAction;
    batchBar.classList.add("sb-screen-history__batch-bar", "sb-compact-footer-bar");
    batchBar.hidden = true;
    batchBar.applyProps({
      secondaryLabel: "",
      secondaryAction: HISTORY_ACTIONS.batchDelete,
      primaryLabel: "",
      primaryAction: HISTORY_ACTIONS.batchSync
    });

    const tabBar = document.createElement("sb-tab-bar") as SbTabBar;
    tabBar.active = "history";

    // The row action sheet (DSN-06 · Ride actions — phone): a bottom sheet
    // over the scrim, attached only while a row's context action asked for it.
    const sheetLayer = document.createElement("div");
    sheetLayer.className = "sb-screen-history__sheet-layer";

    const scrim = document.createElement("div");
    scrim.className = "sb-screen-history__scrim";

    const sheet = document.createElement("section");
    sheet.className = "sb-screen-history__sheet";
    sheet.setAttribute("role", "dialog");
    sheet.setAttribute("aria-modal", "true");
    sheet.setAttribute("aria-label", t("screens.history.sheet.title"));

    const grabber = document.createElement("div");
    grabber.className = "sb-screen-history__sheet-grabber";
    grabber.setAttribute("aria-hidden", "true");

    const head = document.createElement("div");
    head.className = "sb-screen-history__sheet-head";
    const sheetTitle = document.createElement("h2");
    sheetTitle.className = "sb-screen-history__sheet-title";
    sheetTitle.textContent = t("screens.history.sheet.title");

    const sheetClose = document.createElement("button");
    sheetClose.type = "button";
    sheetClose.className = "sb-screen-history__sheet-close";
    sheetClose.setAttribute("aria-label", t("screens.history.sheet.closeLabel"));
    sheetClose.textContent = t("screens.history.sheet.close");

    head.append(sheetTitle, sheetClose);

    const sheetLine = document.createElement("p");
    sheetLine.className = "sb-screen-history__sheet-line";

    const rule = document.createElement("div");
    rule.className = "sb-screen-history__sheet-rule";
    rule.setAttribute("aria-hidden", "true");

    const sheetDelete = document.createElement("button");
    sheetDelete.type = "button";
    sheetDelete.className = "sb-screen-history__sheet-row";
    const sheetDeleteLabel = document.createElement("span");
    sheetDeleteLabel.className = "sb-screen-history__sheet-row-label";
    sheetDeleteLabel.textContent = t("screens.history.sheet.delete");
    const sheetDeleteChevron = document.createElement("span");
    sheetDeleteChevron.className = "sb-screen-history__sheet-row-chevron";
    sheetDeleteChevron.setAttribute("aria-hidden", "true");
    sheetDeleteChevron.textContent = t("screens.history.sheet.chevron");
    sheetDelete.append(sheetDeleteLabel, sheetDeleteChevron);

    sheet.append(grabber, head, sheetLine, rule, sheetDelete);
    sheetLayer.append(scrim, sheet);

    // The explicit destructive confirmation (Q29 = a): the requirement's
    // DialogDanger inside the contract DialogShell (the shell is the scrim).
    const deleteShell = document.createElement("sb-dialog-shell") as DialogShell;
    deleteShell.classList.add("sb-screen-history__delete-shell");
    deleteShell.dismissName = HISTORY_ACTIONS.deleteCancel;

    const deleteDialog = document.createElement("sb-dialog-danger") as DialogDanger;
    deleteDialog.applyProps({
      title: t("screens.history.delete.title"),
      body: t("screens.history.delete.body"),
      primaryLabel: t("screens.history.delete.primary"),
      primaryName: HISTORY_ACTIONS.deleteConfirm,
      secondaryLabel: t("screens.history.delete.secondary"),
      secondaryName: HISTORY_ACTIONS.deleteCancel
    });

    const deleteError = document.createElement("p");
    deleteError.className = "sb-screen-history__delete-error";
    deleteError.setAttribute("role", "alert");
    deleteError.hidden = true;

    // The opt-in row `Also delete in Intervals.icu` (Q48 = c, DATA-09): built
    // once, attached to the dialog's question slot only while the ride's sync
    // word is `synced`.
    const deleteRemoteOption = createDeleteRemoteOption(
      t("screens.history.delete.remoteOption")
    );
    const deleteRemoteLabel = deleteRemoteOption.row.querySelector(
      ".sb-delete-remote-option__label"
    ) as HTMLSpanElement;
    deleteRemoteOption.input.addEventListener("change", () => {
      this.#deleteRemoteChecked = deleteRemoteOption.input.checked;
    });

    deleteShell.cardSlot.append(deleteDialog, deleteError);

    this.replaceChildren(header, body, errorView, batchBar, tabBar);
    this.#parts = {
      header,
      body,
      range,
      chip,
      chipLabel,
      templateMenu,
      selection,
      selectAll,
      count,
      clearSelection,
      result,
      list,
      empty,
      errorView,
      batchBar,
      tabBar,
      sheetLayer,
      sheetLine,
      deleteShell,
      deleteDialog,
      deleteError,
      deleteRemoteOption,
      deleteRemoteLabel
    };
    return this.#parts;
  }

  // ---- state transitions -------------------------------------------------

  private setRange(next: RangeWord): void {
    if (next === this.#range) return;
    this.#range = next;
    this.#menuOpen = false;
    this.reload();
    this.requestRender();
  }

  private setTemplate(workoutId: string | null): void {
    this.#menuOpen = false;
    if (workoutId === this.#workoutId) {
      this.requestRender();
      return;
    }
    this.#workoutId = workoutId;
    this.reload();
    this.requestRender();
  }

  /** Clear both controls to the widest view: all rides, every template. */
  private clearFilters(): void {
    this.#menuOpen = false;
    const changed = this.#range !== RANGE_ALL || this.#workoutId !== null;
    this.#range = RANGE_ALL;
    this.#workoutId = null;
    if (changed) this.reload();
    this.requestRender();
  }

  private openSheet(rideId: string | null): void {
    if (rideId === null || rideId === "") return;
    this.#menuOpen = false;
    this.#sheetRideId = rideId;
    this.requestRender();
  }

  private closeSheet(): void {
    if (this.#sheetRideId === null) return;
    this.#sheetRideId = null;
    this.requestRender();
  }

  private requestDelete(rideId: string | null): void {
    if (rideId === null || rideId === "") return;
    this.#sheetRideId = null;
    this.#batchDeleteIds = null;
    this.#deleteRideId = rideId;
    this.#deleteError = null;
    this.#deleteRemoteAvailable = this.#sheetRemoteDelete;
    this.#deleteRemoteChecked = false;
    this.requestRender();
  }

  private cancelDelete(): void {
    if (this.#deleteBusy) return;
    this.#deleteRideId = null;
    this.#batchDeleteIds = null;
    this.#deleteError = null;
    this.#deleteRemoteChecked = false;
    this.requestRender();
  }

  /** `delete_ride` or `delete_rides` — the open confirmation decides which. */
  private confirmDelete(): void {
    if (this.#batchDeleteIds !== null) {
      this.confirmBatchDelete(this.#batchDeleteIds);
      return;
    }
    const rideId = this.#deleteRideId;
    if (rideId === null || this.#deleteBusy) return;
    this.#deleteBusy = true;
    const remote = this.#deleteRemoteChecked ? [DELETE_REMOTE_DESTINATION] : undefined;
    deleteRide(rideId, true, remote).then(
      (result) => {
        this.#deleteBusy = false;
        if (!this.isConnected) return;
        this.#deleteRideId = null;
        this.#deleteError = null;
        this.#deleteRemoteChecked = false;
        this.dropRide(result.rideId);
        this.requestRender();
      },
      (error: unknown) => {
        this.#deleteBusy = false;
        if (!this.isConnected) return;
        this.#deleteError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  /**
   * `delete_rides { rideIds, confirmed: true, remote? }` (DATA-09 batch,
   * issue 419): every deleted ride leaves the list and the selection; a ride
   * the core answered in `failed` stays in the list and stays checked, and the
   * result line names the failure (`1 of 3 failed: <reason>`).
   */
  private confirmBatchDelete(ids: string[]): void {
    if (this.#deleteBusy) return;
    this.#deleteBusy = true;
    const remote = this.#deleteRemoteChecked ? [DELETE_REMOTE_DESTINATION] : undefined;
    deleteRides(ids, true, remote).then(
      (result) => {
        this.#deleteBusy = false;
        if (!this.isConnected) return;
        this.#batchDeleteIds = null;
        this.#deleteError = null;
        this.#deleteRemoteChecked = false;
        for (const entry of result.deleted) {
          this.#checkedIds.delete(entry.rideId);
          this.dropRide(entry.rideId);
        }
        const failed = result.failed;
        if (failed.length > 0) {
          const first = failed[0] as { message: string };
          this.#result = {
            text: `${failed.length} ${t("screens.history.batch.of")} ${ids.length} ${t(
              "screens.history.batch.failed"
            )}: ${first.message}`,
            tone: "danger"
          };
        } else {
          this.#result = null;
        }
        this.requestRender();
      },
      (error: unknown) => {
        this.#deleteBusy = false;
        if (!this.isConnected) return;
        this.#deleteError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  /** Open the batch delete confirmation for the current selection. */
  private openBatchDelete(): void {
    if (this.#deleteBusy) return;
    const ids = this.selectedIds();
    if (ids.length === 0) return;
    this.#sheetRideId = null;
    this.#deleteRideId = null;
    this.#batchDeleteIds = ids;
    this.#deleteError = null;
    this.#deleteRemoteChecked = false;
    this.requestRender();
  }

  private dropRide(rideId: string): void {
    const dto = this.#dto;
    if (dto === null) return;
    this.#dto = {
      ...dto,
      rides: dto.rides.filter((ride) => ride.rideId !== rideId),
      matchedCount: Math.max(0, dto.matchedCount - 1)
    };
  }

  // ---- multi-select model (issue 419) -------------------------------------

  /** The ride ids of the current read, in its sort order (the filtered set). */
  private visibleIds(): string[] {
    return (this.#dto?.rides ?? []).map((ride) => ride.rideId);
  }

  /** The checked ids in the order of the current read. */
  private selectedIds(): string[] {
    return this.visibleIds().filter((id) => this.#checkedIds.has(id));
  }

  /** Whether at least one of the selected rides can be queued or repaired. */
  private anySyncable(ids: readonly string[]): boolean {
    const rides = (this.#dto as HistoryDto).rides;
    return rides.some((ride) => ids.includes(ride.rideId) && SYNCABLE_STATES.includes(ride.syncState));
  }

  /**
   * The filter applies first: only ids of the current read stay checked and
   * the Shift anchor is dropped once its row is filtered out.
   */
  private pruneSelection(): void {
    const ids = new Set(this.visibleIds());
    for (const id of [...this.#checkedIds]) {
      if (!ids.has(id)) this.#checkedIds.delete(id);
    }
    if (this.#anchorId !== null && !ids.has(this.#anchorId)) this.#anchorId = null;
  }

  private clearSelection(): void {
    this.#checkedIds.clear();
    this.#anchorId = null;
    this.syncBatchChrome();
  }

  /** Toggle one row's checkbox; the row becomes the new Shift anchor. */
  private toggleChecked(rideId: string): void {
    if (this.#checkedIds.has(rideId)) this.#checkedIds.delete(rideId);
    else this.#checkedIds.add(rideId);
    this.#anchorId = rideId;
    this.syncBatchChrome();
  }

  /**
   * Shift-click / Shift+arrow: the range from the anchor to the clicked row in
   * the current sort order — replacing the selection unless Ctrl/Cmd adds to
   * it. The clicked row becomes the new anchor (review 2026-12-26).
   */
  private selectRange(toId: string, additive: boolean): void {
    const ids = this.visibleIds();
    const toIndex = Math.max(ids.indexOf(toId), 0);
    const anchorIndex = Math.max(ids.indexOf(this.#anchorId ?? toId), 0);
    const lo = Math.min(anchorIndex, toIndex);
    const hi = Math.max(anchorIndex, toIndex);
    if (!additive) this.#checkedIds.clear();
    for (const id of ids.slice(lo, hi + 1)) this.#checkedIds.add(id);
    this.#anchorId = toId;
    this.syncBatchChrome();
  }

  /**
   * Select-all over the filtered set only: a press of the header checkbox /
   * compact `Select all` toggles (all filtered rows checked clears them again,
   * a partial selection fills up to every filtered row); Ctrl/Cmd+A always
   * marks every filtered row. Rides a filter hides are never reached.
   */
  private selectAllVisible(toggle = true): void {
    const ids = this.visibleIds();
    if (ids.length === 0) return;
    const clear = toggle && ids.every((id) => this.#checkedIds.has(id));
    for (const id of ids) {
      if (clear) this.#checkedIds.delete(id);
      else this.#checkedIds.add(id);
    }
    this.#anchorId = clear ? null : (ids[0] as string);
    this.syncBatchChrome();
  }

  /** `ride` / `rides` for the count. */
  private rideWord(count: number): string {
    return t(count === 1 ? "screens.history.wide.rideOne" : "screens.history.wide.rideOther");
  }

  /** The drawn skip word of a `SyncRidesResultDto.skipped[].reason`. */
  private skipReasonWord(reason: string): string {
    if (reason === "alreadySynced") return t("screens.history.batch.alreadySynced");
    if (reason === "conflict") return t("screens.history.sync.conflict");
    if (reason === "merged") return t("screens.history.batch.merged");
    if (reason === "notFound") return t("screens.history.batch.notFound");
    return reason;
  }

  /**
   * The result line of a batch sync (review 2026-12-26): `Queued 3 rides` when
   * every ride was queued, `2 queued · 1 already synced` with skips grouped by
   * reason, and the core's stop word as a danger line when nothing was queued.
   */
  private syncResultLine(result: SyncRidesResultDto): BatchResult {
    if (result.stop !== null) {
      return {
        text: t(
          result.stop === "authRejected"
            ? "screens.history.batch.stopAuthRejected"
            : "screens.history.batch.stopSwitchOff"
        ),
        tone: "danger"
      };
    }
    const skipped = result.skipped;
    if (skipped.length === 0) {
      return {
        text: `${t("screens.history.batch.queued")} ${result.queued} ${this.rideWord(result.queued)}`,
        tone: "info"
      };
    }
    const parts: string[] = [`${result.queued} ${t("screens.history.batch.queuedLower")}`];
    const byReason = new Map<string, number>();
    for (const skip of skipped) {
      const word = this.skipReasonWord(skip.reason);
      byReason.set(word, (byReason.get(word) ?? 0) + 1);
    }
    for (const [word, count] of byReason) parts.push(`${count} ${word}`);
    return { text: parts.join(t("screens.history.batch.separator")), tone: "info" };
  }

  /**
   * `sync_rides { rideIds }` (SYNC-08 §6, issue 419): the selection is cleared,
   * the result line reports queued / skipped / stop and the history is
   * re-read (the rows show `pending`) with the result line kept.
   */
  private runBatchSync(): void {
    if (this.#deleteBusy) return;
    const ids = this.selectedIds();
    if (ids.length === 0 || !this.anySyncable(ids)) return;
    this.#deleteBusy = true;
    syncRides(ids).then(
      (result) => {
        this.#deleteBusy = false;
        if (!this.isConnected) return;
        this.#checkedIds.clear();
        this.#anchorId = null;
        this.#result = this.syncResultLine(result);
        this.reload(true);
        this.syncBatchChrome();
        this.renderResultInto(this.#parts?.result);
        this.renderResultInto(this.#wideParts?.result);
      },
      (error: unknown) => {
        this.#deleteBusy = false;
        if (!this.isConnected) return;
        this.#result = { text: toErrorDto(error).message, tone: "danger" };
        this.syncBatchChrome();
        this.renderResultInto(this.#parts?.result);
        this.renderResultInto(this.#wideParts?.result);
      }
    );
  }

  /** Write the result line into one `<p>` (compact or wide, if mounted). */
  private renderResultInto(element: HTMLParagraphElement | undefined): void {
    if (element === undefined) return;
    const result = this.#result;
    element.hidden = result === null;
    element.textContent = result?.text ?? "";
    element.setAttribute("data-tone", result?.tone ?? "info");
  }

  /**
   * Push the selection state into the DOM and the chrome: row
   * `data-checked` + checkbox, the header checkbox (checked / indeterminate),
   * the count lines, the compact batch bar / wide footer.
   */
  private syncBatchChrome(): void {
    this.pruneSelection();
    const visible = this.visibleIds();
    const selected = visible.filter((id) => this.#checkedIds.has(id));
    const count = selected.length;

    for (const row of this.querySelectorAll<HTMLTableRowElement>(".sb-screen-history__wide-row")) {
      const id = row.getAttribute("data-ride-id") as string;
      const checked = this.#checkedIds.has(id);
      row.setAttribute("data-checked", checked ? "true" : "false");
      const box = row.querySelector(".sb-screen-history__check-input") as HTMLInputElement;
      box.checked = checked;
    }
    const head = this.querySelector<HTMLInputElement>(".sb-screen-history__head-check");
    if (head !== null) {
      head.checked = visible.length > 0 && count === visible.length;
      head.indeterminate = count > 0 && count < visible.length;
    }
    for (const item of this.querySelectorAll<HTMLElement>(".sb-screen-history__item")) {
      const id = item.getAttribute("data-ride-id") as string;
      const checked = this.#checkedIds.has(id);
      const row = item.querySelector(".sb-screen-history__row") as HTMLElement;
      row.setAttribute("data-checked", checked ? "true" : "false");
      const box = item.querySelector(".sb-screen-history__check-input") as HTMLInputElement;
      box.checked = checked;
    }

    const countText = `${count} ${t("screens.history.selection.selected")}`;
    const parts = this.#parts;
    if (parts !== null) {
      parts.selection.hidden = visible.length === 0;
      parts.selectAll.hidden = visible.length === 0;
      parts.count.hidden = count === 0;
      parts.count.textContent = countText;
      parts.clearSelection.hidden = count === 0;
      parts.batchBar.hidden = count === 0;
      parts.tabBar.hidden = count > 0;
      if (count > 0) {
        parts.batchBar.applyProps({
          secondaryLabel: `${t("screens.history.batch.delete")} ${count}`,
          secondaryAction: HISTORY_ACTIONS.batchDelete,
          primaryLabel: `${t("screens.history.batch.sync")} ${count}`,
          primaryAction: HISTORY_ACTIONS.batchSync,
          primaryDisabled: !this.anySyncable(selected)
        });
      }
    }
    const wide = this.#wideParts;
    if (wide !== null) {
      wide.selection.hidden = count === 0;
      wide.count.textContent = countText;
      wide.clearSelection.hidden = count === 0;
    }
    this.reportFooter(selected);
  }

  /** Report the wide shell footer (issue 416): empty without a selection. */
  private reportFooter(selected: readonly string[]): void {
    const writer = this.setFooterAction;
    if (writer === null || !this.wideMode) return;
    if (selected.length === 0) {
      writer("", "", false, []);
      return;
    }
    const count = selected.length;
    writer(
      `${t("screens.history.batch.sync")} ${count}`,
      HISTORY_ACTIONS.batchSync,
      !this.anySyncable(selected),
      [
        {
          label: `${t("screens.history.batch.delete")} ${count}${t("screens.history.batch.ellipsis")}`,
          action: HISTORY_ACTIONS.batchDelete,
          variant: "danger",
          className: "sb-screen-history__batch-delete"
        }
      ]
    );
  }

  // ---- events ------------------------------------------------------------

  private readonly cancelLongPress = (): void => {
    if (this.#longPressTimer !== null) {
      clearTimeout(this.#longPressTimer);
      this.#longPressTimer = null;
    }
  };

  private rowOf(target: EventTarget | null): HTMLButtonElement | null {
    const node = target as Element | null;
    if (node === null || typeof node.closest !== "function") return null;
    return node.closest<HTMLButtonElement>(".sb-screen-history__row");
  }

  private readonly onClick = (event: Event): void => {
    const target = event.target as Element | null;
    if (target === null || typeof target.closest !== "function") return;

    if (this.#suppressClick) {
      // The click that follows the long press that opened the sheet.
      this.#suppressClick = false;
      return;
    }

    if (this.handleFilterClick(target)) return;
    if (this.handleCheckClick(target)) return;
    if (this.handleRowClick(target, event as MouseEvent)) return;
    this.handleSheetClick(target);
  };

  private handleFilterClick(target: Element): boolean {
    const chip = target.closest(".sb-screen-history__chip");
    if (chip !== null) {
      this.#menuOpen = !this.#menuOpen;
      this.requestRender();
      return true;
    }

    const option = target.closest<HTMLElement>(".sb-screen-history__template-option");
    if (option !== null) {
      const id = option.getAttribute("data-workout-id") ?? "";
      this.setTemplate(id === "" ? null : id);
      return true;
    }

    if (target.closest(".sb-screen-history__sort-chip") !== null) {
      this.toggleSort();
      return true;
    }

    if (target.closest(".sb-screen-history__clear") !== null) {
      this.clearFilters();
      return true;
    }

    if (target.closest(".sb-screen-history__select-all") !== null) {
      this.selectAllVisible();
      return true;
    }

    if (target.closest(".sb-screen-history__clear-selection") !== null) {
      this.clearSelection();
      return true;
    }
    return false;
  }

  /** A click on a header or row checkbox toggles the selection (issue 419). */
  private handleCheckClick(target: Element): boolean {
    const box = target.closest<HTMLInputElement>(".sb-screen-history__check-input");
    if (box === null) return false;
    if (box.classList.contains("sb-screen-history__head-check")) {
      this.selectAllVisible();
      return true;
    }
    const holder = box.closest(".sb-screen-history__wide-row, .sb-screen-history__item") as HTMLElement;
    this.toggleChecked(holder.getAttribute("data-ride-id") as string);
    return true;
  }

  private handleRowClick(target: Element, event: MouseEvent): boolean {
    const additive = event.ctrlKey || event.metaKey;
    const wideRow = target.closest(".sb-screen-history__wide-row");
    if (wideRow !== null) {
      const rideId = wideRow.getAttribute("data-ride-id") as string;
      // Shift = range from the anchor (replaces), Ctrl/Cmd = additive range;
      // Ctrl/Cmd on a row toggles it without opening; plain click opens.
      if (event.shiftKey) {
        this.selectRange(rideId, additive);
        return true;
      }
      if (additive) {
        this.toggleChecked(rideId);
        return true;
      }
      this.openWideRide(rideId);
      return true;
    }

    const row = this.rowOf(target);
    if (row === null) return false;
    const rideId = row.getAttribute("data-ride-id") as string;
    if (event.shiftKey) {
      this.selectRange(rideId, additive);
      return true;
    }
    if (additive) {
      this.toggleChecked(rideId);
      return true;
    }
    const ride = this.#dto?.rides.find((entry) => entry.rideId === rideId) ?? null;
    const mergedFrom = Array.isArray(ride?.mergedFrom) ? ride.mergedFrom : [];
    // A row opens the ride on the summary screen as `Ride details`
    // (UI-27/UI-28 — the same screen the laptop row opens).
    this.emit("sb-action", {
      name: HISTORY_ACTIONS.openRide,
      route: "summary",
      rideId,
      ...(mergedFrom.length === 0 ? {} : { mergedFrom })
    });
    return true;
  }

  private handleSheetClick(target: Element): void {
    if (target.closest(".sb-screen-history__sheet-close") !== null) {
      this.closeSheet();
      return;
    }

    if (target.closest(".sb-screen-history__scrim") !== null) {
      this.closeSheet();
      return;
    }

    const sheetRow = target.closest(".sb-screen-history__sheet-row");
    if (sheetRow !== null) {
      this.requestDelete(this.#sheetRideId);
    }
  }

  private readonly onContextMenu = (event: Event): void => {
    const row = this.rowOf(event.target);
    if (row === null) return;
    event.preventDefault();
    this.cancelLongPress();
    this.#suppressClick = false;
    this.openSheet(row.getAttribute("data-ride-id"));
  };

  private readonly onPointerDown = (event: Event): void => {
    const row = this.rowOf(event.target);
    if (row === null) return;
    this.cancelLongPress();
    const rideId = row.getAttribute("data-ride-id");
    this.#longPressTimer = setTimeout(() => {
      this.#longPressTimer = null;
      this.#suppressClick = true;
      this.openSheet(rideId);
    }, LONG_PRESS_MS);
  };

  /** `↑` / `↓` + Enter over the L12 table (UI-26): move the selected row, open it. */
  private handleWideNavigation(event: KeyboardEvent): boolean {
    const key = event.key;
    if (key !== "ArrowDown" && key !== "ArrowUp" && key !== "Enter") return false;
    if (this.querySelector(".sb-screen-history__wide-table") === null) return false;

    const target = event.target as Element | null;
    if (
      target !== null &&
      target !== (this as unknown as Element) &&
      typeof target.closest === "function" &&
      target.closest(".sb-screen-history__wide-filters") !== null
    ) {
      return false;
    }

    const rides = this.#dto?.rides ?? [];
    const ids = rides.map((ride) => ride.rideId);
    if (ids.length === 0) return false;
    // The focused row is the selection (focusin); ↑ / ↓ carry focus with it.
    const currentId = this.#selectedRideId;

    if (key === "Enter") {
      if (currentId === null) return false;
      event.preventDefault();
      this.openWideRide(currentId);
      return true;
    }

    // An arrow press with no focused row starts at the first row.
    if (currentId === null) {
      event.preventDefault();
      const first = ids[0] as string;
      this.selectWideRide(first, true);
      if (event.shiftKey) {
        this.#checkedIds.add(first);
        this.#anchorId = this.#anchorId ?? first;
        this.syncBatchChrome();
      }
      return true;
    }

    const currentIndex = ids.indexOf(currentId);
    const nextIndex =
      key === "ArrowDown"
        ? Math.min(currentIndex + 1, ids.length - 1)
        : Math.max(currentIndex - 1, 0);
    const nextId = ids[nextIndex];
    if (nextId === undefined) return false;
    event.preventDefault();
    this.selectWideRide(nextId, true);
    // Shift + ↑ / ↓ extends the selection and moves the focus with it (issue
    // 419); the range starts at the anchor (or the row the focus left).
    if (event.shiftKey) {
      this.#anchorId = this.#anchorId ?? currentId;
      this.#checkedIds.add(currentId);
      this.#checkedIds.add(nextId);
      this.syncBatchChrome();
    }
    return true;
  }

  /** Ctrl/Cmd+A selects every filtered row while the focus is inside the screen. */
  private handleSelectAllKey(event: KeyboardEvent): boolean {
    if (event.key.toLowerCase() !== "a" || !(event.ctrlKey || event.metaKey)) return false;
    if (
      this.#menuOpen ||
      this.#sheetRideId !== null ||
      this.#deleteRideId !== null ||
      this.#batchDeleteIds !== null
    ) {
      return false;
    }
    if (this.#error !== null || this.#dto === null) return false;
    event.preventDefault();
    this.selectAllVisible(false);
    return true;
  }

  /** Space on a focused row toggles its selection (Enter still opens it). */
  private handleRowSpace(event: KeyboardEvent): boolean {
    if (event.key !== " ") return false;
    const target = event.target as Element;
    if (target.closest(".sb-screen-history__wide-filters") !== null) return false;
    // A native checkbox toggles itself; its click lands in handleCheckClick.
    if (target.closest(".sb-screen-history__check-input") !== null) return false;
    const row = target.closest(".sb-screen-history__wide-row, .sb-screen-history__row");
    if (row === null) return false;
    if (
      this.#menuOpen ||
      this.#sheetRideId !== null ||
      this.#deleteRideId !== null ||
      this.#batchDeleteIds !== null
    ) {
      return false;
    }
    event.preventDefault();
    this.toggleChecked(row.getAttribute("data-ride-id") as string);
    return true;
  }

  private readonly onKeyDown = (event: KeyboardEvent): void => {
    if (this.wideMode && this.handleWideNavigation(event)) return;
    if (this.handleSelectAllKey(event)) return;
    if (this.handleRowSpace(event)) return;
    if (event.key !== "Escape") return;
    // Escape clears the selection first, then the menu / sheet / dialog.
    if (this.#checkedIds.size > 0) {
      this.clearSelection();
      return;
    }
    if (this.#menuOpen) {
      this.#menuOpen = false;
      this.requestRender();
      return;
    }
    if (this.#sheetRideId !== null) {
      this.closeSheet();
      return;
    }
    if (this.#deleteRideId !== null || this.#batchDeleteIds !== null) this.cancelDelete();
  };

  private readonly onAction = (event: Event): void => {
    // Our own re-emits carry a `route` and bubble back to the host; ignore
    // them so the screen never answers itself. A forwarded chrome action (the
    // wide shell footer, issue 416) targets this screen with no route.
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    if (event.target === this && "route" in detail) return;
    const name = (detail as { name?: unknown }).name;

    switch (name) {
      case HISTORY_ACTIONS.range: {
        // SegmentedControl: erg is the first (active) segment, sim the second.
        const mode = (detail as { mode?: unknown }).mode;
        this.setRange(mode === "erg" ? RANGE_30D : RANGE_ALL);
        break;
      }
      case HISTORY_ACTIONS.clear:
        this.clearFilters();
        break;
      case HISTORY_ACTIONS.retry:
        this.#error = null;
        this.requestRender();
        this.reload();
        break;
      case HISTORY_ACTIONS.deleteConfirm:
        this.confirmDelete();
        break;
      case HISTORY_ACTIONS.deleteCancel:
        this.cancelDelete();
        break;
      case HISTORY_ACTIONS.batchDelete:
        this.openBatchDelete();
        break;
      case HISTORY_ACTIONS.batchSync:
        this.runBatchSync();
        break;
      case SETTINGS_ACTION:
        this.emit("sb-action", { name: SETTINGS_ACTION, route: "settings" });
        break;
      default:
        // `back` (the hidden header control), the tab bar's `nav` items and
        // the dialog buttons' own actions travel on to the shell untouched.
        break;
    }
  };
}

if (!customElements.get("sb-screen-history")) {
  customElements.define("sb-screen-history", ScreenHistory);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenHistory | null = null;

/** Render the phone or the laptop L12 History block and read it. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const wide = ctx.wide === true;
  const screen = document.createElement("sb-screen-history") as ScreenHistory;
  screen.className = "sb-screen sb-screen-history";
  screen.setAttribute("data-route", ctx.route);
  screen.setAttribute("data-layout", wide ? "wide" : "compact");
  screen.setHeader = wide ? (ctx.setHeader ?? null) : null;
  screen.setFooterAction = wide ? (ctx.setFooterAction ?? null) : null;
  active = screen;
  root.replaceChildren(screen);
  screen.reload();
}

/** Accept a HistoryDto the shell or a test delivers (the read is the screen's own). */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as HistoryDto;
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active !== null) {
    active.destroy();
    active.setFooterAction?.("", "", false, []);
    active.setFooterAction = null;
    active.remove();
    active = null;
  }
}
