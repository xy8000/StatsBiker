// <sb-screen-home> — 01 Home (plan §3 order 11, UI-07).
//
// What the screen renders (from the one HomeDto read of RC-01):
//   - the contract ScreenHeaderPhone with the title and the settings glyph in
//     its trailing slot — the gear opens the `settings` route (UI-24, Q27 = a);
//   - `Start workout` (ButtonPrimary, tap 1) and `Free ride` (ButtonSecondary,
//     only when the DTO offers it) — each emits one `sb-action` whose detail
//     carries the route: `choose` for Start workout, `workout` with
//     `freeRide: true` for Free ride (PLT-15, WKT-26, NFR-31);
//   - the planned-today entry (WKT-20) when `plannedToday` is non-empty: the
//     first entry as a ListTile whose action opens the chooser (route
//     `choose`), marked `Preselected` when it is the DTO's `preselectedId`
//     (§8.6: the chooser opens with it highlighted);
//   - the remembered-devices status line (DEV-11): one ListTile per device
//     line (name, role, state) plus, for every metric no ready line supplies,
//     the §8.6 "not connected — 1 more step" sentence — the same rule RC-02's
//     `missing_metrics` applies on the pre-ride check (control, power, cadence,
//     heartRate, in that order);
//   - the unfinished-ride offer (`<sb-unfinished-ride-offer>`, DATA-01) only
//     when `unfinishedRideId` is set: the FIRST block of the content, above
//     Start workout / planned / devices (issue 462 finding 11) — `Resume` (route
//     `workout`, the ride id in the detail) and `Start fresh` (route `choose`,
//     the workout stays pre-selected, §8.6); while it waits, the start
//     entries are disabled (`canFreeRide` is already false);
//   - the phone tab bar (UI-24, Q27 = a) as the last block of the compact
//     composition, with Home active: the non-contract `<sb-tab-bar>` module
//     of `ui/src/lib/tabBar.ts`, also drawn on `history`.
//
// State lives in the module: `mount(root, ctx)` creates the `<sb-screen-home>`
// element, fills it from `homeState()` and keeps the one read per mount;
// `update(dto)` accepts a HomeDto the shell or a test delivers; `unmount()`
// drops the element and ignores a late answer. The screen never computes a
// domain figure (ADR-0006) — it formats the DTO and composes contract
// components only.

import "./Home.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { EmptyState } from "../components/EmptyState";
import { ListTile } from "../components/ListTile";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { t, type StringKey } from "../copy/strings";
import {
  homeState,
  toErrorDto,
  type DeviceLineDto,
  type ErrorDto,
  type HomeDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { contentionNote, deviceLimitNote } from "../lib/contention";
import { formatDuration } from "../lib/format";
import { deviceRoleLabel, deviceStateBusy, deviceStateLabel } from "../lib/deviceStatus";
import { SbTabBar } from "../lib/tabBar";
import { SbUnfinishedRideOffer } from "../lib/unfinishedRideOffer";
import type { ScreenContext } from "./screen";

/** The sb-action names the home screen handles (and the shell may observe). */
export const HOME_ACTIONS = {
  start: "startWorkout",
  freeRide: "freeRide",
  openPlanned: "openPlanned",
  resume: "resume",
  startFresh: "startFresh",
  retry: "retry"
} as const;

const SETTINGS_ACTION = "settings";

/** The metrics a ready device line supplies, in the fixed §8.6 order. */
export type RequiredMetric = "control" | "power" | "cadence" | "heartRate";

const REQUIRED_METRICS: readonly {
  readonly metric: RequiredMetric;
  readonly supplies: (line: DeviceLineDto) => boolean;
  readonly key: StringKey;
}[] = [
  { metric: "control", supplies: (line) => line.control, key: "screens.home.missing.control" },
  { metric: "power", supplies: (line) => line.power, key: "screens.home.missing.power" },
  { metric: "cadence", supplies: (line) => line.cadence, key: "screens.home.missing.cadence" },
  {
    metric: "heartRate",
    supplies: (line) => line.heartRate,
    key: "screens.home.missing.heartRate"
  }
];

/**
 * The metrics no ready device line supplies (§8.6 "3 + 1"), mirroring
 * RC-02's `missing_metrics`: only a `ready` line counts as supplying a
 * capability, and the order is control, power, cadence, heartRate.
 */
export function missingMetrics(devices: readonly DeviceLineDto[]): RequiredMetric[] {
  const supplied = (supplies: (line: DeviceLineDto) => boolean): boolean =>
    devices.some((line) => line.ready && supplies(line));
  return REQUIRED_METRICS.filter((entry) => !supplied(entry.supplies)).map(
    (entry) => entry.metric
  );
}

interface HomeParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  actions: HTMLDivElement;
  start: ButtonPrimary;
  freeRide: ButtonSecondary;
  planned: HTMLElement;
  plannedTile: ListTile;
  devices: HTMLElement;
  contention: HTMLParagraphElement;
  deviceList: HTMLUListElement;
  missing: HTMLDivElement;
  offer: SbUnfinishedRideOffer;
  errorView: EmptyState;
}

export class ScreenHome extends SbElement {
  #dto: HomeDto | null = null;
  #error: ErrorDto | null = null;
  #parts: HomeParts | null = null;

  /** Called when the error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  /** The HomeDto the screen renders, or null while the read is in flight. */
  get dto(): HomeDto | null {
    return this.#dto;
  }

  set dto(value: HomeDto | null) {
    this.#dto = value;
    if (value !== null) this.#error = null;
    this.requestRender();
  }

  /** The failed home read, or null. */
  get error(): ErrorDto | null {
    return this.#error;
  }

  set error(value: ErrorDto | null) {
    this.#error = value;
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-screen-home");
    const parts = this.ensureParts();

    if (this.#error !== null) {
      parts.body.hidden = true;
      parts.errorView.hidden = false;
      parts.errorView.applyProps({
        title: t("app.error.title"),
        body: `${t("app.error.body")} (${this.#error.message})`,
        actionLabel: t("app.error.retry"),
        actionName: HOME_ACTIONS.retry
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
    this.renderDto(parts, dto);
  }

  private renderDto(parts: HomeParts, dto: HomeDto): void {
    // An unfinished ride waiting (issue 462 finding 11): the offer is the one start
    // path — Resume or Start fresh — and the start entries stay inoperable
    // until it is resolved (the core refuses `go`/`start_free_ride` anyway).
    const blocked = dto.unfinishedRideId !== null;
    parts.start.disabled = blocked;
    this.applyFreeRide(parts, dto, blocked);

    // The planned-today entry (WKT-20): the first entry, marked when it is the
    // DTO's preselectedId (§8.6). An entry whose template is gone from the
    // library stays listed as `Unavailable` and carries no action — it is
    // shown, never choosable (BE-24). While an unfinished ride waits, tapping
    // the entry opens nothing either (it leads into the chooser).
    const entry = dto.plannedToday[0] ?? null;
    if (entry !== null) this.applyPlannedEntry(parts, dto, entry, blocked);

    // issue 553: the contention suspicion is one page-level hint in the
    // devices block, never repeated under every device line.
    const contention = contentionNote(dto.devices);
    parts.contention.hidden = contention === null;
    parts.contention.textContent = contention?.label ?? "";
    parts.contention.setAttribute("data-contention", contention?.word ?? "");

    parts.deviceList.replaceChildren(
      ...dto.devices.map((device) => this.createDeviceLine(device))
    );

    const missing = missingMetrics(dto.devices);
    parts.missing.replaceChildren(...missing.map((metric) => this.createMissingLine(metric)));

    this.composeBlocks(parts, dto, entry);
  }

  private applyFreeRide(parts: HomeParts, dto: HomeDto, blocked: boolean): void {
    // Free ride is offered only when the DTO says so (WKT-26).
    if (dto.canFreeRide) {
      if (!parts.actions.contains(parts.freeRide)) parts.actions.append(parts.freeRide);
    } else {
      parts.freeRide.remove();
    }
    parts.freeRide.disabled = blocked;
  }

  private applyPlannedEntry(
    parts: HomeParts,
    dto: HomeDto,
    entry: NonNullable<HomeDto["plannedToday"][number]>,
    blocked: boolean
  ): void {
    const preselected =
      entry.available && dto.preselectedId !== null && entry.workoutId === dto.preselectedId;
    parts.plannedTile.action = entry.available && !blocked ? HOME_ACTIONS.openPlanned : "";
    parts.plannedTile.applyProps({
      title: entry.name,
      meta: this.plannedMeta(entry),
      status: this.plannedStatus(entry, preselected)
    });
  }

  private plannedMeta(entry: HomeDto["plannedToday"][number]): string {
    return entry.available
      ? `${t("screens.home.today")} · ${formatDuration(entry.durationS * 1000)}`
      : t("screens.home.today");
  }

  private plannedStatus(entry: HomeDto["plannedToday"][number], preselected: boolean): string {
    if (!entry.available) return t("screens.home.unavailable");
    if (preselected) return t("screens.home.preselected");
    return "";
  }

  private composeBlocks(
    parts: HomeParts,
    dto: HomeDto,
    entry: HomeDto["plannedToday"][number] | null
  ): void {
    // Fixed block order; an optional block is attached only when its data is
    // present, so a hidden stale entry never lingers in the DOM. The
    // unfinished-ride offer is the FIRST block (issue 462 finding 11): the waiting
    // ride sits above Start workout, the planned entry and the devices.
    const blocks: HTMLElement[] = [];
    if (dto.unfinishedRideId !== null) {
      parts.offer.rideId = dto.unfinishedRideId;
      blocks.push(parts.offer);
    }
    blocks.push(parts.actions);
    if (entry !== null) blocks.push(parts.planned);
    blocks.push(parts.devices);
    parts.body.replaceChildren(...blocks);
  }

  private createDeviceLine(device: DeviceLineDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-home__device";
    item.setAttribute("data-role", device.role);
    item.setAttribute("data-state", device.state);
    item.setAttribute("data-ready", device.ready ? "true" : "false");

    const tile = document.createElement("sb-list-tile") as ListTile;
    tile.applyProps({
      title: device.name,
      meta: deviceRoleLabel(device.role),
      status: deviceStateLabel(device.state),
      statusBusy: deviceStateBusy(device.state)
    });
    item.append(tile);
    const limit = deviceLimitNote(device);
    if (limit !== "") {
      const line = document.createElement("p");
      line.className = "sb-screen-home__device-note";
      line.textContent = limit;
      item.append(line);
    }
    return item;
  }

  private createMissingLine(metric: RequiredMetric): HTMLParagraphElement {
    const entry = REQUIRED_METRICS.find((candidate) => candidate.metric === metric);
    const line = document.createElement("p");
    line.className = "sb-screen-home__missing-line";
    line.setAttribute("data-metric", metric);

    const dot = document.createElement("span");
    dot.className = "sb-screen-home__missing-dot";
    dot.setAttribute("aria-hidden", "true");

    const text = document.createElement("span");
    text.className = "sb-screen-home__missing-text";
    text.textContent = entry === undefined ? metric : t(entry.key);

    line.append(dot, text);
    return line;
  }

  private ensureParts(): HomeParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-home__header");
    header.applyProps({
      title: t("screens.home.title"),
      back: false,
      actionLabel: t("screens.home.settings"),
      actionName: SETTINGS_ACTION
    });

    const body = document.createElement("div");
    body.className = "sb-screen-home__body";

    const actions = document.createElement("div");
    actions.className = "sb-screen-home__actions";

    const start = document.createElement("sb-button-primary") as ButtonPrimary;
    start.applyProps({ label: t("screens.home.startWorkout"), action: HOME_ACTIONS.start });

    const freeRide = document.createElement("sb-button-secondary") as ButtonSecondary;
    freeRide.applyProps({ label: t("screens.home.freeRide"), action: HOME_ACTIONS.freeRide });

    actions.append(start, freeRide);

    const planned = document.createElement("section");
    planned.className = "sb-screen-home__planned";

    const plannedLabel = document.createElement("sb-section-label") as SectionLabel;
    plannedLabel.applyProps({ label: t("screens.home.plannedLabel") });

    const plannedTile = document.createElement("sb-list-tile") as ListTile;
    plannedTile.action = HOME_ACTIONS.openPlanned;

    planned.append(plannedLabel, plannedTile);

    const devices = document.createElement("section");
    devices.className = "sb-screen-home__devices";

    const devicesLabel = document.createElement("sb-section-label") as SectionLabel;
    devicesLabel.applyProps({ label: t("screens.home.devicesLabel") });

    const deviceList = document.createElement("ul");
    deviceList.className = "sb-screen-home__device-list";

    // issue 553: one page-level contention hint under the devices label.
    const contention = document.createElement("p");
    contention.className = "sb-screen-home__contention-note";
    contention.hidden = true;

    const missing = document.createElement("div");
    missing.className = "sb-screen-home__missing";

    devices.append(devicesLabel, contention, deviceList, missing);

    // The shared unfinished-ride offer (issue 462 finding 11): one block for every
    // start path, mounted here only while `dto.unfinishedRideId !== null`.
    const offer = document.createElement("sb-unfinished-ride-offer") as SbUnfinishedRideOffer;

    body.append(actions);

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-home__error");
    errorView.hidden = true;

    // The phone tab bar (UI-24, Q27 = a): the four-slot non-contract bar at
    // the bottom of the compact composition, Home active.
    const tabBar = document.createElement("sb-tab-bar") as SbTabBar;
    tabBar.active = "home";

    this.replaceChildren(header, body, errorView, tabBar);
    this.#parts = {
      header,
      body,
      actions,
      start,
      freeRide,
      planned,
      plannedTile,
      devices,
      contention,
      deviceList,
      missing,
      offer,
      errorView
    };
    return this.#parts;
  }

  private readonly onAction = (event: Event): void => {
    // Our own re-emit (the route-carrying sb-action) bubbles back to the
    // host; ignore it so the screen never answers itself.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;

    switch (name) {
      case HOME_ACTIONS.start:
        this.emit("sb-action", { name: HOME_ACTIONS.start, route: "choose" });
        break;
      case HOME_ACTIONS.freeRide:
        // Free ride opens the start step (v0.1.6 operator report 2026-12-20):
        // the step's `Start` and its 5 s countdown run before `start_free_ride`
        // — the shell never starts the ride from this tap.
        this.emit("sb-action", {
          name: HOME_ACTIONS.freeRide,
          route: "freeRideStart"
        });
        break;
      case HOME_ACTIONS.openPlanned: {
        const entry = this.#dto?.plannedToday[0] ?? null;
        this.emit("sb-action", {
          name: HOME_ACTIONS.openPlanned,
          route: "choose",
          workoutId: entry?.workoutId ?? null
        });
        break;
      }
      case HOME_ACTIONS.resume:
        this.emit("sb-action", {
          name: HOME_ACTIONS.resume,
          route: "workout",
          rideId: this.#dto?.unfinishedRideId ?? null
        });
        break;
      case HOME_ACTIONS.startFresh:
        this.emit("sb-action", { name: HOME_ACTIONS.startFresh, route: "choose" });
        break;
      case HOME_ACTIONS.retry:
        this.retry?.();
        break;
      case SETTINGS_ACTION:
        // The header gear opens the settings route (UI-24, Q27 = a).
        this.emit("sb-action", { name: SETTINGS_ACTION, route: "settings" });
        break;
      default:
        break;
    }
  };
}

if (!customElements.get("sb-screen-home")) {
  customElements.define("sb-screen-home", ScreenHome);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenHome | null = null;

function load(screen: ScreenHome): void {
  homeState().then(
    (dto) => {
      if (active === screen) screen.dto = dto;
    },
    (error: unknown) => {
      if (active === screen) screen.error = toErrorDto(error);
    }
  );
}

/** Render the home screen into the shell's screen host and fetch its read. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-home") as ScreenHome;
  screen.className = "sb-screen sb-screen-home";
  screen.setAttribute("data-route", ctx.route);
  screen.retry = () => load(screen);
  active = screen;
  root.replaceChildren(screen);
  load(screen);
}

/** Accept a HomeDto the shell or a test delivers (the read is the screen's own). */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as HomeDto;
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  active.retry = null;
  active.remove();
  active = null;
}
