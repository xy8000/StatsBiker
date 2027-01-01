// <sb-screen-summary> — 05 Summary / Ride complete = Ride details (plan §3
// orders 19, 20, 23 and 25; UI-15, UI-16, UI-21, UI-27, UI-28; WKT-23, PLT-16,
// ANA-10, ANA-11, ANA-12, DATA-02, DATA-03, DATA-04, DATA-05, DATA-09,
// DATA-13; Q29 = a, Q30 = a, Q31 = a, Q32 = c, Q35 = b, Q36 = b).
//
// The ONE ride screen of the app (operator report 2026-12-19, v0.1.3: "Ride
// complete" and "Ride details" become one — the ride-complete screen looks
// like the details screen, the separate details screen is gone, and a click
// on a completed ride in History opens this screen titled "Ride details").
// It has two modes, one composition per layout, and reads one ride:
//
//   - live (`historical` false): the post-ride screen, read from
//     `ride_summary`. Header `Ride complete`; `Quit` as the header text
//     action and `Done` as the one primary exist only once the ride is
//     finalised (PLT-16, DATA-02); on the wide composition `Quit` is the
//     LaptopShell header's text action (setHeaderAction);
//   - historical (`historical` true, `rideId` given from a History row —
//     compact AND wide now, UI-27/UI-28): the stored ride, read from
//     `ride_detail { rideId }`. Header `Ride details`; on the laptop the ride
//     meta (`15 Dec 2026 · Sweet Spot 3 × 10`) is the shell header's subtitle
//     (the phone header keeps its title alone — its row also carries the `⋯`
//     button); `Quit` and `Done` are gone and the screen returns to History —
//     the compact footer `Back` control (132 px, `05 Summary — past ride`) or
//     the wide LaptopShell back chevron, and the merged ride names both
//     sources (Q36 = b, `mergedFrom` travels through ScreenContext).
//
// What the screen renders from the one read (every value read-only text):
//   - the six statistics one under another on the phone (WKT-23) / the six
//     L04 stat tiles beside the content column on the laptop: duration,
//     average power, max power, work kJ, cadence, heart rate — `N.A.` when
//     the source was absent (the formatters render N.A. for null, never 0);
//   - the zone distribution: the static `ZoneProgressBar` (one segment per
//     zone Z1 → Z7, 2 px gaps, never under 2 px — style-guide §13 rule 4),
//     the `ZoneLegendItem` key of the bar, one contract `ZoneRow` per zone
//     (`zone · time · share`) / the five-column L04 zone table (ZONE / TIME /
//     SHARE / AVG W / AVG HR) and the Sweet Spot "of which" line under the
//     table (`of which SS · mm:ss · nn %`, style-guide §13 rule 9) — never
//     an eighth segment; the line is not attached when `sweetSpot` is null;
//   - the heart-rate zone distribution (issue 548, 2026-12-29): the SAME
//     block anatomy as the power-zone block — its own overline, a static
//     `ZoneProgressBar` on the band words `h1` … `h5`, the `ZoneLegendItem`
//     key and the `ZoneRow` band variant (two-line label `Z1 50–60 %` /
//     `93–111 bpm`, share track and share text from `sharePermille`) / the
//     wide four-column table (BAND / BPM / TIME / SHARE, no AVG W / AVG HR);
//     the band colours are the five-colour heart-rate ramp `zone.h1` …
//     `zone.h5` (style-guide §13 "Heart-rate zones"), never the power
//     `zone.z*` tokens. Directly after the power `zones` block on the page;
//     `HR max not set` when a stored ride carries no bands, no block at all
//     on a live `ride_summary` with an empty list;
//   - the interval table (WKT-23): exactly six columns — Block, Duration,
//     Target W, Avg W, Avg cadence, Avg HR — and NO deviation column; the
//     block is not attached on a free ride (no intervals); the last block of
//     the phone body since 2026-12-29 (operator finding 6, v0.1.25: "move the
//     laps at the bottom of the page") — the wide main column already ends
//     with it;
//   - the ride graph (UI-16, UI-21, UI-27, WKT-23, Q25 = a): the compact
//     uPlot plot through `ui/src/ride/uplot.ts` on the phone, and the wide
//     `<sb-ride-graph variant="detail">` (1152 x 520, hover cursor, whole
//     ride) inside the contract ChartPanel on the laptop — left axis
//     `Power (W)` from 0 W, right axis `Heart rate (bpm)` over the observed
//     HR range, gridlines on the power axis only, no third axis and no
//     cadence trace (style-guide §13). A graph without a heart-rate series
//     draws the power trace only; a graph with no trace is not attached;
//   - the one devices & sync section `sb-screen-summary__ride-log` (issue
//     issue 550 design comment, 2026-12-29): a `sb-section-label` overline
//     (`Devices & sync`), the contract `DeviceChip` line (`role · name`, one
//     per device, omitted when the ride lists none) and one destination row
//     per destination — the union of the read's `sync[]` and `uploads[]` so
//     the destination prints once. Each row: the destination 13/600, the
//     contract `SyncStateChip` on the DTO's state word verbatim (`Not
//     configured` only while the destination is unconfigured, never an error
//     — WKT-23, SYNC-07; the ride's own word once it is configured, V17-5),
//     the facts line `remote <id> · <date> · <time>` (or `not uploaded yet`)
//     and, when the ride id is known and the destination has an upload entry,
//     the per-ride `Audit log ›` link in the row's trailing cell. The section
//     is attached only when at least one device, sync entry or upload exists;
//   - the ride-details block (L11, UI-27) in both layouts: the merged ride's
//     sources line (Q36 = b, only when the row named duplicates). The snapshot
//     line and its ANA-10 rule sentence are gone from the user view (operator
//     finding 4, v0.1.25, 2026-12-29); the values stay in the ride record
//     (DATA-13 / ANA-10 are data rules); the heart-rate zone block moved out
//     of this block into its own section after `zones` (issue 548,
//     2026-12-29). The screen no longer draws
//     the L11 one-line facts row: its seven figures are the six statistics
//     plus the Sweet Spot "of which" line, which this screen keeps rendering
//     (recorded in the PR body — rendering both would print every figure
//     twice);
//   - the actions: live and finalised — `Done` (the one primary, compact
//     footer / wide bottom right), `Quit` (header text action) and, on the
//     laptop, the L11 `Delete…` (Q29 = a: the contract destructive
//     `DialogDanger` in a `DialogShell` whose body states the consequence,
//     `Deletes this ride and its samples on this device.` — issue 418 — and
//     which asks `Also delete in Intervals.icu` while the ride is synced
//     there with a remote id, Q48 = c, issue 417; confirming calls
//     `delete_ride { rideId, confirmed: true, remote? }` and routes back to
//     History with the tombstone's answer) and `Export` (contract
//     `ButtonSecondary` 200 x 44
//     emitting `sb-action { name: "export", rideId }`; the flow is UI-29).
//     Historical: the laptop offers `Delete…` and `Export`, the phone keeps
//     the `⋯` overflow menu (UI-28: `MenuButton` + `ui/src/lib/menu.ts`
//     carrying the one row `Export ride · FIT`, DATA-05, Q32 = c) — phone
//     deletion lives on the History row sheet (DATA-09). Export on the phone
//     opens the shared flow as the bottom sheet, on the laptop as the dialog;
//   - the compact footer loses its `Done` / `Back` slots to nothing before a
//     ride is finalised, and `Quit` / `Done` both route to `home` and discard
//     nothing (the ride is already saved, WKT-23).
//
// Wide (>= 1200 px) is the L04 Summary block inside the LaptopShell: the
// stats column (368 px: six L04 stat tiles, then the one devices & sync card)
// beside the content column (760 px: the 1152 x 520 ride graph in its ChartPanel, the
// zone distribution, the heart-rate zone distribution, the ride-details block
// and the interval table) — the same blocks as the compact composition, moved
// not copied. There is no load / NP / TSS / gap figure (Q18 = a, DATA-14).
//
// State lives in the module: `mount(root, ctx)` creates the element, fills it
// from `rideSummary()` (live) or `rideDetail(rideId)` (historical) and keeps
// the one read per mount; `update(dto)` accepts a SummaryDto the shell or a
// test delivers; `unmount()` drops the element and ignores a late answer. The
// screen never computes a domain figure (ADR-0006) — it formats the DTO and
// composes contract components.

import "./Summary.css";
import "../lib/compactFooterBar.css";
import "../lib/tableBand.css";
import "../lib/tableSurface.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { ChartPanel } from "../components/ChartPanel";
import { DeviceChip } from "../components/DeviceChip";
import { DialogDanger } from "../components/DialogDanger";
import { DialogShell } from "../components/DialogShell";
import { EmptyState } from "../components/EmptyState";
import { hrBandBpmRange, hrBandPercentRange, hrBandTag } from "../components/HrZoneRow";
import { MenuButton } from "../components/MenuButton";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { SyncStateChip } from "../components/SyncStateChip";
import { ZoneLegendItem } from "../components/ZoneLegendItem";
import { ZoneRow } from "../components/ZoneRow";
import { t, type StringKey } from "../copy/strings";
import {
  deleteRide,
  rideDetail,
  rideSummary,
  toErrorDto,
  type DeviceLineDto,
  type ErrorDto,
  type HrZoneTimeDto,
  type PowerCurvePointDto,
  type RideGraphDto,
  type RideUploadDto,
  type SummaryDto,
  type SummaryIntervalDto,
  type SweetSpotDto,
  type SyncStateDto,
  type ZoneShareDto
} from "../ipc";
import {
  DELETE_REMOTE_DESTINATION,
  createDeleteRemoteOption,
  type DeleteRemoteOption
} from "../lib/deleteRemoteOption";
import { SbElement, textWord } from "../lib/element";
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
import { destinationLabel } from "../lib/syncWords";
import { ZoneProgressBar, type ZoneSegmentInput } from "../ride/ZoneProgressBar";
import { RideGraph, type LiveSample } from "../ride/RideGraph";
import { fillRideGaps } from "../ride/traceAlign";
import {
  POWER_CURVE_WIDE_FALLBACK_WIDTH,
  POWER_CURVE_WIDE_HEIGHT,
  powerCurveData,
  powerCurveHasCurve,
  powerCurveOptions,
  powerCurveSpanText
} from "../ride/PowerCurve";
import { EXPORT_FLOW_ACTIONS, ExportFlow } from "./ExportFlow";
import { formatHistoryWhen, formatHistoryWideDate } from "./History";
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
import type { LaptopFooterAction, ScreenContext } from "./screen";

/** The sb-action names the summary screen handles (and the shell may observe). */
export const SUMMARY_ACTIONS = {
  done: "done",
  quit: "quit",
  /** The header `⋯` MenuButton (compact): toggles the overflow menu (UI-28). */
  menu: "menu",
  /** The export entry (the `⋯` row on the phone, the `Export` button wide). */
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
  retry: "retry",
  /** `Delete…` (L11, Q29 = a): asks the shell about the ride and opens the dialog. */
  delete: "delete",
  /**
   * The wide shell footer's `Delete…` (L11, issue 416): the danger text action the
   * LaptopShell renders from the footer contract. Its click is forwarded to
   * this screen, which opens the confirmation (the outward `delete` follows).
   */
  footerDelete: "summaryFooterDelete",
  /**
   * The wide shell footer's `Export` (L11, issue 416, DATA-05): the secondary the
   * LaptopShell renders; forwarded like `footerDelete`, it opens the flow.
   */
  footerExport: "summaryFooterExport",
  deleteConfirm: "deleteConfirm",
  deleteCancel: "deleteCancel",
  /** The routed action a confirmed delete emits: back to 13 History. */
  deleted: "deleted",
  /** The per-ride `Audit log ›` link on an upload row (UI-39): routes to `audit` with the ride id. */
  auditLog: "auditLog"
} as const;

/**
 * The six interval-table columns in WKT-23 order — no deviation column. The
 * visible header is the DSN-05 Blocks-sheet label on the phone; `name` is the
 * full WKT-23 column name, the header's accessible name. `width` is the
 * column's share of the table so the six columns fit the 358 px phone column
 * without a mid-word break beside the 8 px inline cell padding (ISSUE-259:
 * measured in Chromium — TARGET 49 px, AVG W 42.4, DUR value 37.5, CAD 26.4,
 * 3-digit values 24.8, 10:00 37.5 — the block column absorbs the remainder).
 */
export const INTERVAL_COLUMNS = [
  { key: "block", labelKey: "screens.summary.column.block", nameKey: "screens.summary.columnName.block", width: "26.5%" },
  { key: "duration", labelKey: "screens.summary.column.duration", nameKey: "screens.summary.columnName.duration", width: "15%" },
  { key: "targetW", labelKey: "screens.summary.column.targetW", nameKey: "screens.summary.columnName.targetW", width: "18.5%" },
  { key: "avgW", labelKey: "screens.summary.column.avgW", nameKey: "screens.summary.columnName.avgW", width: "16.5%" },
  { key: "avgCadence", labelKey: "screens.summary.column.avgCadence", nameKey: "screens.summary.columnName.avgCadence", width: "12%" },
  { key: "avgHr", labelKey: "screens.summary.column.avgHr", nameKey: "screens.summary.columnName.avgHr", width: "11.5%" }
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

/**
 * The heart-rate band block's palette key: `h1` … `h5` derived from the DTO's
 * `index` (the DTO carries no band word; issue 548 design comment).
 */
export function hrZoneKey(zone: Pick<HrZoneTimeDto, "index">): string {
  return `h${zone.index}`;
}

/** The band's label in the key and the tables: tag + percent range (`Z1 50–60 %`). */
export function hrZoneBandTitle(zone: HrZoneTimeDto): string {
  return `${hrBandTag(zone.index)} ${hrZoneBandLabel(zone)}`;
}

/** The heart-rate distribution bar's segments: one per band, zone `h1` … `h5`. */
export function hrZoneBarSegments(bands: readonly HrZoneTimeDto[]): ZoneSegmentInput[] {
  return bands.map((band) => ({ zone: hrZoneKey(band), durationS: band.durationMs / 1000 }));
}

/** One ZoneRow's props for a heart-rate band (the band variant of the row). */
export type HrZoneRowView = {
  readonly zone: string;
  readonly name: string;
  readonly range: string;
  readonly time: string;
  readonly pct: string;
  readonly sharePermille: number;
};

/** The `band · bpm range · time · share` row of one heart-rate band (issue 548). */
export function hrZoneRowView(zone: HrZoneTimeDto): HrZoneRowView {
  return {
    zone: hrZoneKey(zone),
    name: hrZoneBandTitle(zone),
    range: hrZoneBpmRange(zone),
    time: formatDuration(zone.durationMs),
    pct: formatSharePercent(zone.sharePermille),
    sharePermille: zone.sharePermille
  };
}

/**
 * The laptop wide heart-rate zone table's four columns (issue 548 design
 * comment): BAND 380 / BPM 240 / TIME 200 / SHARE 180 — no AVG W / AVG HR,
 * the DTO carries no per-band averages.
 */
export const WIDE_HR_ZONE_COLUMNS = [
  { key: "band", labelKey: "screens.summary.hrZoneColumn.band", plan: 380 },
  { key: "bpm", labelKey: "screens.summary.hrZoneColumn.bpm", plan: 240 },
  { key: "time", labelKey: "screens.summary.hrZoneColumn.time", plan: 200 },
  { key: "share", labelKey: "screens.summary.hrZoneColumn.share", plan: 180 }
] as const;

export type WideHrZoneColumnKey = (typeof WIDE_HR_ZONE_COLUMNS)[number]["key"];

/** The wide heart-rate table's plan total: 380 + 240 + 200 + 180 = 1000. */
export const WIDE_HR_ZONE_PLAN_TOTAL = WIDE_HR_ZONE_COLUMNS.reduce(
  (total, column) => total + column.plan,
  0
);

/** A plan weight as the HR colgroup's percentage of the inner table width. */
export function wideHrZoneColumnWidth(plan: number): string {
  return `${((plan / WIDE_HR_ZONE_PLAN_TOTAL) * 100).toFixed(4)}%`;
}

/** One row of the wide heart-rate table: band, bpm range, time and share. */
export function wideHrZoneCells(zone: HrZoneTimeDto): Record<WideHrZoneColumnKey, string> {
  return {
    band: hrZoneBandTitle(zone),
    bpm: hrZoneBpmRange(zone),
    time: formatDuration(zone.durationMs),
    share: formatSharePercent(zone.sharePermille)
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

/** The destination word of an upload fact row: `intervals` → `Intervals.icu`. */
export function uploadDestinationText(upload: Pick<RideUploadDto, "destination">): string {
  return destinationLabel(upload.destination);
}

/** One destination row of the ride log (issue 550): the destination as
 * printed, the state word the read carries (verbatim) and the upload entry
 * when the ride has one for this destination. */
export type SummaryRideLogRow = {
  readonly destination: string;
  readonly state: string;
  readonly upload: RideUploadDto | null;
};

/**
 * The ride log's destination key and printed name (issue 550): the union of
 * the read's `sync[]` and `uploads[]` is keyed on the printed destination —
 * the sync row names `Intervals.icu` while the upload row carries the word
 * `intervals`, so both print and key as `Intervals.icu` (one row per
 * destination). An unknown word prints as-is.
 */
export function rideLogDestination(destination: string): string {
  return destinationLabel(destination);
}

/**
 * The ride log's facts line (issue 550): the remote id joined with the
 * upload time by `screens.summary.uploads.join` (`remote 8f3c2a1 · 28 Dec ·
 * 17:54`); no upload entry → `not uploaded yet`, no time; an upload without a
 * remote id → `not uploaded yet` plus the time.
 */
export function rideLogFacts(
  upload: Pick<RideUploadDto, "remoteId" | "uploadedAtEpochMs"> | null
): string {
  if (upload === null) return t("screens.summary.uploads.noRemote");
  const remote = uploadRemoteText(upload);
  const when = uploadTimeText(upload);
  return when === ""
    ? remote
    : `${remote}${t("screens.summary.uploads.join")}${when}`;
}

/**
 * The ride log's state word (issue 550 design comment): the sync entry's
 * word when the read carries one for the destination; else `synced` when the
 * upload carries a remote id, else `pending`. The word goes to the
 * contract SyncStateChip verbatim.
 */
export function rideLogState(sync: SyncStateDto | null, upload: RideUploadDto | null): string {
  if (sync !== null) return sync.state;
  const id = upload !== null && typeof upload.remoteId === "string" ? upload.remoteId.trim() : "";
  return id === "" ? "pending" : "synced";
}

/**
 * The ride log's destination rows (issue 550): one row per destination —
 * the read's `sync[]` entries in order, then every `uploads[]` destination
 * that has no sync entry, in order. A destination never appears twice.
 */
export function summaryRideLogRows(dto: SummaryDto): SummaryRideLogRow[] {
  const sync = Array.isArray(dto.sync) ? dto.sync : [];
  const uploads = Array.isArray(dto.uploads) ? dto.uploads : [];
  const uploadByDestination = new Map<string, RideUploadDto>();
  for (const upload of uploads) {
    const key = rideLogDestination(String(upload.destination ?? ""));
    if (!uploadByDestination.has(key)) uploadByDestination.set(key, upload);
  }
  const rows: SummaryRideLogRow[] = [];
  const seen = new Set<string>();
  for (const entry of sync) {
    const destination = rideLogDestination(String(entry.destination ?? ""));
    if (seen.has(destination)) continue;
    seen.add(destination);
    const upload = uploadByDestination.get(destination) ?? null;
    rows.push({ destination, state: rideLogState(entry, upload), upload });
  }
  for (const upload of uploads) {
    const destination = rideLogDestination(String(upload.destination ?? ""));
    if (seen.has(destination)) continue;
    seen.add(destination);
    rows.push({ destination, state: rideLogState(null, upload), upload });
  }
  return rows;
}

/**
 * Whether the delete confirmation offers the opt-in row `Also delete in
 * Intervals.icu` (Q48 = c, DATA-09, issue 417): the ride is synced at
 * Intervals.icu **with a remote id** in the read's own facts — the ride log's
 * row for the destination reads `synced` and its upload carries the remote
 * id. Strava and Garmin are never remote-delete targets (SYNC-13), so the one
 * destination this read knows is the one asked about.
 */
export function remoteDeleteAvailable(dto: Pick<SummaryDto, "sync" | "uploads">): boolean {
  const intervals = rideLogDestination(DELETE_REMOTE_DESTINATION);
  const sync = Array.isArray(dto.sync) ? dto.sync : [];
  const uploads = Array.isArray(dto.uploads) ? dto.uploads : [];
  const entry = sync.find(
    (row) => rideLogDestination(String(row.destination ?? "")) === intervals
  );
  if (entry?.state !== "synced") return false;
  const upload = uploads.find(
    (row) => rideLogDestination(String(row.destination ?? "")) === intervals
  );
  const remoteId =
    upload !== undefined && typeof upload.remoteId === "string" ? upload.remoteId.trim() : "";
  return remoteId !== "";
}

/**
 * `remote 8f3c2a1` from the DTO's remote id, or `not uploaded yet` while the
 * destination has not named one (SYNC-01: the per-ride view shows the
 * destination, the time and the remote id).
 */
export function uploadRemoteText(upload: Pick<RideUploadDto, "remoteId">): string {
  const id = typeof upload.remoteId === "string" ? upload.remoteId.trim() : "";
  return id === ""
    ? t("screens.summary.uploads.noRemote")
    : `${t("screens.summary.uploads.remote")} ${id}`;
}

/** The upload time `2 Dec · 08:12` from the DTO's own instant, or "" before an upload. */
export function uploadTimeText(upload: Pick<RideUploadDto, "uploadedAtEpochMs">): string {
  return formatHistoryWhen(upload.uploadedAtEpochMs ?? NaN);
}

/**
 * The ride meta line (the wide header's subtitle — the compact header keeps
 * its title alone): `02 Dec 2026 · Sweet Spot 3 × 10` — the L12 date format
 * and the workout name, `—` for a plan-less or free ride (Q31 = a).
 */
export function formatRideDetailMeta(dto: SummaryDto): string {
  const date = formatHistoryWideDate(dto.startedAtEpochMs);
  const workout =
    typeof dto.workoutName === "string" && dto.workoutName.trim() !== ""
      ? dto.workoutName
      : t("screens.rideDetail.noWorkout");
  return date === "" ? workout : `${date}${t("screens.rideDetail.dot")}${workout}`;
}

/** The merged ride's sources line, or "" for an unmerged ride (Q36 = b). */
export function formatRideDetailSources(rideId: string, mergedFrom: readonly string[]): string {
  const merged = mergedFrom.filter((value) => typeof value === "string" && value !== "");
  if (merged.length === 0) return "";
  const dot = t("screens.rideDetail.dot");
  return [
    t("screens.rideDetail.sources.prefix"),
    [rideId, ...merged].join(" + "),
    t("screens.rideDetail.sources.kept")
  ].join(dot);
}

/** One HR band's percent label: `50–60 %` (the neutral HrZoneRow band, Q35 = b). */
export function hrZoneBandLabel(zone: HrZoneTimeDto): string {
  return hrBandPercentRange(zone.lowPercent, zone.highPercent);
}

/** One HR band's bpm range: `93–111 bpm`. */
export function hrZoneBpmRange(zone: HrZoneTimeDto): string {
  return hrBandBpmRange(zone.lowBpm, zone.highBpm);
}

/** One HR band's stored time as the block prints it: `mm:ss`. */
export function hrZoneTime(zone: HrZoneTimeDto): string {
  return formatDuration(zone.durationMs);
}

/**
 * The summary graph's samples for the wide RideGraph (`variant="detail"`):
 * the decimated DTO points as ride-relative time plus power and heart-rate
 * readings. Cadence is never part of the graph (style-guide §13, UI-16/UI-20).
 */
export function summaryGraphSamples(graph: RideGraphDto): LiveSample[] {
  const points = Array.isArray(graph.points) ? graph.points : [];
  return points
    .filter((point) => Number.isFinite(point.tMs))
    .map((point) => ({
      tMs: point.tMs,
      // The saved ride graph is one whole-ride series on the ride clock
      // (ISSUE-274): the detail face plots tMs, never a plan clock.
      planTMs: null,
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
 * neither averages nor re-samples them. `fillRideGaps` bridges the ≤ 2 s
 * holes a staggered second source leaves between its own samples (issue 323), so a
 * channel draws as one trace instead of isolated points.
 */
export function summaryGraphData(graph: RideGraphDto): PlotData {
  const points = Array.isArray(graph.points) ? graph.points : [];
  const presence = summaryGraphPresence(graph);
  const xMs = points.map((point) => (Number.isFinite(point.tMs) ? point.tMs : 0));
  const x = xMs.map((milliseconds) => milliseconds / 1000);
  const columns: Array<Array<number | null>> = [];
  if (presence.power) columns.push(fillRideGaps(xMs, points.map((point) => point.powerW)));
  if (presence.heartRate) {
    columns.push(fillRideGaps(xMs, points.map((point) => point.heartRateBpm)));
  }
  return [x, ...columns] as PlotData;
}

/**
 * The right axis spans the ride's observed heart-rate range (style-guide §13
 * rule 9): the DTO's min/max, falling back to the points when the bounds are
 * null. A flat range is widened by one bpm so uPlot has a positive span.
 */
export function summaryHeartRateRange(graph: RideGraphDto): PlotRange {
  const bounds = heartRateBounds(graph);
  if (bounds === null) return [0, 1];
  const [lo, hi] = bounds;
  if (hi > lo) return [lo, hi];
  return [lo - 1, lo + 1];
}

/** The observed heart-rate bounds of the graph: the DTO's, else the points'. */
function heartRateBounds(graph: RideGraphDto): [number, number] | null {
  const lo = finiteOrNull(graph.minHeartRateBpm);
  const hi = finiteOrNull(graph.maxHeartRateBpm);
  if (lo !== null && hi !== null) return [lo, hi];
  return observedHeartRateBounds(graph, lo, hi);
}

/**
 * The heart-rate bounds from the points: fills whichever side the DTO left
 * null and widens a given side with the points' range.
 */
function observedHeartRateBounds(
  graph: RideGraphDto,
  initialLo: number | null,
  initialHi: number | null
): [number, number] | null {
  let lo = initialLo;
  let hi = initialHi;
  const points = Array.isArray(graph.points) ? graph.points : [];
  for (const point of points) {
    const value = finiteOrNull(point.heartRateBpm);
    if (value === null) continue;
    const widened = widenHeartRateBounds(lo, hi, value);
    lo = widened.lo;
    hi = widened.hi;
  }
  if (lo === null || hi === null) return null;
  return [lo, hi];
}

/** One point folded into the bounds: a null side takes the point's value. */
function widenHeartRateBounds(
  lo: number | null,
  hi: number | null,
  value: number
): { lo: number; hi: number } {
  return {
    lo: lo === null ? value : Math.min(lo, value),
    hi: hi === null ? value : Math.max(hi, value)
  };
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

/** The counts of the ride log's device chips and destination rows. */
interface RideLogCounts {
  readonly devices: number;
  readonly rows: number;
}

/**
 * The `detail` of an `sb-action` event, or null when the screen ignores it.
 *
 * Our own re-emit (the route-carrying done / quit / deleted action)
 * bubbles back to the host; ignore it so the screen never answers itself.
 * An action the shell hands over from the wide header (Quit, no route
 * yet) arrives on this element and is answered like a child component's
 * action.
 */
function summaryActionDetail(event: Event, host: EventTarget): object | null {
  const detail = (event as CustomEvent<unknown>).detail;
  if (typeof detail !== "object") return null;
  if (detail === null) return null;
  if (event.target === host && "route" in detail) return null;
  return detail;
}

/** Whether the ride graph carries a trace that is worth mounting. */
function summaryGraphAvailable(graph: RideGraphDto | null): boolean {
  if (graph === null) return false;
  const presence = summaryGraphPresence(graph);
  return presence.power || presence.heartRate;
}

/** The footer controls of the historical and the finalised ride (UI-27, UI-28). */
function summaryFooterChildren(
  parts: SummaryParts,
  historical: boolean,
  finalised: boolean
): HTMLElement[] {
  if (historical) return [parts.back];
  if (!finalised) return [];
  return [parts.done];
}

/**
 * The wide shell footer's leading actions (issue 416, style-guide §19): the L11
 * `Delete…` danger text action and the `Export` secondary, in that order,
 * before the one primary. Only a finalised ride or a stored ride offers them;
 * the elements and their styling belong to the shared LaptopShell footer
 * (`.sb-wide-action-bar`), the screen owns the words, the action names and the
 * behaviour behind them.
 */
function summaryFooterLeading(historical: boolean, finalised: boolean): LaptopFooterAction[] {
  if (!historical && !finalised) return [];
  return [
    {
      label: t("screens.rideDetail.deleteAction"),
      action: SUMMARY_ACTIONS.footerDelete,
      variant: "danger",
      className: "sb-screen-summary__delete"
    },
    {
      label: t("screens.rideDetail.export"),
      action: SUMMARY_ACTIONS.footerExport,
      variant: "secondary",
      className: "sb-screen-summary__export"
    }
  ];
}

/**
 * The compact body's blocks in order. The ride-details block follows the
 * graph, as on the wide screen and in the L11 master (lines under the chart);
 * the interval (laps) table closes the phone body after the devices & sync
 * section (operator finding 6, v0.1.25, 2026-12-29: "move the laps at the bottom
 * of the page") — the same position the wide main column already gives it.
 */
function summaryBodyBlocks(
  parts: SummaryParts,
  freeRide: boolean,
  hrAttached: boolean,
  intervalCount: number,
  graphAvailable: boolean,
  powerCurveAvailable: boolean,
  counts: RideLogCounts
): HTMLElement[] {
  const bodyBlocks: HTMLElement[] = [parts.stats];
  if (!freeRide) bodyBlocks.push(parts.zones);
  if (hrAttached) bodyBlocks.push(parts.hrZones);
  if (graphAvailable) bodyBlocks.push(parts.graph);
  // The power curve sits directly under the ride graph (issue 551): the
  // ride's two power charts read as a pair before the distributions.
  if (powerCurveAvailable) bodyBlocks.push(parts.powerCurve);
  bodyBlocks.push(parts.details);
  if (counts.devices > 0 || counts.rows > 0) bodyBlocks.push(parts.rideLog);
  if (intervalCount > 0) bodyBlocks.push(parts.intervals);
  return bodyBlocks;
}

/** The Ride / Max legend above the power-curve plot (issue 788). */
function createPowerLegend(): HTMLUListElement {
  const legend = document.createElement("ul");
  legend.className = "sb-screen-summary__power-legend";
  const items: Array<{ series: string; label: string }> = [
    { series: "ride", label: t("screens.summary.powerCurve.seriesRide") },
    { series: "max", label: t("screens.summary.powerCurve.seriesMax") }
  ];
  for (const entry of items) {
    const row = document.createElement("li");
    row.className = "sb-screen-summary__power-legend-item";
    const swatch = document.createElement("span");
    swatch.className = "sb-screen-summary__power-legend-swatch";
    swatch.dataset.series = entry.series;
    swatch.setAttribute("aria-hidden", "true");
    const word = document.createElement("span");
    word.textContent = entry.label;
    row.append(swatch, word);
    legend.append(row);
  }
  return legend;
}

/** The mean-max helper line under the power-curve plot (issue 788, operator
 * feedback 2027-01-01: the card names what the curve is). */
function createPowerCaption(): HTMLParagraphElement {
  const caption = document.createElement("p");
  caption.className = "sb-screen-summary__power-caption";
  caption.textContent = t("screens.summary.powerCurve.caption");
  return caption;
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
  /** The power-curve block (issue 551, DATA-15): the same overline + raised
   * card anatomy as the ride graph, its plot filled by the one chart wrapper. */
  powerCurve: HTMLElement;
  powerCurveCard: HTMLDivElement;
  powerPlot: HTMLDivElement;
  /** The Ride / Max legend (one persistent node, moved wide ↔ compact). */
  powerLegend: HTMLUListElement;
  /** The mean-max helper line under the plot (issue 788). */
  powerCaption: HTMLParagraphElement;
  /** The ride-details block (L11): the merged sources line. */
  details: HTMLDivElement;
  sources: HTMLParagraphElement;
  /** The heart-rate zone block (issue 548): its own section after `zones`. */
  hrZones: HTMLElement;
  hrLabel: SectionLabel;
  hrBar: ZoneProgressBar;
  hrLegend: HTMLUListElement;
  hrZoneTable: HTMLUListElement;
  hrEmpty: HTMLParagraphElement;
  /** The one devices & sync section (issue 550): overline, device chips and
   * destination rows. */
  rideLog: HTMLElement;
  rideLogLabel: SectionLabel;
  rideLogDevices: HTMLUListElement;
  rideLogRows: HTMLUListElement;
  footer: HTMLDivElement;
  done: ButtonPrimary;
  /** Historical mode's one control (UI-28): `Back` to History. */
  back: ButtonSecondary;
  errorView: EmptyState;
  deleteShell: DialogShell;
  deleteDialog: DialogDanger;
  deleteError: HTMLParagraphElement;
  /** The opt-in row `Also delete in Intervals.icu` (Q48 = c): attached to the
   * dialog's question slot only while the ride is synced there. */
  deleteRemoteOption: DeleteRemoteOption;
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
  /** The power curve's own ChartPanel (Wide) under the ride graph (issue 551). */
  powerCurve: HTMLElement;
  powerPanel: ChartPanel;
  powerPlot: HTMLDivElement;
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
  static readonly observedAttributes = ["wide", "historical"];
  static override readonly booleanAttributes = ["wide", "historical"];

  #dto: SummaryDto | null = null;
  #error: ErrorDto | null = null;
  #parts: SummaryParts | null = null;
  #plot: PlotHandle | null = null;
  #plotResize: ResizeObserver | null = null;
  #powerPlot: PlotHandle | null = null;
  #powerResize: ResizeObserver | null = null;
  #wide = false;
  #appliedWide: boolean | null = null;
  #wideParts: WideParts | null = null;
  #historical = false;
  #rideId = "";
  #mergedFrom: readonly string[] = [];
  #menuOpen = false;
  #exportFlow: ExportFlow | null = null;
  #deleteOpen = false;
  #deleteBusy = false;
  #deleteError: string | null = null;
  /** The opt-in `Also delete in Intervals.icu` box (Q48 = c): off by default,
   * reset to off on every dialog open. */
  #deleteRemoteChecked = false;

  /** Called when the error state's Retry action is pressed (set by mount). */
  retry: (() => void) | null = null;

  /**
   * Report the wide shell header copy (title + the ride meta subtitle; set by
   * mount from ScreenContext.setHeader; null in compact). The shell header
   * carries the title in both modes (`Ride complete` / `Ride details`).
   */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  /**
   * Report the wide shell header's text action (live `Quit`; set by mount
   * from ScreenContext.setHeaderAction; null in compact). The shell forwards
   * the emitted action back to this screen's own `sb-action` listener.
   */
  public setHeaderAction: ((label: string, actionName: string) => void) | null = null;

  /**
   * Report the wide shell footer (issue 416; set by mount from
   * ScreenContext.setFooterAction; null in compact): the one primary and the
   * leading `Delete…` · `Export` actions. The LaptopShell owns the bar.
   */
  public setFooterAction:
    | ((
        label: string,
        actionName: string,
        disabled?: boolean,
        leading?: readonly LaptopFooterAction[]
      ) => void)
    | null = null;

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

  /** True when the screen is the past ride opened from History (Ride details). */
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
    const next = textWord(value);
    if (next === this.#rideId) return;
    this.#rideId = next;
    if (next === "") delete this.dataset.rideId;
    else this.reflectString("data-ride-id", next);
    this.requestRender();
  }

  /** The duplicate ride ids a merged History row named (Q36 = b). */
  get mergedFrom(): readonly string[] {
    return this.#mergedFrom;
  }

  set mergedFrom(value: readonly string[] | null) {
    this.#mergedFrom = Array.isArray(value) ? value : [];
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

  /** The failed read, or null. */
  get error(): ErrorDto | null {
    return this.#error;
  }

  set error(value: ErrorDto | null) {
    this.#error = value;
    this.requestRender();
  }

  /** The header title of the mode: `Ride complete` live, `Ride details` from History. */
  private get heading(): string {
    return t(this.#historical ? "screens.rideDetail.title" : "screens.summary.title");
  }

  protected render(): void {
    this.classList.add("sb-screen-summary");
    this.dataset.layout = this.#wide ? "wide" : "compact";
    this.dataset.mode = this.#historical ? "historical" : "live";
    const parts = this.ensureParts();
    // The interval table is ONE element in both compositions: the shared 40 px
    // accent header band (`.sb-table-band`, ui/src/lib/tableBand.css, ISSUE-260,
    // #347) rides only in the wide layout; the phone table keeps the neutral
    // caption header of the DSN-05 Blocks sheet.
    parts.intervalTable.tHead?.classList.toggle("sb-table-band", this.#wide);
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
      this.reportHeader("");
      this.reportFooter(null);
      this.renderDeleteDialog(parts);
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
      this.reportHeader("");
      this.reportFooter(null);
      this.renderDeleteDialog(parts);
      return;
    }
    if (this.#wide) {
      parts.body.hidden = true;
      this.ensureWideParts().layout.hidden = false;
    } else {
      parts.body.hidden = false;
    }
    this.renderDto(parts, dto);
    this.renderDeleteDialog(parts);
  }

  /** Report the header copy for a DTO (or the empty subtitle without one). */
  private reportHeader(meta: string): void {
    const parts = this.#parts;
    if (parts === null) return;
    const dto = this.#dto;
    const historical = this.#historical;
    const finalised = dto?.finalised === true;
    const quit = t("screens.summary.quit");
    const showQuit = finalised && !historical;
    parts.header.applyProps({
      title: this.heading,
      // The phone header keeps the title alone (its row carries Quit and the
      // `⋯` button too — the meta would break the title mid-word); the ride
      // meta is the laptop shell header's subtitle.
      subtitle: "",
      back: false,
      actionLabel: showQuit ? quit : "",
      actionGlyph: showQuit ? quit : "",
      actionName: SUMMARY_ACTIONS.quit
    });
    if (this.#wide) {
      this.setHeader?.(this.heading, meta);
      this.setHeaderAction?.(showQuit ? quit : "", showQuit ? SUMMARY_ACTIONS.quit : "");
    }
  }

  private renderDto(parts: SummaryParts, dto: SummaryDto): void {
    const freeRide = dto.freeRide === true;
    const historical = this.#historical;
    const finalised = dto.finalised === true;

    // 0. The header: the mode's title, the ride meta subtitle on the laptop
    //    and `Quit` on the live finalised ride only (the wide header is the
    //    LaptopShell's).
    this.reportHeader(formatRideDetailMeta(dto));
    this.syncRideIdAttribute(dto.rideId);

    // 1. The six statistics one under another (WKT-23).
    this.renderStats(parts, dto);

    // 2. The zone distribution: one stacked bar (static mode), the key of the
    //    bar, the table and — when the ride had power to zone — the Sweet
    //    Spot "of which" line under the table.
    this.renderZones(parts, dto, freeRide);

    // 3. The interval table; a free ride has no intervals and no interval
    //    block is attached.
    const intervalCount = this.renderIntervalRows(parts, dto);

    // 4. The heart-rate zone block (issue 548): attached directly after the
    //    power `zones` block when the read carries bands, and always on a
    //    stored ride (overline + `HR max not set` when the list is empty).
    const hrAttached = this.renderHrZones(parts, dto, historical);

    // 5. The ride-details block (L11, UI-27): the merged sources line (the
    //    snapshot line and the ANA-10 rule sentence were removed from the
    //    user view on 2026-12-29).
    this.renderDetailsBlock(parts, dto);

    // 5. The ride graph (UI-16): attached only when it carries a trace, and
    //    mounted after the block is in the DOM so it can measure its width.
    const graph = dto.graph ?? null;
    const graphAvailable = summaryGraphAvailable(graph);

    // 5b. The power curve (issue 551, DATA-15): the best-effort curve the
    //     read carries — attached directly under the ride graph only when it
    //     has at least two points (empty array or one point: no overline, no
    //     card, no axes).
    const powerCurve = Array.isArray(dto.powerCurve) ? dto.powerCurve : [];
    // The all-workouts Max curve (issue 788, DATA-15): the same read carries
    // it beside the ride's curve; drawn only beside a ride curve.
    const powerCurveMax = Array.isArray(dto.powerCurveMax) ? dto.powerCurveMax : [];
    const powerCurveMaxDrawn = powerCurveHasCurve(powerCurveMax);

    // 6. The one devices & sync section (issue 550): the device chips line
    //    and the destination rows — attached only when the summary carries a
    //    device, a sync entry or an upload, never as an empty block.
    const counts = this.renderRideLog(parts, dto);

    // 7. The actions. Live and finalised: `Quit` in the header, `Done` as the
    //    one primary; on the laptop the shared LaptopShell footer carries
    //    `Delete…` · `Export` · `Done` (issue 416, the L11 actions, UI-27) and on
    //    the stored ride `Delete…` · `Export` with the header chevron as the
    //    way back. The phone keeps its own footer bar — `Done` live, `Back`
    //    historical (UI-28) — with `Delete…` / `Export` in the `⋯` menu.
    this.reportFooter(dto);
    this.renderCompactFooter(parts, finalised);

    this.renderBody(
      parts,
      dto,
      freeRide,
      hrAttached,
      intervalCount,
      graph,
      graphAvailable,
      powerCurve,
      powerCurveMax,
      counts
    );

    this.disposePlot();
    if (!this.#wide) {
      parts.powerCurveCard.replaceChildren(
        ...(powerCurveMaxDrawn ? [parts.powerLegend] : []),
        parts.powerPlot,
        parts.powerCaption
      );
    }
    if (!this.#wide && graphAvailable && graph !== null) this.mountGraph(parts, graph);
    if (powerCurveHasCurve(powerCurve)) this.mountPowerCurve(parts, powerCurve, powerCurveMax);

    // The phone header's `⋯` menu (UI-28): only a finalised ride has an
    // export, and the wide L04 has no `⋯` menu (the LaptopShell header owns
    // that surface).
    this.renderMenu(finalised);
  }

  /** Mirror the DTO's ride id on the root once (`data-ride-id`). */
  private syncRideIdAttribute(rideId: string): void {
    if (rideId === "") return;
    if (this.#rideId !== "") return;
    this.dataset.rideId = rideId;
  }

  /** The six statistics one under another (WKT-23). */
  private renderStats(parts: SummaryParts, dto: SummaryDto): void {
    parts.stats.replaceChildren(...summaryStats(dto).map((stat) => this.createStat(stat)));
  }

  /**
   * The zone distribution: one stacked bar (static mode), the key of the bar,
   * the table and — when the ride had power to zone — the Sweet Spot "of
   * which" line under the table.
   */
  private renderZones(parts: SummaryParts, dto: SummaryDto, freeRide: boolean): void {
    const zones = !freeRide && Array.isArray(dto.zones) ? dto.zones : [];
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
    this.appendSweetSpot(parts, dto, zoneBlocks);
    parts.zones.replaceChildren(...zoneBlocks);
  }

  /** The Sweet Spot "of which" line under the zone table, when the ride has one. */
  private appendSweetSpot(
    parts: SummaryParts,
    dto: SummaryDto,
    zoneBlocks: HTMLElement[]
  ): void {
    const band = dto.sweetSpot ?? null;
    if (band === null) return;
    parts.sweetSpotText.textContent = sweetSpotLine(band);
    zoneBlocks.push(parts.sweetSpot);
  }

  /** The interval table rows (WKT-23); returns the interval count. */
  private renderIntervalRows(parts: SummaryParts, dto: SummaryDto): number {
    const intervals = Array.isArray(dto.intervals) ? dto.intervals : [];
    parts.intervalBody.replaceChildren(
      ...intervals.map((interval) => this.createIntervalRow(interval))
    );
    return intervals.length;
  }

  /**
   * The ride-details block (L11, UI-27): the merged sources line (the
   * snapshot line and the ANA-10 rule sentence were removed from the user
   * view on 2026-12-29; the HR-zone block moved into its own section after
   * `zones`, issue 548).
   */
  private renderDetailsBlock(parts: SummaryParts, dto: SummaryDto): void {
    const sourcesText = formatRideDetailSources(dto.rideId ?? "", this.#mergedFrom);
    parts.sources.textContent = sourcesText;
    parts.sources.hidden = sourcesText === "";
    ensureChildren(parts.details, [parts.sources]);
  }

  /**
   * The heart-rate zone block (issue 548, design comment 2026-12-29): the
   * power-zone block's anatomy on the five ANA-12 bands — overline, static
   * `ZoneProgressBar` on `h1` … `h5`, `ZoneLegendItem` key and the `ZoneRow`
   * band variant (phone) / the four-column table (laptop). Values come from
   * the DTO only (`durationMs`, `sharePermille`, the band bounds). A stored
   * ride with no bands keeps the overline and the `HR max not set` line and
   * attaches no bar, key or table; a live read with no bands attaches no
   * block at all. Returns whether the block is attached.
   */
  private renderHrZones(parts: SummaryParts, dto: SummaryDto, historical: boolean): boolean {
    const hrBands = Array.isArray(dto.hrZoneTimes) ? dto.hrZoneTimes : [];
    if (hrBands.length === 0) {
      parts.hrLegend.replaceChildren();
      parts.hrZoneTable.replaceChildren();
      parts.hrZones.replaceChildren(parts.hrLabel, parts.hrEmpty);
      parts.hrEmpty.textContent = t("screens.rideDetail.hrZones.empty");
      parts.hrEmpty.hidden = false;
      return historical;
    }
    parts.hrBar.applyProps({
      segments: hrZoneBarSegments(hrBands),
      progressPermille: 0,
      static: true
    });
    parts.hrLegend.replaceChildren(...hrBands.map((zone) => this.createHrLegendItem(zone)));
    parts.hrZoneTable.replaceChildren(...hrBands.map((zone) => this.createHrZoneRow(zone)));
    const hrTableEl: HTMLElement = this.#wide
      ? this.buildWideHrZoneTable(hrBands)
      : parts.hrZoneTable;
    parts.hrZones.replaceChildren(parts.hrLabel, parts.hrBar, parts.hrLegend, hrTableEl);
    parts.hrEmpty.textContent = "";
    parts.hrEmpty.hidden = true;
    return true;
  }

  /**
   * The one devices & sync section (issue 550): the DeviceChip line (omitted
   * when the ride lists no device) and one destination row per destination —
   * the union of the read's `sync[]` and `uploads[]`. Returns the counts so
   * the body blocks attach the section only when it has content.
   */
  private renderRideLog(parts: SummaryParts, dto: SummaryDto): RideLogCounts {
    const devices = Array.isArray(dto.devices) ? dto.devices : [];
    if (devices.length > 0) {
      parts.rideLogDevices.replaceChildren(...devices.map((device) => this.createDeviceItem(device)));
    } else {
      parts.rideLogDevices.replaceChildren();
    }
    const rideId = typeof dto.rideId === "string" ? dto.rideId : "";
    const rows = summaryRideLogRows(dto);
    parts.rideLogRows.replaceChildren(...rows.map((entry) => this.createRideLogRow(entry, rideId)));

    // The master omits the device line when the ride lists no device; the
    // section keeps the overline and the destination rows.
    ensureChildren(parts.rideLog, [
      parts.rideLogLabel,
      ...(devices.length > 0 ? [parts.rideLogDevices] : []),
      parts.rideLogRows
    ]);
    return { devices: devices.length, rows: rows.length };
  }

  /** The compact footer bar: `Done` live / `Back` stored (UI-27, UI-28). */
  private renderCompactFooter(parts: SummaryParts, finalised: boolean): void {
    if (this.#wide) return;
    const footerChildren = summaryFooterChildren(parts, this.#historical, finalised);
    ensureChildren(parts.footer, footerChildren);
    parts.footer.hidden = footerChildren.length === 0;
  }

  /**
   * Report the wide shell footer (issue 416): the one primary `Done` on the live
   * finalised ride plus the leading `Delete…` · `Export`, or the leading pair
   * alone on the stored ride (`Ride details`, no primary — the header chevron
   * is the way back). No finalised ride offers no footer at all.
   */
  private reportFooter(dto: SummaryDto | null): void {
    if (!this.#wide) return;
    const writer = this.setFooterAction;
    if (writer === null) return;
    const historical = this.#historical;
    const finalised = dto?.finalised === true;
    const leading = summaryFooterLeading(historical, finalised);
    if (historical) {
      writer("", "", false, leading);
      return;
    }
    if (!finalised) {
      writer("", "", false, []);
      return;
    }
    writer(t("screens.summary.done"), SUMMARY_ACTIONS.done, false, leading);
  }

  /** Compose the compact body or the wide L04 two-column body. */
  private renderBody(
    parts: SummaryParts,
    dto: SummaryDto,
    freeRide: boolean,
    hrAttached: boolean,
    intervalCount: number,
    graph: RideGraphDto | null,
    graphAvailable: boolean,
    powerCurve: readonly PowerCurvePointDto[],
    powerCurveMax: readonly PowerCurvePointDto[],
    counts: RideLogCounts
  ): void {
    if (this.#wide) {
      this.renderWideBody(
        parts,
        dto,
        freeRide,
        hrAttached,
        intervalCount,
        graph,
        graphAvailable,
        powerCurve,
        powerCurveMax,
        counts
      );
      return;
    }
    parts.body.replaceChildren(
      ...summaryBodyBlocks(
        parts,
        freeRide,
        hrAttached,
        intervalCount,
        graphAvailable,
        powerCurveHasCurve(powerCurve),
        counts
      )
    );
  }

  /**
   * Wide L04 Summary (UI-21): the same blocks in two columns — the stats
   * column (six tiles, then the one devices & sync card) and the content
   * column (graph, the power curve under it — issue 551 — the zone
   * distributions, the ride-details block, intervals; page order per the
   * issue 548 design comment). The compact graph card is never mounted.
   */
  private renderWideBody(
    parts: SummaryParts,
    dto: SummaryDto,
    freeRide: boolean,
    hrAttached: boolean,
    intervalCount: number,
    graph: RideGraphDto | null,
    graphAvailable: boolean,
    powerCurve: readonly PowerCurvePointDto[],
    powerCurveMax: readonly PowerCurvePointDto[],
    counts: RideLogCounts
  ): void {
    const wide = this.ensureWideParts();
    this.renderWideSide(wide, parts, counts);

    const mainBlocks: HTMLElement[] = [];
    if (graphAvailable && graph !== null) {
      const totalMs = summaryGraphTotalMs(graph, dto.durationMs);
      wide.graph.applyProps({
        variant: "detail",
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
    // The power curve's own ChartPanel directly under the ride graph (issue
    // 551): label, covered span as meta and the plot 726 x 260.
    if (powerCurveHasCurve(powerCurve)) {
      wide.powerPanel.applyProps({
        bp: "wide",
        label: t("screens.summary.powerCurve.label"),
        meta: powerCurveSpanText(powerCurve, powerCurveMax),
        axisUnit: t("screens.summary.graph.powerAxis")
      });
      // The screen-owned legend above the panel and the mean-max helper line
      // under it; the same persistent nodes travel compact ↔ wide.
      ensureChildren(
        wide.powerCurve,
        powerCurveHasCurve(powerCurveMax)
          ? [parts.powerLegend, wide.powerPanel, parts.powerCaption]
          : [wide.powerPanel, parts.powerCaption]
      );
      mainBlocks.push(wide.powerCurve);
    }
    if (!freeRide) mainBlocks.push(parts.zones);
    if (hrAttached) mainBlocks.push(parts.hrZones);
    mainBlocks.push(parts.details);
    if (intervalCount > 0) mainBlocks.push(parts.intervals);
    ensureChildren(wide.main, mainBlocks);
  }

  /** The wide L04 side column: the six stat tiles and the devices & sync card. */
  private renderWideSide(wide: WideParts, parts: SummaryParts, counts: RideLogCounts): void {
    const sideBlocks: HTMLElement[] = [parts.stats];
    if (counts.devices > 0 || counts.rows > 0) sideBlocks.push(parts.rideLog);
    ensureChildren(wide.side, sideBlocks);
  }

  /** The phone header's `⋯` menu (UI-28): finalised rides only, never wide. */
  private renderMenu(finalised: boolean): void {
    const menuAvailable = finalised && !this.#wide;
    this.applyMenu(menuAvailable && this.#menuOpen, menuAvailable);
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
      ensureChildren(wide.grid, [wide.side, wide.main]);
      wide.layout.append(wide.grid);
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

    // The L11 whole-ride graph (UI-27): 1152 x 520 with the hover cursor.
    const graph = document.createElement("sb-ride-graph") as RideGraph;
    graph.classList.add("sb-screen-summary__wide-graph");
    graph.applyProps({ variant: "detail" });
    panel.plotSlot.append(graph);

    // The power curve (issue 551): its own ChartPanel (Wide) beside the ride
    // graph's — the panel sits in its own section, not inside `wide.chart`
    // (the graph's ChartPanel keeps its single child).
    const powerCurve = document.createElement("section");
    powerCurve.className = "sb-screen-summary__wide-power-curve";
    powerCurve.setAttribute("aria-label", t("screens.summary.powerCurve.label"));

    const powerPanel = document.createElement("sb-chart-panel") as ChartPanel;
    powerPanel.classList.add("sb-screen-summary__wide-power-panel");

    const powerPlot = document.createElement("div");
    powerPlot.className = "sb-screen-summary__power-plot";
    powerPlot.setAttribute("role", "img");
    powerPlot.setAttribute("aria-label", t("screens.summary.powerCurve.label"));
    powerPanel.plotSlot.append(powerPlot);
    powerCurve.append(powerPanel);

    this.#wideParts = {
      layout,
      grid,
      side,
      main,
      chart,
      panel,
      graph,
      powerCurve,
      powerPanel,
      powerPlot
    };
    return this.#wideParts;
  }

  private createStat(stat: SummaryStat): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-summary__stat";
    item.dataset.stat = stat.key;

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
    table.className = "sb-screen-summary__wide-zone-table sb-table-surface sb-table-surface-lg";

    const colgroup = document.createElement("colgroup");
    for (const column of WIDE_ZONE_COLUMNS) {
      const col = document.createElement("col");
      col.className = `sb-screen-summary__wide-zone-col-${column.key}`;
      col.style.setProperty("width", wideZoneColumnWidth(column.plan));
      colgroup.append(col);
    }

    const head = document.createElement("thead");
    // The 40 px accent header band is the shared `.sb-table-band`
    // (ui/src/lib/tableBand.css, ISSUE-260); this sheet adds only the layout.
    head.className = "sb-table-band";
    const headRow = document.createElement("tr");
    for (const column of WIDE_ZONE_COLUMNS) {
      const th = document.createElement("th");
      th.setAttribute("scope", "col");
      th.dataset.column = column.key;
      th.textContent = t(column.labelKey);
      headRow.append(th);
    }
    head.append(headRow);

    const body = document.createElement("tbody");
    for (const zone of zones) {
      const row = document.createElement("tr");
      row.className = "sb-screen-summary__wide-zone-row";
      row.dataset.zone = zone.zone;
      const cells = wideZoneCells(zone);
      for (const column of WIDE_ZONE_COLUMNS) {
        const cell: HTMLTableCellElement = document.createElement(
          column.key === "zone" ? "th" : "td"
        );
        cell.dataset.column = column.key;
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
    row.dataset.interval = String(interval.index);

    const cells = intervalCells(interval);
    for (const column of INTERVAL_COLUMNS) {
      const cell: HTMLTableCellElement = document.createElement(
        column.key === "block" ? "th" : "td"
      );
      cell.dataset.column = column.key;
      if (column.key === "block") cell.setAttribute("scope", "row");
      cell.textContent = cells[column.key];
      row.append(cell);
    }
    return row;
  }

  private createHrLegendItem(zone: HrZoneTimeDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-summary__legend-item";

    const legend = document.createElement("sb-zone-legend-item") as ZoneLegendItem;
    legend.applyProps({ zone: hrZoneKey(zone), label: hrZoneBandTitle(zone) });
    item.append(legend);
    return item;
  }

  /**
   * The wide laptop heart-rate zone table (issue 548, design comment
   * 2026-12-29): the four columns BAND / BPM / TIME / SHARE with the plan's
   * 380 / 240 / 200 / 180 ratio on the colgroup — the same wide-table
   * classes as the zone table above it, no AVG W / AVG HR column.
   */
  private buildWideHrZoneTable(bands: readonly HrZoneTimeDto[]): HTMLTableElement {
    const table = document.createElement("table");
    table.className =
      "sb-screen-summary__wide-zone-table sb-screen-summary__wide-hr-zone-table sb-table-surface sb-table-surface-lg";

    const colgroup = document.createElement("colgroup");
    for (const column of WIDE_HR_ZONE_COLUMNS) {
      const col = document.createElement("col");
      col.className = `sb-screen-summary__wide-hr-zone-col-${column.key}`;
      col.style.setProperty("width", wideHrZoneColumnWidth(column.plan));
      colgroup.append(col);
    }

    const head = document.createElement("thead");
    head.className = "sb-table-band";
    const headRow = document.createElement("tr");
    for (const column of WIDE_HR_ZONE_COLUMNS) {
      const th = document.createElement("th");
      th.setAttribute("scope", "col");
      th.dataset.column = column.key;
      th.textContent = t(column.labelKey);
      headRow.append(th);
    }
    head.append(headRow);

    const body = document.createElement("tbody");
    for (const band of bands) {
      const row = document.createElement("tr");
      row.className = "sb-screen-summary__wide-zone-row";
      row.dataset.zone = hrZoneKey(band);
      const cells = wideHrZoneCells(band);
      for (const column of WIDE_HR_ZONE_COLUMNS) {
        const cell: HTMLTableCellElement = document.createElement(
          column.key === "band" ? "th" : "td"
        );
        cell.dataset.column = column.key;
        if (column.key === "band") cell.setAttribute("scope", "row");
        cell.textContent = cells[column.key];
        row.append(cell);
      }
      body.append(row);
    }

    table.append(colgroup, head, body);
    return table;
  }

  /** One HR band row of the phone table — the same contract ZoneRow as a power zone. */
  private createHrZoneRow(zone: HrZoneTimeDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-summary__zone-item";
    item.dataset.zoneIndex = String(zone.index);

    const row = document.createElement("sb-zone-row") as ZoneRow;
    row.applyProps({ ...hrZoneRowView(zone) });
    item.append(row);
    return item;
  }

  private createDeviceItem(device: DeviceLineDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-summary__device";
    item.dataset.device = device.id;
    item.dataset.role = device.role;

    const chip = document.createElement("sb-device-chip") as DeviceChip;
    chip.applyProps({ label: deviceChipLabel(device) });
    item.append(chip);
    return item;
  }

  /**
   * One destination row of the ride log (issue 550 design comment): the
   * destination, the contract SyncStateChip on the read's state word verbatim,
   * the facts line and — when the ride id is known and the destination has an
   * upload entry — the per-ride `Audit log ›` link in the trailing cell
   * (`sync_audit { rideId }`), its accessible name carrying the destination.
   */
  private createRideLogRow(entry: SummaryRideLogRow, rideId: string): HTMLLIElement {
    const row = document.createElement("li");
    row.className = "sb-screen-summary__ride-log-row";
    row.dataset.destination = entry.destination;
    row.dataset.state = entry.state;

    const destination = document.createElement("span");
    destination.className = "sb-screen-summary__ride-log-destination";
    destination.textContent = entry.destination;

    const chip = document.createElement("sb-sync-state-chip") as SyncStateChip;
    chip.applyProps({ state: entry.state });

    const facts = document.createElement("span");
    facts.className = "sb-screen-summary__ride-log-facts";
    facts.textContent = rideLogFacts(entry.upload);

    row.append(destination, chip, facts);

    if (rideId !== "" && entry.upload !== null) {
      const link = document.createElement("button");
      link.type = "button";
      link.className = "sb-screen-summary__ride-log-audit";
      link.textContent = t("screens.summary.uploads.auditLink");
      link.setAttribute(
        "aria-label",
        `${t("screens.summary.uploads.auditLabel")}${t("screens.summary.uploads.join")}${entry.destination}`
      );
      link.addEventListener("click", () => {
        this.emit("sb-action", { name: SUMMARY_ACTIONS.auditLog, route: "audit", rideId });
      });
      row.append(link);
    }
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
    parts.plot.dataset.series = traces.join(" ");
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

  /**
   * Mount the power curve through the same ride wrapper (issue 551): the
   * compact plot at `SUMMARY_GRAPH_HEIGHT` on the phone, the wide plot at
   * `POWER_CURVE_WIDE_HEIGHT` in the ChartPanel; both resize with the
   * container width through their own `ResizeObserver`.
   */
  private mountPowerCurve(
    parts: SummaryParts,
    points: readonly PowerCurvePointDto[],
    max: readonly PowerCurvePointDto[]
  ): void {
    const target = this.#wide ? this.ensureWideParts().powerPlot : parts.powerPlot;
    const height = this.#wide ? POWER_CURVE_WIDE_HEIGHT : SUMMARY_GRAPH_HEIGHT;
    const fallback = this.#wide
      ? POWER_CURVE_WIDE_FALLBACK_WIDTH
      : SUMMARY_GRAPH_FALLBACK_WIDTH;
    const measured = target.clientWidth > 0 ? Math.floor(target.clientWidth) : fallback;
    target.dataset.series = "power";

    this.#powerPlot = createPlot(
      target,
      powerCurveOptions(points, max, measured, height),
      powerCurveData(points, max)
    );

    if (typeof ResizeObserver !== "undefined") {
      this.#powerResize = new ResizeObserver(() => {
        const width = target.clientWidth;
        if (width > 0 && this.#powerPlot !== null) {
          this.#powerPlot.setSize(Math.floor(width), height);
        }
      });
      this.#powerResize.observe(target);
    }
  }

  /** Destroy the current plots and stop observing their containers. */
  private disposePlot(): void {
    if (this.#plotResize !== null) {
      this.#plotResize.disconnect();
      this.#plotResize = null;
    }
    if (this.#plot !== null) {
      this.#plot.destroy();
      this.#plot = null;
    }
    if (this.#powerResize !== null) {
      this.#powerResize.disconnect();
      this.#powerResize = null;
    }
    if (this.#powerPlot !== null) {
      this.#powerPlot.destroy();
      this.#powerPlot = null;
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
    zones.className = "sb-screen-summary__zones sb-screen-summary__zone-block";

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
    sweetSpot.dataset.band = "ss";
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
    intervalTable.className =
      "sb-screen-summary__interval-table sb-table-surface sb-table-surface-lg";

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
      th.dataset.column = column.key;
      th.setAttribute("aria-label", t(column.nameKey));
      th.textContent = t(column.labelKey);
      headRow.append(th);
    }
    head.append(headRow);

    const intervalBody = document.createElement("tbody");
    intervalTable.append(head, intervalBody);
    intervals.append(intervalsLabel, intervalTable);

    body.append(stats);

    // The ride graph block (UI-16, issue 551): the `Ride graph` overline over
    // the raised card holding the uPlot plot. The plot carries an accessible
    // name; the block is attached only when the summary graph has a trace.
    const graph = document.createElement("section");
    graph.className = "sb-screen-summary__graph";
    graph.setAttribute("aria-label", t("screens.summary.graph.label"));

    const graphLabel = document.createElement("sb-section-label") as SectionLabel;
    graphLabel.applyProps({ label: t("screens.summary.graph.label") });

    const graphCard = document.createElement("div");
    graphCard.className = "sb-screen-summary__graph-card";

    const plot = document.createElement("div");
    plot.className = "sb-screen-summary__plot";
    plot.setAttribute("role", "img");
    plot.setAttribute("aria-label", t("screens.summary.graph.label"));
    graphCard.append(plot);
    graph.append(graphLabel, graphCard);

    // The power-curve block (issue 551, DATA-15): the ride graph's overline +
    // raised card anatomy, its plot filled by the one chart wrapper. Attached
    // directly under the graph card only when the read carries at least two
    // curve points.
    const powerCurve = document.createElement("section");
    powerCurve.className = "sb-screen-summary__power-curve";
    powerCurve.setAttribute("aria-label", t("screens.summary.powerCurve.label"));

    const powerCurveLabel = document.createElement("sb-section-label") as SectionLabel;
    powerCurveLabel.applyProps({ label: t("screens.summary.powerCurve.label") });

    const powerCurveCard = document.createElement("div");
    powerCurveCard.className = "sb-screen-summary__power-curve-card";

    const powerPlot = document.createElement("div");
    powerPlot.className = "sb-screen-summary__power-plot";
    powerPlot.setAttribute("role", "img");
    powerPlot.setAttribute("aria-label", t("screens.summary.powerCurve.label"));
    powerCurveCard.append(powerPlot);
    powerCurve.append(powerCurveLabel, powerCurveCard);
    const powerLegend = createPowerLegend();
    const powerCaption = createPowerCaption();

    // The ride-details block (L11, UI-27): the merged sources line and the
    // five-band HR-zone time block (snapshot line and ANA-10 rule removed
    // 2026-12-29).
    const details = document.createElement("div");
    details.className = "sb-screen-summary__details";

    const sources = document.createElement("p");
    sources.className = "sb-screen-summary__sources";
    sources.hidden = true;

    const hrZones = document.createElement("section");
    hrZones.className = "sb-screen-summary__hr-zones sb-screen-summary__zone-block";

    const hrLabel = document.createElement("sb-section-label") as SectionLabel;
    hrLabel.applyProps({ label: t("screens.rideDetail.hrZones.label") });

    const hrBar = document.createElement("sb-zone-progress-bar") as ZoneProgressBar;
    hrBar.classList.add("sb-screen-summary__zone-bar");

    const hrLegend = document.createElement("ul");
    hrLegend.className = "sb-screen-summary__legend";

    const hrZoneTable = document.createElement("ul");
    hrZoneTable.className = "sb-screen-summary__zone-table";

    const hrEmpty = document.createElement("p");
    hrEmpty.className = "sb-screen-summary__hr-empty";
    hrEmpty.hidden = true;

    hrZones.append(hrLabel, hrEmpty);
    details.append(sources);

    // The one devices & sync section (issue 550): the `Devices & sync`
    // overline, the device chips list (omitted when the ride lists no device)
    // and the destination rows. The aria-label stays on the chips list.
    const rideLog = document.createElement("section");
    rideLog.className = "sb-screen-summary__ride-log";

    const rideLogLabel = document.createElement("sb-section-label") as SectionLabel;
    rideLogLabel.applyProps({ label: t("screens.summary.rideLog.label") });

    const rideLogDevices = document.createElement("ul");
    rideLogDevices.className = "sb-screen-summary__device-list";
    rideLogDevices.setAttribute("aria-label", t("screens.summary.devicesUsed"));

    const rideLogRows = document.createElement("ul");
    rideLogRows.className = "sb-screen-summary__ride-log-rows";

    rideLog.append(rideLogLabel, rideLogDevices, rideLogRows);

    // The compact actions band: `Done` live / `Back` stored on the phone. The
    // wide actions live in the shared LaptopShell footer (issue 416: `Delete…` ·
    // `Export` · `Done`), never in a screen band. The buttons are attached
    // only when the mode and the ride's finalised state allow them.
    const footer = document.createElement("div");
    // The shared compact pin (ISSUE-438): the bar sticks to the screen bottom
    // while the body scrolls.
    footer.className = "sb-screen-summary__footer sb-compact-footer-bar";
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

    // The explicit destructive confirmation (Q29 = a): the requirement's
    // DialogDanger inside the contract DialogShell (the shell is the scrim).
    const deleteShell = document.createElement("sb-dialog-shell") as DialogShell;
    deleteShell.classList.add("sb-screen-summary__delete-shell");
    deleteShell.dismissName = SUMMARY_ACTIONS.deleteCancel;

    const deleteDialog = document.createElement("sb-dialog-danger") as DialogDanger;
    deleteDialog.applyProps({
      title: t("screens.rideDetail.delete.title"),
      body: t("screens.rideDetail.delete.body"),
      primaryLabel: t("screens.rideDetail.delete.primary"),
      primaryName: SUMMARY_ACTIONS.deleteConfirm,
      secondaryLabel: t("screens.rideDetail.delete.secondary"),
      secondaryName: SUMMARY_ACTIONS.deleteCancel
    });

    const deleteError = document.createElement("p");
    deleteError.className = "sb-screen-summary__delete-error";
    deleteError.setAttribute("role", "alert");
    deleteError.hidden = true;

    // The opt-in row `Also delete in Intervals.icu` (Q48 = c, DATA-09): built
    // once, attached to the dialog's question slot only while the ride is
    // synced at Intervals.icu with a remote id.
    const deleteRemoteOption = createDeleteRemoteOption(
      t("screens.rideDetail.delete.remoteOption")
    );
    deleteRemoteOption.input.addEventListener("change", () => {
      this.#deleteRemoteChecked = deleteRemoteOption.input.checked;
    });

    deleteShell.cardSlot.append(deleteDialog, deleteError);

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
      powerCurve,
      powerCurveCard,
      powerPlot,
      powerLegend,
      powerCaption,
      details,
      sources,
      hrZones,
      hrLabel,
      hrBar,
      hrLegend,
      hrZoneTable,
      hrEmpty,
      rideLog,
      rideLogLabel,
      rideLogDevices,
      rideLogRows,
      footer,
      done,
      back,
      errorView,
      deleteShell,
      deleteDialog,
      deleteError,
      deleteRemoteOption
    };
    return this.#parts;
  }

  private renderDeleteDialog(parts: SummaryParts): void {
    if (!this.#deleteOpen || this.#dto === null) {
      parts.deleteShell.remove();
      return;
    }
    // The opt-in row exists only while the ride is synced at Intervals.icu
    // with a remote id (Q48 = c, DATA-09): attached to the dialog's question
    // slot, never merely hidden; without it the slot stays empty.
    const slot = parts.deleteDialog.bodySlot;
    if (remoteDeleteAvailable(this.#dto)) {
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

  /** `Delete…`: emit the action, then open the confirmation over the screen. */
  private requestDelete(): void {
    const rideId = this.#dto?.rideId ?? "";
    if (rideId === "") return;
    this.emit("sb-action", { name: SUMMARY_ACTIONS.delete, rideId });
    this.#deleteError = null;
    this.#deleteRemoteChecked = false;
    this.#deleteOpen = true;
    this.requestRender();
  }

  private cancelDelete(): void {
    if (this.#deleteBusy || !this.#deleteOpen) return;
    this.#deleteOpen = false;
    this.#deleteError = null;
    this.#deleteRemoteChecked = false;
    this.requestRender();
  }

  /**
   * Delete only on the confirmation: `delete_ride { rideId, confirmed: true }`
   * (plus `remote: ["intervals"]` when the athlete ticked `Also delete in
   * Intervals.icu` — Q48 = c: the default path sends no `remote` list and
   * makes zero remote calls; the row exists only while the ride is synced and
   * renderDeleteDialog clears the tick otherwise).
   */
  private confirmDelete(): void {
    const rideId = this.#dto?.rideId ?? "";
    if (rideId === "" || this.#deleteBusy || !this.#deleteOpen) return;
    this.#deleteBusy = true;
    const remote = this.#deleteRemoteChecked ? [DELETE_REMOTE_DESTINATION] : undefined;
    deleteRide(rideId, true, remote).then(
      () => {
        this.#deleteBusy = false;
        if (!this.isConnected) return;
        this.#deleteOpen = false;
        this.#deleteRemoteChecked = false;
        this.#deleteError = null;
        this.emit("sb-action", { name: SUMMARY_ACTIONS.deleted, route: "history" });
      },
      (error: unknown) => {
        this.#deleteBusy = false;
        if (!this.isConnected) return;
        this.#deleteError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  private openExportFlow(rideId: string): void {
    if (this.#exportFlow !== null) return;
    const flow = document.createElement("sb-export-flow") as ExportFlow;
    flow.classList.add("sb-screen-summary__export-flow");
    // The phone opens the shared flow as its bottom sheet (DSN-11), the
    // laptop as the 406 px dialog (L11's `Export`).
    flow.applyProps({ rideId, layout: this.#wide ? "dialog" : "sheet" });
    this.#exportFlow = flow;
    this.append(flow);
  }

  private readonly onAction = (event: Event): void => {
    const detail = summaryActionDetail(event, this);
    if (detail === null) return;
    const name = (detail as { name?: unknown }).name;
    if (this.handleMenuAction(event, name)) return;
    if (this.handleExportAction(event, name)) return;
    if (this.handleNavigationAction(event, name)) return;
    if (this.handleDeleteAction(event, name)) return;
    // Unknown actions and `back` are not the summary's to handle; retry is
    // the screen's own reload hook.
    this.handleRetryAction(name);
  };

  /** The phone `⋯` menu and its close action (UI-28). */
  private handleMenuAction(event: Event, name: unknown): boolean {
    switch (name) {
      case SUMMARY_ACTIONS.menu:
        // The phone header's `⋯` (UI-28): toggles the overflow menu surface.
        if (event.target === this) return true;
        if (!this.menuAvailable()) return true;
        this.#menuOpen = !this.#menuOpen;
        this.requestRender();
        return true;
      case MENU_CLOSE_ACTION:
        // Scrim tap or Escape: the owner closes the menu (nothing navigates).
        if (!this.#menuOpen) return true;
        this.#menuOpen = false;
        this.requestRender();
        return true;
      default:
        return false;
    }
  }

  /** Whether the phone header's `⋯` menu exists: a finalised ride on the phone. */
  private menuAvailable(): boolean {
    if (this.#wide) return false;
    return this.#dto?.finalised === true;
  }

  /** The export action and the export flow's close action (DATA-05, UI-29). */
  private handleExportAction(event: Event, name: unknown): boolean {
    switch (name) {
      case SUMMARY_ACTIONS.export:
        // The phone `⋯` row (DATA-05, Q32 = c): the re-emit below carries the
        // same name, so a self-emitted event never starts a second flow.
        if (event.target === this) return true;
        return this.beginExport();
      case SUMMARY_ACTIONS.footerExport:
        // The wide shell footer's `Export` (issue 416): forwarded from the
        // LaptopShell footer, so the event is targeted at this screen.
        return this.beginExport();
      case EXPORT_FLOW_ACTIONS.close:
        this.#exportFlow = null;
        return true;
      default:
        return false;
    }
  }

  /**
   * Start the export flow of a finalised ride: re-emit `{ name: export,
   * rideId }` so UI-29 can open the native save dialog through ipc.ts, then
   * open the shared surface (the phone's bottom sheet / the laptop's dialog,
   * DSN-11) over the ride screen.
   */
  private beginExport(): boolean {
    if (this.#dto?.finalised !== true) return true;
    const rideId = this.exportRideId();
    if (rideId === "") return true;
    this.#menuOpen = false;
    this.requestRender();
    this.emit("sb-action", { name: SUMMARY_ACTIONS.export, rideId });
    this.openExportFlow(rideId);
    return true;
  }

  /** The ride id the export action carries: the historical one, else the DTO's. */
  private exportRideId(): string {
    if (this.#historical && this.#rideId !== "") return this.#rideId;
    return this.#dto?.rideId ?? "";
  }

  /** The back, done and quit navigation actions (UI-27, UI-28). */
  private handleNavigationAction(event: Event, name: unknown): boolean {
    switch (name) {
      case SUMMARY_ACTIONS.backControl:
        // Historical mode's one control (UI-28): back to 13 History. The
        // routed re-emit is the only `back` that reaches the shell.
        if (event.target === this) return true;
        if (!this.#historical) return true;
        this.emit("sb-action", { name: SUMMARY_ACTIONS.back, route: "history" });
        return true;
      case SUMMARY_ACTIONS.done:
      case SUMMARY_ACTIONS.quit:
        // Both close the summary and route home without discarding anything
        // (WKT-23): the ride is already saved. They exist only once the ride
        // is finalised (PLT-16, DATA-02) and never in historical mode, where
        // `Back` is the one control (UI-28).
        if (!this.canCloseRide()) return true;
        this.emit("sb-action", { name, route: "home" });
        return true;
      default:
        return false;
    }
  }

  /** Whether Done / Quit may close the summary: a finalised, live ride only. */
  private canCloseRide(): boolean {
    if (this.#historical) return false;
    return this.#dto?.finalised === true;
  }

  /** The delete confirmation and cancel actions (DATA-02). */
  private handleDeleteAction(event: Event, name: unknown): boolean {
    switch (name) {
      case SUMMARY_ACTIONS.footerDelete:
        // The wide shell footer's `Delete…` (issue 416): forwarded from the
        // LaptopShell footer; opens the confirmation over the ride.
        this.requestDelete();
        return true;
      case SUMMARY_ACTIONS.deleteConfirm:
        if (event.target === this) return true;
        this.confirmDelete();
        return true;
      case SUMMARY_ACTIONS.deleteCancel:
        if (event.target === this) return true;
        this.cancelDelete();
        return true;
      default:
        return false;
    }
  }

  /** The retry action: the screen's own reload hook. */
  private handleRetryAction(name: unknown): boolean {
    if (name !== SUMMARY_ACTIONS.retry) return false;
    this.retry?.();
    return true;
  }
}

if (!customElements.get("sb-screen-summary")) {
  customElements.define("sb-screen-summary", ScreenSummary);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenSummary | null = null;

function load(screen: ScreenSummary): void {
  // Historical mode (the ride opened from History) reads the stored ride
  // (`ride_detail`); the live post-ride summary keeps reading `ride_summary`.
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
  screen.dataset.route = ctx.route;
  screen.retry = () => load(screen);
  screen.setHeader = wide ? (ctx.setHeader ?? null) : null;
  screen.setHeaderAction = ctx.setHeaderAction ?? null;
  screen.setFooterAction = wide ? (ctx.setFooterAction ?? null) : null;
  screen.mergedFrom = ctx.mergedFrom ?? [];
  screen.wide = wide;
  screen.rideId = rideId;
  // A ride id opens the finished ride as `Ride details` in both layouts; an
  // id-less mount is the live `Ride complete` summary.
  screen.historical = rideId !== "";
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
  active.setHeader = null;
  active.setHeaderAction = null;
  active.setFooterAction?.("", "", false, []);
  active.setFooterAction = null;
  active.remove();
  active = null;
}
