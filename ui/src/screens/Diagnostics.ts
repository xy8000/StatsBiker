// <sb-screen-diagnostics> — 09 Diagnostics (UI-45, v0.4 implementation plan
// order 39; PLT-10, PLT-12; DSN-09 `Diagnostics — phone` / `— laptop`,
// approved 2026-12-24, Q39; Q52 = a).
//
// One screen with sections, not tabs (DSN-09 decision 1) — built from the
// written record (`docs/penpot/dsn-09-diagnostics.md`, the 2026-12-15
// responsive.md measure of the two frames) and the card's scope:
//
//   - build and storage: the build version, the schema version, the database
//     size, the free space and the library counts, all from `DiagnosticsDto`
//     (the schema row the frame no longer draws is rendered because the
//     requirement governs — DSN-09 acceptance "build, schema and
//     capabilities", plan §6 item 20);
//   - the capability matrix: the five rows of PLT-12 in fixed order
//     (`ble`, `ant`, `backgroundRecording`, `notifications`, `localNetwork`;
//     Q52 = a — no replication row in v0.4, `localNetwork` is the cluster's
//     LAN discovery permission, issue 494), each row a dot AND a state word
//     (`Available` / `Not on this device` / `Allowed` / `Denied` / `Not
//     asked`, DSN-09 decision 4) — the state never rests on hue alone;
//   - the logs: the sync summary (`syncSummary`, `Not configured` when no
//     destination is configured), the connection-log entry
//     (`Connection log — last ride`: `<N> entries · last ride <date>` or
//     `No ride logged yet` with what the log will hold — DSN-09 decision 6);
//     the entry opens the existing connection-log export (BE-51 preview, the
//     native save dialog, `export_connection_log`), choice JSON / text; and
//     the read-only cluster log (issue 639, PLT-20, CLU-01) between it and the
//     error reports: `<N> entries · newest <HH:MM>` or `No cluster events
//     yet`, opening a read-only dialog (newest first, local only, nothing
//     uploaded, one `Close`);
//   - the report export: `Export report` on the phone opens the format choice
//     (a non-contract composite — no `cmp / sheet` master exists, plan §6
//     item 20), the laptop draws both format buttons; either calls
//     `pick_export_destination` with a suggested name and writes with
//     `export_diagnostics { format, destinationPath }`, rendering the written
//     state (`Written <file> · <size> · <path>`) or the core's line with a
//     `Retry`; nothing is uploaded;
//   - the laptop right column carries the `EXPORT` block, the `WHAT LEAVES`
//     note (DSN-09 decision 8) and the report preview lines built from the
//     DTO;
//   - the only list on the screen is the five-row capability matrix, so no
//     load-more control is needed (the `124 earlier entries — scroll to load`
//     pattern is the connection-log screen's and the audit log's; the
//     connection-log entry here carries the count only).
//
// Every colour, type step, radius and spacing resolves from the token layer;
// no colour literal, no custom property defined locally, no `@media`. The
// screen owns no copy: every word comes from the catalogue. Every read and
// write goes through `ui/src/ipc.ts` — the screen touches no Tauri global.

import "./Diagnostics.css";
import "../lib/compactFooterBar.css";
import { BottomBarTwoAction } from "../components/BottomBarTwoAction";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { EmptyState } from "../components/EmptyState";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { t, type StringKey } from "../copy/strings";
import {
  diagnostics,
  errorReports,
  exportConnectionLog,
  exportDiagnostics,
  pickExportDestination,
  toErrorDto,
  type CapabilityRowDto,
  type ClusterLogDto,
  type ClusterLogEntryDto,
  type ConnectionLogExportDto,
  type ConnectionLogPreviewDto,
  type DiagnosticsDto,
  type DiagnosticsFormat,
  type DiagnosticsReportDto,
  type SyncStatusDto
} from "../ipc";
import {
  capabilityLabel,
  capabilityStateOf,
  capabilityStateText
} from "../lib/capabilities";
import { SbElement } from "../lib/element";
import { formatClockTime, formatClockTimeSeconds } from "../lib/format";
import { destinationLabel, stateWordLabel } from "../lib/syncWords";
import type { ScreenContext } from "./screen";

/** The sb-action names the diagnostics screen answers. */
export const DIAGNOSTICS_ACTIONS = {
  /** The error state's `Retry` — re-reads the diagnostics. */
  retry: "retryDiagnostics",
  /** The compact bottom bar's one primary (`Export report`) — opens the format choice. */
  exportReport: "openDiagnosticsReport",
  /** The laptop `Export JSON` / `Export text` buttons. */
  reportJson: "diagnosticsExportJson",
  reportText: "diagnosticsExportText",
  /** The connection-log dialog's actions (UI-35's existing export). */
  logRetry: "diagnosticsLogRetry",
  logClose: "diagnosticsLogClose",
  /** The cluster-log dialog's actions (issue 639: read-only, Close only). */
  clusterLogClose: "diagnosticsClusterLogClose",
  /** A scrim tap dismisses the open surface (phone format choice or log dialog). */
  dismissReport: "diagnosticsReportDismiss",
  dismissLog: "diagnosticsLogDismiss",
  dismissClusterLog: "diagnosticsClusterLogDismiss",
  /** PLT-25: the `Error reports · <count>` row opens the Error reports screen. */
  openErrorReports: "openErrorReports"
} as const;

// The capability row / state words live in `ui/src/lib/capabilities.ts` (UI-46:
// one capability truth for the diagnostics screen, the pair surface and the
// Settings Devices card). Re-exported here because UI-45's tests and the
// screens read them from this module.
export {
  capabilityAvailable,
  capabilityLabel,
  capabilityRowState,
  capabilityStateOf,
  capabilityStateText,
  capabilityStateWord
} from "../lib/capabilities";

/** The connection-log export dialog's three rendered states (UI-35's pattern). */
export type DiagnosticsLogState = "choice" | "busy" | "written" | "failed";

/** A non-finite or negative count reads as zero (never a NaN in a sentence). */
function safeCount(value: number): number {
  return Number.isFinite(value) && value > 0 ? Math.floor(value) : 0;
}

function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

/**
 * The save dialog's suggested file name for a diagnostics report (the UI
 * builds it — `export_diagnostics` answers the name actually written from the
 * chosen path and RC-12 ships no preview command for it): 
 * `statsbiker-diagnostics-YYYYMMDD-HHMMSS.<json|txt>` in local time. The
 * `now` argument exists for the tests; the screen passes no clock.
 */
export function diagnosticsReportName(format: DiagnosticsFormat, now: Date = new Date()): string {
  const stamp =
    `${now.getFullYear()}${pad2(now.getMonth() + 1)}${pad2(now.getDate())}` +
    `-${pad2(now.getHours())}${pad2(now.getMinutes())}${pad2(now.getSeconds())}`;
  const extension = format === "text" ? "txt" : "json";
  return `statsbiker-diagnostics-${stamp}.${extension}`;
}

/** A byte count in the storage and report rows: `412 MB`, `1.6 GB`, `500 KB`. */
export function formatDiagnosticsBytes(byteCount: number): string {
  const safe = Number.isFinite(byteCount) && byteCount > 0 ? byteCount : 0;
  const gib = 1024 * 1024 * 1024;
  const mib = 1024 * 1024;
  if (safe >= gib) return `${(safe / gib).toFixed(1)} ${t("screens.diagnostics.bytes.gb")}`;
  if (safe >= 100 * mib) return `${Math.round(safe / mib)} ${t("screens.diagnostics.bytes.mb")}`;
  if (safe >= mib) return `${(safe / mib).toFixed(1)} ${t("screens.diagnostics.bytes.mb")}`;
  return `${Math.max(1, Math.round(safe / 1024))} ${t("screens.diagnostics.bytes.kb")}`;
}

/** The build version cell: the DTO's version string, `Unknown` when empty. */
export function diagnosticsVersionText(version: string): string {
  const text = typeof version === "string" ? version.trim() : "";
  return text === "" ? t("screens.diagnostics.unknown") : text;
}

/** The schema version cell: the DTO's number as a whole number, `Unknown` when not a number. */
export function diagnosticsSchemaText(schemaVersion: number): string {
  return Number.isFinite(schemaVersion)
    ? String(Math.round(schemaVersion))
    : t("screens.diagnostics.unknown");
}

/** The library cell: `47 rides · 5 templates` (`1 ride` / `1 template`). */
export function diagnosticsCountsText(rideCount: number, templateCount: number): string {
  const rides = safeCount(rideCount);
  const templates = safeCount(templateCount);
  const rideWord =
    rides === 1 ? t("screens.diagnostics.counts.rideOne") : t("screens.diagnostics.counts.rideOther");
  const templateWord =
    templates === 1
      ? t("screens.diagnostics.counts.templateOne")
      : t("screens.diagnostics.counts.templateOther");
  return `${rides} ${rideWord}${t("screens.diagnostics.logs.joined")}${templates} ${templateWord}`;
}

/**
 * The sync summary row's value: `Intervals.icu · Synced · 0 queued · last
 * synced 19:41` shaped from `DiagnosticsDto.syncSummary`; `Not configured`
 * while the DTO's `syncSummary` is null (no destination configured, BE-78).
 * The queued and conflict phrases appear only when non-zero; the clock time
 * comes from `lastSyncedAtEpochMs` (24-hour, device timezone).
 */
export function syncSummaryText(summary: SyncStatusDto | null): string {
  if (summary === null) return t("screens.diagnostics.logs.syncNotConfigured");
  const joined = t("screens.diagnostics.logs.joined");
  const parts: string[] = [];
  const destination =
    typeof summary.destination === "string" && summary.destination.trim() !== ""
      ? destinationLabel(summary.destination)
      : "";
  if (destination !== "") parts.push(destination);
  const state =
    typeof summary.state === "string" && summary.state.trim() !== ""
      ? stateWordLabel(summary.state)
      : "";
  if (state !== "") parts.push(state);
  const queued = safeCount(summary.queuedCount);
  if (queued > 0) {
    parts.push(
      queued === 1
        ? t("screens.diagnostics.logs.queuedOne")
        : `${queued} ${t("screens.diagnostics.logs.queuedOther")}`
    );
  }
  const conflicts = safeCount(summary.conflictCount);
  if (conflicts > 0) {
    parts.push(
      conflicts === 1
        ? t("screens.diagnostics.logs.conflictOne")
        : `${conflicts} ${t("screens.diagnostics.logs.conflictOther")}`
    );
  }
  const synced = formatClockTime(summary.lastSyncedAtEpochMs);
  if (synced !== "") {
    parts.push(`${t("screens.diagnostics.logs.syncLastSynced")} ${synced}`);
  }
  return parts.join(joined);
}

/** `<N> entries` / `1 entry` — the connection-log entry's count phrase. */
export function diagnosticsConnectionLogEntries(count: number): string {
  const safe = safeCount(count);
  const word =
    safe === 1
      ? t("screens.diagnostics.logs.entryOne")
      : t("screens.diagnostics.logs.entryOther");
  return `${safe} ${word}`;
}

/**
 * The last ride's date stamp of a preview: `ConnectionLogPreviewDto` carries
 * no date field (RC-09), the core's suggested file name carries the ride's
 * local start stamp (`YYYY-MM-DD_HHMM_connection-log.<ext>`), so the screen
 * reads the date prefix of that name. A name without the stamp yields "".
 */
export function diagnosticsConnectionLogDate(
  preview: Pick<ConnectionLogPreviewDto, "suggestedFileName">
): string {
  const name = typeof preview.suggestedFileName === "string" ? preview.suggestedFileName : "";
  const match = /^(\d{4}-\d{2}-\d{2})_/.exec(name);
  return match === null ? "" : match[1]!.trim();
}

/**
 * The connection-log entry's value: `<N> entries · last ride <date>` for a
 * preview carrying a ride, `No ride logged yet` for the null-ride shape
 * (DSN-09 decision 6).
 */
export function diagnosticsConnectionLogText(preview: ConnectionLogPreviewDto): string {
  if (typeof preview.rideId !== "string" || preview.rideId === "") {
    return t("screens.diagnostics.logs.noRide");
  }
  const entries = diagnosticsConnectionLogEntries(preview.entryCount);
  const date = diagnosticsConnectionLogDate(preview);
  if (date === "") return entries;
  return `${entries}${t("screens.diagnostics.logs.joined")}${t("screens.diagnostics.logs.lastRide")} ${date}`;
}

/** The newest entries the read-only cluster-log view prints. */
export const CLUSTER_LOG_VISIBLE = 50;

function clusterLogEntries(log: ClusterLogDto | null | undefined): ClusterLogEntryDto[] {
  if (log === null || log === undefined) return [];
  return Array.isArray(log.entries) ? log.entries : [];
}

/** How many events the cluster ring holds (the DTO's total, never the view cap). */
export function clusterLogTotal(log: ClusterLogDto | null | undefined): number {
  if (log === null || log === undefined) return 0;
  const entries = clusterLogEntries(log);
  return Number.isFinite(log.total) ? Math.max(0, Math.floor(log.total)) : entries.length;
}

/**
 * The cluster-log row's value (issue 639, PLT-20, CLU-01): `<n> entries ·
 * newest <HH:MM>` from the DTO's total and newest entry, or
 * `No cluster events yet` when the ring is empty.
 */
export function diagnosticsClusterLogText(log: ClusterLogDto | null | undefined): string {
  const total = clusterLogTotal(log);
  if (total === 0) return t("screens.diagnostics.logs.clusterLogEmpty");
  const count = diagnosticsConnectionLogEntries(total);
  const newest = formatClockTime(clusterLogEntries(log)[0]?.atMs);
  if (newest === "") return count;
  return `${count}${t("screens.diagnostics.logs.joined")}${t("screens.diagnostics.logs.newest")} ${newest}`;
}

/** The closed event vocabulary word of one entry kind word. */
export function clusterLogEventWord(kind: string): string {
  switch (kind) {
    case "linkRestored":
      return t("screens.diagnostics.clusterLog.events.linkRestored");
    case "linkLost":
      return t("screens.diagnostics.clusterLog.events.linkLost");
    case "paired":
      return t("screens.diagnostics.clusterLog.events.paired");
    case "pairingRefused":
      return t("screens.diagnostics.clusterLog.events.pairingRefused");
    case "unpaired":
      return t("screens.diagnostics.clusterLog.events.unpaired");
    case "syncState":
      return t("screens.diagnostics.clusterLog.events.sync");
    case "dialFailed":
      return t("screens.diagnostics.clusterLog.events.dialFailed");
    case "sessionFormed":
      return t("screens.diagnostics.clusterLog.events.sessionFormed");
    case "sessionAdopted":
      return t("screens.diagnostics.clusterLog.events.sessionAdopted");
    case "leaderChanged":
      return t("screens.diagnostics.clusterLog.events.leaderChanged");
    case "joinRefused":
      return t("screens.diagnostics.clusterLog.events.joinRefused");
    default:
      return kind;
  }
}

/** The CLU-23 cluster-state word of a `sync` line; an unknown word prints as-is. */
function clusterLogStateWord(word: string | null): string {
  switch (word) {
    case "synced":
      return t("screens.diagnostics.clusterLog.states.synced");
    case "syncing":
      return t("screens.diagnostics.clusterLog.states.syncing");
    case "degraded":
      return t("screens.diagnostics.clusterLog.states.degraded");
    case "error":
      return t("screens.diagnostics.clusterLog.states.error");
    default:
      return word ?? "";
  }
}

/** The refusal-word prefix of a `refused: <refusal word>` cause (issue 670). */
const CLUSTER_LOG_REFUSED_PREFIX = "refused: ";

/** The catalogue word of one closed cause word; an unknown word prints as-is. */
function clusterLogCauseWord(word: string): string {
  switch (word) {
    case "paired":
      return t("screens.diagnostics.clusterLog.reasons.paired");
    case "dial":
      return t("screens.diagnostics.clusterLog.reasons.dial");
    case "inbound":
      return t("screens.diagnostics.clusterLog.reasons.inbound");
    case "peer closed":
      return t("screens.diagnostics.clusterLog.reasons.peerClosed");
    case "read error":
      return t("screens.diagnostics.clusterLog.reasons.readError");
    case "frame error":
      return t("screens.diagnostics.clusterLog.reasons.frameError");
    case "write error":
      return t("screens.diagnostics.clusterLog.reasons.writeError");
    case "keepalive silence":
      return t("screens.diagnostics.clusterLog.reasons.keepaliveSilence");
    case "disconnect":
      return t("screens.diagnostics.clusterLog.reasons.disconnect");
    case "replaced":
      return t("screens.diagnostics.clusterLog.reasons.replaced");
    case "not nearby":
      return t("screens.diagnostics.clusterLog.reasons.notNearby");
    case "unreachable":
      return t("screens.diagnostics.clusterLog.reasons.unreachable");
    case "tls error":
      return t("screens.diagnostics.clusterLog.reasons.tlsError");
    case "hello failed":
      return t("screens.diagnostics.clusterLog.reasons.helloFailed");
    case "no reply":
      return t("screens.diagnostics.clusterLog.reasons.noReply");
    case "unexpected frame":
      return t("screens.diagnostics.clusterLog.reasons.unexpectedFrame");
    case "weight_election":
      return t("screens.diagnostics.clusterLog.reasons.weightElection");
    case "owner_loss_fallback":
      return t("screens.diagnostics.clusterLog.reasons.ownerLossFallback");
    case "not in the trust list":
      return t("screens.diagnostics.clusterLog.reasons.notInTrustList");
    case "protocol version":
      return t("screens.diagnostics.clusterLog.reasons.protocolVersion");
    case "data version":
      return t("screens.diagnostics.clusterLog.reasons.dataVersion");
    case "code expired":
      return t("screens.diagnostics.clusterLog.reasons.codeExpired");
    case "code cancelled":
      return t("screens.diagnostics.clusterLog.reasons.codeCancelled");
    default:
      return word;
  }
}

/**
 * The display word of one cluster-log cause (`entry.reason`, issue 670): the
 * link-lost cause, the link-restored origin, the dial failure, the
 * leader-change basis and the refusal word of a `pairingRefused` or
 * `joinRefused` entry. A `refused: <refusal word>` cause composes both words
 * from the catalogue. A blank or absent cause prints nothing; an unknown word
 * prints as-is, so a new core cause is never swallowed.
 */
export function clusterLogReasonWord(reason: string | null): string {
  const word = reason === null ? "" : reason.trim();
  if (word === "") return "";
  if (word.startsWith(CLUSTER_LOG_REFUSED_PREFIX)) {
    const refusal = clusterLogCauseWord(word.slice(CLUSTER_LOG_REFUSED_PREFIX.length).trim());
    return `${t("screens.diagnostics.clusterLog.reasons.refused")}: ${refusal}`;
  }
  return clusterLogCauseWord(word);
}

/**
 * One cluster-log line (issue 639): `HH:MM:SS · <event> · <device name>` plus
 * ` · <detail>` where it applies — the CLU-23 state word of a `sync` event
 * (`synced`/`syncing`/`degraded`/`error`) and the cause word (`reason`, issue
 * 670) of every other event that carries one (link lost/restored, dial
 * failed, the session events, a refusal).
 */
export function clusterLogLineText(entry: ClusterLogEntryDto): string {
  const joined = t("screens.diagnostics.logs.joined");
  const clock = formatClockTimeSeconds(entry.atMs);
  const kind = typeof entry.kind === "string" ? entry.kind : "";
  const event = clusterLogEventWord(kind);
  const device = typeof entry.deviceName === "string" ? entry.deviceName.trim() : "";
  const detail =
    kind === "syncState"
      ? clusterLogStateWord(entry.state ?? null)
      : clusterLogReasonWord(entry.reason ?? null);
  return [clock, event, device, detail].filter((part) => part !== "").join(joined);
}

/**
 * True when the preview carries the ride id and the core's suggested file
 * name the existing connection-log export needs:
 * `pick_export_destination(suggestedFileName)` first,
 * `export_connection_log(rideId, format, path)` only with the chosen path.
 */
export function canExportDiagnosticsConnectionLog(
  preview: ConnectionLogPreviewDto | null
): preview is ConnectionLogPreviewDto & { rideId: string; suggestedFileName: string } {
  return (
    preview !== null &&
    typeof preview.rideId === "string" &&
    preview.rideId !== "" &&
    typeof preview.suggestedFileName === "string" &&
    preview.suggestedFileName !== ""
  );
}

/** The written state line of a report: `Written <file> · <size> · <path>`. */
export function diagnosticsWrittenText(result: DiagnosticsReportDto): string {
  const dot = t("screens.diagnostics.report.separator");
  const parts = [
    `${t("screens.diagnostics.export.writtenPrefix")} ${result.fileName}`,
    formatDiagnosticsBytes(result.byteCount)
  ];
  if (typeof result.place === "string" && result.place !== "") parts.push(result.place);
  return parts.join(dot);
}

/** The connection-log dialog's written meta line: `<size> · <N> entries`. */
export function diagnosticsLogWrittenMeta(
  result: Pick<ConnectionLogExportDto, "byteCount" | "entryCount">
): string {
  return `${formatDiagnosticsBytes(result.byteCount)}${t("screens.diagnostics.logs.joined")}${diagnosticsConnectionLogEntries(result.entryCount)}`;
}

/**
 * The report preview lines (the laptop's `REPORT PREVIEW` box): the same
 * facts the report carries, six lines — header, build + schema, storage, the
 * capability matrix, the connection-log entry and the sync summary.
 */
export function reportPreviewLines(dto: DiagnosticsDto): string[] {
  const dot = t("screens.diagnostics.report.separator");
  const storage = dto.storage;
  const capabilities = Array.isArray(dto.capabilities) ? dto.capabilities : [];
  const capabilityCells = capabilities.map((entry) => {
    const raw = entry === null || entry === undefined ? {} : (entry as { row?: unknown });
    const label = capabilityLabel(typeof raw.row === "string" ? raw.row : "");
    const word = capabilityStateText(entry);
    return label === "" ? word : `${label} ${word}`;
  });
  const capabilityLine =
    capabilityCells.length === 0
      ? t("screens.diagnostics.report.capability")
      : `${t("screens.diagnostics.report.capability")} ${capabilityCells.join(dot)}`;
  return [
    t("screens.diagnostics.report.header"),
    `${t("screens.diagnostics.report.build")} ${t("screens.diagnostics.report.version")} ${diagnosticsVersionText(dto.version)}${dot}${t("screens.diagnostics.report.schema")} ${diagnosticsSchemaText(dto.schemaVersion)}`,
    `${t("screens.diagnostics.report.storage")} ${t("screens.diagnostics.report.database")} ${formatDiagnosticsBytes(storage.databaseBytes)}${dot}${t("screens.diagnostics.report.free")} ${formatDiagnosticsBytes(storage.freeBytes)}${dot}${diagnosticsCountsText(storage.rideCount, storage.templateCount)}`,
    capabilityLine,
    `${t("screens.diagnostics.report.connectionLog")} ${diagnosticsConnectionLogText(dto.connectionLog)}`,
    `${t("screens.diagnostics.report.sync")} ${syncSummaryText(dto.syncSummary)}`
  ];
}

interface DiagnosticsParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  content: HTMLDivElement;
  wideLayout: HTMLDivElement;
  colLeft: HTMLDivElement;
  colRight: HTMLDivElement;
  buildSection: HTMLDivElement;
  buildRows: HTMLDivElement;
  capSection: HTMLDivElement;
  capRows: HTMLDivElement;
  capNote: HTMLParagraphElement;
  logSection: HTMLDivElement;
  logRows: HTMLDivElement;
  logNote: HTMLParagraphElement;
  exportSection: HTMLDivElement;
  exportBody: HTMLDivElement;
  exportJson: ButtonPrimary;
  exportText: ButtonSecondary;
  reportStatus: HTMLDivElement;
  reportWritten: HTMLParagraphElement;
  reportError: HTMLParagraphElement;
  reportRetry: HTMLButtonElement;
  leavesSection: HTMLDivElement;
  previewSection: HTMLDivElement;
  previewBox: HTMLDivElement;
  footer: BottomBarTwoAction;
  loading: EmptyState;
  errorView: EmptyState;
  sheetShell: DialogShell;
  sheetCard: HTMLDivElement;
  sheetTitle: HTMLHeadingElement;
  sheetJson: HTMLButtonElement;
  sheetText: HTMLButtonElement;
  sheetCancel: HTMLButtonElement;
  logShell: DialogShell;
  logForm: DialogForm;
  logOptions: HTMLDivElement;
  logJson: HTMLButtonElement;
  logText: HTMLButtonElement;
  logResult: HTMLDivElement;
  logFile: HTMLParagraphElement;
  logMeta: HTMLParagraphElement;
  logPlace: HTMLParagraphElement;
  logError: HTMLParagraphElement;
  clusterShell: DialogShell;
  clusterForm: DialogForm;
  clusterList: HTMLDivElement;
  clusterMore: HTMLParagraphElement;
  clusterRestart: HTMLParagraphElement;
  clusterEmpty: HTMLParagraphElement;
  clusterHint: HTMLParagraphElement;
}

let sheetSequence = 0;

export class ScreenDiagnostics extends SbElement {
  static readonly observedAttributes = ["wide"];
  static override readonly booleanAttributes = ["wide"];

  #wide = false;
  #parts: DiagnosticsParts | null = null;
  #dto: DiagnosticsDto | null = null;
  #errorCount: number | null = null;
  #errorMessage = "";
  #loadToken = 0;
  #generation = 0;
  #arrangement = "";

  // Report export (screen-level: the save dialog then `export_diagnostics`).
  #reportBusy = false;
  #reportFormat: DiagnosticsFormat = "json";
  #reportResult: DiagnosticsReportDto | null = null;
  #reportError: string | null = null;

  // The compact format choice (`Export report` opens it).
  #sheetOpen = false;

  // The connection-log export dialog (UI-35's existing export).
  #logOpen = false;
  #logState: DiagnosticsLogState = "choice";
  #logFormat: DiagnosticsFormat = "json";
  #logResult: ConnectionLogExportDto | null = null;
  #logError = "";

  // The read-only cluster-log dialog (issue 639, PLT-20, CLU-01).
  #clusterOpen = false;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  disconnectedCallback(): void {
    this.#generation += 1;
  }

  /** True when the screen draws its wide (laptop) composition. */
  get wide(): boolean {
    return this.#wide;
  }

  set wide(value: boolean) {
    const next = value === true;
    if (next === this.#wide) return;
    this.#wide = next;
    this.reflectBoolean("wide", next);
    this.requestRender();
  }

  /** The last `diagnostics` answer, or null before it arrived. */
  get dto(): DiagnosticsDto | null {
    return this.#dto;
  }

  /** The failed read's message, or "". */
  get errorMessage(): string {
    return this.#errorMessage;
  }

  /** True while the report's save dialog or write is in flight. */
  get reportBusy(): boolean {
    return this.#reportBusy;
  }

  /** The written state of the last report export, or null. */
  get reportResult(): DiagnosticsReportDto | null {
    return this.#reportResult;
  }

  /** The failed report export's one-line reason, or null. */
  get reportError(): string | null {
    return this.#reportError;
  }

  /** True while the compact format choice is open. */
  get sheetOpen(): boolean {
    return this.#sheetOpen;
  }

  /** True while the connection-log export dialog is open. */
  get logOpen(): boolean {
    return this.#logOpen;
  }

  /** The connection-log export dialog's rendered state. */
  get logState(): DiagnosticsLogState {
    return this.#logState;
  }

  /** The written state of the last connection-log export, or null. */
  get logResult(): ConnectionLogExportDto | null {
    return this.#logResult;
  }

  /** True while the read-only cluster-log dialog is open (issue 639). */
  get clusterOpen(): boolean {
    return this.#clusterOpen;
  }

  /** The failed connection-log export's one-line reason ("" while none). */
  get logError(): string {
    return this.#logError;
  }

  /** Start the view: reset state, then read the diagnostics. */
  begin(): void {
    this.#generation += 1;
    this.#dto = null;
    this.#errorMessage = "";
    this.#reportBusy = false;
    this.#reportResult = null;
    this.#reportError = null;
    this.#sheetOpen = false;
    this.#logOpen = false;
    this.#clusterOpen = false;
    this.#closeLogState();
    this.requestRender();
    this.load();
  }

  protected render(): void {
    this.classList.add("sb-screen-diagnostics");
    this.dataset.layout = this.#wide ? "wide" : "compact";
    const parts = this.ensureParts();
    if (!this.#wide) {
      parts.header.applyProps({ title: t("screens.diagnostics.title"), back: true });
    }
    this.compose(parts);
    this.renderBody(parts);
    this.renderFooter(parts);
    this.renderReportStatus(parts);
    this.renderSheet(parts);
    this.renderLogDialog(parts);
    this.renderClusterLogDialog(parts);
  }

  // ---- read -----------------------------------------------------------------

  private load(): void {
    const token = ++this.#loadToken;
    this.loadErrorCount();
    diagnostics().then(
      (dto) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#errorMessage = "";
        this.#dto = dto;
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#errorMessage = toErrorDto(error).message;
        this.#dto = null;
        this.requestRender();
      }
    );
  }

  // ---- error reports row (PLT-25) -------------------------------------------

  /**
   * Read the error-report count for the `Error reports · <count>` row. A
   * failed read leaves the count unknown and never fails the diagnostics
   * screen: the row still opens the Error reports screen, which reads the
   * directory itself.
   */
  private loadErrorCount(): void {
    const token = this.#loadToken;
    errorReports().then(
      (dto) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#errorCount = Array.isArray(dto?.reports) ? dto.reports.length : 0;
        this.requestRender();
      },
      () => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#errorCount = null;
        this.requestRender();
      }
    );
  }

  // ---- report export ---------------------------------------------------------

  private openReportSheet(): void {
    if (this.#sheetOpen || this.#dto === null) return;
    this.#sheetOpen = true;
    this.requestRender();
  }

  private closeReportSheet(): void {
    if (!this.#sheetOpen) return;
    this.#sheetOpen = false;
    this.requestRender();
  }

  /** `pick_export_destination` with the suggested name, then `export_diagnostics`. */
  private async runReportExport(format: DiagnosticsFormat): Promise<void> {
    if (this.#reportBusy) return;
    const generation = this.#generation;
    this.#reportBusy = true;
    this.#reportFormat = format;
    this.#reportResult = null;
    this.#reportError = null;
    this.requestRender();
    try {
      const path = await pickExportDestination(diagnosticsReportName(format));
      if (generation !== this.#generation || !this.isConnected) return;
      const chosen = typeof path === "string" ? path.trim() : "";
      if (chosen === "") {
        // A cancelled save dialog writes nothing and is not an error.
        this.#reportBusy = false;
        this.requestRender();
        return;
      }
      const answer = await exportDiagnostics(format, chosen);
      if (generation !== this.#generation || !this.isConnected) return;
      this.#reportBusy = false;
      this.#reportResult = answer;
      this.requestRender();
    } catch (error: unknown) {
      if (generation !== this.#generation || !this.isConnected) return;
      this.#reportBusy = false;
      this.#reportError = toErrorDto(error).message;
      this.requestRender();
    }
  }

  /** `Retry` on a failed report write: the save dialog and the write again. */
  private retryReportExport(): void {
    if (this.#reportError === null || this.#reportBusy) return;
    void this.runReportExport(this.#reportFormat);
  }

  // ---- connection-log export (UI-35's existing export) -----------------------

  private previewOrNull(): ConnectionLogPreviewDto | null {
    return this.#dto === null ? null : this.#dto.connectionLog;
  }

  private openLogDialog(): void {
    if (this.#logOpen) return;
    if (!canExportDiagnosticsConnectionLog(this.previewOrNull())) return;
    this.#logOpen = true;
    this.#logState = "choice";
    this.#logResult = null;
    this.#logError = "";
    this.requestRender();
  }

  private closeLogDialog(): void {
    if (!this.#logOpen || this.#logState === "busy") return;
    this.#logOpen = false;
    this.#closeLogState();
    this.requestRender();
  }

  #closeLogState(): void {
    this.#logState = "choice";
    this.#logResult = null;
    this.#logError = "";
  }

  // ---- cluster log (read-only, issue 639, PLT-20, CLU-01) --------------------

  private openClusterLogDialog(): void {
    if (this.#clusterOpen) return;
    this.#clusterOpen = true;
    this.requestRender();
  }

  private closeClusterLogDialog(): void {
    if (!this.#clusterOpen) return;
    this.#clusterOpen = false;
    this.requestRender();
  }

  /** The save dialog with the preview's name, then `export_connection_log`. */
  private async runLogExport(format: DiagnosticsFormat): Promise<void> {
    if (!this.#logOpen || this.#logState === "busy") return;
    const preview = this.previewOrNull();
    if (!canExportDiagnosticsConnectionLog(preview)) return;
    const suggested = preview.suggestedFileName;
    const rideId = preview.rideId;
    const generation = this.#generation;
    this.#logState = "busy";
    this.#logFormat = format;
    this.#logResult = null;
    this.#logError = "";
    this.requestRender();
    try {
      const path = await pickExportDestination(suggested);
      if (generation !== this.#generation || !this.isConnected) return;
      const chosen = typeof path === "string" ? path.trim() : "";
      if (chosen === "") {
        this.#logState = "choice";
        this.requestRender();
        return;
      }
      const answer = await exportConnectionLog(rideId, format, chosen);
      if (generation !== this.#generation || !this.isConnected) return;
      this.#logState = "written";
      this.#logResult = answer;
      this.requestRender();
    } catch (error: unknown) {
      if (generation !== this.#generation || !this.isConnected) return;
      this.#logState = "failed";
      this.#logError = toErrorDto(error).message;
      this.requestRender();
    }
  }

  private retryLogExport(): void {
    if (this.#logState !== "failed") return;
    void this.runLogExport(this.#logFormat);
  }

  // ---- rendering -------------------------------------------------------------

  /** Put the compact header/footer or the wide two-column block under the host. */
  private compose(parts: DiagnosticsParts): void {
    const arrangement = this.#wide ? "wide" : "compact";
    if (arrangement === this.#arrangement) return;
    this.#arrangement = arrangement;
    if (this.#wide) {
      parts.colLeft.replaceChildren(parts.buildSection, parts.capSection);
      parts.exportBody.append(parts.reportStatus);
      parts.colRight.replaceChildren(
        parts.logSection,
        parts.exportSection,
        parts.leavesSection,
        parts.previewSection
      );
      parts.content.replaceChildren();
      this.replaceChildren(parts.body);
    } else {
      parts.content.replaceChildren(
        parts.buildSection,
        parts.capSection,
        parts.logSection,
        parts.reportStatus
      );
      parts.colLeft.replaceChildren();
      parts.colRight.replaceChildren();
      this.replaceChildren(parts.header, parts.body, parts.footer);
    }
  }

  private renderBody(parts: DiagnosticsParts): void {
    const dto = this.#dto;
    const ready = dto !== null && this.#errorMessage === "";
    const loading = dto === null && this.#errorMessage === "";
    const error = this.#errorMessage !== "";

    parts.content.hidden = !ready || this.#wide;
    parts.wideLayout.hidden = !ready || !this.#wide;
    parts.loading.hidden = !loading;
    parts.errorView.hidden = !error;

    if (loading) {
      parts.loading.applyProps({
        title: t("screens.diagnostics.loading.title"),
        body: t("screens.diagnostics.loading.body"),
        actionLabel: ""
      });
    }
    if (error) {
      parts.errorView.applyProps({
        title: t("screens.diagnostics.error.title"),
        body: this.#errorMessage,
        actionLabel: t("screens.diagnostics.error.retry"),
        actionName: DIAGNOSTICS_ACTIONS.retry
      });
    }
    if (ready && dto !== null) {
      this.renderReady(parts, dto);
    } else {
      parts.buildRows.replaceChildren();
      parts.capRows.replaceChildren();
      parts.logRows.replaceChildren();
      parts.previewBox.replaceChildren();
    }
  }

  private renderReady(parts: DiagnosticsParts, dto: DiagnosticsDto): void {
    const storage = dto.storage;
    parts.buildRows.replaceChildren(
      this.factRow(t("screens.diagnostics.rows.version"), diagnosticsVersionText(dto.version)),
      this.factRow(t("screens.diagnostics.rows.schema"), diagnosticsSchemaText(dto.schemaVersion)),
      this.factRow(
        t("screens.diagnostics.rows.database"),
        formatDiagnosticsBytes(storage.databaseBytes)
      ),
      this.factRow(t("screens.diagnostics.rows.free"), formatDiagnosticsBytes(storage.freeBytes)),
      this.factRow(
        t("screens.diagnostics.rows.library"),
        diagnosticsCountsText(storage.rideCount, storage.templateCount)
      )
    );

    const capabilities = Array.isArray(dto.capabilities) ? dto.capabilities : [];
    parts.capRows.replaceChildren(...capabilities.map((row) => this.capabilityRow(row)));
    parts.capNote.textContent = t("screens.diagnostics.capabilityNote");

    parts.logRows.replaceChildren(...this.logRowNodes(dto));

    const preview = dto.connectionLog;
    const exportable = canExportDiagnosticsConnectionLog(preview);
    parts.logNote.hidden = exportable;
    parts.logNote.textContent = exportable ? "" : t("screens.diagnostics.logs.noRideHint");

    const lines = reportPreviewLines(dto).map((line) => {
      const p = document.createElement("p");
      p.className = "sb-screen-diagnostics__preview-line";
      p.textContent = line;
      return p;
    });
    const foot = document.createElement("p");
    foot.className = "sb-screen-diagnostics__preview-foot";
    foot.textContent = t("screens.diagnostics.export.previewFoot");
    parts.previewBox.replaceChildren(...lines, foot);
  }

  private factRow(label: string, value: string): HTMLDivElement {
    const row = document.createElement("div");
    row.className = "sb-screen-diagnostics__row";
    row.dataset.kind = "fact";
    const labelEl = document.createElement("span");
    labelEl.className = "sb-screen-diagnostics__row-label";
    labelEl.textContent = label;
    const valueEl = document.createElement("span");
    valueEl.className = "sb-screen-diagnostics__row-value";
    valueEl.textContent = value;
    row.append(labelEl, valueEl);
    return row;
  }

  private capabilityRow(row: CapabilityRowDto): HTMLDivElement {
    const state = capabilityStateOf(row);
    const rowWord = typeof (row as { row?: unknown }).row === "string"
      ? ((row as { row?: unknown }).row as string)
      : "";
    const el = document.createElement("div");
    el.className = "sb-screen-diagnostics__cap";
    el.dataset.row = rowWord;
    el.dataset.state = state;
    const dot = document.createElement("span");
    dot.className = "sb-screen-diagnostics__dot";
    dot.setAttribute("aria-hidden", "true");
    const label = document.createElement("span");
    label.className = "sb-screen-diagnostics__cap-label";
    label.textContent = capabilityLabel(rowWord);
    const word = document.createElement("span");
    word.className = "sb-screen-diagnostics__cap-state";
    word.textContent = capabilityStateText(row);
    el.append(dot, label, word);
    return el;
  }

  /** The log section rows: the sync summary fact and the connection-log entry. */
  private logRowNodes(dto: DiagnosticsDto): HTMLElement[] {
    const nodes: HTMLElement[] = [
      this.factRow(t("screens.diagnostics.logs.sync"), syncSummaryText(dto.syncSummary))
    ];
    const preview = dto.connectionLog;
    const exportable = canExportDiagnosticsConnectionLog(preview);
    const entry = document.createElement("button");
    entry.type = "button";
    entry.className = "sb-screen-diagnostics__log-row";
    entry.dataset.kind = "connectionLog";
    entry.dataset.empty = String(!exportable);
    entry.disabled = !exportable;
    const label = document.createElement("span");
    label.className = "sb-screen-diagnostics__row-label";
    label.textContent = t("screens.diagnostics.logs.connectionLog");
    const value = document.createElement("span");
    value.className = "sb-screen-diagnostics__row-value";
    value.textContent = diagnosticsConnectionLogText(preview);
    const chevron = document.createElement("span");
    chevron.className = "sb-screen-diagnostics__chevron";
    chevron.setAttribute("aria-hidden", "true");
    chevron.textContent = "›";
    chevron.hidden = !exportable;
    entry.append(label, value, chevron);
    entry.addEventListener("click", () => this.openLogDialog());
    nodes.push(entry);

    // Issue 639 (PLT-20, CLU-01): the read-only cluster log row between the
    // connection-log row and the error-reports row — local only, nothing
    // uploaded, nothing to export. The row always opens the read-only view;
    // the dialog carries the empty state.
    const cluster = document.createElement("button");
    cluster.type = "button";
    cluster.className = "sb-screen-diagnostics__cluster-log-row";
    cluster.dataset.kind = "clusterLog";
    cluster.dataset.empty = String(clusterLogTotal(dto.clusterLog) === 0);
    const clusterLabel = document.createElement("span");
    clusterLabel.className = "sb-screen-diagnostics__row-label";
    clusterLabel.textContent = t("screens.diagnostics.logs.clusterLog");
    const clusterValue = document.createElement("span");
    clusterValue.className = "sb-screen-diagnostics__row-value";
    clusterValue.textContent = diagnosticsClusterLogText(dto.clusterLog);
    const clusterChevron = document.createElement("span");
    clusterChevron.className = "sb-screen-diagnostics__chevron";
    clusterChevron.setAttribute("aria-hidden", "true");
    clusterChevron.textContent = "›";
    cluster.append(clusterLabel, clusterValue, clusterChevron);
    cluster.addEventListener("click", () => this.openClusterLogDialog());
    nodes.push(cluster);

    // PLT-25, DSN-09: the one entry into the Error reports screen, carrying
    // the report count. The row is always enabled: the Error reports screen
    // reads the error-report directory without the store.
    const errors = document.createElement("button");
    errors.type = "button";
    errors.className = "sb-screen-diagnostics__entry-row sb-screen-diagnostics__error-row";
    errors.dataset.kind = "errorReports";
    const errorsLabel = document.createElement("span");
    errorsLabel.className = "sb-screen-diagnostics__row-label";
    errorsLabel.textContent =
      this.#errorCount === null
        ? t("screens.diagnostics.logs.errorReports")
        : `${t("screens.diagnostics.logs.errorReports")}${t("screens.diagnostics.logs.joined")}${this.#errorCount}`;
    const errorsChevron = document.createElement("span");
    errorsChevron.className = "sb-screen-diagnostics__chevron";
    errorsChevron.setAttribute("aria-hidden", "true");
    errorsChevron.textContent = "›";
    errors.append(errorsLabel, errorsChevron);
    errors.addEventListener("click", () => {
      this.emit("sb-action", { name: DIAGNOSTICS_ACTIONS.openErrorReports, route: "errorReports" });
    });
    nodes.push(errors);
    return nodes;
  }

  private renderFooter(parts: DiagnosticsParts): void {
    const ready = this.#dto !== null && this.#errorMessage === "";
    parts.footer.hidden = !ready || this.#wide;
    parts.footer.applyProps({
      secondaryLabel: "",
      primaryLabel: t("screens.diagnostics.export.report"),
      primaryAction: DIAGNOSTICS_ACTIONS.exportReport,
      primaryDisabled: this.#reportBusy
    });
  }

  private renderReportStatus(parts: DiagnosticsParts): void {
    const written = this.#reportResult;
    const error = this.#reportError;
    parts.reportWritten.hidden = written === null;
    parts.reportWritten.textContent = written === null ? "" : diagnosticsWrittenText(written);
    parts.reportError.hidden = error === null;
    parts.reportError.textContent = error === null ? "" : error;
    parts.reportRetry.hidden = error === null;
    parts.reportRetry.disabled = this.#reportBusy;
    parts.reportRetry.textContent = t("screens.diagnostics.export.retry");
    parts.exportJson.applyProps({
      label: this.#reportBusy
        ? t("screens.diagnostics.export.exporting")
        : t("screens.diagnostics.export.exportJson"),
      action: DIAGNOSTICS_ACTIONS.reportJson,
      disabled: this.#reportBusy
    });
    parts.exportText.applyProps({
      label: t("screens.diagnostics.export.exportText"),
      action: DIAGNOSTICS_ACTIONS.reportText,
      disabled: this.#reportBusy
    });
  }

  /** The compact format choice: attached only while `#sheetOpen`. */
  private renderSheet(parts: DiagnosticsParts): void {
    if (!this.#sheetOpen) {
      parts.sheetShell.remove();
      return;
    }
    if (parts.sheetShell.parentNode !== this) this.append(parts.sheetShell);
  }

  /** The connection-log export dialog: attached only while `#logOpen`. */
  private renderLogDialog(parts: DiagnosticsParts): void {
    if (!this.#logOpen) {
      parts.logShell.remove();
      return;
    }
    const state = this.#logState;
    const choice = state === "choice";
    const written = state === "written";
    const failed = state === "failed";
    const preview = this.previewOrNull();
    const result = this.#logResult;
    let primaryLabel = "";
    if (written) primaryLabel = t("screens.diagnostics.export.done");
    else if (failed) primaryLabel = t("screens.diagnostics.export.retry");

    parts.logForm.applyProps({
      title: t("screens.diagnostics.export.logTitle"),
      // The dialog opens only through openLogDialog's exportable-preview
      // guard, so the preview is never null in the choice state.
      body: choice ? diagnosticsConnectionLogText(preview as ConnectionLogPreviewDto) : "",
      closable: false,
      primaryLabel,
      primaryName: failed ? DIAGNOSTICS_ACTIONS.logRetry : DIAGNOSTICS_ACTIONS.logClose,
      primaryDisabled: state === "busy" || choice,
      secondaryLabel: written ? "" : t("common.cancel"),
      secondaryName: DIAGNOSTICS_ACTIONS.logClose
    });
    const locked = state === "busy" || !canExportDiagnosticsConnectionLog(preview);
    parts.logJson.disabled = locked;
    parts.logText.disabled = locked;
    parts.logOptions.hidden = !choice;
    parts.logResult.hidden = !written;
    parts.logFile.textContent = result === null ? "" : result.fileName;
    parts.logMeta.textContent = result === null ? "" : diagnosticsLogWrittenMeta(result);
    parts.logPlace.textContent = result === null ? "" : result.place;
    parts.logError.hidden = !failed;
    parts.logError.textContent = failed ? this.#logError : "";
    if (parts.logShell.parentNode !== this) this.append(parts.logShell);
  }

  /** The read-only cluster-log dialog: attached only while `#clusterOpen`. */
  private renderClusterLogDialog(parts: DiagnosticsParts): void {
    if (!this.#clusterOpen) {
      parts.clusterShell.remove();
      return;
    }
    parts.clusterForm.applyProps({
      title: t("screens.diagnostics.clusterLog.dialogTitle"),
      body: t("screens.diagnostics.clusterLog.subtitle"),
      closable: false,
      primaryLabel: t("screens.diagnostics.clusterLog.close"),
      primaryName: DIAGNOSTICS_ACTIONS.clusterLogClose,
      secondaryLabel: "",
      secondaryName: DIAGNOSTICS_ACTIONS.clusterLogClose
    });
    const log = this.#dto === null ? null : this.#dto.clusterLog;
    const total = clusterLogTotal(log);
    const entries = clusterLogEntries(log).slice(0, CLUSTER_LOG_VISIBLE);
    const lines = entries.map((entry) => {
      const line = document.createElement("p");
      line.className = "sb-screen-diagnostics__cluster-log-line";
      line.textContent = clusterLogLineText(entry);
      return line;
    });
    parts.clusterList.replaceChildren(...lines);
    parts.clusterList.hidden = entries.length === 0;
    parts.clusterEmpty.hidden = entries.length !== 0;
    parts.clusterHint.hidden = entries.length !== 0;
    parts.clusterRestart.hidden = entries.length === 0;
    parts.clusterRestart.textContent =
      entries.length === 0 ? "" : t("screens.diagnostics.clusterLog.restartNote");
    parts.clusterMore.hidden = total <= entries.length;
    parts.clusterMore.textContent =
      total <= entries.length
        ? ""
        : `${t("screens.diagnostics.clusterLog.more")} ${entries.length} ${t(
            "screens.diagnostics.clusterLog.of"
          )} ${total}`;
    if (parts.clusterShell.parentNode !== this) this.append(parts.clusterShell);
  }

  private ensureParts(): DiagnosticsParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-diagnostics__header");

    const body = document.createElement("div");
    body.className = "sb-screen-diagnostics__body";

    const content = document.createElement("div");
    content.className = "sb-screen-diagnostics__content";

    const wideLayout = document.createElement("div");
    wideLayout.className = "sb-screen-diagnostics__wide";
    wideLayout.hidden = true;
    const colLeft = document.createElement("div");
    colLeft.className = "sb-screen-diagnostics__col sb-screen-diagnostics__col-left";
    const colRight = document.createElement("div");
    colRight.className = "sb-screen-diagnostics__col sb-screen-diagnostics__col-right";
    wideLayout.append(colLeft, colRight);

    const makeSection = (className: string, labelKey: StringKey): HTMLDivElement => {
      const section = document.createElement("div");
      section.className = `sb-screen-diagnostics__section ${className}`;
      const head = document.createElement("div");
      head.className = "sb-screen-diagnostics__section-head";
      const label = document.createElement("sb-section-label") as SectionLabel;
      label.classList.add("sb-screen-diagnostics__section-label");
      label.applyProps({ label: t(labelKey) });
      head.append(label);
      section.append(head);
      return section;
    };

    const buildSection = makeSection("sb-screen-diagnostics__build", "screens.diagnostics.sections.build");
    const buildRows = document.createElement("div");
    buildRows.className = "sb-screen-diagnostics__rows";
    buildSection.append(buildRows);

    const capSection = makeSection("sb-screen-diagnostics__capabilities", "screens.diagnostics.sections.capabilities");
    const capRows = document.createElement("div");
    capRows.className = "sb-screen-diagnostics__caps";
    const capNote = document.createElement("p");
    capNote.className = "sb-screen-diagnostics__note sb-screen-diagnostics__cap-note";
    capSection.append(capRows, capNote);

    const logSection = makeSection("sb-screen-diagnostics__logs", "screens.diagnostics.sections.logs");
    const logRows = document.createElement("div");
    logRows.className = "sb-screen-diagnostics__logs-rows";
    const logNote = document.createElement("p");
    logNote.className = "sb-screen-diagnostics__note sb-screen-diagnostics__log-note";
    logNote.hidden = true;
    logSection.append(logRows, logNote);

    const exportSection = makeSection("sb-screen-diagnostics__export", "screens.diagnostics.sections.export");
    const exportBody = document.createElement("div");
    exportBody.className = "sb-screen-diagnostics__export-body";
    const exportButtons = document.createElement("div");
    exportButtons.className = "sb-screen-diagnostics__export-actions";
    const exportJson = document.createElement("sb-button-primary") as ButtonPrimary;
    exportJson.classList.add("sb-screen-diagnostics__export-json");
    const exportText = document.createElement("sb-button-secondary") as ButtonSecondary;
    exportText.classList.add("sb-screen-diagnostics__export-text");
    exportButtons.append(exportJson, exportText);
    exportBody.append(exportButtons);

    const reportStatus = document.createElement("div");
    reportStatus.className = "sb-screen-diagnostics__report-status";
    const reportWritten = document.createElement("p");
    reportWritten.className = "sb-screen-diagnostics__written";
    reportWritten.setAttribute("role", "status");
    reportWritten.hidden = true;
    const reportError = document.createElement("p");
    reportError.className = "sb-screen-diagnostics__action-error";
    reportError.setAttribute("role", "alert");
    reportError.hidden = true;
    const reportRetry = document.createElement("button");
    reportRetry.type = "button";
    reportRetry.className = "sb-screen-diagnostics__retry";
    reportRetry.hidden = true;
    reportRetry.addEventListener("click", () => this.retryReportExport());
    reportStatus.append(reportWritten, reportError, reportRetry);
    exportSection.append(exportBody);

    const leavesSection = makeSection("sb-screen-diagnostics__leaves", "screens.diagnostics.sections.leaves");
    const leavesNote = document.createElement("div");
    leavesNote.className = "sb-screen-diagnostics__leaves-note";
    const leavesOne = document.createElement("p");
    leavesOne.className = "sb-screen-diagnostics__note";
    leavesOne.textContent = t("screens.diagnostics.export.leavesNothing");
    const leavesTwo = document.createElement("p");
    leavesTwo.className = "sb-screen-diagnostics__note";
    leavesTwo.textContent = t("screens.diagnostics.export.leavesJson");
    leavesNote.append(leavesOne, leavesTwo);
    leavesSection.append(leavesNote);

    const previewSection = makeSection("sb-screen-diagnostics__preview", "screens.diagnostics.sections.preview");
    const previewBox = document.createElement("div");
    previewBox.className = "sb-screen-diagnostics__preview-box";
    previewSection.append(previewBox);

    const footer = document.createElement("sb-bottom-bar-two-action") as BottomBarTwoAction;
    footer.classList.add("sb-screen-diagnostics__footer", "sb-compact-footer-bar");
    footer.hidden = true;

    const loading = document.createElement("sb-empty-state") as EmptyState;
    loading.classList.add("sb-screen-diagnostics__loading");
    loading.hidden = true;
    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-diagnostics__error");
    errorView.hidden = true;

    body.append(content, wideLayout, loading, errorView);

    // ---- the compact report format choice (non-contract composite) ----------
    const sheetShell = document.createElement("sb-dialog-shell") as DialogShell;
    sheetShell.classList.add("sb-screen-diagnostics__sheet");
    sheetShell.dismissName = DIAGNOSTICS_ACTIONS.dismissReport;
    const sheetCard = document.createElement("div");
    sheetCard.className = "sb-screen-diagnostics__sheet-card";
    sheetCard.setAttribute("role", "dialog");
    sheetCard.setAttribute("aria-modal", "true");
    const sheetTitle = document.createElement("h2");
    sheetTitle.className = "sb-screen-diagnostics__sheet-title";
    sheetTitle.id = `sb-screen-diagnostics-sheet-title-${++sheetSequence}`;
    sheetCard.setAttribute("aria-labelledby", sheetTitle.id);
    sheetTitle.textContent = t("screens.diagnostics.export.reportTitle");
    const sheetBody = document.createElement("p");
    sheetBody.className = "sb-screen-diagnostics__sheet-body";
    sheetBody.textContent = t("screens.diagnostics.export.reportBody");
    const sheetJson = this.exportOption("json", t("screens.diagnostics.export.json"), t("screens.diagnostics.export.jsonCaption"));
    const sheetText = this.exportOption("text", t("screens.diagnostics.export.text"), t("screens.diagnostics.export.textCaption"));
    sheetJson.addEventListener("click", () => {
      this.closeReportSheet();
      void this.runReportExport("json");
    });
    sheetText.addEventListener("click", () => {
      this.closeReportSheet();
      void this.runReportExport("text");
    });
    const sheetOptions = document.createElement("div");
    sheetOptions.className = "sb-screen-diagnostics__export-options";
    sheetOptions.append(sheetJson, sheetText);
    const sheetCancel = document.createElement("button");
    sheetCancel.type = "button";
    sheetCancel.className = "sb-screen-diagnostics__sheet-cancel";
    sheetCancel.textContent = t("common.cancel");
    sheetCancel.addEventListener("click", () => this.closeReportSheet());
    sheetCard.append(sheetTitle, sheetBody, sheetOptions, sheetCancel);
    sheetShell.cardSlot.append(sheetCard);

    // ---- the connection-log export dialog (UI-35's existing export) ---------
    const logShell = document.createElement("sb-dialog-shell") as DialogShell;
    logShell.classList.add("sb-screen-diagnostics__log-shell");
    logShell.dismissName = DIAGNOSTICS_ACTIONS.dismissLog;
    const logForm = document.createElement("sb-dialog-form") as DialogForm;
    logForm.classList.add("sb-screen-diagnostics__dialog-form");
    logShell.cardSlot.append(logForm);
    const logOptions = document.createElement("div");
    logOptions.className = "sb-screen-diagnostics__export-options";
    const logJson = this.exportOption("json", t("screens.diagnostics.export.exportJson"), "");
    const logText = this.exportOption("text", t("screens.diagnostics.export.exportText"), "");
    logJson.addEventListener("click", () => this.runLogExport("json"));
    logText.addEventListener("click", () => this.runLogExport("text"));
    logOptions.append(logJson, logText);
    const logResult = document.createElement("div");
    logResult.className = "sb-screen-diagnostics__export-result";
    logResult.hidden = true;
    const logFile = document.createElement("p");
    logFile.className = "sb-screen-diagnostics__export-file";
    const logMeta = document.createElement("p");
    logMeta.className = "sb-screen-diagnostics__export-meta";
    const logPlace = document.createElement("p");
    logPlace.className = "sb-screen-diagnostics__export-place";
    logResult.append(logFile, logMeta, logPlace);
    const logError = document.createElement("p");
    logError.className = "sb-screen-diagnostics__export-error";
    logError.setAttribute("role", "alert");
    logError.hidden = true;
    logForm.bodySlot.append(logOptions, logResult, logError);

    // ---- the read-only cluster-log dialog (issue 639, PLT-20, CLU-01) -------
    const clusterShell = document.createElement("sb-dialog-shell") as DialogShell;
    clusterShell.classList.add("sb-screen-diagnostics__cluster-log-shell");
    clusterShell.dismissName = DIAGNOSTICS_ACTIONS.dismissClusterLog;
    const clusterForm = document.createElement("sb-dialog-form") as DialogForm;
    clusterForm.classList.add("sb-screen-diagnostics__dialog-form");
    clusterShell.cardSlot.append(clusterForm);
    const clusterList = document.createElement("div");
    clusterList.className = "sb-screen-diagnostics__cluster-log-list";
    const clusterMore = document.createElement("p");
    clusterMore.className = "sb-screen-diagnostics__note sb-screen-diagnostics__cluster-log-more";
    clusterMore.hidden = true;
    const clusterRestart = document.createElement("p");
    clusterRestart.className = "sb-screen-diagnostics__note sb-screen-diagnostics__cluster-log-restart";
    clusterRestart.hidden = true;
    const clusterEmpty = document.createElement("p");
    clusterEmpty.className = "sb-screen-diagnostics__cluster-log-empty";
    clusterEmpty.textContent = t("screens.diagnostics.logs.clusterLogEmpty");
    clusterEmpty.hidden = true;
    const clusterHint = document.createElement("p");
    clusterHint.className = "sb-screen-diagnostics__note sb-screen-diagnostics__cluster-log-hint";
    clusterHint.textContent = t("screens.diagnostics.clusterLog.emptyHint");
    clusterHint.hidden = true;
    clusterForm.bodySlot.append(
      clusterList,
      clusterMore,
      clusterEmpty,
      clusterHint,
      clusterRestart
    );

    this.#parts = {
      header,
      body,
      content,
      wideLayout,
      colLeft,
      colRight,
      buildSection,
      buildRows,
      capSection,
      capRows,
      capNote,
      logSection,
      logRows,
      logNote,
      exportSection,
      exportBody,
      exportJson,
      exportText,
      reportStatus,
      reportWritten,
      reportError,
      reportRetry,
      leavesSection,
      previewSection,
      previewBox,
      footer,
      loading,
      errorView,
      sheetShell,
      sheetCard,
      sheetTitle,
      sheetJson,
      sheetText,
      sheetCancel,
      logShell,
      logForm,
      logOptions,
      logJson,
      logText,
      logResult,
      logFile,
      logMeta,
      logPlace,
      logError,
      clusterShell,
      clusterForm,
      clusterList,
      clusterMore,
      clusterRestart,
      clusterEmpty,
      clusterHint
    };
    return this.#parts;
  }

  /** One format option button of the export choice rows. */
  private exportOption(format: DiagnosticsFormat, label: string, caption: string): HTMLButtonElement {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "sb-screen-diagnostics__export-option";
    button.dataset.format = format;
    const labelEl = document.createElement("span");
    labelEl.className = "sb-screen-diagnostics__export-option-label";
    labelEl.textContent = label;
    button.append(labelEl);
    if (caption !== "") {
      const captionEl = document.createElement("span");
      captionEl.className = "sb-screen-diagnostics__export-option-caption";
      captionEl.textContent = caption;
      button.append(captionEl);
    }
    return button;
  }

  // ---- events ----------------------------------------------------------------

  private readonly onAction = (event: Event): void => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    const name = (detail as { name?: unknown }).name;
    switch (name) {
      case DIAGNOSTICS_ACTIONS.retry:
        this.load();
        break;
      case DIAGNOSTICS_ACTIONS.exportReport:
        this.openReportSheet();
        break;
      case DIAGNOSTICS_ACTIONS.reportJson:
        void this.runReportExport("json");
        break;
      case DIAGNOSTICS_ACTIONS.reportText:
        void this.runReportExport("text");
        break;
      case DIAGNOSTICS_ACTIONS.dismissReport:
        this.closeReportSheet();
        break;
      case DIAGNOSTICS_ACTIONS.logRetry:
        this.retryLogExport();
        break;
      case DIAGNOSTICS_ACTIONS.logClose:
      case DIAGNOSTICS_ACTIONS.dismissLog:
        this.closeLogDialog();
        break;
      case DIAGNOSTICS_ACTIONS.clusterLogClose:
      case DIAGNOSTICS_ACTIONS.dismissClusterLog:
        this.closeClusterLogDialog();
        break;
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  };
}

if (!customElements.get("sb-screen-diagnostics")) {
  customElements.define("sb-screen-diagnostics", ScreenDiagnostics);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenDiagnostics | null = null;

/** Render the diagnostics route into the shell's screen host and read the facts. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-diagnostics") as ScreenDiagnostics;
  screen.className = "sb-screen sb-screen-diagnostics";
  screen.dataset.route = ctx.route;
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
  screen.begin();
}

/** The diagnostics view is DTO-driven through its own read; no poll DTO. */
export function update(_dto: unknown): void {
  // No DTO-backed state beyond the screen's own `diagnostics` answer.
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  active.remove();
  active = null;
}
