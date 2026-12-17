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
//   - the ride graph (UI-16, WKT-23, Q25 = a): the compact uPlot plot through
//     `ui/src/ride/uplot.ts` — left axis `Power (W)` from 0 W, right axis
//     `Heart rate (bpm)` over the observed HR range, horizontal gridlines on
//     the power axis only, no third axis and no cadence trace (style-guide
//     §13). A graph without a heart-rate series draws the power trace only;
//   - the devices used line (UI-16): one contract `DeviceChip` per device of
//     the summary (`role · name`), and the sync state rows (UI-16): one
//     `StatusChip` per destination — `Not configured` is the only v0.1 state
//     and is never an error (WKT-23, SYNC-07);
//   - `Done` (ButtonPrimary) as the one primary action in the footer — only
//     once the ride is finalised. `Quit` and `Done` both route to `home`
//     and discard nothing: the ride is already saved (WKT-23).
//
// There is NO export action anywhere on 05 (DATA-05 is v0.2) and no load / NP
// / TSS / gap figure (Q18 = a, DATA-14, WKT-23).
//
// State lives in the module: `mount(root, ctx)` creates the element, fills it
// from `rideSummary()` and keeps the one read per mount; `update(dto)`
// accepts a SummaryDto the shell or a test delivers; `unmount()` drops the
// element and ignores a late answer. The screen never computes a domain
// figure (ADR-0006) — it formats the DTO and composes contract components.

import "./Summary.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { DeviceChip } from "../components/DeviceChip";
import { EmptyState } from "../components/EmptyState";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { StatusChip } from "../components/StatusChip";
import { ZoneLegendItem } from "../components/ZoneLegendItem";
import { ZoneRow } from "../components/ZoneRow";
import { t, type StringKey } from "../copy/strings";
import {
  rideSummary,
  toErrorDto,
  type DeviceLineDto,
  type ErrorDto,
  type RideGraphDto,
  type SummaryDto,
  type SummaryIntervalDto,
  type SweetSpotDto,
  type SyncStateDto,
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
import {
  createPlot,
  plotTheme,
  type PlotAxis,
  type PlotData,
  type PlotHandle,
  type PlotOptions,
  type PlotRange,
  type PlotScales,
  type PlotSeries
} from "../ride/uplot";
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

/** The 05 master's compact graph height (164 px; coverage-matrix `05 Summary`). */
export const SUMMARY_GRAPH_HEIGHT = 164;

/** Fallback plot width for a container without layout (happy-dom) — 390 - 2 × 16 - 2 × 8. */
export const SUMMARY_GRAPH_FALLBACK_WIDTH = 342;

/** type.caption 11/400 on the canvas: uPlot draws axis values and titles itself. */
const PLOT_AXIS_FONT = "11px sans-serif";

const DEVICE_ROLE_KEYS: Readonly<Record<string, StringKey>> = {
  control: "screens.summary.deviceRole.control",
  power: "screens.summary.deviceRole.power",
  cadence: "screens.summary.deviceRole.cadence",
  heartRate: "screens.summary.deviceRole.heartRate",
  speed: "screens.summary.deviceRole.speed"
};

/** The SYNC-07 state words; v0.1 reaches only `notConfigured`. */
const SYNC_STATE_KEYS: Readonly<Record<string, StringKey>> = {
  notConfigured: "screens.summary.syncState.notConfigured",
  queued: "screens.summary.syncState.queued",
  uploading: "screens.summary.syncState.uploading",
  synced: "screens.summary.syncState.synced",
  conflict: "screens.summary.syncState.conflict",
  failed: "screens.summary.syncState.failed"
};

/** The catalogue label of a DEV-04 role word on the summary; unknown words print as-is. */
export function summaryDeviceRoleLabel(role: string): string {
  const key = DEVICE_ROLE_KEYS[role];
  return key === undefined ? role : t(key);
}

/** One DeviceChip's label: `role · name` (the DeviceChip contract's wording). */
export function deviceChipLabel(device: Pick<DeviceLineDto, "role" | "name">): string {
  const role = summaryDeviceRoleLabel(String(device.role ?? ""));
  const name = String(device.name ?? "").trim();
  if (role === "") return name;
  return name === "" ? role : `${role} · ${name}`;
}

/** The catalogue label of a SYNC-07 state word; unknown words print as-is, never as an error. */
export function syncStateLabel(state: string): string {
  const key = SYNC_STATE_KEYS[state];
  return key === undefined ? state : t(key);
}

/** Whether the ride graph actually carries power and/or heart-rate samples. */
export interface SummaryGraphPresence {
  readonly power: boolean;
  readonly heartRate: boolean;
}

function finiteOrNull(value: number | null | undefined): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/** Which of the two traces the summary graph draws (`null` series are omitted). */
export function summaryGraphPresence(
  graph: RideGraphDto | null | undefined
): SummaryGraphPresence {
  const points = Array.isArray(graph?.points) ? graph.points : [];
  return {
    power: points.some((point) => finiteOrNull(point.powerW) !== null),
    heartRate: points.some((point) => finiteOrNull(point.heartRateBpm) !== null)
  };
}

/**
 * The uPlot aligned data of the ride graph: ride-relative seconds on the x
 * axis and one column per present trace (power first, heart rate second).
 * The points are already decimated by the core (Q25 = a, RC-03); the screen
 * neither averages nor re-samples them.
 */
export function summaryGraphData(graph: RideGraphDto): PlotData {
  const points = Array.isArray(graph.points) ? graph.points : [];
  const presence = summaryGraphPresence(graph);
  const x = points.map((point) => (Number.isFinite(point.tMs) ? point.tMs / 1000 : 0));
  const columns: Array<Array<number | null>> = [];
  if (presence.power) columns.push(points.map((point) => finiteOrNull(point.powerW)));
  if (presence.heartRate) columns.push(points.map((point) => finiteOrNull(point.heartRateBpm)));
  return [x, ...columns] as PlotData;
}

/**
 * The right axis spans the ride's observed heart-rate range (style-guide §13
 * rule 9): the DTO's min/max, falling back to the points when the bounds are
 * null. A flat range is widened by one bpm so uPlot has a positive span.
 */
export function summaryHeartRateRange(graph: RideGraphDto): PlotRange {
  let lo = finiteOrNull(graph.minHeartRateBpm);
  let hi = finiteOrNull(graph.maxHeartRateBpm);
  if (lo === null || hi === null) {
    const points = Array.isArray(graph.points) ? graph.points : [];
    for (const point of points) {
      const value = finiteOrNull(point.heartRateBpm);
      if (value === null) continue;
      lo = lo === null ? value : Math.min(lo, value);
      hi = hi === null ? value : Math.max(hi, value);
    }
  }
  if (lo === null || hi === null) return [0, 1];
  if (hi > lo) return [lo, hi];
  return [lo - 1, lo + 1];
}

/**
 * The compact summary graph's uPlot options (style-guide §13 "two axes, never
 * three"): exactly one left axis `Power (W)` starting at 0 W, one right axis
 * `Heart rate (bpm)` spanning the observed range with no gridlines, no third
 * axis and no cadence trace. A null HR series drops the right axis and its
 * trace; a graph with no series at all returns null (the block is not drawn).
 */
export function summaryGraphOptions(graph: RideGraphDto, width: number): PlotOptions | null {
  const presence = summaryGraphPresence(graph);
  if (!presence.power && !presence.heartRate) return null;

  const theme = plotTheme();
  const series: PlotSeries[] = [{}];
  const scales: PlotScales = { x: { time: false } };
  const axes: PlotAxis[] = [
    {
      scale: "x",
      side: 2,
      stroke: theme.text,
      font: PLOT_AXIS_FONT,
      labelFont: PLOT_AXIS_FONT,
      grid: { show: false },
      ticks: { show: true, stroke: theme.axis, width: 1 },
      border: { show: true, stroke: theme.axis },
      values: (_self, splits) => splits.map((value) => formatDuration(value * 1000))
    }
  ];

  if (presence.power) {
    series.push({
      label: t("screens.summary.graph.powerAxis"),
      scale: "power",
      stroke: theme.power,
      width: 2,
      points: { show: false }
    });
    scales.power = { range: [0, null] };
    axes.push({
      scale: "power",
      side: 3,
      stroke: theme.text,
      font: PLOT_AXIS_FONT,
      labelFont: PLOT_AXIS_FONT,
      label: t("screens.summary.graph.powerAxis"),
      labelSize: 16,
      grid: { show: true, stroke: theme.grid, width: 1 },
      ticks: { show: true, stroke: theme.axis, width: 1 },
      border: { show: true, stroke: theme.axis }
    });
  }

  if (presence.heartRate) {
    series.push({
      label: t("screens.summary.graph.heartRateAxis"),
      scale: "hr",
      stroke: theme.heartRate,
      width: 1.5,
      points: { show: false }
    });
    scales.hr = { range: summaryHeartRateRange(graph) };
    axes.push({
      scale: "hr",
      side: 1,
      stroke: theme.text,
      font: PLOT_AXIS_FONT,
      labelFont: PLOT_AXIS_FONT,
      label: t("screens.summary.graph.heartRateAxis"),
      labelSize: 16,
      grid: { show: false },
      ticks: { show: true, stroke: theme.axis, width: 1 },
      border: { show: true, stroke: theme.axis }
    });
  }

  return {
    width: Math.max(1, Math.floor(width)),
    height: SUMMARY_GRAPH_HEIGHT,
    legend: { show: false },
    cursor: { show: false },
    scales,
    axes,
    series
  };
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
  graph: HTMLElement;
  plot: HTMLDivElement;
  devices: HTMLElement;
  devicesList: HTMLUListElement;
  sync: HTMLElement;
  syncList: HTMLUListElement;
  footer: HTMLDivElement;
  done: ButtonPrimary;
  errorView: EmptyState;
}

export class ScreenSummary extends SbElement {
  #dto: SummaryDto | null = null;
  #error: ErrorDto | null = null;
  #parts: SummaryParts | null = null;
  #plot: PlotHandle | null = null;
  #plotResize: ResizeObserver | null = null;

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
      this.disposePlot();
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
      this.disposePlot();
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

    // 4. The ride graph (UI-16): attached only when it carries a trace, and
    //    mounted after the block is in the DOM so it can measure its width.
    const graph = dto.graph ?? null;
    const graphPresence = summaryGraphPresence(graph);
    const graphAvailable = graph !== null && (graphPresence.power || graphPresence.heartRate);

    // 5. The devices used line and the sync state rows (UI-16): each block is
    //    attached only when the summary carries an entry, never as an empty
    //    list.
    const devices = Array.isArray(dto.devices) ? dto.devices : [];
    if (devices.length > 0) {
      parts.devicesList.replaceChildren(...devices.map((device) => this.createDeviceItem(device)));
    }
    const sync = Array.isArray(dto.sync) ? dto.sync : [];
    if (sync.length > 0) {
      parts.syncList.replaceChildren(...sync.map((entry) => this.createSyncRow(entry)));
    }

    const bodyBlocks: HTMLElement[] = [parts.stats, parts.zones];
    if (intervals.length > 0) bodyBlocks.push(parts.intervals);
    if (graphAvailable) bodyBlocks.push(parts.graph);
    if (devices.length > 0) bodyBlocks.push(parts.devices);
    if (sync.length > 0) bodyBlocks.push(parts.sync);
    parts.body.replaceChildren(...bodyBlocks);

    this.disposePlot();
    if (graphAvailable && graph !== null) this.mountGraph(parts, graph);

    // 6. `Quit` (header text action) and `Done` (the one primary) exist only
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

  private createDeviceItem(device: DeviceLineDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-summary__device";
    item.setAttribute("data-device", device.id);
    item.setAttribute("data-role", device.role);

    const chip = document.createElement("sb-device-chip") as DeviceChip;
    chip.applyProps({ label: deviceChipLabel(device) });
    item.append(chip);
    return item;
  }

  private createSyncRow(entry: SyncStateDto): HTMLLIElement {
    const row = document.createElement("li");
    row.className = "sb-screen-summary__sync-row";
    row.setAttribute("data-destination", entry.destination);
    row.setAttribute("data-state", entry.state);

    const destination = document.createElement("span");
    destination.className = "sb-screen-summary__sync-destination";
    destination.textContent = entry.destination;

    const chip = document.createElement("sb-status-chip") as StatusChip;
    chip.applyProps({ label: syncStateLabel(entry.state) });
    row.append(destination, chip);
    return row;
  }

  /** Mount the compact uPlot plot through the ride wrapper (UI-16). */
  private mountGraph(parts: SummaryParts, graph: RideGraphDto): void {
    const measured =
      parts.plot.clientWidth > 0
        ? Math.floor(parts.plot.clientWidth)
        : SUMMARY_GRAPH_FALLBACK_WIDTH;
    const options = summaryGraphOptions(graph, measured);
    if (options === null) return;

    const presence = summaryGraphPresence(graph);
    const traces: string[] = [];
    if (presence.power) traces.push("power");
    if (presence.heartRate) traces.push("hr");
    parts.plot.setAttribute("data-series", traces.join(" "));
    parts.plot.setAttribute("aria-label", t("screens.summary.graph.label"));

    this.#plot = createPlot(parts.plot, options, summaryGraphData(graph));

    if (typeof ResizeObserver !== "undefined") {
      this.#plotResize = new ResizeObserver(() => {
        const width = parts.plot.clientWidth;
        if (width > 0 && this.#plot !== null) {
          this.#plot.setSize(Math.floor(width), SUMMARY_GRAPH_HEIGHT);
        }
      });
      this.#plotResize.observe(parts.plot);
    }
  }

  /** Destroy the current plot and stop observing its container. */
  private disposePlot(): void {
    if (this.#plotResize !== null) {
      this.#plotResize.disconnect();
      this.#plotResize = null;
    }
    if (this.#plot !== null) {
      this.#plot.destroy();
      this.#plot = null;
    }
  }

  disconnectedCallback(): void {
    this.disposePlot();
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

    // The ride graph block (UI-16): a raised card holding the uPlot plot. The
    // plot carries an accessible name; the block is attached only when the
    // summary graph has a trace.
    const graph = document.createElement("section");
    graph.className = "sb-screen-summary__graph";
    graph.setAttribute("aria-label", t("screens.summary.graph.label"));

    const plot = document.createElement("div");
    plot.className = "sb-screen-summary__plot";
    plot.setAttribute("role", "img");
    plot.setAttribute("aria-label", t("screens.summary.graph.label"));
    graph.append(plot);

    // The devices used line (UI-16): one DeviceChip per device.
    const devices = document.createElement("section");
    devices.className = "sb-screen-summary__devices";
    devices.setAttribute("aria-label", t("screens.summary.devicesUsed"));
    const devicesList = document.createElement("ul");
    devicesList.className = "sb-screen-summary__device-list";
    devices.append(devicesList);

    // The sync state rows (UI-16): one row per destination.
    const sync = document.createElement("section");
    sync.className = "sb-screen-summary__sync";
    sync.setAttribute("aria-label", t("screens.summary.syncLabel"));
    const syncList = document.createElement("ul");
    syncList.className = "sb-screen-summary__sync-list";
    sync.append(syncList);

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
      graph,
      plot,
      devices,
      devicesList,
      sync,
      syncList,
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
