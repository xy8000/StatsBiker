// <sb-screen-summary> — 05 Summary (plan §3 order 19, UI-15; WKT-23, PLT-16,
// ANA-11, DATA-02).
//
// What the screen renders from the one ride summary read (`ride_summary`):
//   - the contract ScreenHeaderPhone (`Ride complete`, no back) with the
//     `Quit` text action in its trailing slot — present only once the ride is
//     finalised (PLT-16, DATA-02); the action passes the word as the glyph
//     (screen-header-phone: "a text action (the summary's Quit) passes the
//     word as the glyph");
//   - the statistic list one under another (WKT-23): duration, average power,
//     max power, work kJ, cadence, heart rate — `N.A.` when the source was
//     absent (the formatters render N.A. for null, never 0);
//   - the zone distribution: the static `ZoneProgressBar` (one segment per
//     zone Z1 → Z7, 2 px gaps, never under 2 px — style-guide §13 rule 4),
//     the `ZoneLegendItem` key of the bar, one contract `ZoneRow` per zone
//     (`zone · time · share`) and the Sweet Spot "of which" line under the
//     table (`of which SS · mm:ss · nn %`, style-guide §13 rule 9) — never
//     an eighth segment; the line is not attached when `sweetSpot` is null;
//   - the interval table (WKT-23): exactly six columns — Block, Duration,
//     Target W, Avg W, Avg cadence, Avg HR — and NO deviation column; the
//     block is not attached on a free ride (no intervals);
//   - `Done` (ButtonPrimary) as the one primary action in the footer — only
//     once the ride is finalised. `Quit` and `Done` both route to `home`
//     and discard nothing: the ride is already saved (WKT-23).
//
// There is NO export action anywhere on 05 (DATA-05 is v0.2) and no load / NP
// / TSS / gap figure (Q18 = a, DATA-14, WKT-23). The graph, the devices line
// and the sync row are UI-16's blocks of this same screen.
//
// State lives in the module: `mount(root, ctx)` creates the element, fills it
// from `rideSummary()` and keeps the one read per mount; `update(dto)`
// accepts a SummaryDto the shell or a test delivers; `unmount()` drops the
// element and ignores a late answer. The screen never computes a domain
// figure (ADR-0006) — it formats the DTO and composes contract components.

import "./Summary.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { EmptyState } from "../components/EmptyState";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { ZoneLegendItem } from "../components/ZoneLegendItem";
import { ZoneRow } from "../components/ZoneRow";
import { t } from "../copy/strings";
import {
  rideSummary,
  toErrorDto,
  type ErrorDto,
  type SummaryDto,
  type SummaryIntervalDto,
  type SweetSpotDto,
  type ZoneShareDto
} from "../ipc";
import { SbElement } from "../lib/element";
import {
  formatCadence,
  formatDuration,
  formatHeartRate,
  formatKj,
  formatMetricValue,
  formatSharePercent,
  formatWatts,
  formatZoneLabel
} from "../lib/format";
import { ZoneProgressBar, type ZoneSegmentInput } from "../ride/ZoneProgressBar";
import type { ScreenContext } from "./screen";

/** The sb-action names the summary screen handles (and the shell may observe). */
export const SUMMARY_ACTIONS = {
  done: "done",
  quit: "quit",
  retry: "retry"
} as const;

/**
 * The six interval-table columns in WKT-23 order — no deviation column. The
 * visible header is the DSN-05 Blocks-sheet label on the phone; `name` is the
 * full WKT-23 column name, the header's accessible name. `width` is the
 * column's share of the table so the six columns fit the 358 px phone column
 * without a mid-word break (sheet widths: block widest, then the averages).
 */
export const INTERVAL_COLUMNS = [
  { key: "block", labelKey: "screens.summary.column.block", nameKey: "screens.summary.columnName.block", width: "35%" },
  { key: "duration", labelKey: "screens.summary.column.duration", nameKey: "screens.summary.columnName.duration", width: "13%" },
  { key: "targetW", labelKey: "screens.summary.column.targetW", nameKey: "screens.summary.columnName.targetW", width: "17%" },
  { key: "avgW", labelKey: "screens.summary.column.avgW", nameKey: "screens.summary.columnName.avgW", width: "15%" },
  { key: "avgCadence", labelKey: "screens.summary.column.avgCadence", nameKey: "screens.summary.columnName.avgCadence", width: "10%" },
  { key: "avgHr", labelKey: "screens.summary.column.avgHr", nameKey: "screens.summary.columnName.avgHr", width: "10%" }
] as const;

export type IntervalColumnKey = (typeof INTERVAL_COLUMNS)[number]["key"];

/** The six statistics of WKT-23, in the order they are listed. */
export type SummaryStatKey =
  | "duration"
  | "avgPower"
  | "maxPower"
  | "work"
  | "cadence"
  | "heartRate";

export interface SummaryStat {
  readonly key: SummaryStatKey;
  readonly label: string;
  readonly value: string;
}

/**
 * The six statistics one under another (WKT-23): duration, average power,
 * max power, work in kJ, cadence, heart rate. A missing source renders `N.A.`
 * through the formatters, never 0.
 */
export function summaryStats(
  dto: Pick<
    SummaryDto,
    "durationMs" | "avgPowerW" | "maxPowerW" | "workKj" | "avgCadenceRpm" | "avgHeartRateBpm"
  >
): SummaryStat[] {
  return [
    {
      key: "duration",
      label: t("screens.summary.stat.duration"),
      value: formatDuration(dto.durationMs)
    },
    {
      key: "avgPower",
      label: t("screens.summary.stat.avgPower"),
      value: formatWatts(dto.avgPowerW)
    },
    {
      key: "maxPower",
      label: t("screens.summary.stat.maxPower"),
      value: formatWatts(dto.maxPowerW)
    },
    {
      key: "work",
      label: t("screens.summary.stat.work"),
      value: formatKj(dto.workKj)
    },
    {
      key: "cadence",
      label: t("screens.summary.stat.cadence"),
      value: formatCadence(dto.avgCadenceRpm)
    },
    {
      key: "heartRate",
      label: t("screens.summary.stat.heartRate"),
      value: formatHeartRate(dto.avgHeartRateBpm)
    }
  ];
}

/**
 * A zone's reading as it appears in the table and the key: the zone word and
 * its name (`Z1 Active recovery`, ANA-11 — colour is never the only cue). An
 * empty name degrades to the word alone; an unknown word prints as it came.
 */
export function zoneTitle(zone: Pick<ZoneShareDto, "zone" | "name">): string {
  const word = formatZoneLabel(zone.zone);
  const name = String(zone.name ?? "").trim();
  if (word === "") return name;
  return name === "" ? word : `${word} ${name}`;
}

/** One ZoneRow's props: zone word, title, time, share text and the bar fill. */
export type ZoneRowView = {
  readonly zone: string;
  readonly name: string;
  readonly time: string;
  readonly pct: string;
  readonly sharePermille: number;
};

/** The `zone · time · share` row of one zone (WKT-23, ANA-11). */
export function zoneRowView(zone: ZoneShareDto): ZoneRowView {
  return {
    zone: zone.zone,
    name: zoneTitle(zone),
    time: formatDuration(zone.seconds * 1000),
    pct: formatSharePercent(zone.sharePermille),
    sharePermille: zone.sharePermille
  };
}

/** The zone distribution bar's segments: one per zone in the DTO's Z1→Z7 order. */
export function zoneBarSegments(zones: readonly ZoneShareDto[]): ZoneSegmentInput[] {
  return zones.map((zone) => ({ zone: zone.zone, durationS: zone.seconds }));
}

/**
 * The Sweet Spot "of which" line under the zone table (style-guide §13 rule
 * 9): `of which SS · 00:12:30 · 18 %` — never an eighth segment.
 */
export function sweetSpotLine(
  sweetSpot: Pick<SweetSpotDto, "seconds" | "sharePermille">
): string {
  return `${t("screens.summary.sweetSpot")} · ${formatDuration(sweetSpot.seconds * 1000)} · ${formatSharePercent(sweetSpot.sharePermille)}`;
}

/**
 * One interval row's six formatted cells (WKT-23 — no deviation column). The
 * four numeric columns print the bare number like the DSN-05 Blocks sheet;
 * the unit lives in the column's name (`Target W`, `Avg W`, `Avg cadence`,
 * `Avg HR`). A missing average reads `N.A.`, never 0.
 */
export function intervalCells(interval: SummaryIntervalDto): Record<IntervalColumnKey, string> {
  return {
    block: interval.label,
    duration: formatDuration(interval.durationS * 1000),
    targetW: formatMetricValue(interval.targetW),
    avgW: formatMetricValue(interval.avgPowerW),
    avgCadence: formatMetricValue(interval.avgCadenceRpm),
    avgHr: formatMetricValue(interval.avgHeartRateBpm)
  };
}

interface SummaryParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  stats: HTMLUListElement;
  zones: HTMLElement;
  zonesLabel: SectionLabel;
  bar: ZoneProgressBar;
  legend: HTMLUListElement;
  zoneTable: HTMLUListElement;
  sweetSpot: HTMLParagraphElement;
  sweetSpotText: HTMLSpanElement;
  intervals: HTMLElement;
  intervalsLabel: SectionLabel;
  intervalTable: HTMLTableElement;
  intervalBody: HTMLTableSectionElement;
  footer: HTMLDivElement;
  done: ButtonPrimary;
  errorView: EmptyState;
}

export class ScreenSummary extends SbElement {
  #dto: SummaryDto | null = null;
  #error: ErrorDto | null = null;
  #parts: SummaryParts | null = null;

  /** Called when the error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  /** The SummaryDto the screen renders, or null while the read is in flight. */
  get dto(): SummaryDto | null {
    return this.#dto;
  }

  set dto(value: SummaryDto | null) {
    this.#dto = value;
    if (value !== null) this.#error = null;
    this.requestRender();
  }

  /** The failed summary read, or null. */
  get error(): ErrorDto | null {
    return this.#error;
  }

  set error(value: ErrorDto | null) {
    this.#error = value;
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-screen-summary");
    const parts = this.ensureParts();

    if (this.#error !== null) {
      parts.body.hidden = true;
      parts.footer.hidden = true;
      parts.errorView.hidden = false;
      parts.errorView.applyProps({
        title: t("app.error.title"),
        body: `${t("app.error.body")} (${this.#error.message})`,
        actionLabel: t("app.error.retry"),
        actionName: SUMMARY_ACTIONS.retry
      });
      return;
    }

    parts.errorView.hidden = true;
    const dto = this.#dto;
    if (dto === null) {
      parts.body.hidden = true;
      parts.footer.hidden = true;
      return;
    }
    parts.body.hidden = false;
    this.renderDto(parts, dto);
  }

  private renderDto(parts: SummaryParts, dto: SummaryDto): void {
    const zones = Array.isArray(dto.zones) ? dto.zones : [];
    const intervals = Array.isArray(dto.intervals) ? dto.intervals : [];

    // 1. The six statistics one under another (WKT-23).
    parts.stats.replaceChildren(...summaryStats(dto).map((stat) => this.createStat(stat)));

    // 2. The zone distribution: one stacked bar (static mode), the key of the
    //    bar, the table and — when the ride had power to zone — the Sweet
    //    Spot "of which" line under the table.
    parts.bar.applyProps({
      segments: zoneBarSegments(zones),
      progressPermille: 0,
      freeRide: false,
      static: true
    });
    parts.legend.replaceChildren(...zones.map((zone) => this.createLegendItem(zone)));
    parts.zoneTable.replaceChildren(...zones.map((zone) => this.createZoneRow(zone)));

    const zoneBlocks: HTMLElement[] = [parts.zonesLabel, parts.bar, parts.legend, parts.zoneTable];
    const band = dto.sweetSpot ?? null;
    if (band !== null) {
      parts.sweetSpotText.textContent = sweetSpotLine(band);
      zoneBlocks.push(parts.sweetSpot);
    }
    parts.zones.replaceChildren(...zoneBlocks);

    // 3. The interval table; a free ride has no intervals and no interval
    //    block is attached.
    parts.intervalBody.replaceChildren(
      ...intervals.map((interval) => this.createIntervalRow(interval))
    );
    const bodyBlocks: HTMLElement[] = [parts.stats, parts.zones];
    if (intervals.length > 0) bodyBlocks.push(parts.intervals);
    parts.body.replaceChildren(...bodyBlocks);

    // 4. `Quit` (header text action) and `Done` (the one primary) exist only
    //    once the ride is finalised (PLT-16, DATA-02).
    const quit = t("screens.summary.quit");
    parts.header.applyProps({
      title: t("screens.summary.title"),
      back: false,
      actionLabel: dto.finalised ? quit : "",
      actionGlyph: dto.finalised ? quit : "",
      actionName: SUMMARY_ACTIONS.quit
    });
    if (dto.finalised) {
      parts.footer.replaceChildren(parts.done);
      parts.footer.hidden = false;
    } else {
      parts.footer.replaceChildren();
      parts.footer.hidden = true;
    }
  }

  private createStat(stat: SummaryStat): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-summary__stat";
    item.setAttribute("data-stat", stat.key);

    const label = document.createElement("span");
    label.className = "sb-screen-summary__stat-label";
    label.textContent = stat.label;

    const value = document.createElement("span");
    value.className = "sb-screen-summary__stat-value";
    value.textContent = stat.value;

    item.append(label, value);
    return item;
  }

  private createLegendItem(zone: ZoneShareDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-summary__legend-item";

    const legend = document.createElement("sb-zone-legend-item") as ZoneLegendItem;
    legend.applyProps({ zone: zone.zone, label: zoneTitle(zone) });
    item.append(legend);
    return item;
  }

  private createZoneRow(zone: ZoneShareDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-summary__zone-item";

    const row = document.createElement("sb-zone-row") as ZoneRow;
    row.applyProps(zoneRowView(zone));
    item.append(row);
    return item;
  }

  private createIntervalRow(interval: SummaryIntervalDto): HTMLTableRowElement {
    const row = document.createElement("tr");
    row.className = "sb-screen-summary__interval-row";
    row.setAttribute("data-interval", String(interval.index));

    const cells = intervalCells(interval);
    for (const column of INTERVAL_COLUMNS) {
      const cell: HTMLTableCellElement = document.createElement(
        column.key === "block" ? "th" : "td"
      );
      cell.setAttribute("data-column", column.key);
      if (column.key === "block") cell.setAttribute("scope", "row");
      cell.textContent = cells[column.key];
      row.append(cell);
    }
    return row;
  }

  private ensureParts(): SummaryParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-summary__header");
    header.applyProps({ title: t("screens.summary.title"), back: false });

    const body = document.createElement("div");
    body.className = "sb-screen-summary__body";

    // The six statistics.
    const stats = document.createElement("ul");
    stats.className = "sb-screen-summary__stats";

    // The zone distribution block.
    const zones = document.createElement("section");
    zones.className = "sb-screen-summary__zones";

    const zonesLabel = document.createElement("sb-section-label") as SectionLabel;
    zonesLabel.applyProps({ label: t("screens.summary.zonesLabel") });

    const bar = document.createElement("sb-zone-progress-bar") as ZoneProgressBar;
    bar.classList.add("sb-screen-summary__zone-bar");

    const legend = document.createElement("ul");
    legend.className = "sb-screen-summary__legend";

    const zoneTable = document.createElement("ul");
    zoneTable.className = "sb-screen-summary__zone-table";

    const sweetSpot = document.createElement("p");
    sweetSpot.className = "sb-screen-summary__sweet-spot";
    sweetSpot.setAttribute("data-band", "ss");
    const sweetSpotKey = document.createElement("span");
    sweetSpotKey.className = "sb-screen-summary__sweet-spot-key";
    sweetSpotKey.setAttribute("aria-hidden", "true");
    const sweetSpotText = document.createElement("span");
    sweetSpotText.className = "sb-screen-summary__sweet-spot-text";
    sweetSpot.append(sweetSpotKey, sweetSpotText);

    // The interval table block: the six-column header is fixed, the body is
    // rebuilt per render.
    const intervals = document.createElement("section");
    intervals.className = "sb-screen-summary__intervals";

    const intervalsLabel = document.createElement("sb-section-label") as SectionLabel;
    intervalsLabel.applyProps({ label: t("screens.summary.intervalsLabel") });

    const intervalTable = document.createElement("table");
    intervalTable.className = "sb-screen-summary__interval-table";

    // Explicit column widths: the six columns share the phone column so no
    // header or value breaks mid-word (fixed layout; the shares are the
    // DSN-05 Blocks-sheet proportions).
    const colgroup = document.createElement("colgroup");
    for (const column of INTERVAL_COLUMNS) {
      const col = document.createElement("col");
      col.className = `sb-screen-summary__interval-col-${column.key}`;
      col.style.setProperty("width", column.width);
      colgroup.append(col);
    }
    intervalTable.append(colgroup);

    const head = document.createElement("thead");
    const headRow = document.createElement("tr");
    for (const column of INTERVAL_COLUMNS) {
      const th = document.createElement("th");
      th.setAttribute("scope", "col");
      th.setAttribute("data-column", column.key);
      th.setAttribute("aria-label", t(column.nameKey));
      th.textContent = t(column.labelKey);
      headRow.append(th);
    }
    head.append(headRow);

    const intervalBody = document.createElement("tbody");
    intervalTable.append(head, intervalBody);
    intervals.append(intervalsLabel, intervalTable);

    body.append(stats);

    // The footer: one primary `Done`; the button is attached only when the
    // ride is finalised (renderDto), never merely hidden.
    const footer = document.createElement("div");
    footer.className = "sb-screen-summary__footer";
    footer.hidden = true;

    const done = document.createElement("sb-button-primary") as ButtonPrimary;
    done.applyProps({ label: t("screens.summary.done"), action: SUMMARY_ACTIONS.done });

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-summary__error");
    errorView.hidden = true;

    this.replaceChildren(header, body, footer, errorView);
    this.#parts = {
      header,
      body,
      stats,
      zones,
      zonesLabel,
      bar,
      legend,
      zoneTable,
      sweetSpot,
      sweetSpotText,
      intervals,
      intervalsLabel,
      intervalTable,
      intervalBody,
      footer,
      done,
      errorView
    };
    return this.#parts;
  }

  private readonly onAction = (event: Event): void => {
    // Our own re-emit (the route-carrying done / quit action) bubbles back to
    // the host; ignore it so the screen never answers itself.
    if (event.target === this) return;
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;

    switch (name) {
      case SUMMARY_ACTIONS.done:
      case SUMMARY_ACTIONS.quit:
        // Both close the summary and route home without discarding anything
        // (WKT-23): the ride is already saved. They exist only once the ride
        // is finalised (PLT-16, DATA-02).
        if (this.#dto?.finalised !== true) break;
        this.emit("sb-action", { name, route: "home" });
        break;
      case SUMMARY_ACTIONS.retry:
        this.retry?.();
        break;
      default:
        // Unknown actions and `back` are not the summary's to handle.
        break;
    }
  };
}

if (!customElements.get("sb-screen-summary")) {
  customElements.define("sb-screen-summary", ScreenSummary);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenSummary | null = null;

function load(screen: ScreenSummary): void {
  rideSummary().then(
    (dto) => {
      if (active === screen) screen.dto = dto;
    },
    (error: unknown) => {
      if (active === screen) screen.error = toErrorDto(error);
    }
  );
}

/** Render the summary screen into the shell's screen host and fetch its read. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-summary") as ScreenSummary;
  screen.className = "sb-screen sb-screen-summary";
  screen.setAttribute("data-route", ctx.route);
  screen.retry = () => load(screen);
  active = screen;
  root.replaceChildren(screen);
  load(screen);
}

/** Accept a SummaryDto the shell or a test delivers (the read is the screen's own). */
export function update(dto: unknown): void {
  if (active === null) return;
  if (typeof dto === "object" && dto !== null) active.dto = dto as SummaryDto;
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  active.retry = null;
  active.remove();
  active = null;
}
