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
//   - the row tap opens the ride: `sb-action { name: "openRide", route:
//     "detail", rideId }` (the shell routes `detail`, the history detail
//     route; UI-27 fills L11 and UI-28 the past-ride summary);
//   - the row action sheet (`DSN-06 · Ride actions — phone`, `cmp / sheet`:
//     `This ride`, the ride's identity line, `Delete…` as its one row) and,
//     behind it, the explicit destructive `DialogDanger` confirmation whose
//     body is the 2026-12-12 requirement wording `export in the ride detail
//     first` (Q29 = a) — confirming calls `delete_ride { rideId, confirmed:
//     true }` and drops the row the tombstone answers;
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
// Wide (≥ 1200 px) is L12 History — UI-26 fills it; this card keeps the empty
// wide body the UI-24 placeholder drew so the route keeps booting inside the
// LaptopShell.

import "./History.css";
import { DialogDanger } from "../components/DialogDanger";
import { DialogShell } from "../components/DialogShell";
import { EmptyState } from "../components/EmptyState";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SegmentedControl } from "../components/SegmentedControl";
import { t, type StringKey } from "../copy/strings";
import {
  deleteRide,
  rideHistory,
  toErrorDto,
  type ErrorDto,
  type HistoryDto,
  type HistoryQueryDto,
  type HistoryRideDto,
  type HistoryWorkoutDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { formatDuration, formatKj } from "../lib/format";
import { SbTabBar } from "../lib/tabBar";
import type { ScreenContext } from "./screen";

/** The sb-action names the history screen handles (and the shell may observe). */
export const HISTORY_ACTIONS = {
  /** SegmentedControl change (detail carries `mode`: erg = 30 days, sim = all). */
  range: "range",
  clear: "clearFilters",
  openRide: "openRide",
  retry: "retry",
  deleteConfirm: "deleteConfirm",
  deleteCancel: "deleteCancel"
} as const;

const SETTINGS_ACTION = "settings";
const RANGE_30D = "30d";
const RANGE_ALL = "all";
const SORT_NEWEST = "newest";
/** The segment the range control starts on (the drawn 13 History state). */
const DEFAULT_RANGE = RANGE_30D;
/** How long a press on a row is held before the action sheet opens. */
const LONG_PRESS_MS = 500;

type RangeWord = typeof RANGE_30D | typeof RANGE_ALL;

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
  synced: "screens.history.sync.synced",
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
  list: HTMLDivElement;
  empty: EmptyState;
  errorView: EmptyState;
  tabBar: SbTabBar;
  sheetLayer: HTMLDivElement;
  sheetLine: HTMLParagraphElement;
  deleteShell: DialogShell;
  deleteDialog: DialogDanger;
  deleteError: HTMLParagraphElement;
}

export class ScreenHistory extends SbElement {
  #dto: HistoryDto | null = null;
  #error: ErrorDto | null = null;
  #parts: HistoryParts | null = null;

  // Filter state: kept in the screen across responses (Q33 = a).
  #range: RangeWord = DEFAULT_RANGE;
  #workoutId: string | null = null;
  #workouts: HistoryWorkoutDto[] = [];
  #menuOpen = false;

  // Row action sheet and the destructive confirmation.
  #sheetRideId: string | null = null;
  #deleteRideId: string | null = null;
  #deleteError: string | null = null;
  #deleteBusy = false;

  #loadToken = 0;
  #longPressTimer: ReturnType<typeof setTimeout> | null = null;
  #suppressClick = false;

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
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

  /** Re-read the history with the filter state in force. */
  reload(): void {
    const token = ++this.#loadToken;
    const query: HistoryQueryDto = {
      range: this.#range,
      workoutId: this.#workoutId,
      sort: SORT_NEWEST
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
    if (this.getAttribute("data-layout") === "wide") {
      // Wide (≥ 1200 px) is L12 History — UI-26 fills it; until then the route
      // keeps the empty body the UI-24 placeholder drew.
      this.renderWidePlaceholder();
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
      return;
    }

    parts.errorView.hidden = true;
    const dto = this.#dto;
    if (dto === null) {
      parts.body.hidden = true;
      return;
    }
    parts.body.hidden = false;
    this.renderBody(parts, dto);
  }

  private renderWidePlaceholder(): void {
    if (this.querySelector(".sb-screen-history__wide-placeholder") !== null) return;
    const body = document.createElement("div");
    body.className = "sb-screen-history__wide-placeholder";
    this.replaceChildren(body);
  }

  private renderBody(parts: HistoryParts, dto: HistoryDto): void {
    // The range control is the contract SegmentedControl with the two drawn
    // labels: ERG stays the first (active) segment and carries `30 days`.
    parts.range.mode = this.#range === RANGE_30D ? "erg" : "sim";

    parts.chipLabel.textContent = this.chipLabel();
    parts.chip.setAttribute("aria-expanded", this.#menuOpen ? "true" : "false");
    this.renderTemplateMenu(parts);

    if (dto.rides.length === 0) {
      parts.list.hidden = true;
      parts.list.replaceChildren();
      parts.empty.hidden = false;
      this.renderEmpty(parts);
      return;
    }

    parts.empty.hidden = true;
    parts.list.hidden = false;
    parts.list.replaceChildren(...this.buildList(dto.rides));
  }

  private renderEmpty(parts: HistoryParts): void {
    // `No rides yet` is the unfiltered read with nothing in it (`All`, every
    // template); every other empty answer is a filter hiding the rides.
    if (this.#range === RANGE_ALL && this.#workoutId === null) {
      parts.empty.applyProps({
        title: t("screens.history.empty.noRides.title"),
        body: t("screens.history.empty.noRides.body"),
        actionLabel: ""
      });
      return;
    }
    parts.empty.applyProps({
      title: t("screens.history.empty.noMatch.title"),
      body: t("screens.history.empty.noMatch.body"),
      actionLabel: t("screens.history.clearFilters"),
      actionName: HISTORY_ACTIONS.clear
    });
  }

  private renderTemplateMenu(parts: HistoryParts): void {
    parts.templateMenu.hidden = !this.#menuOpen;
    if (!this.#menuOpen) {
      parts.templateMenu.replaceChildren();
      return;
    }
    const all = this.createTemplateOption(null, t("screens.history.filters.allTemplates"));
    const options = this.#workouts.map((workout) =>
      this.createTemplateOption(workout.workoutId, workout.workoutName)
    );
    parts.templateMenu.replaceChildren(all, ...options);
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

  private createRow(ride: HistoryRideDto): HTMLButtonElement {
    const row = document.createElement("button");
    row.type = "button";
    row.className = "sb-screen-history__row";
    row.setAttribute("data-ride-id", ride.rideId);
    row.setAttribute("data-sync", ride.syncState);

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
    return row;
  }

  private renderSheet(parts: HistoryParts): void {
    const rideId = this.#sheetRideId;
    const ride =
      rideId === null ? null : (this.#dto?.rides.find((entry) => entry.rideId === rideId) ?? null);
    if (ride === null) {
      parts.sheetLayer.remove();
      return;
    }
    parts.sheetLine.textContent = formatHistorySheetLine(ride);
    if (parts.sheetLayer.parentElement !== this) this.append(parts.sheetLayer);
  }

  private renderDeleteDialog(parts: HistoryParts): void {
    if (this.#deleteRideId === null) {
      parts.deleteShell.remove();
      return;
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

    const list = document.createElement("div");
    list.className = "sb-screen-history__list";

    const empty = document.createElement("sb-empty-state") as EmptyState;
    empty.classList.add("sb-screen-history__empty");
    empty.hidden = true;

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-history__error");
    errorView.hidden = true;

    body.append(filters, list, empty, errorView);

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

    deleteShell.cardSlot.append(deleteDialog, deleteError);

    this.replaceChildren(header, body, errorView, tabBar);
    this.#parts = {
      header,
      body,
      range,
      chip,
      chipLabel,
      templateMenu,
      list,
      empty,
      errorView,
      tabBar,
      sheetLayer,
      sheetLine,
      deleteShell,
      deleteDialog,
      deleteError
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
    this.#deleteRideId = rideId;
    this.#deleteError = null;
    this.requestRender();
  }

  private cancelDelete(): void {
    if (this.#deleteBusy || this.#deleteRideId === null) return;
    this.#deleteRideId = null;
    this.#deleteError = null;
    this.requestRender();
  }

  private confirmDelete(): void {
    const rideId = this.#deleteRideId;
    if (rideId === null || this.#deleteBusy) return;
    this.#deleteBusy = true;
    deleteRide(rideId, true).then(
      (result) => {
        this.#deleteBusy = false;
        if (!this.isConnected) return;
        this.#deleteRideId = null;
        this.#deleteError = null;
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

  private dropRide(rideId: string): void {
    const dto = this.#dto;
    if (dto === null) return;
    this.#dto = {
      ...dto,
      rides: dto.rides.filter((ride) => ride.rideId !== rideId),
      matchedCount: Math.max(0, dto.matchedCount - 1)
    };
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

    const chip = target.closest(".sb-screen-history__chip");
    if (chip !== null) {
      this.#menuOpen = !this.#menuOpen;
      this.requestRender();
      return;
    }

    const option = target.closest<HTMLElement>(".sb-screen-history__template-option");
    if (option !== null) {
      const id = option.getAttribute("data-workout-id") ?? "";
      this.setTemplate(id === "" ? null : id);
      return;
    }

    if (target.closest(".sb-screen-history__clear") !== null) {
      this.clearFilters();
      return;
    }

    const row = this.rowOf(target);
    if (row !== null) {
      this.emit("sb-action", {
        name: HISTORY_ACTIONS.openRide,
        route: "detail",
        rideId: row.getAttribute("data-ride-id")
      });
      return;
    }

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
  };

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

  private readonly onKeyDown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    if (this.#menuOpen) {
      this.#menuOpen = false;
      this.requestRender();
      return;
    }
    if (this.#sheetRideId !== null) {
      this.closeSheet();
      return;
    }
    if (this.#deleteRideId !== null) this.cancelDelete();
  };

  private readonly onAction = (event: Event): void => {
    // Our own re-emits bubble back to the host; ignore them so the screen
    // never answers itself.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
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
let activeWide: HTMLElement | null = null;

/** Render the wide (laptop) placeholder body — L12 History is UI-26. */
function mountWide(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-history");
  screen.className = "sb-screen sb-screen-history";
  screen.setAttribute("data-route", ctx.route);
  screen.setAttribute("data-layout", "wide");
  root.replaceChildren(screen);
  activeWide = screen;
}

/** Render the phone history list into the shell's screen host and read it. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  if (ctx.wide === true) {
    mountWide(root, ctx);
    return;
  }
  const screen = document.createElement("sb-screen-history") as ScreenHistory;
  screen.className = "sb-screen sb-screen-history";
  screen.setAttribute("data-route", ctx.route);
  screen.setAttribute("data-layout", "compact");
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
    active.remove();
    active = null;
  }
  if (activeWide !== null) {
    activeWide.remove();
    activeWide = null;
  }
}
