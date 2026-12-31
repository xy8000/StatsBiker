// <sb-screen-choose-workout> — 02 Choose workout (plan §3 order 13, UI-09;
// PLT-15 tap 2 "Choose", WKT-03/04/05/06/07/08/09/10, WKT-13, WKT-24, WKT-27).
//
// What the screen renders from the library read (`workout_library`):
//   - the contract ScreenHeaderPhone ("Choose workout" + back — the shell's
//     route table follows `back` to `home`);
//   - `YOUR WORKOUTS` first (the athlete's own templates, WKT-27) with a
//     one-line empty state when there are none;
//   - the four slot groups 30 / 60 / 90 / 120 minutes in that order; an empty
//     slot keeps its heading and a one-line "Nothing for this slot" (a missing
//     group reads as a bug, WKT-27);
//   - one row per workout: a contract ListTile (name, meta line with the real
//     duration, block count and repeat count, the `Preselected` word on the
//     DTO's `preselectedId` — the word only, no highlight, operator decision
//     2026-12-20; only the opened row is marked) over the generated thumbnail
//     profile of UI-08 (`<sb-workout-profile mode="thumbnail">`, WKT-03/05 —
//     no stored image).
//
// Tapping anywhere on a compact row — the tile and its profile strip — opens
// the detail block in place, under that row (ISSUE-439: the row owns the tap
// target; the contract ListTile keeps its own click / Enter / Space emit). An
// open row draws its profile once: its thumbnail is detached while the
// detail's full profile is on screen and comes back when the row closes. The
// detail renders from the `PreRideDto` the `choose_workout` command answers
// with — the plan that will execute (WKT-10):
//   - the full profile (`<sb-workout-profile mode="full">`, WKT-04);
//   - the repeat `Stepper` (one whole block per press, bounded by the DTO's
//     `repeat.min` / `repeat.max` — 1..99, a disabled control at the bound and
//     no error text, WKT-06/08); every press calls `set_repeats` and the
//     returned DTO re-renders the block in one pass (WKT-10);
//   - the derived duration beside that stepper in one row (repeats left,
//     duration right, WKT-07 — no duration control, no caption since the
//     operator decision 2026-12-20) and the estimate block: duration and total
//     work in kJ, no load figure (Q18 = a; WKT-09);
//   - `Choose` (tap 2) — ButtonPrimary at the end of the detail block, after
//     the estimate block (ISSUE-439; the compact screen has no action footer
//     bar any more) — which emits ONE routed `sb-action`
//     `{ name: "choose", route: "preRide", workoutId }` (PLT-15). Wide (L01)
//     keeps its primary in the LaptopShell footer (ISSUE-270).
//   - the phone tab bar (`<sb-tab-bar active="workouts">`, UI-24, ISSUE-458)
//     as the last flow child of the compact composition, pinned to the bottom
//     by the shared `.sb-compact-footer-bar` rule so the library scrolls
//     above it. Wide mounts no tab bar (the LaptopShell NavRail is there).
// A template without a repeat group shows no stepper and its `repeat.count`
// stays the DTO's.
//
// The library-error dialog (WKT-13) is a `DialogForm` under a scrim over the
// still-visible library; it carries the count only: `Could not load N files`
// over `N of M templates` and one `OK`, never a per-file reason.
//
// WKT-13's counts come from the `workout_library` DTO itself (BE-23): when
// `failedCount > 0` the screen derives `libraryError = { failedCount,
// loadedCount }` and draws the dialog; `failedCount === 0` leaves it null, so
// a clean library never shows a scrim. `OK` dismisses the dialog until the
// next DTO arrives.
//
// The render-ready profile travels on the `PreRideDto` (`profile`, production
// by sb-ipc's `profile_dto`): the screen draws it as returned after every
// `choose_workout` / `set_repeats` answer and does no target arithmetic here
// (ADR-0006, WKT-04/06/10).
//
// Unfinished ride (issue 462 finding 11): the screen reads `home_state` on mount
// (`fetchUnfinishedRideId`, tolerant). While an unfinished ride waits, the
// shared `<sb-unfinished-ride-offer>` stands in for the library, the detail
// and `Choose` (both compositions; the phone tab bar of ISSUE-458 stays, the
// wide footer primary is hidden): no row is selectable, the import control is
// not attached and no `choose` / `set_repeats` / `openWorkout` action is
// emitted — Resume and Start fresh are the only answers until it is resolved.
// The core's `go` refusal stays the backstop.

import "./ChooseWorkout.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { DialogForm } from "../components/DialogForm";
import { EmptyState } from "../components/EmptyState";
import { ListTile } from "../components/ListTile";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { Stepper } from "../components/Stepper";
import { t, type StringKey } from "../copy/strings";
import {
  chooseWorkout,
  importWorkoutsNow,
  setRepeats,
  toErrorDto,
  workoutLibrary,
  type ErrorDto,
  type PreRideDto,
  type WorkoutImportRunDto,
  type WorkoutLibraryDto,
  type WorkoutSummaryDto
} from "../ipc";
import { SbElement, type TextProps } from "../lib/element";
import { createMountedRefresh, type MountedRefresh } from "../lib/mountedRefresh";
import { formatDuration, formatKj } from "../lib/format";
import { SbTabBar } from "../lib/tabBar";
import {
  fetchUnfinishedRideId,
  SbUnfinishedRideOffer,
  UNFINISHED_OFFER_ACTIONS
} from "../lib/unfinishedRideOffer";
import { WorkoutProfile } from "../ride/WorkoutProfile";
import type { ScreenContext } from "./screen";

/** The sb-action names the choose screen handles (and the shell observes). */
export const CHOOSE_WORKOUT_ACTIONS = {
  open: "openWorkout",
  choose: "choose",
  repeatDown: "repeatDown",
  repeatUp: "repeatUp",
  retry: "retry",
  retryDetail: "retryDetail",
  dismissLibraryError: "dismissLibraryError",
  import: "importWorkouts",
  dismissImportRefusal: "dismissImportRefusal"
} as const;

/** The four starter slots of WKT-27, always rendered in this order. */
export const SLOT_MINUTES: readonly number[] = [30, 60, 90, 120];

const SLOT_KEYS: Readonly<Record<number, StringKey>> = {
  30: "screens.chooseWorkout.slots.m30",
  60: "screens.chooseWorkout.slots.m60",
  90: "screens.chooseWorkout.slots.m90",
  120: "screens.chooseWorkout.slots.m120"
};

/**
 * The count a template file failed validation with (WKT-13): `failedCount`
 * files could not be loaded, `loadedCount` templates loaded. `M` in the
 * dialog's `N of M templates` is the sum of the two. The field names are the
 * `workout_library` DTO's (`WorkoutLibraryDto.loadedCount` / `failedCount`).
 */
export interface LibraryError {
  readonly failedCount: number;
  readonly loadedCount: number;
}

/**
 * The WKT-13 dialog input a `workout_library` DTO yields: a failed file shows
 * the dialog with the DTO's two counts, an all-clean library shows no dialog.
 */
export function libraryErrorOf(dto: WorkoutLibraryDto): LibraryError | null {
  if (dto.failedCount <= 0) return null;
  return { failedCount: dto.failedCount, loadedCount: dto.loadedCount };
}

/**
 * The count an import run refused (SYNC-17, WKT-13): how many workouts the
 * source delivered were refused whole and how many it delivered in total —
 * `2 of 9 workouts`, **no per-workout reason**. The field names are the
 * `import_workouts_now` DTO's (`WorkoutImportRunDto.refused` / `total`).
 */
export interface ImportRefusal {
  readonly refusedCount: number;
  readonly totalCount: number;
}

/**
 * The count-only refusal dialog input an `import_workouts_now` answer yields:
 * a refused workout shows the dialog with the run's two counts, a clean run
 * shows no dialog.
 */
export function importRefusalOf(run: WorkoutImportRunDto): ImportRefusal | null {
  if (run.refused <= 0) return null;
  return { refusedCount: run.refused, totalCount: run.total };
}

/** The catalogue word of an import source word (`intervals`). */
const IMPORT_SOURCE_KEYS: Readonly<Record<string, StringKey>> = {
  intervals: "screens.chooseWorkout.importSources.intervals"
};

/**
 * The row's source word for an imported template: the catalogue label of the
 * source the DTO names (`Intervals.icu`); an unknown word prints as given.
 */
export function importSourceLabel(word: string): string {
  const key = IMPORT_SOURCE_KEYS[word];
  return key === undefined ? word : t(key);
}

/** The group heading of a slot, `30 minutes` … `120 minutes` (uppercased by CSS). */
export function slotHeading(minutes: number): string {
  const key = SLOT_KEYS[minutes];
  return key === undefined ? `${minutes}` : t(key);
}

/** `one` / `other` wording of a count from the catalogue. */
function countLabel(count: number, oneKey: StringKey, otherKey: StringKey): string {
  return `${count} ${t(count === 1 ? oneKey : otherKey)}`;
}

/**
 * The row's meta line: the template's real duration, its block count and the
 * repeat count when the template has a repeat group (WKT-27 keeps the row
 * honest — a template in a slot shows its own length, never the slot's).
 */
export function rowMeta(summary: WorkoutSummaryDto): string {
  const parts = [
    formatDuration(summary.durationS * 1000),
    countLabel(
      summary.blockCount,
      "screens.chooseWorkout.blockOne",
      "screens.chooseWorkout.blockOther"
    )
  ];
  if (summary.repeat !== null && summary.repeat !== undefined) {
    parts.push(
      countLabel(
        summary.repeat.count,
        "screens.chooseWorkout.repeatOne",
        "screens.chooseWorkout.repeatOther"
      )
    );
  }
  return parts.join(" · ");
}

/** Every row of the library in display order (own templates, then the slots). */
function allSummaries(library: WorkoutLibraryDto): WorkoutSummaryDto[] {
  const rows: WorkoutSummaryDto[] = [...library.yourWorkouts];
  for (const slot of library.slots) rows.push(...slot.workouts);
  return rows;
}

/**
 * The L01 header subtitle from the library DTO: `<n> sessions · <min> to
 * <max> min` (L01 Workouts frame: `5 sessions · 30 to 120 min`). Counts every
 * row once (own templates plus the slot sessions); a library without slots
 * keeps the session count alone.
 */
export function librarySubtitle(library: WorkoutLibraryDto): string {
  const count = allSummaries(library).length;
  const sessions = `${count} ${t(
    count === 1 ? "screens.workouts.sessionOne" : "screens.workouts.sessionOther"
  )}`;
  const slotMinutes = library.slots.map((slot) => slot.slotMinutes).filter((value) => Number.isFinite(value));
  if (slotMinutes.length === 0) return sessions;
  const min = Math.min(...slotMinutes);
  const max = Math.max(...slotMinutes);
  if (min === max) return `${sessions} · ${min} ${t("screens.workouts.unitMinutes")}`;
  return `${sessions} · ${min} ${t("screens.workouts.rangeTo")} ${max} ${t("screens.workouts.unitMinutes")}`;
}

function findSummary(library: WorkoutLibraryDto | null, id: string): WorkoutSummaryDto | null {
  if (library === null) return null;
  return allSummaries(library).find((row) => row.id === id) ?? null;
}

interface SlotParts {
  readonly minutes: number;
  readonly root: HTMLElement;
  readonly label: SectionLabel;
  readonly rows: HTMLUListElement;
  readonly empty: HTMLParagraphElement;
}

interface DetailParts {
  readonly root: HTMLElement;
  readonly content: HTMLDivElement;
  readonly profile: WorkoutProfile;
  readonly controls: HTMLDivElement;
  readonly stepper: Stepper;
  readonly derivedValue: HTMLSpanElement;
  readonly estimateDuration: HTMLSpanElement;
  readonly estimateWork: HTMLSpanElement;
  readonly choose: ButtonPrimary;
  readonly errorView: EmptyState;
}

interface WideParts {
  readonly layout: HTMLDivElement;
  readonly list: HTMLDivElement;
  readonly detail: HTMLElement;
}

interface ChooseParts {
  readonly header: ScreenHeaderPhone;
  readonly body: HTMLDivElement;
  readonly library: HTMLDivElement;
  readonly importBar: HTMLDivElement;
  readonly importButton: ButtonSecondary;
  readonly yourRows: HTMLUListElement;
  readonly yourEmpty: HTMLParagraphElement;
  readonly slots: SlotParts[];
  readonly errorView: EmptyState;
  readonly scrim: HTMLDivElement;
  readonly dialog: DialogForm;
  readonly importScrim: HTMLDivElement;
  readonly importDialog: DialogForm;
  readonly tabBar: SbTabBar;
  readonly offer: SbUnfinishedRideOffer;
}

export class ScreenChooseWorkout extends SbElement {
  static readonly observedAttributes = ["wide"];
  static override readonly booleanAttributes = ["wide"];

  static override readonly textProps: TextProps = {
    /**
     * The unfinished ride waiting in the core, or null (issue 462 finding 11). While
     * set, the offer replaces the library and the detail; nothing is choosable.
     */
    unfinishedRideId: { nullable: true }
  };

  declare unfinishedRideId: string | null;

  #dto: WorkoutLibraryDto | null = null;
  #error: ErrorDto | null = null;
  #libraryError: LibraryError | null = null;
  #imports: ImportRefusal | null = null;
  #importing = false;
  #activeId: string | null = null;
  #preRide: PreRideDto | null = null;
  #detailError: ErrorDto | null = null;
  #wide = false;
  #appliedWide: boolean | null = null;
  #appliedBlocked: boolean | null = null;

  #openToken = 0;
  #repeatInFlight = false;

  #parts: ChooseParts | null = null;
  #wideParts: WideParts | null = null;
  #detailParts: DetailParts | null = null;
  #renderedDto: WorkoutLibraryDto | null = null;
  /** The focus an `applyRefreshed` pass asked to restore after the rebuild. */
  #pendingFocus: { readonly rowId: string } | { readonly element: HTMLElement } | null = null;
  /** The compact rows' thumbnails by workout id (ISSUE-439, one graph per row). */
  #thumbs = new Map<string, WorkoutProfile>();

  /** Called when the read error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

  /**
   * Report the wide shell header copy (title, subtitle) when a library DTO
   * arrives (set by mount from ScreenContext.setHeader; null in compact).
   */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  /**
   * The wide shell footer writer (mount passes ScreenContext.setFooterAction):
   * the wide composition's one primary `Choose` sits in the LaptopShell footer
   * bar (ISSUE-270). Disabled until a row is open and its pre-ride plan has
   * answered (see `canChoose`); an empty label hides the bar.
   */
  public setFooterAction:
    | ((label: string, actionName: string, disabled?: boolean) => void)
    | null = null;

  /** True when the screen draws its wide L01 composition (UI-18). */
  get wide(): boolean {
    return this.#wide;
  }

  set wide(value: boolean) {
    const next = Boolean(value);
    if (next === this.#wide) return;
    this.#wide = next;
    this.reflectBoolean("wide", next);
    this.#renderedDto = null;
    this.requestRender();
  }

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  /** The library DTO the screen renders, or null while the read is in flight. */
  get dto(): WorkoutLibraryDto | null {
    return this.#dto;
  }

  set dto(value: WorkoutLibraryDto | null) {
    this.#dto = value;
    if (value !== null) this.#error = null;
    this.#libraryError = value === null ? null : libraryErrorOf(value);
    this.requestRender();
  }

  /**
   * Apply a changed polled `workout_library` (issue 714) without a remount:
   * the rows repaint on the same screen; an open detail, an in-flight repeat
   * edit and the import dialog stay. A focused row (rebuilt from the DTO) or
   * a control inside the screen keeps focus — restored from the render
   * completion (`scheduleFocusRestore`), never before the rebuilt row's own
   * render.
   */
  applyRefreshed(value: WorkoutLibraryDto): void {
    const focused = document.activeElement as Element;
    const inDetail = focused.closest(".sb-screen-choose-workout__detail") !== null;
    const row = inDetail ? null : focused.closest<HTMLElement>(".sb-screen-choose-workout__row");
    const rowId = row === null ? null : (row.dataset.workoutId as string);
    if (rowId !== null) {
      this.#pendingFocus = { rowId };
    } else if (this.contains(focused)) {
      this.#pendingFocus = { element: focused as HTMLElement };
    }
    this.dto = value;
  }

  /**
   * Run the focus restore an `applyRefreshed` pass asked for, one microtask
   * after the render (issue 714). `buildLibrary` creates a fresh `sb-list-tile`
   * per row and queues the tile's own render (which adds the class, the role
   * and `tabindex="0"`) behind the screen render; focusing before that render
   * is a no-op in Chromium and drops focus to the body. The microtask queued
   * here runs after the tile renders queued during the render. A row that was
   * removed has no match and drops focus with its detached element.
   */
  private scheduleFocusRestore(): void {
    const request = this.#pendingFocus;
    if (request === null) return;
    this.#pendingFocus = null;
    queueMicrotask(() => {
      if ("rowId" in request) {
        const next = this.findRow(request.rowId);
        if (next === null) return;
        const target = next.querySelector<HTMLElement>(
          "button.sb-screen-choose-workout__wide-row, sb-list-tile"
        ) as HTMLElement;
        target.focus();
        return;
      }
      request.element.focus();
    });
  }

  /** The failed library read, or null. */
  get error(): ErrorDto | null {
    return this.#error;
  }

  set error(value: ErrorDto | null) {
    this.#error = value;
    this.requestRender();
  }

  /**
   * The WKT-13 count the library-error dialog shows, or null (no dialog).
   * Derived from the `workout_library` DTO on every DTO assignment.
   */
  get libraryError(): LibraryError | null {
    return this.#libraryError;
  }

  /**
   * The SYNC-17 refusal count the import dialog shows after an import run,
   * or null (no dialog). Set from the `import_workouts_now` answer only.
   */
  get importRefusal(): ImportRefusal | null {
    return this.#imports;
  }

  /** The row whose detail block is open, or null. */
  get activeWorkoutId(): string | null {
    return this.#activeId;
  }

  /** The `PreRideDto` of the open detail (the plan the detail renders), or null. */
  get preRide(): PreRideDto | null {
    return this.#preRide;
  }

  /**
   * True when a workout counts as selected (ISSUE-270): a row is open and its
   * `pre_ride_check` answer is on screen without a detail error. That is
   * exactly the condition under which the detail's Choose used to be drawn.
   * Never while an unfinished ride waits (issue 462): nothing counts as chosen.
   */
  get canChoose(): boolean {
    return (
      this.unfinishedRideId === null &&
      this.#activeId !== null &&
      this.#preRide !== null &&
      this.#detailError === null
    );
  }

  protected render(): void {
    try {
      this.renderScreen();
    } finally {
      // Focus restore runs after the whole render pass (and after the rebuilt
      // rows' own render microtasks queued by buildLibrary) — issue 714.
      this.scheduleFocusRestore();
    }
  }

  private renderScreen(): void {
    this.classList.add("sb-screen-choose-workout");
    this.dataset.layout = this.#wide ? "wide" : "compact";
    const parts = this.ensureParts();
    const blocked = this.unfinishedRideId !== null;
    if (this.unfinishedRideId !== null) parts.offer.rideId = this.unfinishedRideId;
    this.applyLayout(parts);
    parts.importButton.disabled = this.#importing;

    const showContent = this.#error === null && this.#dto !== null && !blocked;
    const showOffer = this.#error === null && blocked;
    parts.body.hidden = !showContent && !(showOffer && !this.#wide);
    if (this.#wide) {
      this.ensureWideParts().layout.hidden = !showContent;
      // The wide LaptopShell header carries the block title; while the offer
      // stands alone the subtitle names the blocking state, not a library count.
      if (showOffer) this.setHeader?.(t("screens.workouts.title"), "");
    }
    this.renderFooter(showContent);

    if (this.#error !== null) {
      parts.errorView.hidden = false;
      parts.errorView.applyProps({
        title: t("app.error.title"),
        body: `${t("app.error.body")} (${this.#error.message})`,
        actionLabel: t("app.error.retry"),
        actionName: CHOOSE_WORKOUT_ACTIONS.retry
      });
      this.renderDetail();
      this.renderDialog();
      this.renderImportDialog();
      return;
    }

    parts.errorView.hidden = true;
    if (this.#dto === null) {
      this.renderDetail();
      this.renderDialog();
      this.renderImportDialog();
      return;
    }

    if (this.#dto !== this.#renderedDto) {
      this.buildLibrary(this.#dto);
      this.#renderedDto = this.#dto;
    }
    if (this.#wide && !blocked) {
      this.setHeader?.(t("screens.workouts.title"), librarySubtitle(this.#dto));
    }
    if (!blocked) this.renderDetail();
    this.renderDialog();
    this.renderImportDialog();
  }

  /**
   * The wide composition's one primary `Choose` (ISSUE-270): wide writes it
   * into the LaptopShell footer bar, disabled until a workout counts as
   * selected (`canChoose`); with no library on screen the bar's label is
   * empty so the shell hides it. The compact/medium composition has no action
   * footer bar any more (ISSUE-439): its `Choose` sits at the end of the open
   * detail block (`ensureDetail` / `attachDetail`) and the screen's bottom
   * footer is the phone tab bar (ISSUE-458).
   */
  private renderFooter(showContent: boolean): void {
    if (!this.#wide) return;
    if (!showContent) {
      this.setFooterAction?.("", "", false);
      return;
    }
    this.setFooterAction?.(
      t("screens.chooseWorkout.choose"),
      CHOOSE_WORKOUT_ACTIONS.choose,
      !this.canChoose
    );
  }

  /**
   * Put the library in the compact body or the wide list column. The compact
   * DOM order is the Home/History order: header → body → error view → tab
   * bar, then the fixed overlay layers (ISSUE-439: no action footer bar;
   * ISSUE-458: the phone tab bar is the screen's bottom footer). Wide mounts
   * no tab bar.
   */
  private applyLayout(parts: ChooseParts): void {
    const blocked = this.unfinishedRideId !== null;
    if (this.#appliedWide === this.#wide && this.#appliedBlocked === blocked) return;
    if (this.#wide) {
      const wide = this.ensureWideParts();
      wide.list.append(parts.library);
      this.replaceChildren(
        blocked ? parts.offer : wide.layout,
        parts.errorView,
        parts.scrim,
        parts.importScrim
      );
    } else {
      parts.body.replaceChildren(blocked ? parts.offer : parts.library);
      this.replaceChildren(
        parts.header,
        parts.body,
        parts.errorView,
        parts.tabBar,
        parts.scrim,
        parts.importScrim
      );
    }
    this.#appliedWide = this.#wide;
    this.#appliedBlocked = blocked;
  }

  // ---- library list -------------------------------------------------------

  private buildLibrary(dto: WorkoutLibraryDto): void {
    const parts = this.ensureParts();
    const preselectedId = dto.preselectedId;
    this.#thumbs.clear();

    // SYNC-17: the import control exists only while `template/library
    // download` is on. It is attached/removed (never just hidden) so no import
    // control exists in the DOM with the switch off.
    if (dto.importEnabled === true) {
      if (!parts.importBar.isConnected) parts.library.prepend(parts.importBar);
    } else {
      parts.importBar.remove();
    }
    parts.importButton.applyProps({
      label: t("screens.chooseWorkout.importLabel"),
      action: CHOOSE_WORKOUT_ACTIONS.import
    });

    parts.yourRows.replaceChildren(
      ...dto.yourWorkouts.map((summary) => this.createRow(summary, preselectedId))
    );
    const ownEmpty = dto.yourWorkouts.length === 0;
    parts.yourEmpty.hidden = !ownEmpty;
    parts.yourEmpty.textContent = ownEmpty ? t("screens.chooseWorkout.noOwnWorkouts") : "";
    parts.yourRows.hidden = ownEmpty;

    for (const slot of parts.slots) {
      const source = dto.slots.find((candidate) => candidate.slotMinutes === slot.minutes);
      const workouts = source?.workouts ?? [];
      slot.label.applyProps({
        label:
          this.#wide && slot.minutes === 120 ? t("screens.workouts.slot120") : slotHeading(slot.minutes)
      });
      slot.rows.replaceChildren(
        ...workouts.map((summary) => this.createRow(summary, preselectedId))
      );
      const empty = workouts.length === 0;
      slot.empty.hidden = !empty;
      slot.empty.textContent = empty ? t("screens.chooseWorkout.emptySlot") : "";
      slot.rows.hidden = empty;
    }
  }

  private createRow(summary: WorkoutSummaryDto, preselectedId: string | null): HTMLLIElement {
    const preselected = preselectedId !== null && summary.id === preselectedId;
    const item = document.createElement("li");
    item.className = "sb-screen-choose-workout__row";
    item.dataset.workoutId = summary.id;
    item.dataset.preselected = preselected ? "true" : "false";
    item.dataset.open = "false";

    if (this.#wide) {
      item.append(this.createWideRow(summary, preselected));
      return item;
    }

    const tile = document.createElement("sb-list-tile") as ListTile;
    tile.applyProps({
      title: summary.name,
      meta: rowMeta(summary),
      status: preselected ? t("screens.chooseWorkout.preselected") : "",
      action: CHOOSE_WORKOUT_ACTIONS.open
    });

    const thumb = document.createElement("sb-workout-profile") as WorkoutProfile;
    thumb.classList.add("sb-screen-choose-workout__thumb");
    thumb.mode = "thumbnail";
    thumb.profile = summary.profile;
    this.#thumbs.set(summary.id, thumb);

    const provenance = this.createProvenance(summary);
    if (provenance !== null) item.append(provenance);
    item.append(tile, thumb);

    // ISSUE-439: the whole card is the tap target, not only the ListTile. The
    // tile still emits its own `openWorkout` on click / Enter / Space (the
    // contract ListTile stays untouched), so a click inside the tile is left
    // to the tile and the detail block's own controls answer for themselves.
    item.addEventListener("click", (event) => {
      const target = event.target as Element | null;
      if (target === null) return;
      if (target.closest(".sb-screen-choose-workout__detail") !== null) return;
      if (target.closest("sb-list-tile") !== null) return;
      this.toggleRow(summary.id);
    });
    return item;
  }

  /**
   * The import provenance line of an imported row (SYNC-17): the source word
   * (`Intervals.icu`) and, when the workout was deleted at the source, the
   * `source removed` state word. A starter or an athlete-made template
   * carries none and gets no element.
   */
  private createProvenance(summary: WorkoutSummaryDto): HTMLDivElement | null {
    const source = summary.importSource ?? "";
    if (source === "") return null;
    const box = document.createElement("div");
    box.className = "sb-screen-choose-workout__provenance";
    box.dataset.importSource = source;
    const removed = summary.sourceRemoved === true;
    box.dataset.sourceRemoved = removed ? "true" : "false";
    const from = document.createElement("span");
    from.className = "sb-screen-choose-workout__source";
    from.textContent = importSourceLabel(source);
    box.append(from);
    if (removed) {
      const state = document.createElement("span");
      state.className = "sb-screen-choose-workout__source-removed";
      state.textContent = t("screens.chooseWorkout.sourceRemoved");
      box.append(state);
    }
    return box;
  }

  /**
   * One L01 row (UI-18): the whole row is a native button (style-guide §19:
   * 72 px high since v0.1.3 so the generated thumbnail renders at its native
   * aspect, name + meta line, description line, thumbnail at the right). It
   * emits the same `openWorkout` sb-action as the compact row.
   */
  private createWideRow(summary: WorkoutSummaryDto, preselected: boolean): HTMLButtonElement {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "sb-screen-choose-workout__wide-row";

    const text = document.createElement("span");
    text.className = "sb-screen-choose-workout__wide-row-text";

    const head = document.createElement("span");
    head.className = "sb-screen-choose-workout__wide-row-head";
    const title = document.createElement("span");
    title.className = "sb-screen-choose-workout__wide-row-title";
    title.textContent = summary.name;
    const meta = document.createElement("span");
    meta.className = "sb-screen-choose-workout__wide-row-meta";
    meta.textContent = rowMeta(summary);
    head.append(title);
    if (preselected) {
      const status = document.createElement("span");
      status.className = "sb-screen-choose-workout__wide-row-status";
      status.textContent = t("screens.chooseWorkout.preselected");
      head.append(status);
    }
    head.append(meta);

    const description = document.createElement("span");
    description.className = "sb-screen-choose-workout__wide-row-description";
    const descriptionText = summary.description ?? "";
    description.textContent = descriptionText;
    description.hidden = descriptionText === "";

    text.append(head, description);
    const provenance = this.createProvenance(summary);
    if (provenance !== null) text.append(provenance);

    const thumb = document.createElement("sb-workout-profile") as WorkoutProfile;
    thumb.classList.add("sb-screen-choose-workout__wide-thumb");
    thumb.mode = "thumbnail";
    thumb.profile = summary.profile;

    button.append(text, thumb);
    button.addEventListener("click", () => {
      button.dispatchEvent(
        new CustomEvent("sb-action", {
          bubbles: true,
          composed: true,
          detail: { name: CHOOSE_WORKOUT_ACTIONS.open }
        })
      );
    });
    return button;
  }

  // ---- detail block -------------------------------------------------------

  private renderDetail(): void {
    const activeId = this.#activeId;
    const preRide = this.#preRide;

    const detail = this.ensureDetail();
    // The mark follows the tap, not the answer: the tapped row highlights as
    // soon as it is opened and loses the mark the moment nothing is open.
    const row = activeId === null ? null : this.findRow(activeId);
    this.markOpen(row === null ? null : activeId);
    if (row === null || activeId === null || (preRide === null && this.#detailError === null)) {
      this.detachDetail(detail);
      return;
    }

    if (this.#detailError !== null || preRide === null) {
      detail.content.hidden = true;
      detail.errorView.hidden = false;
      const error = this.#detailError;
      detail.errorView.applyProps({
        title: t("app.error.title"),
        body: error === null ? t("app.error.body") : `${t("app.error.body")} (${error.message})`,
        actionLabel: t("app.error.retry"),
        actionName: CHOOSE_WORKOUT_ACTIONS.retryDetail
      });
      this.attachDetail(detail, row);
      return;
    }

    detail.errorView.hidden = true;
    detail.content.hidden = false;

    detail.profile.profile = preRide.profile;
    detail.profile.mode = "full";

    const control = preRide.repeat;
    if (control !== null && control !== undefined) {
      detail.controls.hidden = false;
      detail.stepper.applyProps({
        label: t("screens.chooseWorkout.repeatsLabel"),
        unit: t("screens.chooseWorkout.repeatUnit"),
        value: control.count,
        min: control.min,
        max: control.max,
        step: 1,
        bounds: "",
        decreaseName: CHOOSE_WORKOUT_ACTIONS.repeatDown,
        increaseName: CHOOSE_WORKOUT_ACTIONS.repeatUp
      });
    } else {
      detail.controls.hidden = true;
    }

    const duration = formatDuration(preRide.plan.totalDurationS * 1000);
    detail.derivedValue.textContent = duration;
    detail.estimateDuration.textContent = duration;
    detail.estimateWork.textContent = formatKj(preRide.plan.totalWorkKj);

    this.attachDetail(detail, row);
  }

  /**
   * Place the detail under its row (compact) or beside the list (wide L01).
   * ISSUE-439: the compact detail carries `Choose` as its last block (after
   * the estimate); the wide detail panel has no primary of its own — its
   * `Choose` stays in the LaptopShell footer (ISSUE-270).
   */
  private attachDetail(detail: DetailParts, row: HTMLElement): void {
    if (this.#wide) {
      detail.choose.remove();
      const wide = this.ensureWideParts();
      wide.layout.dataset.detail = "true";
      wide.detail.hidden = false;
      wide.detail.append(detail.root);
      return;
    }
    detail.choose.disabled = !this.canChoose;
    detail.content.append(detail.choose);
    row.append(detail.root);
  }

  private detachDetail(detail: DetailParts): void {
    detail.root.remove();
    if (this.#wideParts !== null) {
      this.#wideParts.layout.dataset.detail = "false";
      this.#wideParts.detail.hidden = true;
    }
  }

  /**
   * Mark the one row whose detail is open (`data-open="true"`); every other
   * row — the pre-selected one included — stays unmarked. `null` clears the
   * mark so a closed row keeps no highlight (operator decision 2026-12-20).
   * In compact, an open row also loses its thumbnail (ISSUE-439): the
   * detail's full profile is the open row's only `<sb-workout-profile>`.
   */
  private markOpen(activeId: string | null): void {
    const parts = this.#parts;
    if (parts === null) return;
    for (const row of parts.library.querySelectorAll<HTMLElement>(
      ".sb-screen-choose-workout__row"
    )) {
      const open =
        activeId !== null && row.dataset.workoutId === activeId;
      row.dataset.open = open ? "true" : "false";
      if (!this.#wide) this.syncThumb(row, open);
    }
  }

  /**
   * ISSUE-439: a compact row draws its profile once. While the row is open
   * its thumbnail is detached from the DOM (never merely hidden), so the
   * detail's full profile is the row's one `<sb-workout-profile>`; a closed
   * row gets its thumbnail appended back after the tile.
   */
  private syncThumb(row: HTMLElement, open: boolean): void {
    const id = row.dataset.workoutId;
    const thumb = id === undefined ? undefined : this.#thumbs.get(id);
    if (thumb === undefined) return;
    if (open) {
      thumb.remove();
    } else if (!thumb.isConnected) {
      row.append(thumb);
    }
  }

  private findRow(activeId: string): HTMLElement | null {
    const parts = this.#parts;
    if (parts === null) return null;
    for (const row of parts.library.querySelectorAll<HTMLElement>(
      ".sb-screen-choose-workout__row"
    )) {
      if (row.dataset.workoutId === activeId) return row;
    }
    return null;
  }

  // ---- library-error dialog (WKT-13) --------------------------------------

  private renderDialog(): void {
    const parts = this.ensureParts();
    const error = this.#libraryError;
    if (error === null) {
      parts.scrim.hidden = true;
      return;
    }
    const failed = Math.max(0, Math.trunc(error.failedCount));
    const loaded = Math.max(0, Math.trunc(error.loadedCount));
    const total = failed + loaded;
    parts.dialog.applyProps({
      title: `${t("screens.chooseWorkout.loadError.title")} ${failed} ${t("screens.chooseWorkout.loadError.files")}`,
      body: `${failed} ${t("screens.chooseWorkout.loadError.of")} ${total} ${t("screens.chooseWorkout.loadError.templates")}`,
      closable: false,
      secondaryLabel: "",
      primaryLabel: t("screens.chooseWorkout.loadError.action"),
      primaryName: CHOOSE_WORKOUT_ACTIONS.dismissLibraryError
    });
    parts.scrim.hidden = false;
  }

  // ---- import refusal dialog (SYNC-17, WKT-13) ----------------------------

  /**
   * The count-only refusal dialog of an import run: `Could not load 2
   * workouts` over `2 of 9 workouts`, one OK action — never a per-workout
   * reason (WKT-13, SYNC-17).
   */
  private renderImportDialog(): void {
    const parts = this.ensureParts();
    const refusal = this.#imports;
    if (refusal === null) {
      parts.importScrim.hidden = true;
      return;
    }
    const refused = Math.max(0, Math.trunc(refusal.refusedCount));
    const total = Math.max(refused, Math.trunc(refusal.totalCount));
    const one = refused === 1;
    const workouts = t(
      one
        ? "screens.chooseWorkout.importRefusal.workoutOne"
        : "screens.chooseWorkout.importRefusal.workoutOther"
    );
    parts.importDialog.applyProps({
      title: `${t("screens.chooseWorkout.importRefusal.title")} ${refused} ${workouts}`,
      body: `${refused} ${t("screens.chooseWorkout.importRefusal.of")} ${total} ${t(
        "screens.chooseWorkout.importRefusal.workoutOther"
      )}`,
      closable: false,
      secondaryLabel: "",
      primaryLabel: t("screens.chooseWorkout.importRefusal.action"),
      primaryName: CHOOSE_WORKOUT_ACTIONS.dismissImportRefusal
    });
    parts.importScrim.hidden = false;
  }

  // ---- actions ------------------------------------------------------------

  private toggleRow(id: string): void {
    if (this.#activeId === id && this.#preRide !== null) {
      this.#openToken += 1;
      this.#activeId = null;
      this.#preRide = null;
      this.#detailError = null;
      this.#repeatInFlight = false;
      this.requestRender();
      return;
    }
    this.openRow(id);
  }

  private openRow(id: string): void {
    const template = findSummary(this.#dto, id);
    if (template === null) return;
    const token = ++this.#openToken;
    this.#activeId = id;
    this.#preRide = null;
    this.#detailError = null;
    this.#repeatInFlight = false;
    chooseWorkout(id).then(
      (dto) => {
        if (token !== this.#openToken || !this.isConnected) return;
        this.#preRide = dto;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#openToken || !this.isConnected) return;
        this.#detailError = toErrorDto(error);
        this.requestRender();
      }
    );
  }

  private stepRepeat(direction: 1 | -1): void {
    const preRide = this.#preRide;
    if (preRide === null || this.#repeatInFlight) return;
    const control = preRide.repeat;
    if (control === null || control === undefined) return;
    const next = control.count + direction;
    if (next < control.min || next > control.max) return;
    const token = this.#openToken;
    this.#repeatInFlight = true;
    setRepeats(next).then(
      (dto) => {
        if (token !== this.#openToken || !this.isConnected) return;
        this.#repeatInFlight = false;
        this.#preRide = dto;
        this.#detailError = null;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#openToken || !this.isConnected) return;
        this.#repeatInFlight = false;
        this.#detailError = toErrorDto(error);
        this.requestRender();
      }
    );
  }

  /**
   * One Intervals.icu structured-workout import run (SYNC-17, UI-50): the
   * `import_workouts_now` command, then the library read again — the fresh
   * DTO lists the imported rows with their source. A run that refused
   * workouts shows the count-only dialog (WKT-13); a failed call is the
   * screen's read error with Retry. A second press while the first run is in
   * flight is ignored.
   */
  private runImport(): void {
    if (this.#importing) return;
    this.#importing = true;
    this.#imports = null;
    this.requestRender();
    importWorkoutsNow().then(
      (run) => {
        if (!this.isConnected) return;
        this.#importing = false;
        this.#imports = importRefusalOf(run);
        this.retry?.();
        this.requestRender();
      },
      (error: unknown) => {
        if (!this.isConnected) return;
        this.#importing = false;
        this.error = toErrorDto(error);
      }
    );
  }

  // ---- skeleton -----------------------------------------------------------

  private ensureParts(): ChooseParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-choose-workout__header");
    header.applyProps({ title: t("screens.chooseWorkout.title"), back: true });

    const body = document.createElement("div");
    body.className = "sb-screen-choose-workout__body";

    const library = document.createElement("div");
    library.className = "sb-screen-choose-workout__library";

    // SYNC-17: the import control lives above YOUR WORKOUTS and is attached
    // to `library` only while `template/library download` is on.
    const importBar = document.createElement("div");
    importBar.className = "sb-screen-choose-workout__import";
    const importButton = document.createElement("sb-button-secondary") as ButtonSecondary;
    importButton.applyProps({
      label: t("screens.chooseWorkout.importLabel"),
      action: CHOOSE_WORKOUT_ACTIONS.import
    });
    importBar.append(importButton);

    const yourGroup = document.createElement("section");
    yourGroup.className = "sb-screen-choose-workout__group";
    yourGroup.dataset.group = "your-workouts";
    const yourLabel = document.createElement("sb-section-label") as SectionLabel;
    yourLabel.applyProps({ label: t("screens.chooseWorkout.yourWorkouts") });
    const yourRows = document.createElement("ul");
    yourRows.className = "sb-screen-choose-workout__rows";
    const yourEmpty = document.createElement("p");
    yourEmpty.className = "sb-screen-choose-workout__empty";
    yourEmpty.hidden = true;
    yourGroup.append(yourLabel, yourRows, yourEmpty);
    library.append(yourGroup);

    const slots: SlotParts[] = [];
    for (const minutes of SLOT_MINUTES) {
      const root = document.createElement("section");
      root.className = "sb-screen-choose-workout__group";
      root.dataset.slot = String(minutes);
      const label = document.createElement("sb-section-label") as SectionLabel;
      label.applyProps({ label: slotHeading(minutes) });
      const rows = document.createElement("ul");
      rows.className = "sb-screen-choose-workout__rows";
      const empty = document.createElement("p");
      empty.className = "sb-screen-choose-workout__empty";
      empty.hidden = true;
      root.append(label, rows, empty);
      library.append(root);
      slots.push({ minutes, root, label, rows, empty });
    }

    body.append(library);

    // ISSUE-439: the compact composition has no action footer bar — its
    // `Choose` primary sits at the end of the opened detail block
    // (ensureDetail). ISSUE-458: its bottom footer is the phone tab bar, the
    // Workouts slot active (the same non-contract bar as Home and History).
    const tabBar = document.createElement("sb-tab-bar") as SbTabBar;
    tabBar.active = "workouts";

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-choose-workout__error");
    errorView.hidden = true;

    const scrim = document.createElement("div");
    scrim.className = "sb-screen-choose-workout__scrim";
    scrim.hidden = true;
    const dialog = document.createElement("sb-dialog-form") as DialogForm;
    scrim.append(dialog);

    // The import refusal dialog carries its own scrim (SYNC-17): it can open
    // while the WKT-13 library-error dialog is dismissed or present.
    const importScrim = document.createElement("div");
    importScrim.className = "sb-screen-choose-workout__scrim sb-screen-choose-workout__import-scrim";
    importScrim.hidden = true;
    const importDialog = document.createElement("sb-dialog-form") as DialogForm;
    importScrim.append(importDialog);

    this.replaceChildren(header, body, errorView, tabBar, scrim, importScrim);

    // The shared unfinished-ride offer (issue 462 finding 11); attached in place of
    // the library (or the wide layout) only while an unfinished ride waits.
    const offer = document.createElement("sb-unfinished-ride-offer") as SbUnfinishedRideOffer;

    this.#parts = {
      header,
      body,
      library,
      importBar,
      importButton,
      yourRows,
      yourEmpty,
      slots,
      errorView,
      scrim,
      dialog,
      importScrim,
      importDialog,
      tabBar,
      offer
    };
    return this.#parts;
  }

  private ensureDetail(): DetailParts {
    if (this.#detailParts !== null) return this.#detailParts;

    const root = document.createElement("section");
    root.className = "sb-screen-choose-workout__detail";

    const content = document.createElement("div");
    content.className = "sb-screen-choose-workout__detail-content";

    const profile = document.createElement("sb-workout-profile") as WorkoutProfile;
    profile.classList.add("sb-screen-choose-workout__detail-profile");
    profile.mode = "full";

    const controls = document.createElement("div");
    controls.className = "sb-screen-choose-workout__controls";
    controls.hidden = true;
    const stepper = document.createElement("sb-stepper") as Stepper;
    controls.append(stepper);

    const derived = document.createElement("div");
    derived.className = "sb-screen-choose-workout__derived";
    const derivedLabel = document.createElement("span");
    derivedLabel.className = "sb-screen-choose-workout__derived-label";
    derivedLabel.textContent = t("screens.chooseWorkout.durationLabel");
    const derivedValue = document.createElement("span");
    derivedValue.className = "sb-screen-choose-workout__derived-value";
    derived.append(derivedLabel, derivedValue);

    // Operator decision 2026-12-20: the repeat stepper (left) and the derived
    // duration (right) share one row — the caption `from the repeat count` is
    // gone (WKT-07 amended).
    const setup = document.createElement("div");
    setup.className = "sb-screen-choose-workout__setup";
    setup.append(controls, derived);

    // Issue #656 (operator finding 2 on v0.1.27): the estimate card carries no
    // `Estimate · no ride yet` section label any more — the two cells (Duration
    // / Work) are the whole card.
    const estimate = document.createElement("div");
    estimate.className = "sb-screen-choose-workout__estimate";
    const estimateRow = document.createElement("div");
    estimateRow.className = "sb-screen-choose-workout__estimate-row";

    const durationCell = document.createElement("div");
    durationCell.className = "sb-screen-choose-workout__estimate-cell";
    durationCell.dataset.estimate = "duration";
    const durationName = document.createElement("span");
    durationName.className = "sb-screen-choose-workout__estimate-label";
    durationName.textContent = t("screens.chooseWorkout.estimateDuration");
    const estimateDuration = document.createElement("span");
    estimateDuration.className = "sb-screen-choose-workout__estimate-value";
    durationCell.append(durationName, estimateDuration);

    const workCell = document.createElement("div");
    workCell.className = "sb-screen-choose-workout__estimate-cell";
    workCell.dataset.estimate = "work";
    const workName = document.createElement("span");
    workName.className = "sb-screen-choose-workout__estimate-label";
    workName.textContent = t("screens.chooseWorkout.estimateWork");
    const estimateWork = document.createElement("span");
    estimateWork.className = "sb-screen-choose-workout__estimate-value";
    workCell.append(workName, estimateWork);

    estimateRow.append(durationCell, workCell);
    estimate.append(estimateRow);

    // ISSUE-439: the compact detail ends with the `Choose` primary (after the
    // estimate block); attachDetail appends it in compact only — the wide
    // detail panel keeps the LaptopShell footer primary (ISSUE-270).
    content.append(profile, setup, estimate);
    const choose = document.createElement("sb-button-primary") as ButtonPrimary;
    choose.classList.add("sb-screen-choose-workout__detail-choose");
    choose.applyProps({
      label: t("screens.chooseWorkout.choose"),
      action: CHOOSE_WORKOUT_ACTIONS.choose,
      disabled: true
    });

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-choose-workout__detail-error");
    errorView.hidden = true;

    root.append(content, errorView);
    this.#detailParts = {
      root,
      content,
      profile,
      controls,
      stepper,
      derivedValue,
      estimateDuration,
      estimateWork,
      choose,
      errorView
    };
    return this.#detailParts;
  }

  /**
   * The wide L01 composition box (UI-18): one content column holding the
   * library list and, when a row is opened, the detail panel beside it
   * (`data-detail="true"`, 640 + 488 at 1440 per laptop-screens.md).
   */
  private ensureWideParts(): WideParts {
    if (this.#wideParts !== null) return this.#wideParts;
    const layout = document.createElement("div");
    layout.className = "sb-screen-choose-workout__wide-layout";
    layout.dataset.detail = "false";
    const list = document.createElement("div");
    list.className = "sb-screen-choose-workout__wide-list";
    const detail = document.createElement("aside");
    detail.className = "sb-screen-choose-workout__wide-detail";
    detail.hidden = true;
    layout.append(list, detail);
    this.#wideParts = { layout, list, detail };
    return this.#wideParts;
  }

  private readonly onAction = (event: Event): void => {
    // Our own re-emit (the route-carrying sb-action) bubbles back to the
    // host; ignore it so the screen never answers itself. A shell-forwarded
    // footer primary arrives with the same screen target but carries no
    // `route` (ISSUE-270: the footer Choose must reach the action below).
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    if (event.target === this && "route" in detail) return;
    const name = (detail as { name?: unknown }).name;
    const blocked = this.unfinishedRideId !== null;
    this.dispatchAction(name, event, blocked);
  };

  private dispatchAction(name: unknown, event: Event, blocked: boolean): void {
    switch (name) {
      case UNFINISHED_OFFER_ACTIONS.resume:
        // While an unfinished ride waits the offer is the one start path
        // (issue 462 finding 11): Resume carries the waiting ride id to the shell.
        this.emit("sb-action", {
          name: UNFINISHED_OFFER_ACTIONS.resume,
          route: "workout",
          rideId: this.unfinishedRideId
        });
        break;
      case UNFINISHED_OFFER_ACTIONS.startFresh:
        this.emit("sb-action", { name: UNFINISHED_OFFER_ACTIONS.startFresh, route: "choose" });
        break;
      case CHOOSE_WORKOUT_ACTIONS.open:
        this.handleOpenAction(event, blocked);
        break;
      case CHOOSE_WORKOUT_ACTIONS.repeatDown:
        this.handleRepeatAction(-1, blocked);
        break;
      case CHOOSE_WORKOUT_ACTIONS.repeatUp:
        this.handleRepeatAction(1, blocked);
        break;
      case CHOOSE_WORKOUT_ACTIONS.choose:
        this.handleChooseAction(blocked);
        break;
      case CHOOSE_WORKOUT_ACTIONS.retry:
        this.retry?.();
        break;
      case CHOOSE_WORKOUT_ACTIONS.retryDetail:
        this.handleRetryDetail();
        break;
      case CHOOSE_WORKOUT_ACTIONS.dismissLibraryError:
        this.#libraryError = null;
        this.requestRender();
        break;
      case CHOOSE_WORKOUT_ACTIONS.import:
        this.handleImportAction(blocked);
        break;
      case CHOOSE_WORKOUT_ACTIONS.dismissImportRefusal:
        this.#imports = null;
        this.requestRender();
        break;
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  }

  private handleOpenAction(event: Event, blocked: boolean): void {
    if (blocked) return;
    const target = event.target as HTMLElement | null;
    const row = target?.closest<HTMLElement>("[data-workout-id]") ?? null;
    const id = row?.dataset.workoutId ?? null;
    if (id !== null) this.toggleRow(id);
  }

  private handleRepeatAction(delta: 1 | -1, blocked: boolean): void {
    if (blocked) return;
    this.stepRepeat(delta);
  }

  private handleChooseAction(blocked: boolean): void {
    if (blocked) return;
    this.emit("sb-action", {
      name: CHOOSE_WORKOUT_ACTIONS.choose,
      route: "preRide",
      workoutId: this.#preRide?.workoutId ?? this.#activeId
    });
  }

  private handleRetryDetail(): void {
    if (this.#activeId !== null) this.openRow(this.#activeId);
  }

  private handleImportAction(blocked: boolean): void {
    if (blocked) return;
    this.runImport();
  }
}

if (!customElements.get("sb-screen-choose-workout")) {
  customElements.define("sb-screen-choose-workout", ScreenChooseWorkout);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenChooseWorkout | null = null;
let refresh: MountedRefresh | null = null;

function load(screen: ScreenChooseWorkout): void {
  workoutLibrary().then(
    (dto) => {
      if (active === screen) screen.dto = dto;
    },
    (error: unknown) => {
      if (active === screen) screen.error = toErrorDto(error);
    }
  );
  // issue 462 finding 11: the same mount reads the unfinished-ride gate, tolerant —
  // a failed home read never becomes a library error.
  void fetchUnfinishedRideId().then((rideId) => {
    if (active === screen) screen.unfinishedRideId = rideId;
  });
}

/** Render the choose screen into the shell's screen host and fetch its read. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-choose-workout") as ScreenChooseWorkout;
  screen.className = "sb-screen sb-screen-choose-workout";
  screen.dataset.route = ctx.route;
  screen.retry = () => load(screen);
  screen.setHeader = ctx.setHeader ?? null;
  screen.setFooterAction = ctx.setFooterAction ?? null;
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
  load(screen);
  refresh?.stop();
  refresh = createMountedRefresh(
    workoutLibrary,
    () => screen.dto,
    (dto) => screen.applyRefreshed(dto)
  );
  refresh.start();
}

/** Accept a WorkoutLibraryDto the shell or a test delivers. */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as WorkoutLibraryDto;
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  refresh?.stop();
  refresh = null;
  active.retry = null;
  active.setFooterAction?.("", "", false);
  active.setFooterAction = null;
  active.remove();
  active = null;
}
