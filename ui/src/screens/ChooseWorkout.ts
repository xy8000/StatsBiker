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
//     duration, block count and repeat count, the `Preselected` marker on the
//     DTO's `preselectedId`) over the generated thumbnail profile of UI-08
//     (`<sb-workout-profile mode="thumbnail">`, WKT-03/05 — no stored image).
//
// Tapping a row opens the detail block in place, under that row. The detail
// renders from the `PreRideDto` the `choose_workout` command answers with — the
// plan that will execute (WKT-10):
//   - the full profile (`<sb-workout-profile mode="full">`, WKT-04);
//   - the repeat `Stepper` (one whole block per press, bounded by the DTO's
//     `repeat.min` / `repeat.max` — 1..99, a disabled control at the bound and
//     no error text, WKT-06/08); every press calls `set_repeats` and the
//     returned DTO re-renders the block in one pass (WKT-10);
//   - the derived duration (`from the repeat count`, WKT-07 — there is no
//     duration control) and the estimate block: duration and total work in kJ,
//     no load figure (Q18 = a; WKT-09);
//   - `Choose` (tap 2) — ButtonPrimary — which emits ONE routed `sb-action`
//     `{ name: "choose", route: "preRide", workoutId }` (PLT-15).
// A template without a repeat group shows no stepper and its `repeat.count`
// stays the DTO's.
//
// The library-error dialog (WKT-13) is a `DialogForm` under a scrim over the
// still-visible library; it carries the count only: `Could not load N files`
// over `N of M templates` and one `OK`, never a per-file reason.
//
// Recorded contract conflict — the library counts: WKT-13's dialog needs the
// number of failed files and the template total, but RC-01's
// `WorkoutLibraryDto` carries only `yourWorkouts`, `slots` and
// `preselectedId`; BE-23's card promises `loadedCount`/`failedCount` on that
// DTO. The screen exposes them as its `libraryError` property (the future
// source is BE-23's DTO) and a follow-up card tracks adding the fields and
// wiring the screen to them; until then `mount` leaves it null.
//
// Recorded contract conflict — no profile on `PreRideDto`: the detail must
// redraw the full profile after a repeat change (WKT-06/10), but the DTO the
// `set_repeats` / `choose_workout` commands return carries `plan.blocks`
// (targets) and `repeat` (count/min/max) — no `WorkoutProfileDto` and no
// repeat-group span. `profileFromPreRide` builds the render-ready profile from
// that plan in ONE exported function (the same projection sb-ipc's
// `profile_dto` does: `% FTP` × 10, absolute watts half-up against `ftpW`, a
// ramp as the ceil-mean of its endpoints) and scales the group span the
// template's own profile carries; the follow-up card tracks moving it into
// sb-ipc.

import "./ChooseWorkout.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { DialogForm } from "../components/DialogForm";
import { EmptyState } from "../components/EmptyState";
import { ListTile } from "../components/ListTile";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { Stepper } from "../components/Stepper";
import { t, type StringKey } from "../copy/strings";
import {
  chooseWorkout,
  setRepeats,
  toErrorDto,
  workoutLibrary,
  type ErrorDto,
  type PreRideDto,
  type ProfileBlockDto,
  type ProfileRepeatDto,
  type TargetDto,
  type TargetValueDto,
  type WorkoutLibraryDto,
  type WorkoutProfileDto,
  type WorkoutSummaryDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { formatDuration, formatKj } from "../lib/format";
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
  dismissLibraryError: "dismissLibraryError"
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
 * dialog's `N of M templates` is the sum of the two. The fields are BE-23's
 * names for the DTO extension recorded in the header comment.
 */
export interface LibraryError {
  readonly failedCount: number;
  readonly loadedCount: number;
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

function findSummary(library: WorkoutLibraryDto | null, id: string): WorkoutSummaryDto | null {
  if (library === null) return null;
  return allSummaries(library).find((row) => row.id === id) ?? null;
}

/** One target value as per-mille of FTP (mirrors sb-ipc's `target_permille`). */
function targetPermille(value: TargetValueDto, ftpW: number): number {
  if (value.kind === "percentFtp") return Math.round(value.percent * 10);
  const ftp = Math.floor(ftpW);
  if (!Number.isFinite(ftp) || ftp <= 0) return 0;
  const watts = Number(value.watts);
  if (!Number.isFinite(watts)) return 0;
  return Math.floor((watts * 1000 + Math.floor(ftp / 2)) / ftp);
}

/** The block's chart height: a power target as per-mille, a ramp as its mean. */
function blockPermille(target: TargetDto, ftpW: number): number {
  if (target.kind === "power") return targetPermille(target.value, ftpW);
  const low = targetPermille(target.from, ftpW);
  const high = targetPermille(target.to, ftpW);
  return Math.ceil((low + high) / 2);
}

/**
 * Build the render-ready profile of the chosen plan from the `PreRideDto`
 * (recorded contract conflict: the DTO carries the plan, not a
 * `WorkoutProfileDto` — see the header comment). The template's own profile
 * supplies the repeat group's position and the number of blocks that follow
 * it; the group's span in the new plan is every block between those — read
 * off the DTO's own block list, never guessed from the repeat count.
 */
export function profileFromPreRide(
  preRide: PreRideDto,
  template: WorkoutSummaryDto
): WorkoutProfileDto {
  const blocks: ProfileBlockDto[] = preRide.plan.blocks.map((block) => ({
    index: block.index,
    label: block.label,
    kind: block.kind,
    durationS: block.durationS,
    heightPermille: blockPermille(block.target, preRide.ftpW),
    cadenceRpm: block.cadenceRpm
  }));

  const span = template.profile.repeat;
  const count = preRide.plan.repeatCount;
  let repeat: ProfileRepeatDto | null = null;
  if (span !== null && count !== null) {
    const after = Math.max(
      0,
      template.profile.blocks.length - (span.firstIndex + span.blockCount)
    );
    const blockCount = preRide.plan.blocks.length - span.firstIndex - after;
    if (blockCount > 0) {
      repeat = { firstIndex: span.firstIndex, blockCount, times: count };
    }
  }
  return { blocks, repeat };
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

interface ChooseParts {
  readonly header: ScreenHeaderPhone;
  readonly body: HTMLDivElement;
  readonly library: HTMLDivElement;
  readonly yourRows: HTMLUListElement;
  readonly yourEmpty: HTMLParagraphElement;
  readonly slots: SlotParts[];
  readonly errorView: EmptyState;
  readonly scrim: HTMLDivElement;
  readonly dialog: DialogForm;
}

export class ScreenChooseWorkout extends SbElement {
  #dto: WorkoutLibraryDto | null = null;
  #error: ErrorDto | null = null;
  #libraryError: LibraryError | null = null;
  #activeId: string | null = null;
  #preRide: PreRideDto | null = null;
  #detailError: ErrorDto | null = null;

  #openToken = 0;
  #repeatInFlight = false;

  #parts: ChooseParts | null = null;
  #detailParts: DetailParts | null = null;
  #renderedDto: WorkoutLibraryDto | null = null;

  /** Called when the read error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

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
    this.requestRender();
  }

  /** The failed library read, or null. */
  get error(): ErrorDto | null {
    return this.#error;
  }

  set error(value: ErrorDto | null) {
    this.#error = value;
    this.requestRender();
  }

  /** The WKT-13 count the library-error dialog shows, or null (no dialog). */
  get libraryError(): LibraryError | null {
    return this.#libraryError;
  }

  set libraryError(value: LibraryError | null) {
    this.#libraryError = value;
    this.requestRender();
  }

  /** The row whose detail block is open, or null. */
  get activeWorkoutId(): string | null {
    return this.#activeId;
  }

  /** The `PreRideDto` of the open detail (the plan the detail renders), or null. */
  get preRide(): PreRideDto | null {
    return this.#preRide;
  }

  protected render(): void {
    this.classList.add("sb-screen-choose-workout");
    const parts = this.ensureParts();

    if (this.#error !== null) {
      parts.body.hidden = true;
      parts.errorView.hidden = false;
      parts.errorView.applyProps({
        title: t("app.error.title"),
        body: `${t("app.error.body")} (${this.#error.message})`,
        actionLabel: t("app.error.retry"),
        actionName: CHOOSE_WORKOUT_ACTIONS.retry
      });
      this.renderDetail();
      this.renderDialog();
      return;
    }

    parts.errorView.hidden = true;
    if (this.#dto === null) {
      parts.body.hidden = true;
      this.renderDetail();
      this.renderDialog();
      return;
    }

    parts.body.hidden = false;
    if (this.#dto !== this.#renderedDto) {
      this.buildLibrary(this.#dto);
      this.#renderedDto = this.#dto;
    }
    this.renderDetail();
    this.renderDialog();
  }

  // ---- library list -------------------------------------------------------

  private buildLibrary(dto: WorkoutLibraryDto): void {
    const parts = this.ensureParts();
    const preselectedId = dto.preselectedId;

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
    item.setAttribute("data-workout-id", summary.id);
    item.setAttribute("data-preselected", preselected ? "true" : "false");
    item.setAttribute("data-open", "false");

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

    item.append(tile, thumb);
    return item;
  }

  // ---- detail block -------------------------------------------------------

  private renderDetail(): void {
    const activeId = this.#activeId;
    const preRide = this.#preRide;

    const detail = this.ensureDetail();
    if (activeId === null || (preRide === null && this.#detailError === null)) {
      detail.root.remove();
      return;
    }

    const row = this.findRow(activeId);
    if (row === null) {
      detail.root.remove();
      return;
    }

    this.markOpen(activeId);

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
      row.append(detail.root);
      return;
    }

    detail.errorView.hidden = true;
    detail.content.hidden = false;

    const template = findSummary(this.#dto, activeId);
    detail.profile.profile =
      template === null ? { blocks: [], repeat: null } : profileFromPreRide(preRide, template);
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
        bounds: `${control.min} – ${control.max}`,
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

    row.append(detail.root);
  }

  private markOpen(activeId: string): void {
    const parts = this.#parts;
    if (parts === null) return;
    for (const row of parts.library.querySelectorAll<HTMLElement>(
      ".sb-screen-choose-workout__row"
    )) {
      row.setAttribute("data-open", row.getAttribute("data-workout-id") === activeId ? "true" : "false");
    }
  }

  private findRow(activeId: string): HTMLElement | null {
    const parts = this.#parts;
    if (parts === null) return null;
    for (const row of parts.library.querySelectorAll<HTMLElement>(
      ".sb-screen-choose-workout__row"
    )) {
      if (row.getAttribute("data-workout-id") === activeId) return row;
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

    const yourGroup = document.createElement("section");
    yourGroup.className = "sb-screen-choose-workout__group";
    yourGroup.setAttribute("data-group", "your-workouts");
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
      root.setAttribute("data-slot", String(minutes));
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

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-choose-workout__error");
    errorView.hidden = true;

    const scrim = document.createElement("div");
    scrim.className = "sb-screen-choose-workout__scrim";
    scrim.hidden = true;
    const dialog = document.createElement("sb-dialog-form") as DialogForm;
    scrim.append(dialog);

    this.replaceChildren(header, body, errorView, scrim);
    this.#parts = {
      header,
      body,
      library,
      yourRows,
      yourEmpty,
      slots,
      errorView,
      scrim,
      dialog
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
    const derivedCaption = document.createElement("span");
    derivedCaption.className = "sb-screen-choose-workout__derived-caption";
    derivedCaption.textContent = t("screens.chooseWorkout.durationCaption");
    derived.append(derivedLabel, derivedValue, derivedCaption);

    const estimate = document.createElement("div");
    estimate.className = "sb-screen-choose-workout__estimate";
    const estimateLabel = document.createElement("sb-section-label") as SectionLabel;
    estimateLabel.applyProps({ label: t("screens.chooseWorkout.estimateLabel") });
    const estimateRow = document.createElement("div");
    estimateRow.className = "sb-screen-choose-workout__estimate-row";

    const durationCell = document.createElement("div");
    durationCell.className = "sb-screen-choose-workout__estimate-cell";
    durationCell.setAttribute("data-estimate", "duration");
    const durationName = document.createElement("span");
    durationName.className = "sb-screen-choose-workout__estimate-label";
    durationName.textContent = t("screens.chooseWorkout.estimateDuration");
    const estimateDuration = document.createElement("span");
    estimateDuration.className = "sb-screen-choose-workout__estimate-value";
    durationCell.append(durationName, estimateDuration);

    const workCell = document.createElement("div");
    workCell.className = "sb-screen-choose-workout__estimate-cell";
    workCell.setAttribute("data-estimate", "work");
    const workName = document.createElement("span");
    workName.className = "sb-screen-choose-workout__estimate-label";
    workName.textContent = t("screens.chooseWorkout.estimateWork");
    const estimateWork = document.createElement("span");
    estimateWork.className = "sb-screen-choose-workout__estimate-value";
    workCell.append(workName, estimateWork);

    estimateRow.append(durationCell, workCell);
    estimate.append(estimateLabel, estimateRow);

    const choose = document.createElement("sb-button-primary") as ButtonPrimary;
    choose.applyProps({
      label: t("screens.chooseWorkout.choose"),
      action: CHOOSE_WORKOUT_ACTIONS.choose
    });

    content.append(profile, controls, derived, estimate, choose);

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

  private readonly onAction = (event: Event): void => {
    // Our own re-emit (the route-carrying sb-action) bubbles back to the
    // host; ignore it so the screen never answers itself.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;

    switch (name) {
      case CHOOSE_WORKOUT_ACTIONS.open: {
        const target = event.target as HTMLElement | null;
        const row = target?.closest<HTMLElement>("[data-workout-id]") ?? null;
        const id = row?.getAttribute("data-workout-id") ?? null;
        if (id !== null) this.toggleRow(id);
        break;
      }
      case CHOOSE_WORKOUT_ACTIONS.repeatDown:
        this.stepRepeat(-1);
        break;
      case CHOOSE_WORKOUT_ACTIONS.repeatUp:
        this.stepRepeat(1);
        break;
      case CHOOSE_WORKOUT_ACTIONS.choose:
        this.emit("sb-action", {
          name: CHOOSE_WORKOUT_ACTIONS.choose,
          route: "preRide",
          workoutId: this.#preRide?.workoutId ?? this.#activeId
        });
        break;
      case CHOOSE_WORKOUT_ACTIONS.retry:
        this.retry?.();
        break;
      case CHOOSE_WORKOUT_ACTIONS.retryDetail: {
        if (this.#activeId !== null) this.openRow(this.#activeId);
        break;
      }
      case CHOOSE_WORKOUT_ACTIONS.dismissLibraryError:
        this.#libraryError = null;
        this.requestRender();
        break;
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  };
}

if (!customElements.get("sb-screen-choose-workout")) {
  customElements.define("sb-screen-choose-workout", ScreenChooseWorkout);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenChooseWorkout | null = null;

function load(screen: ScreenChooseWorkout): void {
  workoutLibrary().then(
    (dto) => {
      if (active === screen) screen.dto = dto;
    },
    (error: unknown) => {
      if (active === screen) screen.error = toErrorDto(error);
    }
  );
}

/** Render the choose screen into the shell's screen host and fetch its read. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-choose-workout") as ScreenChooseWorkout;
  screen.className = "sb-screen sb-screen-choose-workout";
  screen.setAttribute("data-route", ctx.route);
  screen.retry = () => load(screen);
  active = screen;
  root.replaceChildren(screen);
  load(screen);
}

/** Accept a WorkoutLibraryDto the shell or a test delivers. */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as WorkoutLibraryDto;
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  active.retry = null;
  active.remove();
  active = null;
}
