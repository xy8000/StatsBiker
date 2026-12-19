// <sb-screen-summary> — 05 Summary (plan §3 orders 19, 20 and 25; UI-15,
// UI-16, UI-21; WKT-23, PLT-16, ANA-11, DATA-02).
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
// Historical mode (UI-28; DATA-03, DATA-04, DATA-05 entry): the same screen
// opened from 13 History with a ride id (`ScreenContext.rideId`, compact):
//   - the one read is `ride_detail` (the stored ride's own summary) instead
//     of `ride_summary`; the blocks are the same summary blocks, read-only;
//   - `Quit` and `Done` are replaced by ONE `Back` control (`sb-button-secondary`
//     132 px at the left of the footer band, `05 Summary — past ride`) that
//     routes back to History; the header action slot stays empty;
//   - the graph, the power-zone distribution, the interval table, the devices
//     taken line and the sync rows are kept as they are.
// The live post-ride path is unchanged: `Done` / `Quit` exist only once the
// ride is finalised (PLT-16, DATA-02). Neither mode renders an HR-zone time
// block (Q35 = b: the summary keeps the single power-zone model; the five
// neutral bands live on L11, UI-27).
//
// The phone's one export entry (DATA-05, Q32 = c): the header's `⋯` menu
// (`MenuButton` + `ui/src/lib/menu.ts`, per `menu-overlay.md`) carries the one
// row `Export ride · FIT`. The row emits `sb-action { name: "export", rideId }`
// which UI-29's export flow answers (the native OS save dialog opens through
// `ipc.ts` there). There is no export action on any action band and none on a
// History row.
//
// There is no load / NP / TSS / gap figure (Q18 = a, DATA-14, WKT-23).
//
// The wide L04 Summary composition (UI-21; `data-layout="wide"` when
// ScreenContext.wide, inside the LaptopShell at >= 1200 px): the same DTO and
// the same actions in the two-column L04 block —
//   - the stats column (368 px at the 1152 column): the six 32/600 stat tiles
//     (the L04 368 x 96 cards), then the devices used line and the sync rows;
//   - the content column: the full-width ride graph on the wide RideGraph
//     (`variant="summary"`) inside the contract ChartPanel (Wide), then the
//     zone distribution (static bar + legend key + the five-column L04 zone
//     table — ZONE / TIME / SHARE / AVG W / AVG HR — and the SS line) and
//     the interval table — the compact blocks, moved not copied;
//   - `Done` as the one primary at the bottom right of the content column and
//     `Quit` as the LaptopShell header's text action (setHeaderAction; the
//     shell hands the emitted action to this screen), both only once the ride
//     is finalised and both routing to `home` exactly as on the phone.
// The phone header, the compact graph card and the six-row stat list are not
// attached in the wide composition (one block per DTO field, never a copy).
//
// State lives in the module: `mount(root, ctx)` creates the element, fills it
// from `rideSummary()` and keeps the one read per mount; `update(dto)`
// accepts a SummaryDto the shell or a test delivers; `unmount()` drops the
// element and ignores a late answer. The screen never computes a domain
// figure (ADR-0006) — it formats the DTO and composes contract components.

import "./Summary.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { ChartPanel } from "../components/ChartPanel";
import { DeviceChip } from "../components/DeviceChip";
import { EmptyState } from "../components/EmptyState";
import { MenuButton } from "../components/MenuButton";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { StatusChip } from "../components/StatusChip";
import { ZoneLegendItem } from "../components/ZoneLegendItem";
import { ZoneRow } from "../components/ZoneRow";
import { t, type StringKey } from "../copy/strings";
import {
  rideDetail,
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
import { MENU_CLOSE_ACTION, SbMenu } from "../lib/menu";
import { ZoneProgressBar, type ZoneSegmentInput } from "../ride/ZoneProgressBar";
import { RideGraph, type LiveSample } from "../ride/RideGraph";
import { EXPORT_FLOW_ACTIONS, ExportFlow } from "./ExportFlow";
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
  details: "details",
  /** The header `⋯` MenuButton (compact): toggles the overflow menu (UI-28). */
  menu: "menu",
  /** The overflow menu's one row `Export ride · FIT`: re-emits with the ride id. */
  export: "export",
  /**
   * Historical mode's one control (UI-28): the footer Back button's own
   * action name — distinct from `back` so the routed re-emit below is the
   * only `back` the shell sees (a bare `back` would follow the summary's
   * `home` edge, not History).
   */
  backControl: "summaryBack",
  /** The routed action the Back control emits: back to 13 History. */
  back: "back",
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
 * The laptop L04 zone table's five columns (laptop-screens.md L04,
 * responsive.md L04 Summary): ZONE 380 / TIME 200 / SHARE 180 / AVG W 200 /
 * AVG HR 160 over the table's 1120 inner width (1152 minus the 16 px inset
 * each side). `plan` is the frame's px weight; `wideZoneColumnWidth` turns it
 * into the colgroup's fluid percentage so the five columns keep the plan's
 * ratio at every wide width — the master's own 992 / 736 px inner widths.
 */
export const WIDE_ZONE_COLUMNS = [
  { key: "zone", labelKey: "screens.summary.zoneColumn.zone", plan: 380 },
  { key: "time", labelKey: "screens.summary.zoneColumn.time", plan: 200 },
  { key: "share", labelKey: "screens.summary.zoneColumn.share", plan: 180 },
  { key: "avgW", labelKey: "screens.summary.zoneColumn.avgW", plan: 200 },
  { key: "avgHr", labelKey: "screens.summary.zoneColumn.avgHr", plan: 160 }
] as const;

export type WideZoneColumnKey = (typeof WIDE_ZONE_COLUMNS)[number]["key"];

/** The L04 plan's total: 380 + 200 + 180 + 200 + 160 = 1120. */
export const WIDE_ZONE_PLAN_TOTAL = WIDE_ZONE_COLUMNS.reduce(
  (total, column) => total + column.plan,
  0
);

/** A plan column weight as the colgroup's percentage of the inner table width. */
export function wideZoneColumnWidth(plan: number): string {
  return `${((plan / WIDE_ZONE_PLAN_TOTAL) * 100).toFixed(4)}%`;
}

/**
 * One row of the wide L04 zone table's five cells: the zone number and name
 * (`Z3 Tempo`), the time in the zone, its share and the zone's two averages
 * as bare numbers (the unit lives in the column name, `N.A.` when null —
 * never 0). The screen prints the DTO's readings; it computes no average.
 */
export function wideZoneCells(zone: ZoneShareDto): Record<WideZoneColumnKey, string> {
  return {
    zone: zoneTitle(zone),
    time: formatDuration(zone.seconds * 1000),
    share: formatSharePercent(zone.sharePermille),
    avgW: formatMetricValue(zone.avgPowerW),
    avgHr: formatMetricValue(zone.avgHeartRateBpm)
  };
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

/**
 * The summary graph's samples for the wide RideGraph (`variant="summary"`):
 * the decimated DTO points as ride-relative time plus power and heart-rate
 * readings. Cadence is never part of the graph (style-guide §13, UI-16/UI-20).
 */
export function summaryGraphSamples(graph: RideGraphDto): LiveSample[] {
  const points = Array.isArray(graph.points) ? graph.points : [];
  return points
    .filter((point) => Number.isFinite(point.tMs))
    .map((point) => ({
      tMs: point.tMs,
      powerW: finiteOrNull(point.powerW),
      heartRateBpm: finiteOrNull(point.heartRateBpm)
    }));
}

/**
 * The whole-ride span of the wide summary graph: the DTO's duration, widened
 * to the last point's time when the points run past it (never negative).
 */
export function summaryGraphTotalMs(
  graph: RideGraphDto | null | undefined,
  durationMs: number | null | undefined
): number {
  let lastMs = 0;
  const points = Array.isArray(graph?.points) ? graph.points : [];
  for (const point of points) {
    const tMs = finiteOrNull(point.tMs);
    if (tMs !== null && tMs > lastMs) lastMs = tMs;
  }
  return Math.max(0, finiteOrNull(durationMs) ?? 0, lastMs);
}

/** The wide graph's ChartPanel meta line: `WHOLE RIDE · 00:00 – 50:00` (UI-21). */
export function summaryGraphSpanText(totalMs: number): string {
  const safe = Number.isFinite(totalMs) && totalMs > 0 ? totalMs : 0;
  return (
    `${t("screens.summary.graph.spanWhole")}${t("screens.summary.graph.spanDot")}` +
    `${formatDuration(0)}${t("screens.summary.graph.spanDash")}${formatDuration(safe)}`
  );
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
  /** The compact header row: ScreenHeaderPhone + the `⋯` MenuButton + menu. */
  headerRow: HTMLDivElement;
  header: ScreenHeaderPhone;
  menuButton: MenuButton;
  menu: SbMenu;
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
  /** Historical mode's one control (UI-28): `Back` to History. */
  back: ButtonSecondary;
  errorView: EmptyState;
}

/** The wide L04 Summary elements (UI-21): the two-column block inside the LaptopShell. */
interface WideParts {
  layout: HTMLDivElement;
  grid: HTMLDivElement;
  side: HTMLElement;
  main: HTMLDivElement;
  chart: HTMLElement;
  panel: ChartPanel;
  graph: RideGraph;
  actions: HTMLDivElement;
}

/** Replace a host's children only when the list actually changed (keeps focus/plot nodes). */
function ensureChildren(host: HTMLElement, children: readonly HTMLElement[]): void {
  const current = host.children;
  if (current.length === children.length) {
    let same = true;
    for (let index = 0; index < children.length; index += 1) {
      if (current[index] !== children[index]) {
        same = false;
        break;
      }
    }
    if (same) return;
  }
  host.replaceChildren(...children);
}

export class ScreenSummary extends SbElement {
  static observedAttributes = ["wide", "historical"];
  static override booleanAttributes = ["wide", "historical"];

  #dto: SummaryDto | null = null;
  #error: ErrorDto | null = null;
  #parts: SummaryParts | null = null;
  #plot: PlotHandle | null = null;
  #plotResize: ResizeObserver | null = null;
  #wide = false;
  #appliedWide: boolean | null = null;
  #wideParts: WideParts | null = null;
  #historical = false;
  #rideId = "";
  #menuOpen = false;
  #exportFlow: ExportFlow | null = null;

  /** Called when the error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

  /**
   * Report the wide shell header's text action (L04 `Quit`; set by mount from
   * ScreenContext.setHeaderAction; null in compact). The shell forwards the
   * emitted action back to this screen's own `sb-action` listener.
   */
  public setHeaderAction: ((label: string, actionName: string) => void) | null = null;

  /**
   * Report the wide shell header's secondary text action (L04 `Details ›`,
   * UI-27; set by mount from ScreenContext.setHeaderLink; null in compact).
   */
  public setHeaderLink: ((label: string, actionName: string) => void) | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  /** True when the screen draws its wide L04 composition (UI-21). */
  get wide(): boolean {
    return this.#wide;
  }

  set wide(value: boolean) {
    const next = Boolean(value);
    if (next === this.#wide) return;
    this.#wide = next;
    this.reflectBoolean("wide", next);
    if (next) this.#menuOpen = false;
    this.requestRender();
  }

  /** True when the screen is the past-ride summary opened from History (UI-28). */
  get historical(): boolean {
    return this.#historical;
  }

  set historical(value: boolean) {
    const next = Boolean(value);
    if (next === this.#historical) return;
    this.#historical = next;
    this.reflectBoolean("historical", next);
    if (next) this.#menuOpen = false;
    this.requestRender();
  }

  /** The ride id the historical mode was opened for (also `data-ride-id`). */
  get rideId(): string {
    return this.#rideId;
  }

  set rideId(value: string) {
    const next = value ?? "";
    if (next === this.#rideId) return;
    this.#rideId = next;
    if (next === "") this.removeAttribute("data-ride-id");
    else this.reflectString("data-ride-id", next);
    this.requestRender();
  }

  /** True while the phone header's `⋯` overflow menu is open (UI-28). */
  get menuOpen(): boolean {
    return this.#menuOpen;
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
    this.setAttribute("data-layout", this.#wide ? "wide" : "compact");
    this.setAttribute("data-mode", this.#historical ? "historical" : "live");
    const parts = this.ensureParts();
    this.applyLayout(parts);
    // The export flow's fixed overlay stays a child of the screen across a
    // layout switch (applyLayout replaces the screen's children).
    if (this.#exportFlow !== null && this.#exportFlow.parentElement !== this) {
      this.append(this.#exportFlow);
    }

    if (this.#error !== null) {
      this.disposePlot();
      parts.body.hidden = true;
      parts.footer.hidden = true;
      this.applyMenu(false, false);
      if (this.#wide) this.ensureWideParts().layout.hidden = true;
      parts.errorView.hidden = false;
      parts.errorView.applyProps({
        title: t("app.error.title"),
        body: `${t("app.error.body")} (${this.#error.message})`,
        actionLabel: t("app.error.retry"),
        actionName: SUMMARY_ACTIONS.retry
      });
      this.setHeaderAction?.("", "");
      this.setHeaderLink?.("", "");
      return;
    }

    parts.errorView.hidden = true;
    const dto = this.#dto;
    if (dto === null) {
      this.disposePlot();
      parts.body.hidden = true;
      parts.footer.hidden = true;
      this.applyMenu(false, false);
      if (this.#wide) this.ensureWideParts().layout.hidden = true;
      this.setHeaderAction?.("", "");
      this.setHeaderLink?.("", "");
      return;
    }
    if (this.#wide) {
      parts.body.hidden = true;
      this.ensureWideParts().layout.hidden = false;
    } else {
      parts.body.hidden = false;
    }
    this.renderDto(parts, dto);
  }

  private renderDto(parts: SummaryParts, dto: SummaryDto): void {
    const freeRide = dto.freeRide === true;
    const zones = !freeRide && Array.isArray(dto.zones) ? dto.zones : [];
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

    // The wide L04 composition draws the five-column zone table
    // (`ZONE / TIME / SHARE / AVG W / AVG HR`, RC follow-up after UI-21) in
    // place of the phone's zone · time · share rows; the table element is
    // swapped, never duplicated.
    const zoneTableEl: HTMLElement = this.#wide
      ? this.buildWideZoneTable(zones)
      : parts.zoneTable;
    const zoneBlocks: HTMLElement[] = [parts.zonesLabel, parts.bar, parts.legend, zoneTableEl];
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

    const bodyBlocks: HTMLElement[] = [parts.stats];
    if (!freeRide) bodyBlocks.push(parts.zones);
    if (intervals.length > 0) bodyBlocks.push(parts.intervals);
    if (graphAvailable) bodyBlocks.push(parts.graph);
    if (devices.length > 0) bodyBlocks.push(parts.devices);
    if (sync.length > 0) bodyBlocks.push(parts.sync);

    if (this.#wide) {
      // Wide L04 Summary (UI-21): the same blocks in two columns — the stats
      // column (six tiles, devices, sync) and the content column (graph,
      // zones, intervals). The compact graph card is never mounted.
      const wide = this.ensureWideParts();
      const sideBlocks: HTMLElement[] = [parts.stats];
      if (devices.length > 0) sideBlocks.push(parts.devices);
      if (sync.length > 0) sideBlocks.push(parts.sync);
      ensureChildren(wide.side, sideBlocks);

      const mainBlocks: HTMLElement[] = [];
      if (graphAvailable && graph !== null) {
        const totalMs = summaryGraphTotalMs(graph, dto.durationMs);
        wide.graph.applyProps({
          variant: "summary",
          samples: summaryGraphSamples(graph),
          totalMs
        });
        wide.panel.applyProps({
          bp: "wide",
          label: t("screens.summary.graph.label"),
          meta: summaryGraphSpanText(totalMs),
          axisUnit: t("screens.summary.graph.powerAxis")
        });
        mainBlocks.push(wide.chart);
      }
      if (!freeRide) mainBlocks.push(parts.zones);
      if (intervals.length > 0) mainBlocks.push(parts.intervals);
      ensureChildren(wide.main, mainBlocks);
    } else {
      parts.body.replaceChildren(...bodyBlocks);
    }

    this.disposePlot();
    if (!this.#wide && graphAvailable && graph !== null) this.mountGraph(parts, graph);

    // 6. The actions. Live: `Quit` (header text action) and `Done` (the one
    //    primary) exist only once the ride is finalised (PLT-16, DATA-02) and
    //    on the wide composition `Quit` is the LaptopShell header's action
    //    (UI-21). Historical (UI-28): both are gone, the header action slot
    //    stays empty and one `Back` control returns to History.
    const historical = this.#historical;
    const finalised = dto.finalised === true;
    const quit = t("screens.summary.quit");
    parts.header.applyProps({
      title: t("screens.summary.title"),
      back: false,
      actionLabel: finalised && !historical ? quit : "",
      actionGlyph: finalised && !historical ? quit : "",
      actionName: SUMMARY_ACTIONS.quit
    });
    if (this.#wide) {
      this.setHeaderAction?.(
        finalised ? quit : "",
        finalised ? SUMMARY_ACTIONS.quit : ""
      );
      // L04's secondary header action (UI-27): `Details ›` opens L11 Ride
      // details for this finished ride only.
      this.setHeaderLink?.(
        finalised ? t("screens.summary.details") : "",
        finalised ? SUMMARY_ACTIONS.details : ""
      );
    }
    // The phone header's `⋯` menu (UI-28): only a finalised ride has an
    // export, and the wide L04 has no `⋯` menu (the LaptopShell header owns
    // that surface).
    const menuAvailable = finalised && !this.#wide;
    this.applyMenu(menuAvailable && this.#menuOpen, menuAvailable);
    if (historical) {
      ensureChildren(parts.footer, [parts.back]);
      parts.footer.hidden = false;
    } else if (finalised) {
      ensureChildren(parts.footer, [parts.done]);
      parts.footer.hidden = false;
    } else {
      parts.footer.replaceChildren();
      parts.footer.hidden = true;
    }
  }

  /** Show or hide the `⋯` button and open or close the menu surface. */
  private applyMenu(open: boolean, visible: boolean): void {
    this.#menuOpen = open;
    const parts = this.#parts;
    if (parts === null) return;
    parts.menuButton.hidden = !visible;
    parts.menu.open = open;
  }

  /** Put the compact body or the wide L04 layout under the host. */
  private applyLayout(parts: SummaryParts): void {
    if (this.#appliedWide === this.#wide) return;
    if (this.#wide) {
      const wide = this.ensureWideParts();
      ensureChildren(wide.chart, [wide.panel]);
      if (wide.graph.parentElement !== wide.panel.plotSlot) wide.panel.plotSlot.append(wide.graph);
      wide.actions.append(parts.footer);
      ensureChildren(wide.grid, [wide.side, wide.main]);
      wide.layout.append(wide.grid, wide.actions);
      parts.body.replaceChildren();
      this.replaceChildren(wide.layout, parts.errorView);
    } else {
      this.replaceChildren(parts.headerRow, parts.body, parts.footer, parts.errorView);
    }
    this.#appliedWide = this.#wide;
  }

  /** Build the wide L04 Summary skeleton once (UI-21). */
  private ensureWideParts(): WideParts {
    if (this.#wideParts !== null) return this.#wideParts;

    const layout = document.createElement("div");
    layout.className = "sb-screen-summary__wide-layout";

    const grid = document.createElement("div");
    grid.className = "sb-screen-summary__wide-grid";

    const side = document.createElement("aside");
    side.className = "sb-screen-summary__wide-side";

    const main = document.createElement("div");
    main.className = "sb-screen-summary__wide-main";

    const chart = document.createElement("section");
    chart.className = "sb-screen-summary__wide-chart";
    chart.setAttribute("aria-label", t("screens.summary.graph.label"));

    const panel = document.createElement("sb-chart-panel") as ChartPanel;
    panel.classList.add("sb-screen-summary__wide-panel");

    const graph = document.createElement("sb-ride-graph") as RideGraph;
    graph.classList.add("sb-screen-summary__wide-graph");
    graph.applyProps({ variant: "summary" });
    panel.plotSlot.append(graph);

    const actions = document.createElement("div");
    actions.className = "sb-screen-summary__wide-actions";

    this.#wideParts = { layout, grid, side, main, chart, panel, graph, actions };
    return this.#wideParts;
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

  /**
   * The wide L04 zone table (RC follow-up after UI-21): the five columns of
   * the L04 Summary frame — ZONE / TIME / SHARE / AVG W / AVG HR — with the
   * plan's 380 / 200 / 180 / 200 / 160 column ratio set on the colgroup and
   * the numeric cells right-aligned by the stylesheet.
   */
  private buildWideZoneTable(zones: readonly ZoneShareDto[]): HTMLTableElement {
    const table = document.createElement("table");
    table.className = "sb-screen-summary__wide-zone-table";

    const colgroup = document.createElement("colgroup");
    for (const column of WIDE_ZONE_COLUMNS) {
      const col = document.createElement("col");
      col.className = `sb-screen-summary__wide-zone-col-${column.key}`;
      col.style.setProperty("width", wideZoneColumnWidth(column.plan));
      colgroup.append(col);
    }

    const head = document.createElement("thead");
    const headRow = document.createElement("tr");
    for (const column of WIDE_ZONE_COLUMNS) {
      const th = document.createElement("th");
      th.setAttribute("scope", "col");
      th.setAttribute("data-column", column.key);
      th.textContent = t(column.labelKey);
      headRow.append(th);
    }
    head.append(headRow);

    const body = document.createElement("tbody");
    for (const zone of zones) {
      const row = document.createElement("tr");
      row.className = "sb-screen-summary__wide-zone-row";
      row.setAttribute("data-zone", zone.zone);
      const cells = wideZoneCells(zone);
      for (const column of WIDE_ZONE_COLUMNS) {
        const cell: HTMLTableCellElement = document.createElement(
          column.key === "zone" ? "th" : "td"
        );
        cell.setAttribute("data-column", column.key);
        if (column.key === "zone") cell.setAttribute("scope", "row");
        cell.textContent = cells[column.key];
        row.append(cell);
      }
      body.append(row);
    }

    table.append(colgroup, head, body);
    return table;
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

    const headerRow = document.createElement("div");
    headerRow.className = "sb-screen-summary__header";

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.applyProps({ title: t("screens.summary.title"), back: false });

    // The phone's `⋯` overflow menu (UI-28): the contract MenuButton opening
    // the non-contract surface of ui/src/lib/menu.ts with its one export row.
    const menuButton = document.createElement("sb-menu-button") as MenuButton;
    menuButton.applyProps({
      label: t("screens.summary.menu.label"),
      action: SUMMARY_ACTIONS.menu
    });

    const menu = document.createElement("sb-menu") as SbMenu;
    menu.applyProps({
      label: t("screens.summary.menu.label"),
      rows: [{ action: SUMMARY_ACTIONS.export, label: t("screens.summary.menu.export") }]
    });
    menu.hidden = true;

    headerRow.append(header, menuButton, menu);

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

    // Historical mode's one control (UI-28, `05 Summary — past ride`: the
    // bottom band's secondary slot relabelled `Back` to History): attached
    // only in historical mode, never beside Done.
    const back = document.createElement("sb-button-secondary") as ButtonSecondary;
    back.applyProps({ label: t("screens.summary.back"), action: SUMMARY_ACTIONS.backControl });

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-summary__error");
    errorView.hidden = true;

    this.replaceChildren(headerRow, body, footer, errorView);
    this.#parts = {
      headerRow,
      header,
      menuButton,
      menu,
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
      back,
      errorView
    };
    return this.#parts;
  }

  private openExportFlow(rideId: string): void {
    if (this.#exportFlow !== null) return;
    const flow = document.createElement("sb-export-flow") as ExportFlow;
    flow.classList.add("sb-screen-summary__export-flow");
    flow.applyProps({ rideId, layout: "sheet" });
    this.#exportFlow = flow;
    this.append(flow);
  }

  private readonly onAction = (event: Event): void => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    // Our own re-emit (the route-carrying done / quit action) bubbles back to
    // the host; ignore it so the screen never answers itself. An action the
    // shell hands over from the wide header (Quit, no route yet) arrives on
    // this element and is answered like a child component's action.
    if (event.target === this && "route" in detail) return;
    const name = (detail as { name?: unknown }).name;

    switch (name) {
      case SUMMARY_ACTIONS.menu:
        // The phone header's `⋯` (UI-28): toggles the overflow menu surface.
        if (event.target === this) break;
        if (this.#wide || this.#dto?.finalised !== true) break;
        this.#menuOpen = !this.#menuOpen;
        this.requestRender();
        break;
      case MENU_CLOSE_ACTION:
        // Scrim tap or Escape: the owner closes the menu (nothing navigates).
        if (!this.#menuOpen) break;
        this.#menuOpen = false;
        this.requestRender();
        break;
      case SUMMARY_ACTIONS.export: {
        // The overflow menu's one row (DATA-05, Q32 = c): re-emit with the
        // ride id so UI-29's export flow can open the native save dialog
        // through ipc.ts. Never on the wide composition.
        if (event.target === this) break;
        if (this.#wide || this.#dto?.finalised !== true) break;
        const rideId =
          this.#historical && this.#rideId !== "" ? this.#rideId : this.#dto.rideId ?? "";
        if (rideId === "") break;
        this.#menuOpen = false;
        this.requestRender();
        this.emit("sb-action", { name: SUMMARY_ACTIONS.export, rideId });
        // The export flow (UI-29, DSN-11): the shared surface as the phone's
        // bottom sheet over 05 Summary.
        this.openExportFlow(rideId);
        break;
      }
      case EXPORT_FLOW_ACTIONS.close:
        this.#exportFlow = null;
        break;
      case SUMMARY_ACTIONS.backControl:
        // Historical mode's one control (UI-28): back to 13 History. The
        // routed re-emit is the only `back` that reaches the shell.
        if (event.target === this) break;
        if (!this.#historical) break;
        this.emit("sb-action", { name: SUMMARY_ACTIONS.back, route: "history" });
        break;
      case SUMMARY_ACTIONS.details:
        // L04 `Details ›` (UI-27): only the finished live ride has a detail view.
        if (this.#historical || this.#dto?.finalised !== true) break;
        this.emit("sb-action", {
          name: SUMMARY_ACTIONS.details,
          route: "detail",
          rideId: this.#dto.rideId
        });
        break;
      case SUMMARY_ACTIONS.done:
      case SUMMARY_ACTIONS.quit:
        // Both close the summary and route home without discarding anything
        // (WKT-23): the ride is already saved. They exist only once the ride
        // is finalised (PLT-16, DATA-02) and never in historical mode, where
        // `Back` is the one control (UI-28).
        if (this.#historical || this.#dto?.finalised !== true) break;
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
  // Historical mode (UI-28) reads the stored ride (`ride_detail`); the live
  // post-ride summary keeps reading `ride_summary`.
  const pending =
    screen.historical && screen.rideId !== "" ? rideDetail(screen.rideId) : rideSummary();
  pending.then(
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
  const wide = ctx.wide === true;
  const rideId = typeof ctx.rideId === "string" ? ctx.rideId : "";
  const screen = document.createElement("sb-screen-summary") as ScreenSummary;
  screen.className = "sb-screen sb-screen-summary";
  screen.setAttribute("data-route", ctx.route);
  screen.retry = () => load(screen);
  screen.setHeaderAction = ctx.setHeaderAction ?? null;
  screen.setHeaderLink = ctx.setHeaderLink ?? null;
  screen.wide = wide;
  screen.rideId = rideId;
  // A ride id on the compact route is the past-ride summary (13 History's
  // row, UI-28); the laptop opens L11 for the same row.
  screen.historical = !wide && rideId !== "";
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
  active.setHeaderAction = null;
  active.setHeaderLink = null;
  active.remove();
  active = null;
}
