// <sb-screen-diagnostics> DOM tests (UI-45, v0.4 implementation plan order
// 39; PLT-10, PLT-12, DSN-09): the diagnostics screen over a scripted
// transport — every section renders its facts from `DiagnosticsDto`, each
// capability row renders its state word AND a dot (never colour alone), the
// connection-log entry opens the existing export (or reads `No ride logged
// yet` honestly), `Export report` runs the format choice / the save dialog /
// `export_diagnostics` and renders the written state, the laptop composition
// draws the two columns with `WHAT LEAVES` and the preview, the error state
// re-reads, late answers are dropped.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import { strings, t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type CapabilityRowDto,
  type ClusterLogEntryDto,
  type ConnectionLogExportDto,
  type DiagnosticsDto,
  type DiagnosticsReportDto,
  type SyncStatusDto,
  type Transport
} from "../ipc";
import {
  CLUSTER_LOG_VISIBLE,
  DIAGNOSTICS_ACTIONS,
  ScreenDiagnostics,
  canExportDiagnosticsConnectionLog,
  capabilityLabel,
  capabilityStateOf,
  capabilityStateText,
  capabilityStateWord,
  clusterLogEventWord,
  clusterLogLineText,
  clusterLogReasonWord,
  clusterLogStateWord,
  clusterLogTotal,
  diagnosticsClusterLogText,
  diagnosticsConnectionLogDate,
  diagnosticsConnectionLogEntries,
  diagnosticsConnectionLogText,
  diagnosticsCountsText,
  diagnosticsLogWrittenMeta,
  diagnosticsReportName,
  diagnosticsSchemaText,
  diagnosticsVersionText,
  diagnosticsWrittenText,
  formatDiagnosticsBytes,
  reportPreviewLines,
  syncSummaryText
} from "./Diagnostics";
import * as Diagnostics from "./Diagnostics";
import type { ScreenContext } from "./screen";

const flush = async (turns = 40): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Deferred<T> {
  readonly promise: Promise<T>;
  readonly resolve: (value: T) => void;
  readonly reject: (reason?: unknown) => void;
}

function deferred<T>(): Deferred<T> {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

interface Call {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

type Override = (args?: Record<string, unknown>) => unknown;

interface MountOptions {
  readonly wide?: boolean;
  readonly overrides?: Record<string, Override>;
}

interface Mounted {
  readonly root: HTMLElement;
  readonly screen: ScreenDiagnostics;
  readonly calls: Call[];
}

function syncStatus(overrides: Partial<SyncStatusDto> = {}): SyncStatusDto {
  return {
    destination: "intervals",
    state: "synced",
    lastSyncedAtEpochMs: null,
    queuedCount: 0,
    conflictCount: 0,
    nextAttemptAtEpochMs: null,
    credential: { saved: true, lastFour: "7f2a", state: "saved" },
    switches: {
      destination: "intervals",
      switches: [
        { kind: "metadata", enabled: false },
        { kind: "plannedWorkouts", enabled: false },
        { kind: "templateLibrary", enabled: false },
        { kind: "rideUpload", enabled: true }
      ]
    },
    queue: [],
    destinations: [],
    fieldMapping: null,
    athleteValues: null,
    garminImport: null,
    ...overrides
  };
}

function diagnosticsDto(overrides: Partial<DiagnosticsDto> = {}): DiagnosticsDto {
  return {
    version: "0.1.17",
    schemaVersion: 28,
    storage: {
      databaseBytes: 432128000,
      freeBytes: 1717986918,
      rideCount: 47,
      templateCount: 5
    },
    capabilities: [
      { row: "ble", state: "available" },
      { row: "ant", state: "notOnThisDevice" },
      { row: "backgroundRecording", state: "notOnThisDevice" },
      { row: "notifications", state: "allowed" },
      { row: "localNetwork", state: "allowed" }
    ],
    connectionLog: {
      format: "json",
      rideId: "ride-1792596000000",
      entryCount: 14,
      suggestedFileName: "2026-12-16_1800_connection-log.json"
    },
    syncSummary: syncStatus(),
    clusterLog: clusterLog(),
    ...overrides
  };
}

function clusterLog(entries?: ClusterLogEntryDto[], total?: number): DiagnosticsDto["clusterLog"] {
  const rows: ClusterLogEntryDto[] =
    entries ??
    [
      {
        atMs: 1797445452000,
        kind: "syncState",
        deviceName: "Pixel 8",
        state: "synced",
        reason: null
      },
      {
        atMs: 1797445370000,
        kind: "pairingRefused",
        deviceName: "ThinkPad",
        state: null,
        reason: "not in the trust list"
      },
      {
        atMs: 1797445320000,
        kind: "paired",
        deviceName: "Pixel 8",
        state: null,
        reason: null
      }
    ];
  return { entries: rows, total: total ?? rows.length };
}

const REPORT_JSON: DiagnosticsReportDto = {
  format: "json",
  fileName: "2026-12-16_1805_diagnostics.json",
  byteCount: 2048,
  place: "/home/athlete/Downloads/2026-12-16_1805_diagnostics.json"
};

const REPORT_TEXT: DiagnosticsReportDto = {
  format: "text",
  fileName: "2026-12-16_1805_diagnostics.txt",
  byteCount: 1536,
  place: "/home/athlete/Downloads/2026-12-16_1805_diagnostics.txt"
};

const LOG_EXPORT: ConnectionLogExportDto = {
  format: "json",
  fileName: "2026-12-16_1800_connection-log.json",
  byteCount: 4096,
  entryCount: 14,
  place: "/home/athlete/Downloads/2026-12-16_1800_connection-log.json"
};

async function mountScreen(options: MountOptions = {}): Promise<Mounted> {
  const inner = createFixtureTransport("default");
  const calls: Call[] = [];
  const transport: Transport = (command, args) => {
    calls.push({ command, args });
    const override = options.overrides?.[command];
    if (override !== undefined) {
      try {
        return Promise.resolve(override(args));
      } catch (error: unknown) {
        return Promise.reject(error);
      }
    }
    return inner(command, args);
  };
  setTransport(transport);
  const root = document.createElement("div");
  document.body.append(root);
  const ctx: ScreenContext = {
    route: "diagnostics",
    navigate: vi.fn() as ScreenContext["navigate"],
    wide: options.wide === true
  };
  Diagnostics.mount(root, ctx);
  await flush();
  const screen = root.querySelector("sb-screen-diagnostics") as ScreenDiagnostics;
  return { root, screen, calls };
}

afterEach(() => {
  document.body.replaceChildren();
  setTransport(null);
  vi.useRealTimers();
});

describe("diagnostics text helpers", () => {
  it("builds the suggested report file name in local time", () => {
    const now = new Date(2026, 11, 16, 18, 5, 9);
    expect(diagnosticsReportName("json", now)).toBe("statsbiker-diagnostics-20261216-180509.json");
    expect(diagnosticsReportName("text", now)).toBe("statsbiker-diagnostics-20261216-180509.txt");
  });

  it("formats byte counts in KB / MB / GB", () => {
    expect(formatDiagnosticsBytes(432128000)).toBe("412 MB");
    expect(formatDiagnosticsBytes(1717986918)).toBe("1.6 GB");
    expect(formatDiagnosticsBytes(1572864)).toBe("1.5 MB");
    expect(formatDiagnosticsBytes(2048)).toBe("2 KB");
    expect(formatDiagnosticsBytes(0)).toBe("1 KB");
    expect(formatDiagnosticsBytes(NaN)).toBe("1 KB");
  });

  it("formats the build and schema cells with an honest unknown", () => {
    expect(diagnosticsVersionText("0.1.17")).toBe("0.1.17");
    expect(diagnosticsVersionText("  ")).toBe(t("screens.diagnostics.unknown"));
    expect(diagnosticsVersionText(42 as unknown as string)).toBe(t("screens.diagnostics.unknown"));
    expect(diagnosticsSchemaText(28)).toBe("28");
    expect(diagnosticsSchemaText(NaN)).toBe(t("screens.diagnostics.unknown"));
  });

  it("prints the library counts with singular and plural words", () => {
    expect(diagnosticsCountsText(47, 5)).toBe("47 rides · 5 templates");
    expect(diagnosticsCountsText(1, 1)).toBe("1 ride · 1 template");
    expect(diagnosticsCountsText(0, 0)).toBe("0 rides · 0 templates");
    expect(diagnosticsCountsText(-3, NaN)).toBe("0 rides · 0 templates");
  });

  it("maps the capability row and state words; unknown words print as-is", () => {
    expect(capabilityLabel("ble")).toBe("BLE");
    expect(capabilityLabel("ant")).toBe("ANT+");
    expect(capabilityLabel("backgroundRecording")).toBe("Background recording");
    expect(capabilityLabel("notifications")).toBe("Notifications");
    expect(capabilityLabel("replication")).toBe("replication");
    expect(capabilityLabel(7 as unknown as string)).toBe("");
    expect(capabilityStateWord("available")).toBe("Available");
    expect(capabilityStateWord("notOnThisDevice")).toBe("Not on this device");
    expect(capabilityStateWord("allowed")).toBe("Allowed");
    expect(capabilityStateWord("denied")).toBe("Denied");
    expect(capabilityStateWord("notAsked")).toBe("Not asked");
    expect(capabilityStateWord("weird")).toBe("weird");
    expect(capabilityStateOf({ row: "ble", state: "  allowed " })).toBe("allowed");
    expect(capabilityStateOf({ row: "ble", state: 7 as unknown as string })).toBe("");
    expect(capabilityStateOf(undefined as unknown as CapabilityRowDto)).toBe("");
    expect(capabilityStateOf(null as unknown as CapabilityRowDto)).toBe("");
    expect(capabilityStateText({ row: "ble", state: "" })).toBe(t("screens.diagnostics.unknown"));
    expect(capabilityStateText({ row: "ble", state: "denied" })).toBe("Denied");
  });

  it("composes the sync summary line for every shape", () => {
    expect(syncSummaryText(null)).toBe("Not configured");
    expect(syncSummaryText(syncStatus())).toBe("Intervals.icu · Synced");
    expect(syncSummaryText(syncStatus({ destination: "", state: "" }))).toBe("");
    expect(syncSummaryText(syncStatus({ destination: "strava", state: "queued" }))).toBe(
      "Strava · Queued"
    );
    expect(syncSummaryText(syncStatus({ destination: "garmin", state: "queued" }))).toBe(
      "Garmin Connect · Queued"
    );
    expect(syncSummaryText(syncStatus({ destination: "whoop", state: "queued" }))).toBe(
      "whoop · Queued"
    );
    expect(
      syncSummaryText(syncStatus({ queuedCount: 1, conflictCount: 1, lastSyncedAtEpochMs: 1797445260000 }))
    ).toMatch(/^Intervals\.icu · Synced · 1 queued · 1 conflict · last synced \d{2}:\d{2}$/);
    expect(syncSummaryText(syncStatus({ queuedCount: 3, conflictCount: 2 }))).toBe(
      "Intervals.icu · Synced · 3 queued · 2 conflicts"
    );
    expect(syncSummaryText(syncStatus({ queuedCount: -1, conflictCount: NaN }))).toBe(
      "Intervals.icu · Synced"
    );
    expect(syncSummaryText({ ...syncStatus(), destination: 7 as unknown as string })).toBe("Synced");
  });

  it("composes the connection-log entry text and date", () => {
    const preview = diagnosticsDto().connectionLog;
    expect(diagnosticsConnectionLogEntries(0)).toBe("0 entries");
    expect(diagnosticsConnectionLogEntries(1)).toBe("1 entry");
    expect(diagnosticsConnectionLogEntries(14)).toBe("14 entries");
    expect(diagnosticsConnectionLogEntries(-2)).toBe("0 entries");
    expect(diagnosticsConnectionLogDate(preview)).toBe("2026-12-16");
    expect(diagnosticsConnectionLogDate({ suggestedFileName: null })).toBe("");
    expect(diagnosticsConnectionLogDate({ suggestedFileName: "custom-name.json" })).toBe("");
    expect(diagnosticsConnectionLogText(preview)).toBe("14 entries · last ride 2026-12-16");
    expect(diagnosticsConnectionLogText({ ...preview, suggestedFileName: "x.json" })).toBe(
      "14 entries"
    );
    expect(
      diagnosticsConnectionLogText({ format: "json", rideId: null, entryCount: 0, suggestedFileName: null })
    ).toBe("No ride logged yet");
    expect(
      diagnosticsConnectionLogText({
        format: "json",
        rideId: "" as unknown as string,
        entryCount: 0,
        suggestedFileName: null
      })
    ).toBe("No ride logged yet");
    expect(canExportDiagnosticsConnectionLog(preview)).toBe(true);
    expect(canExportDiagnosticsConnectionLog(null)).toBe(false);
    expect(
      canExportDiagnosticsConnectionLog({
        format: "json",
        rideId: null,
        entryCount: 0,
        suggestedFileName: null
      })
    ).toBe(false);
    expect(
      canExportDiagnosticsConnectionLog({
        format: "json",
        rideId: "ride-1",
        entryCount: 1,
        suggestedFileName: ""
      })
    ).toBe(false);
  });

  it("composes the written states and the report preview lines", () => {
    expect(diagnosticsWrittenText(REPORT_JSON)).toBe(
      "Written 2026-12-16_1805_diagnostics.json · 2 KB · /home/athlete/Downloads/2026-12-16_1805_diagnostics.json"
    );
    expect(diagnosticsWrittenText({ ...REPORT_JSON, place: "" })).toBe(
      "Written 2026-12-16_1805_diagnostics.json · 2 KB"
    );
    expect(diagnosticsLogWrittenMeta(LOG_EXPORT)).toBe("4 KB · 14 entries");

    const lines = reportPreviewLines(diagnosticsDto());
    expect(lines).toHaveLength(6);
    expect(lines[0]).toBe("# statsbiker diagnostics report v1");
    expect(lines[1]).toBe("build version 0.1.17 · schema 28");
    expect(lines[2]).toBe("storage database 412 MB · free 1.6 GB · 47 rides · 5 templates");
    expect(lines[3]).toBe(
      "capability BLE Available · ANT+ Not on this device · Background recording Not on this device · Notifications Allowed · Local network Allowed"
    );
    expect(lines[4]).toBe("connection_log 14 entries · last ride 2026-12-16");
    expect(lines[5]).toBe("sync Intervals.icu · Synced");

    const empty = reportPreviewLines(
      diagnosticsDto({
        capabilities: [],
        connectionLog: {
          format: "json",
          rideId: null,
          entryCount: 0,
          suggestedFileName: null
        },
        syncSummary: null
      })
    );
    expect(empty[3]).toBe("capability");
    expect(empty[4]).toBe("connection_log No ride logged yet");
    expect(empty[5]).toBe("sync Not configured");

    const unnamed = reportPreviewLines(
      diagnosticsDto({ capabilities: [null as unknown as DiagnosticsDto["capabilities"][number]] })
    );
    expect(unnamed[3]).toBe(`capability ${t("screens.diagnostics.unknown")}`);
    const missing = reportPreviewLines(
      diagnosticsDto({
        capabilities: [undefined as unknown as DiagnosticsDto["capabilities"][number]]
      })
    );
    expect(missing[3]).toBe(`capability ${t("screens.diagnostics.unknown")}`);
  });
});

describe("diagnostics screen — compact", () => {
  it("renders every section's facts from DiagnosticsDto", async () => {
    const { root, screen } = await mountScreen();
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe("Diagnostics");

    // Build and storage rows.
    const rows = screen.querySelectorAll(".sb-screen-diagnostics__build .sb-screen-diagnostics__row");
    expect(rows).toHaveLength(5);
    const labels = [...rows].map((row) => row.querySelector(".sb-screen-diagnostics__row-label")?.textContent);
    const values = [...rows].map((row) => row.querySelector(".sb-screen-diagnostics__row-value")?.textContent);
    expect(labels).toEqual([
      "Build version",
      "Schema version",
      "Database",
      "Free space",
      "Library"
    ]);
    expect(values).toEqual(["0.1.17", "28", "412 MB", "1.6 GB", "47 rides · 5 templates"]);

    // The mandatory schema row is rendered although the frame no longer draws it.
    expect(root.textContent).toContain("Schema version");

    // Capability matrix: five rows, each a dot AND the state word (the fifth
    // row `localNetwork` is the cluster's LAN discovery permission, issue 494).
    const caps = screen.querySelectorAll(".sb-screen-diagnostics__cap");
    expect(caps).toHaveLength(5);
    expect([...caps].map((cap) => cap.getAttribute("data-row"))).toEqual([
      "ble",
      "ant",
      "backgroundRecording",
      "notifications",
      "localNetwork"
    ]);
    expect([...caps].map((cap) => cap.getAttribute("data-state"))).toEqual([
      "available",
      "notOnThisDevice",
      "notOnThisDevice",
      "allowed",
      "allowed"
    ]);
    expect([...caps].map((cap) => cap.querySelector(".sb-screen-diagnostics__dot") !== null)).toEqual([
      true,
      true,
      true,
      true,
      true
    ]);
    expect([...caps].map((cap) => cap.querySelector(".sb-screen-diagnostics__dot")?.getAttribute("aria-hidden"))).toEqual([
      "true",
      "true",
      "true",
      "true",
      "true"
    ]);
    expect([...caps].map((cap) => cap.querySelector(".sb-screen-diagnostics__cap-state")?.textContent)).toEqual([
      "Available",
      "Not on this device",
      "Not on this device",
      "Allowed",
      "Allowed"
    ]);
    expect(
      [...caps].map((cap) => cap.querySelector(".sb-screen-diagnostics__cap-label")?.textContent)
    ).toEqual(["BLE", "ANT+", "Background recording", "Notifications", "Local network"]);
    expect(screen.querySelector(".sb-screen-diagnostics__cap-note")?.textContent).toBe(
      t("screens.diagnostics.capabilityNote")
    );

    // Logs: sync row + connection-log entry with count, date and chevron.
    const logRows = screen.querySelectorAll(".sb-screen-diagnostics__logs .sb-screen-diagnostics__row");
    expect(logRows).toHaveLength(1);
    expect(logRows[0]?.querySelector(".sb-screen-diagnostics__row-label")?.textContent).toBe("Sync");
    expect(logRows[0]?.querySelector(".sb-screen-diagnostics__row-value")?.textContent).toMatch(
      /^Intervals\.icu · Synced · last synced \d{2}:\d{2}$/
    );
    const entry = screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row");
    expect(entry?.disabled).toBe(false);
    expect(entry?.getAttribute("data-empty")).toBe("false");
    expect(entry?.querySelector(".sb-screen-diagnostics__row-label")?.textContent).toBe(
      "Connection log — last ride"
    );
    expect(entry?.querySelector(".sb-screen-diagnostics__row-value")?.textContent).toBe(
      "14 entries · last ride 2026-12-16"
    );
    expect(entry?.querySelector<HTMLElement>(".sb-screen-diagnostics__chevron")?.hidden).toBe(false);
    expect(screen.querySelector<HTMLElement>(".sb-screen-diagnostics__log-note")?.hidden).toBe(true);

    // The compact bottom bar carries the one primary.
    const footer = screen.querySelector("sb-bottom-bar-two-action");
    expect(footer).not.toBeNull();
    expect(footer?.getAttribute("primary-label")).toBe("Export report");
    expect(footer?.getAttribute("primary-action")).toBe(DIAGNOSTICS_ACTIONS.exportReport);
    expect(footer?.querySelector<HTMLElement>(".sb-bottom-bar__slot--secondary")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-diagnostics__written")?.textContent).toBe("");
  });

  it("renders `No ride logged yet` honestly and `Not configured` without a destination", async () => {
    const dto = diagnosticsDto({
      connectionLog: {
        format: "json",
        rideId: null,
        entryCount: 0,
        suggestedFileName: null
      },
      syncSummary: null
    });
    const { screen } = await mountScreen({ overrides: { diagnostics: () => dto } });
    const rows = screen.querySelectorAll(".sb-screen-diagnostics__logs .sb-screen-diagnostics__row");
    expect(rows[0]?.querySelector(".sb-screen-diagnostics__row-value")?.textContent).toBe(
      "Not configured"
    );
    const entry = screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row");
    expect(entry?.disabled).toBe(true);
    expect(entry?.getAttribute("data-empty")).toBe("true");
    expect(entry?.querySelector(".sb-screen-diagnostics__row-value")?.textContent).toBe(
      "No ride logged yet"
    );
    expect(entry?.querySelector<HTMLElement>(".sb-screen-diagnostics__chevron")?.hidden).toBe(true);
    const note = screen.querySelector<HTMLElement>(".sb-screen-diagnostics__log-note");
    expect(note?.hidden).toBe(false);
    expect(note?.textContent).toBe(t("screens.diagnostics.logs.noRideHint"));
    // A click on the disabled entry opens nothing.
    entry?.click();
    await flush();
    expect(screen.logOpen).toBe(false);
    expect(screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__log-shell")).toBeNull();
  });

  it("shows the loading state and the error state with Retry re-reading", async () => {
    let fail = true;
    const { screen, calls } = await mountScreen({
      overrides: {
        diagnostics: () => {
          if (fail) throw { message: "store locked", retryable: true };
          return diagnosticsDto();
        }
      }
    });
    const errorView = screen.querySelector<HTMLElement>(".sb-screen-diagnostics__error");
    expect(errorView?.hidden).toBe(false);
    expect(screen.querySelector<HTMLElement>(".sb-screen-diagnostics__content")?.hidden).toBe(true);
    expect(screen.errorMessage).toBe("store locked");
    expect(screen.querySelector<HTMLElement>(".sb-screen-diagnostics__footer")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-diagnostics__build .sb-screen-diagnostics__row")).toBeNull();

    fail = false;
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.retry }, bubbles: true })
    );
    await flush();
    expect(screen.errorMessage).toBe("");
    expect(screen.querySelector<HTMLElement>(".sb-screen-diagnostics__error")?.hidden).toBe(true);
    expect(screen.querySelectorAll(".sb-screen-diagnostics__build .sb-screen-diagnostics__row")).toHaveLength(5);
    expect(calls.filter((call) => call.command === "diagnostics")).toHaveLength(2);
  });

  it("draws the empty capability list and the empty preview when the DTO carries none", async () => {
    const dto = diagnosticsDto({ capabilities: [] });
    const { screen } = await mountScreen({ overrides: { diagnostics: () => dto } });
    expect(screen.querySelectorAll(".sb-screen-diagnostics__cap")).toHaveLength(0);
    expect(screen.querySelector(".sb-screen-diagnostics__cap-note")?.textContent).toBe(
      t("screens.diagnostics.capabilityNote")
    );
    const preview = screen.querySelector(".sb-screen-diagnostics__preview-box");
    expect(preview).toBeNull();
  });

  it("renders a malformed capability row with an empty row word and the unknown state", async () => {
    const dto = diagnosticsDto({
      capabilities: [{ row: 7 as unknown as string, state: "" }]
    });
    const { screen } = await mountScreen({ overrides: { diagnostics: () => dto } });
    const cap = screen.querySelector(".sb-screen-diagnostics__cap");
    expect(cap?.getAttribute("data-row")).toBe("");
    expect(cap?.getAttribute("data-state")).toBe("");
    expect(cap?.querySelector(".sb-screen-diagnostics__cap-label")?.textContent).toBe("");
    expect(cap?.querySelector(".sb-screen-diagnostics__cap-state")?.textContent).toBe(
      t("screens.diagnostics.unknown")
    );
  });

  it("treats a missing capability list as empty", async () => {
    const dto = diagnosticsDto({ capabilities: null as unknown as DiagnosticsDto["capabilities"] });
    const { screen } = await mountScreen({ overrides: { diagnostics: () => dto } });
    expect(screen.querySelectorAll(".sb-screen-diagnostics__cap")).toHaveLength(0);
  });

  it("renders the localNetwork row (issue 494) with its label and state word", async () => {
    for (const [state, word] of [
      ["allowed", "Allowed"],
      ["denied", "Denied"],
      ["notAsked", "Not asked"]
    ] as const) {
      const dto = diagnosticsDto({
        capabilities: [
          { row: "ble", state: "available" },
          { row: "ant", state: "notOnThisDevice" },
          { row: "backgroundRecording", state: "notOnThisDevice" },
          { row: "notifications", state: "allowed" },
          { row: "localNetwork", state }
        ]
      });
      const { root, screen } = await mountScreen({ overrides: { diagnostics: () => dto } });
      const row = screen.querySelector('.sb-screen-diagnostics__cap[data-row="localNetwork"]');
      expect(row).not.toBeNull();
      expect(row?.getAttribute("data-state")).toBe(state);
      expect(row?.querySelector(".sb-screen-diagnostics__cap-label")?.textContent).toBe(
        "Local network"
      );
      expect(row?.querySelector(".sb-screen-diagnostics__cap-state")?.textContent).toBe(word);
      expect(row?.querySelector(".sb-screen-diagnostics__dot")?.getAttribute("aria-hidden")).toBe(
        "true"
      );
      Diagnostics.unmount();
      root.remove();
    }
  });

  it("ignores an event without a detail and an unknown action", async () => {
    const { screen, calls } = await mountScreen();
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: null, bubbles: true }));
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "unknown" }, bubbles: true }));
    screen.dispatchEvent(new CustomEvent("sb-action", { detail: { name: "back" }, bubbles: true }));
    await flush();
    expect(calls.filter((call) => call.command === "diagnostics")).toHaveLength(1);
    expect(screen.dto).not.toBeNull();
  });
});

describe("diagnostics screen — wide", () => {
  it("renders the two columns, the export buttons, WHAT LEAVES and the preview", async () => {
    const { screen } = await mountScreen({ wide: true });
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-bottom-bar-two-action")).toBeNull();
    const left = screen.querySelector(".sb-screen-diagnostics__col-left");
    const right = screen.querySelector(".sb-screen-diagnostics__col-right");
    expect(left).not.toBeNull();
    expect(right).not.toBeNull();
    expect(left?.querySelector(".sb-screen-diagnostics__build")).not.toBeNull();
    expect(left?.querySelector(".sb-screen-diagnostics__capabilities")).not.toBeNull();
    expect(right?.querySelector(".sb-screen-diagnostics__logs")).not.toBeNull();
    expect(right?.querySelector(".sb-screen-diagnostics__export")).not.toBeNull();
    expect(right?.querySelector(".sb-screen-diagnostics__leaves")).not.toBeNull();
    expect(right?.querySelector(".sb-screen-diagnostics__preview")).not.toBeNull();
    // The report status block lives in the export section on the laptop.
    expect(right?.querySelector(".sb-screen-diagnostics__report-status")).not.toBeNull();

    const json = screen.querySelector("sb-button-primary.sb-screen-diagnostics__export-json");
    const text = screen.querySelector("sb-button-secondary.sb-screen-diagnostics__export-text");
    expect(json?.getAttribute("label")).toBe("Export JSON");
    expect(json?.getAttribute("action")).toBe(DIAGNOSTICS_ACTIONS.reportJson);
    expect(text?.getAttribute("label")).toBe("Export text");
    expect(text?.getAttribute("action")).toBe(DIAGNOSTICS_ACTIONS.reportText);

    const leaves = screen.querySelector(".sb-screen-diagnostics__leaves-note");
    expect(leaves?.textContent).toContain(t("screens.diagnostics.export.leavesNothing"));
    expect(leaves?.textContent).toContain(t("screens.diagnostics.export.leavesJson"));
    expect(screen.querySelectorAll(".sb-screen-diagnostics__preview-line")).toHaveLength(6);
    expect(screen.querySelector(".sb-screen-diagnostics__preview-foot")?.textContent).toBe(
      t("screens.diagnostics.export.previewFoot")
    );
    // Switching back to compact re-creates the compact header and footer.
    screen.wide = false;
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();
    expect(screen.querySelector("sb-bottom-bar-two-action")).not.toBeNull();
  });
});

describe("diagnostics screen — report export", () => {
  it("opens the format choice from the bottom bar, runs the dialog then export_diagnostics and renders the written state", async () => {
    const { screen, calls } = await mountScreen({
      overrides: {
        pick_export_destination: () => "/home/athlete/Downloads/2026-12-16_1805_diagnostics.json",
        export_diagnostics: () => REPORT_JSON
      }
    });
    const footer = screen.querySelector("sb-bottom-bar-two-action");
    const primary = footer?.querySelector<HTMLButtonElement>(".sb-bottom-bar__slot--primary");
    primary?.click();
    await flush();
    expect(screen.sheetOpen).toBe(true);
    const sheet = screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__sheet");
    expect(sheet).not.toBeNull();
    expect(sheet?.querySelector(".sb-screen-diagnostics__sheet-title")?.textContent).toBe(
      "Export report"
    );
    const options = screen.querySelectorAll<HTMLButtonElement>(
      ".sb-screen-diagnostics__sheet .sb-screen-diagnostics__export-option"
    );
    expect([...options].map((option) => option.textContent)).toEqual([
      "JSONStructured; keeps the payload the screen does not show.",
      "Plain textThe same entries, readable without tooling."
    ]);

    // A re-render while the sheet is open keeps the same sheet element.
    const sheetBefore = screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__sheet");
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.retry }, bubbles: true })
    );
    await flush();
    expect(screen.sheetOpen).toBe(true);
    expect(screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__sheet")).toBe(sheetBefore);

    screen.querySelectorAll<HTMLButtonElement>(
      ".sb-screen-diagnostics__sheet .sb-screen-diagnostics__export-option"
    )[0]?.click();
    await flush();
    expect(screen.sheetOpen).toBe(false);
    expect(screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__sheet")).toBeNull();
    const pick = calls.find((call) => call.command === "pick_export_destination");
    expect(pick?.args?.suggestedFileName).toMatch(/^statsbiker-diagnostics-\d{8}-\d{6}\.json$/);
    const write = calls.find((call) => call.command === "export_diagnostics");
    expect(write?.args).toEqual({
      format: "json",
      destinationPath: "/home/athlete/Downloads/2026-12-16_1805_diagnostics.json"
    });
    const written = screen.querySelector<HTMLElement>(".sb-screen-diagnostics__written");
    expect(written?.hidden).toBe(false);
    expect(written?.textContent).toBe(
      "Written 2026-12-16_1805_diagnostics.json · 2 KB · /home/athlete/Downloads/2026-12-16_1805_diagnostics.json"
    );
    expect(screen.reportResult).toEqual(REPORT_JSON);
    expect(screen.reportBusy).toBe(false);
  });

  it("chooses plain text on the phone sheet and sends format text", async () => {
    const { screen, calls } = await mountScreen({
      overrides: {
        pick_export_destination: () => "/home/athlete/Downloads/2026-12-16_1805_diagnostics.txt",
        export_diagnostics: () => REPORT_TEXT
      }
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.exportReport }, bubbles: true })
    );
    await flush();
    screen.querySelectorAll<HTMLButtonElement>(
      ".sb-screen-diagnostics__sheet .sb-screen-diagnostics__export-option"
    )[1]?.click();
    await flush();
    const pick = calls.find((call) => call.command === "pick_export_destination");
    expect(String(pick?.args?.suggestedFileName)).toMatch(/\.txt$/);
    expect(calls.find((call) => call.command === "export_diagnostics")?.args).toEqual({
      format: "text",
      destinationPath: "/home/athlete/Downloads/2026-12-16_1805_diagnostics.txt"
    });
    expect(screen.querySelector(".sb-screen-diagnostics__written")?.textContent).toContain(
      "Written 2026-12-16_1805_diagnostics.txt · 2 KB"
    );
  });

  it("exports straight from the laptop buttons without the format choice", async () => {
    const { screen, calls } = await mountScreen({
      wide: true,
      overrides: {
        pick_export_destination: () => "/home/athlete/Downloads/2026-12-16_1805_diagnostics.json",
        export_diagnostics: () => REPORT_JSON
      }
    });
    screen
      .querySelector("sb-button-primary.sb-screen-diagnostics__export-json")
      ?.dispatchEvent(
        new CustomEvent("sb-action", {
          detail: { name: DIAGNOSTICS_ACTIONS.reportJson },
          bubbles: true
        })
      );
    await flush();
    expect(screen.sheetOpen).toBe(false);
    expect(calls.find((call) => call.command === "export_diagnostics")?.args?.format).toBe("json");
    expect(screen.querySelector<HTMLElement>(".sb-screen-diagnostics__written")?.hidden).toBe(false);

    screen
      .querySelector("sb-button-secondary.sb-screen-diagnostics__export-text")
      ?.dispatchEvent(
        new CustomEvent("sb-action", {
          detail: { name: DIAGNOSTICS_ACTIONS.reportText },
          bubbles: true
        })
      );
    await flush();
    const writes = calls.filter((call) => call.command === "export_diagnostics");
    expect(writes).toHaveLength(2);
    expect(writes[1]?.args?.format).toBe("text");
  });

  it("writes nothing and shows no error when the save dialog is cancelled", async () => {
    const { screen, calls } = await mountScreen({
      overrides: { pick_export_destination: () => null }
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.reportJson }, bubbles: true })
    );
    await flush();
    expect(calls.filter((call) => call.command === "export_diagnostics")).toHaveLength(0);
    expect(screen.reportResult).toBeNull();
    expect(screen.reportError).toBeNull();
    expect(screen.reportBusy).toBe(false);
    expect(screen.querySelector<HTMLElement>(".sb-screen-diagnostics__written")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-diagnostics__action-error")?.hidden).toBe(true);
  });

  it("renders the failure line with Retry, and Retry writes again", async () => {
    let attempts = 0;
    const { screen, calls } = await mountScreen({
      overrides: {
        pick_export_destination: () => "/home/athlete/Downloads/report.json",
        export_diagnostics: () => {
          attempts += 1;
          if (attempts === 1) throw { message: "disk full", retryable: true };
          return REPORT_JSON;
        }
      }
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.reportText }, bubbles: true })
    );
    await flush();
    expect(screen.reportError).toBe("disk full");
    const errorLine = screen.querySelector<HTMLElement>(".sb-screen-diagnostics__action-error");
    expect(errorLine?.hidden).toBe(false);
    expect(errorLine?.textContent).toBe("disk full");
    const retry = screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__retry");
    expect(retry?.hidden).toBe(false);
    expect(retry?.textContent).toBe("Retry");
    retry?.click();
    await flush();
    expect(attempts).toBe(2);
    expect(screen.reportError).toBeNull();
    expect(screen.reportResult).toEqual(REPORT_JSON);
    // The retry kept the format of the failed attempt.
    const writes = calls.filter((call) => call.command === "export_diagnostics");
    expect(writes[1]?.args?.format).toBe("text");
    // A click on the hidden Retry button without an error writes nothing.
    retry?.click();
    await flush();
    expect(attempts).toBe(2);
  });

  it("fails on a pick_export_destination rejection and reports the core's message", async () => {
    const { screen } = await mountScreen({
      overrides: {
        pick_export_destination: () => {
          throw { message: "dialog unavailable", retryable: false };
        }
      }
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.reportJson }, bubbles: true })
    );
    await flush();
    expect(screen.reportError).toBe("dialog unavailable");
    expect(screen.reportBusy).toBe(false);
  });

  it("closes the format choice on Cancel and on the scrim dismiss", async () => {
    const { screen } = await mountScreen();
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.exportReport }, bubbles: true })
    );
    await flush();
    screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__sheet-cancel")?.click();
    await flush();
    expect(screen.sheetOpen).toBe(false);
    expect(screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__sheet")).toBeNull();

    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.exportReport }, bubbles: true })
    );
    await flush();
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.dismissReport }, bubbles: true })
    );
    await flush();
    expect(screen.sheetOpen).toBe(false);
    // A second dismiss and a second close are no-ops.
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.dismissReport }, bubbles: true })
    );
    await flush();
    expect(screen.sheetOpen).toBe(false);
  });

  it("ignores the export report action before the read answered", async () => {
    const read = deferred<DiagnosticsDto>();
    const { screen } = await mountScreen({ overrides: { diagnostics: () => read.promise } });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.exportReport }, bubbles: true })
    );
    await flush();
    expect(screen.sheetOpen).toBe(false);
    read.resolve(diagnosticsDto());
    await flush();
    expect(screen.dto).not.toBeNull();
  });
});

describe("diagnostics screen — connection-log export", () => {
  it("opens the existing export, writes through export_connection_log and shows the written state", async () => {
    const { screen, calls } = await mountScreen({
      overrides: {
        pick_export_destination: () => "/home/athlete/Downloads/2026-12-16_1800_connection-log.json",
        export_connection_log: () => LOG_EXPORT
      }
    });
    screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row")?.click();
    await flush();
    expect(screen.logOpen).toBe(true);
    expect(screen.logState).toBe("choice");
    const shell = screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__log-shell");
    expect(shell).not.toBeNull();
    const form = shell?.querySelector("sb-dialog-form");
    expect(form?.getAttribute("title")).toBe("Connection log");
    expect(form?.getAttribute("body")).toBe("14 entries · last ride 2026-12-16");
    const options = Array.from(
      shell?.querySelectorAll<HTMLButtonElement>(".sb-screen-diagnostics__export-option") ?? []
    );
    expect(options.map((option) => option.textContent)).toEqual(["Export JSON", "Export text"]);

    options[0]?.click();
    await flush();
    expect(calls.find((call) => call.command === "pick_export_destination")?.args).toEqual({
      suggestedFileName: "2026-12-16_1800_connection-log.json"
    });
    expect(calls.find((call) => call.command === "export_connection_log")?.args).toEqual({
      rideId: "ride-1792596000000",
      format: "json",
      destinationPath: "/home/athlete/Downloads/2026-12-16_1800_connection-log.json"
    });
    expect(screen.logState).toBe("written");
    expect(screen.querySelector(".sb-screen-diagnostics__export-file")?.textContent).toBe(
      "2026-12-16_1800_connection-log.json"
    );
    expect(screen.querySelector(".sb-screen-diagnostics__export-meta")?.textContent).toBe(
      "4 KB · 14 entries"
    );
    expect(screen.querySelector(".sb-screen-diagnostics__export-place")?.textContent).toBe(
      "/home/athlete/Downloads/2026-12-16_1800_connection-log.json"
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-diagnostics__export-options")?.hidden).toBe(
      true
    );
    expect(form?.getAttribute("primary-label")).toBe("Done");
    expect(form?.getAttribute("secondary-label")).toBe("");

    // Done closes the dialog and drops the element.
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.logClose }, bubbles: true })
    );
    await flush();
    expect(screen.logOpen).toBe(false);
    expect(screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__log-shell")).toBeNull();
  });

  it("returns to the choice on a cancelled save dialog and closes on Cancel", async () => {
    const { screen, calls } = await mountScreen({
      overrides: { pick_export_destination: () => "   " }
    });
    screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row")?.click();
    await flush();
    screen
      .querySelectorAll<HTMLButtonElement>(".sb-screen-diagnostics__log-shell .sb-screen-diagnostics__export-option")[1]
      ?.click();
    await flush();
    expect(calls.filter((call) => call.command === "export_connection_log")).toHaveLength(0);
    expect(screen.logState).toBe("choice");
    expect(screen.logError).toBe("");
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.logClose }, bubbles: true })
    );
    await flush();
    expect(screen.logOpen).toBe(false);
  });

  it("renders the failed state with Retry; Retry repeats the failed format", async () => {
    let attempts = 0;
    const { screen, calls } = await mountScreen({
      overrides: {
        pick_export_destination: () => "/home/athlete/Downloads/log.txt",
        export_connection_log: () => {
          attempts += 1;
          if (attempts === 1) throw { message: "permission denied", retryable: false };
          return { ...LOG_EXPORT, format: "text", fileName: "log.txt" };
        }
      }
    });
    screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row")?.click();
    await flush();
    screen
      .querySelectorAll<HTMLButtonElement>(".sb-screen-diagnostics__log-shell .sb-screen-diagnostics__export-option")[1]
      ?.click();
    await flush();
    expect(screen.logState).toBe("failed");
    expect(screen.logError).toBe("permission denied");
    const errorLine = screen.querySelector<HTMLElement>(".sb-screen-diagnostics__export-error");
    expect(errorLine?.hidden).toBe(false);
    expect(errorLine?.textContent).toBe("permission denied");
    const form = screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__log-shell sb-dialog-form");
    expect(form?.getAttribute("primary-label")).toBe("Retry");
    expect(form?.getAttribute("primary-name")).toBe(DIAGNOSTICS_ACTIONS.logRetry);
    expect(form?.querySelector("sb-button-secondary")?.getAttribute("label")).toBe("Cancel");

    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.logRetry }, bubbles: true })
    );
    await flush();
    expect(attempts).toBe(2);
    expect(screen.logState).toBe("written");
    expect(screen.querySelector(".sb-screen-diagnostics__export-file")?.textContent).toBe("log.txt");
    expect(calls.filter((call) => call.command === "export_connection_log")[1]?.args?.format).toBe(
      "text"
    );
    // Retry in the written state is a no-op.
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.logRetry }, bubbles: true })
    );
    await flush();
    expect(attempts).toBe(2);
  });

  it("reports a pick_export_destination rejection in the dialog", async () => {
    const { screen } = await mountScreen({
      overrides: {
        pick_export_destination: () => {
          throw { message: "no dialog", retryable: false };
        }
      }
    });
    screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row")?.click();
    await flush();
    screen
      .querySelectorAll<HTMLButtonElement>(".sb-screen-diagnostics__log-shell .sb-screen-diagnostics__export-option")[0]
      ?.click();
    await flush();
    expect(screen.logState).toBe("failed");
    expect(screen.logError).toBe("no dialog");
  });

  it("ignores retry while in the choice state, the dismiss action closes, and no dialog exists while closed", async () => {
    const { screen } = await mountScreen();
    expect(screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__log-shell")).toBeNull();
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.logRetry }, bubbles: true })
    );
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.logClose }, bubbles: true })
    );
    await flush();
    expect(screen.logOpen).toBe(false);
    screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row")?.click();
    await flush();
    expect(screen.logOpen).toBe(true);
    // A scrim dismiss closes the dialog (the DialogShell's dismiss name).
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.dismissLog }, bubbles: true })
    );
    await flush();
    expect(screen.logOpen).toBe(false);
  });
});

describe("diagnostics screen — cluster log (issue 639, PLT-20, CLU-01)", () => {
  const clock = (ms: number): string => {
    const date = new Date(ms);
    return [date.getHours(), date.getMinutes(), date.getSeconds()]
      .map((value) => String(value).padStart(2, "0"))
      .join(":");
  };

  it("composes the cluster-log row value and the closed event vocabulary", () => {
    const log = clusterLog();
    expect(clusterLogTotal(log)).toBe(3);
    expect(clusterLogTotal(null)).toBe(0);
    expect(clusterLogTotal({ entries: [], total: Number.NaN } as unknown as DiagnosticsDto["clusterLog"])).toBe(0);
    const newest = new Date(1797445452000);
    const hhmm = `${String(newest.getHours()).padStart(2, "0")}:${String(newest.getMinutes()).padStart(2, "0")}`;
    expect(diagnosticsClusterLogText(log)).toBe(`3 entries · newest ${hhmm}`);
    expect(diagnosticsClusterLogText({ entries: [], total: 0 })).toBe("No cluster events yet");
    expect(diagnosticsClusterLogText(null)).toBe("No cluster events yet");
    expect(diagnosticsClusterLogText({ entries: [], total: 1 })).toBe("1 entry");
    expect(clusterLogEventWord("linkRestored")).toBe("link restored");
    expect(clusterLogEventWord("linkLost")).toBe("link lost");
    expect(clusterLogEventWord("paired")).toBe("paired");
    expect(clusterLogEventWord("pairingRefused")).toBe("pairing refused");
    expect(clusterLogEventWord("unpaired")).toBe("unpaired");
    expect(clusterLogEventWord("syncState")).toBe("sync");
    expect(clusterLogEventWord("dialFailed")).toBe("dial failed");
    expect(clusterLogEventWord("sessionFormed")).toBe("session formed");
    expect(clusterLogEventWord("sessionAdopted")).toBe("session adopted");
    expect(clusterLogEventWord("leaderChanged")).toBe("leader changed");
    expect(clusterLogEventWord("joinRefused")).toBe("join refused");
    expect(clusterLogEventWord("sessionFault")).toBe("session fault");
    expect(clusterLogEventWord("pairingStarted")).toBe("pairing started");
    expect(clusterLogEventWord("pairingCodeRejected")).toBe("pairing code rejected");
    expect(clusterLogEventWord("sessionQuorum")).toBe("session quorum");
    expect(clusterLogEventWord("sessionMember")).toBe("session member");
    expect(clusterLogEventWord("sessionPermit")).toBe("session permit");
    expect(clusterLogEventWord("mystery")).toBe("mystery");
    const entries = log.entries;
    expect(clusterLogLineText(entries[0]!)).toBe(
      `${clock(1797445452000)} · sync · Pixel 8 · synced`
    );
    expect(clusterLogLineText(entries[1]!)).toBe(
      `${clock(1797445370000)} · pairing refused · ThinkPad · not in the trust list`
    );
    expect(clusterLogLineText(entries[2]!)).toBe(`${clock(1797445320000)} · paired · Pixel 8`);
    expect(
      clusterLogLineText({
        atMs: Number.NaN,
        kind: "unpaired",
        deviceName: " ",
        state: null,
        reason: null
      })
    ).toBe("unpaired");
    expect(
      clusterLogLineText({
        atMs: 1797445320000,
        kind: "syncState",
        deviceName: "Pixel 8",
        state: "mystery",
        reason: null
      })
    ).toBe(`${clock(1797445320000)} · sync · Pixel 8 · mystery`);
  });

  it("prints the cause of a link, dial and session event from the catalogue (issue 670)", () => {
    const causes: Array<[string, string]> = [
      ["paired", "paired"],
      ["dial", "dial"],
      ["inbound", "inbound"],
      ["peer closed", "peer closed"],
      ["read error", "read error"],
      ["frame error", "frame error"],
      ["write error", "write error"],
      ["keepalive silence", "keepalive silence"],
      ["disconnect", "disconnect"],
      ["replaced", "replaced"],
      ["not nearby", "not nearby"],
      ["unreachable", "unreachable"],
      ["tls error", "tls error"],
      ["hello failed", "hello failed"],
      ["no reply", "no reply"],
      ["unexpected frame", "unexpected frame"],
      ["weight_election", "weight election"],
      ["owner_loss_fallback", "owner loss fallback"],
      ["not in the trust list", "not in the trust list"],
      ["protocol version", "protocol version"],
      ["data version", "data version"],
      ["code expired", "code expired"],
      ["code cancelled", "code cancelled"],
      ["no link", "no link"],
      ["not converged", "not converged"],
      ["blocked", "blocked"],
      ["wrong code", "wrong code"],
      ["no quorum", "no quorum"],
      ["not permitted", "not permitted"],
      ["no permit", "no permit"]
    ];
    for (const [machine, copy] of causes) {
      expect(clusterLogReasonWord(machine)).toBe(copy);
    }
    // The basis snake words reach the line as copy, never raw.
    expect(clusterLogReasonWord("weight_election")).not.toBe("weight_election");
    // A refused cause composes the refusal word from the catalogue too.
    expect(clusterLogReasonWord("refused: protocol version")).toBe("refused: protocol version");
    expect(clusterLogReasonWord("refused: not in the trust list")).toBe("refused: not in the trust list");
    expect(clusterLogReasonWord("refused: made up")).toBe("refused: made up");
    // An unmapped cause still prints, a blank one prints nothing.
    expect(clusterLogReasonWord("mystery")).toBe("mystery");
    expect(clusterLogReasonWord("  keepalive silence  ")).toBe("keepalive silence");
    expect(clusterLogReasonWord(null)).toBe("");
    expect(clusterLogReasonWord("   ")).toBe("");
    const at = clock(1797445320000);
    const line = (kind: string, reason: string | null): string =>
      clusterLogLineText({ atMs: 1797445320000, kind, deviceName: "Pixel 8", state: null, reason });
    expect(line("linkLost", "keepalive silence")).toBe(
      `${at} · link lost · Pixel 8 · keepalive silence`
    );
    expect(line("linkLost", "refused: not in the trust list")).toBe(
      `${at} · link lost · Pixel 8 · refused: not in the trust list`
    );
    expect(line("linkRestored", "dial")).toBe(`${at} · link restored · Pixel 8 · dial`);
    expect(line("dialFailed", "not nearby")).toBe(`${at} · dial failed · Pixel 8 · not nearby`);
    expect(line("leaderChanged", "weight_election")).toBe(
      `${at} · leader changed · Pixel 8 · weight election`
    );
    expect(line("joinRefused", "protocol version")).toBe(
      `${at} · join refused · Pixel 8 · protocol version`
    );
    expect(line("sessionFormed", null)).toBe(`${at} · session formed · Pixel 8`);
    expect(line("pairingRefused", "code expired")).toBe(
      `${at} · pairing refused · Pixel 8 · code expired`
    );
  });

  it("prints the state word and the cause of every entry with the detail tail (issue 738)", () => {
    const at = clock(1797445320000);
    const states: Array<[string, string]> = [
      ["synced", "synced"],
      ["syncing", "syncing"],
      ["degraded", "degraded"],
      ["error", "error"],
      ["held", "held"],
      ["lost", "lost"],
      ["joined", "joined"],
      ["left", "left"],
      ["granted", "granted"],
      ["renewed", "renewed"],
      ["refused", "refused"],
      ["failed", "failed"],
      ["released", "released"]
    ];
    for (const [machine, copy] of states) {
      expect(clusterLogStateWord(machine)).toBe(copy);
    }
    expect(clusterLogStateWord("mystery")).toBe("mystery");
    expect(clusterLogStateWord(null)).toBe("");
    expect(clusterLogStateWord("  held  ")).toBe("held");
    // The detail tail after the first `, ` stays verbatim beside the mapped head.
    expect(clusterLogReasonWord("keepalive silence, last seen 6 s ago")).toBe(
      "keepalive silence, last seen 6 s ago"
    );
    expect(clusterLogReasonWord("wrong code, 9 attempts left")).toBe(
      "wrong code, 9 attempts left"
    );
    expect(clusterLogReasonWord("refused: protocol version, attempt 2")).toBe(
      "refused: protocol version, attempt 2"
    );
    expect(clusterLogReasonWord("no link, pending 3, converged 42 s ago")).toBe(
      "no link, pending 3, converged 42 s ago"
    );
    const line = (
      kind: string,
      state: string | null,
      reason: string | null,
      device = "Pixel 8"
    ): string =>
      clusterLogLineText({ atMs: 1797445320000, kind, deviceName: device, state, reason });
    expect(line("syncState", "degraded", "no link, never converged")).toBe(
      `${at} · sync · Pixel 8 · degraded · no link, never converged`
    );
    expect(line("sessionPermit", "granted", "Kickr 1234, fence 7", "ThinkPad")).toBe(
      `${at} · session permit · ThinkPad · granted · Kickr 1234, fence 7`
    );
    expect(line("sessionQuorum", "held", "members 2 of 2", "ThinkPad")).toBe(
      `${at} · session quorum · ThinkPad · held · members 2 of 2`
    );
    expect(line("pairingCodeRejected", null, "wrong code, 9 attempts left")).toBe(
      `${at} · pairing code rejected · Pixel 8 · wrong code, 9 attempts left`
    );
    expect(line("sessionFault", null, "panic")).toBe(
      `${at} · session fault · Pixel 8 · panic`
    );
  });

  it("names a catalogue reason row for every contract cause word (issue 670)", () => {
    const words = [
      "paired",
      "dial",
      "inbound",
      "peer closed",
      "read error",
      "frame error",
      "write error",
      "keepalive silence",
      "disconnect",
      "replaced",
      "not nearby",
      "unreachable",
      "tls error",
      "hello failed",
      "no reply",
      "unexpected frame",
      "weight_election",
      "owner_loss_fallback",
      "not in the trust list",
      "protocol version",
      "data version",
      "code expired",
      "code cancelled",
      "no link",
      "not converged",
      "blocked",
      "wrong code",
      "no quorum",
      "not permitted",
      "no permit"
    ];
    const reasons = strings.screens.diagnostics.clusterLog.reasons as Record<string, string>;
    const names = words.map((word) => {
      const parts = word.toLowerCase().split(/[\s_]+/);
      const tail = parts.slice(1).map((part) => `${part[0]!.toUpperCase()}${part.slice(1)}`);
      return `${parts[0]!}${tail.join("")}`;
    });
    for (let index = 0; index < words.length; index += 1) {
      const word = words[index]!;
      const name = names[index]!;
      // The helper prints the catalogue row of its word, never a silent raw fallback.
      expect(reasons[name]).toBeDefined();
      expect(clusterLogReasonWord(word)).toBe(reasons[name]);
    }
    // Every catalogue cause row is one of the contract words, beside `refused`.
    expect(Object.keys(reasons).filter((key) => key !== "refused").sort()).toEqual([...names].sort());
  });

  it("renders the row between the connection log and the error reports with count and newest clock", async () => {
    const { screen } = await mountScreen();
    const rows = [...screen.querySelectorAll<HTMLButtonElement>(".sb-screen-diagnostics__cluster-log-row")];
    expect(rows).toHaveLength(1);
    const row = rows[0]!;
    expect(row.dataset.kind).toBe("clusterLog");
    expect(row.disabled).toBe(false);
    expect(row.dataset.empty).toBe("false");
    expect(row.querySelector(".sb-screen-diagnostics__row-label")?.textContent).toBe("Cluster log");
    expect(row.querySelector(".sb-screen-diagnostics__row-value")?.textContent).toMatch(
      /^3 entries · newest \d{2}:\d{2}$/
    );
    expect(row.querySelector<HTMLElement>(".sb-screen-diagnostics__chevron")?.hidden).toBe(false);
    const logRows = [...screen.querySelectorAll<HTMLElement>(".sb-screen-diagnostics__logs-rows > *")];
    expect(logRows.map((node) => node.dataset.kind ?? "fact")).toEqual([
      "fact",
      "connectionLog",
      "clusterLog",
      "errorReports"
    ]);
  });

  it("opens the read-only dialog with one line per entry newest first, the restart note and Close only", async () => {
    const { screen } = await mountScreen();
    screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__cluster-log-row")?.click();
    await flush();
    expect(screen.clusterOpen).toBe(true);
    const shell = screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__cluster-log-shell");
    expect(shell).not.toBeNull();
    const form = shell?.querySelector("sb-dialog-form");
    expect(form?.getAttribute("title")).toBe("Cluster log");
    expect(form?.getAttribute("body")).toBe("newest first · local only · nothing uploaded");
    expect(form?.getAttribute("primary-label")).toBe("Close");
    expect(form?.getAttribute("secondary-label")).toBe("");
    const lines = [...(shell?.querySelectorAll(".sb-screen-diagnostics__cluster-log-line") ?? [])].map(
      (line) => line.textContent
    );
    expect(lines).toHaveLength(3);
    expect(lines[0]).toMatch(/^\d{2}:\d{2}:\d{2} · sync · Pixel 8 · synced$/);
    expect(lines[1]).toMatch(/^\d{2}:\d{2}:\d{2} · pairing refused · ThinkPad · not in the trust list$/);
    expect(lines[2]).toMatch(/^\d{2}:\d{2}:\d{2} · paired · Pixel 8$/);
    expect(shell?.querySelector<HTMLElement>(".sb-screen-diagnostics__cluster-log-restart")?.hidden).toBe(false);
    expect(shell?.querySelector(".sb-screen-diagnostics__cluster-log-restart")?.textContent).toBe(
      "Cleared when the app restarts."
    );
    expect(shell?.querySelector<HTMLElement>(".sb-screen-diagnostics__cluster-log-more")?.hidden).toBe(true);
    expect(shell?.querySelector<HTMLElement>(".sb-screen-diagnostics__cluster-log-empty")?.hidden).toBe(true);
    // Close (the one primary action) drops the dialog.
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: DIAGNOSTICS_ACTIONS.clusterLogClose },
        bubbles: true
      })
    );
    await flush();
    expect(screen.clusterOpen).toBe(false);
    expect(screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__cluster-log-shell")).toBeNull();
  });

  it("shows the empty state in the row and in the dialog when the ring is empty", async () => {
    const dto = diagnosticsDto({ clusterLog: clusterLog([], 0) });
    const { screen } = await mountScreen({ overrides: { diagnostics: () => dto } });
    const row = screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__cluster-log-row");
    expect(row?.disabled).toBe(false);
    expect(row?.dataset.empty).toBe("true");
    expect(row?.querySelector(".sb-screen-diagnostics__row-value")?.textContent).toBe(
      "No cluster events yet"
    );
    row?.click();
    await flush();
    const shell = screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__cluster-log-shell");
    expect(shell?.querySelector<HTMLElement>(".sb-screen-diagnostics__cluster-log-empty")?.hidden).toBe(false);
    expect(shell?.querySelector(".sb-screen-diagnostics__cluster-log-empty")?.textContent).toBe(
      "No cluster events yet"
    );
    expect(shell?.querySelector<HTMLElement>(".sb-screen-diagnostics__cluster-log-hint")?.hidden).toBe(false);
    expect(shell?.querySelector(".sb-screen-diagnostics__cluster-log-hint")?.textContent).toBe(
      "Link changes, pairing attempts and sync state changes appear here while the app runs."
    );
    expect(shell?.querySelector<HTMLElement>(".sb-screen-diagnostics__cluster-log-list")?.hidden).toBe(true);
    expect(shell?.querySelector<HTMLElement>(".sb-screen-diagnostics__cluster-log-restart")?.hidden).toBe(true);
    // A scrim dismiss closes the dialog.
    screen.dispatchEvent(
      new CustomEvent("sb-action", {
        detail: { name: DIAGNOSTICS_ACTIONS.dismissClusterLog },
        bubbles: true
      })
    );
    await flush();
    expect(screen.clusterOpen).toBe(false);
    expect(screen.querySelector("sb-dialog-shell.sb-screen-diagnostics__cluster-log-shell")).toBeNull();
  });

  it("caps the view at the newest 50 lines and names the total in the note", async () => {
    const entries: ClusterLogEntryDto[] = Array.from({ length: 60 }, (_, index) => ({
      atMs: 1797445452000 - index * 1000,
      kind: "linkRestored",
      deviceName: `Device ${index}`,
      state: null,
      reason: null
    }));
    const dto = diagnosticsDto({ clusterLog: clusterLog(entries, 60) });
    const { screen } = await mountScreen({ overrides: { diagnostics: () => dto } });
    screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__cluster-log-row")?.click();
    await flush();
    const lines = screen.querySelectorAll(".sb-screen-diagnostics__cluster-log-line");
    expect(lines).toHaveLength(CLUSTER_LOG_VISIBLE);
    expect(lines[0]?.textContent).toMatch(/· link restored · Device 0$/);
    expect(lines[49]?.textContent).toMatch(/· link restored · Device 49$/);
    const more = screen.querySelector<HTMLElement>(".sb-screen-diagnostics__cluster-log-more");
    expect(more?.hidden).toBe(false);
    expect(more?.textContent).toBe("showing newest 50 of 60");
  });
});

describe("diagnostics screen — lifecycle and guards", () => {
  it("drops a late diagnostics answer after unmount", async () => {
    const read = deferred<DiagnosticsDto>();
    const { screen } = await mountScreen({ overrides: { diagnostics: () => read.promise } });
    expect(screen.dto).toBeNull();
    Diagnostics.unmount();
    read.resolve(diagnosticsDto());
    await flush();
    expect(screen.dto).toBeNull();
    expect(screen.isConnected).toBe(false);
  });

  it("drops a late failed answer after unmount", async () => {
    const read = deferred<DiagnosticsDto>();
    const { screen } = await mountScreen({ overrides: { diagnostics: () => read.promise } });
    Diagnostics.unmount();
    read.reject({ message: "late failure", retryable: false });
    await flush();
    expect(screen.errorMessage).toBe("");
  });

  it("drops a late report answer after the entry disconnected", async () => {
    const write = deferred<DiagnosticsReportDto>();
    const { screen } = await mountScreen({
      overrides: {
        pick_export_destination: () => "/home/athlete/Downloads/report.json",
        export_diagnostics: () => write.promise
      }
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.reportJson }, bubbles: true })
    );
    await flush();
    expect(screen.reportBusy).toBe(true);
    // While busy a second export is refused.
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.reportJson }, bubbles: true })
    );
    screen.remove();
    write.resolve(REPORT_JSON);
    await flush();
    expect(screen.reportResult).toBeNull();
    expect(screen.reportBusy).toBe(true);
  });

  it("drops a late report rejection after the entry disconnected", async () => {
    const pick = deferred<string | null>();
    const { screen } = await mountScreen({
      overrides: { pick_export_destination: () => pick.promise }
    });
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.reportJson }, bubbles: true })
    );
    await flush();
    screen.remove();
    pick.reject({ message: "late pick failure", retryable: false });
    await flush();
    expect(screen.reportError).toBeNull();
  });

  it("drops a late log export answer after the entry disconnected", async () => {
    const write = deferred<ConnectionLogExportDto>();
    const { screen } = await mountScreen({
      overrides: {
        pick_export_destination: () => "/home/athlete/Downloads/log.json",
        export_connection_log: () => write.promise
      }
    });
    screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row")?.click();
    await flush();
    screen
      .querySelectorAll<HTMLButtonElement>(".sb-screen-diagnostics__log-shell .sb-screen-diagnostics__export-option")[0]
      ?.click();
    await flush();
    expect(screen.logState).toBe("busy");
    // Cancel and a second choice are ignored while the write is in flight.
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.logClose }, bubbles: true })
    );
    expect(screen.logOpen).toBe(true);
    screen.remove();
    write.resolve(LOG_EXPORT);
    await flush();
    expect(screen.logResult).toBeNull();
    expect(screen.logState).toBe("busy");
  });

  it("drops a late log failure and a late pick rejection after the entry disconnected", async () => {
    const write = deferred<ConnectionLogExportDto>();
    const first = await mountScreen({
      overrides: {
        pick_export_destination: () => "/home/athlete/Downloads/log.json",
        export_connection_log: () => write.promise
      }
    });
    first.screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row")?.click();
    await flush();
    first.screen
      .querySelectorAll<HTMLButtonElement>(".sb-screen-diagnostics__log-shell .sb-screen-diagnostics__export-option")[0]
      ?.click();
    await flush();
    first.screen.remove();
    write.reject({ message: "late log failure", retryable: false });
    await flush();
    expect(first.screen.logError).toBe("");

    const pick = deferred<string | null>();
    const second = await mountScreen({
      overrides: { pick_export_destination: () => pick.promise }
    });
    second.screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row")?.click();
    await flush();
    second.screen
      .querySelectorAll<HTMLButtonElement>(".sb-screen-diagnostics__log-shell .sb-screen-diagnostics__export-option")[0]
      ?.click();
    await flush();
    second.screen.remove();
    pick.reject({ message: "late log pick failure", retryable: false });
    await flush();
    expect(second.screen.logError).toBe("");
  });

  it("update() accepts a DTO without rendering it, and unmount() without a mount is safe", async () => {
    const { screen } = await mountScreen();
    const before = screen.dto;
    Diagnostics.update({ ignored: true });
    await flush();
    expect(screen.dto).toBe(before);
    Diagnostics.unmount();
    Diagnostics.unmount();
    expect(document.querySelector("sb-screen-diagnostics")).toBeNull();
  });

  it("re-renders a flipped capability on the next read", async () => {
    let flipped = false;
    const { screen } = await mountScreen({
      overrides: {
        diagnostics: () =>
          diagnosticsDto({
            capabilities: [
              { row: "ble", state: flipped ? "notOnThisDevice" : "available" },
              { row: "ant", state: flipped ? "available" : "notOnThisDevice" },
              { row: "backgroundRecording", state: "notOnThisDevice" },
              { row: "notifications", state: flipped ? "denied" : "notAsked" }
            ]
          })
      }
    });
    expect(
      screen.querySelector('.sb-screen-diagnostics__cap[data-row="ble"]')?.getAttribute("data-state")
    ).toBe("available");
    flipped = true;
    screen.dispatchEvent(
      new CustomEvent("sb-action", { detail: { name: DIAGNOSTICS_ACTIONS.retry }, bubbles: true })
    );
    await flush();
    expect(
      screen.querySelector('.sb-screen-diagnostics__cap[data-row="ble"]')?.getAttribute("data-state")
    ).toBe("notOnThisDevice");
    expect(
      screen.querySelector('.sb-screen-diagnostics__cap[data-row="ble"] .sb-screen-diagnostics__cap-state')
        ?.textContent
    ).toBe("Not on this device");
    expect(
      screen.querySelector('.sb-screen-diagnostics__cap[data-row="ant"] .sb-screen-diagnostics__cap-state')
        ?.textContent
    ).toBe("Available");
    expect(
      screen.querySelector('.sb-screen-diagnostics__cap[data-row="notifications"] .sb-screen-diagnostics__cap-state')
        ?.textContent
    ).toBe("Denied");
  });
});

describe("diagnostics screen — error-reports row and export guards", () => {
  it("counts an absent report list as zero", async () => {
    const { screen } = await mountScreen({
      overrides: { error_reports: () => ({}) }
    });
    const label = screen.querySelector(
      ".sb-screen-diagnostics__error-row .sb-screen-diagnostics__row-label"
    );
    expect(label?.textContent).toBe(
      `${t("screens.diagnostics.logs.errorReports")}${t("screens.diagnostics.logs.joined")}0`
    );
  });

  it("leaves the count unknown when the report read fails and keeps the row enabled", async () => {
    const { screen } = await mountScreen({
      overrides: {
        error_reports: () => {
          throw { message: "reports directory unreadable", retryable: false };
        }
      }
    });
    const row = screen.querySelector<HTMLButtonElement>(
      ".sb-screen-diagnostics__error-row"
    );
    expect(
      row?.querySelector(".sb-screen-diagnostics__row-label")?.textContent
    ).toBe(t("screens.diagnostics.logs.errorReports"));
    expect(row?.disabled).toBe(false);
  });

  it("drops a late report count after the entry disconnected", async () => {
    const read = deferred<{ reports: unknown[] }>();
    const { screen } = await mountScreen({
      overrides: { error_reports: () => read.promise }
    });
    const label = screen.querySelector(
      ".sb-screen-diagnostics__error-row .sb-screen-diagnostics__row-label"
    );
    const before = label?.textContent;
    screen.remove();
    read.resolve({ reports: [{ id: "a" }] });
    await flush();
    expect(label?.textContent).toBe(before);
    expect(screen.isConnected).toBe(false);
  });

  it("ignores a late report-count failure after the entry disconnected", async () => {
    const read = deferred<{ reports: unknown[] }>();
    const { screen } = await mountScreen({
      overrides: { error_reports: () => read.promise }
    });
    screen.remove();
    read.reject({ message: "late reports failure", retryable: false });
    await flush();
    expect(screen.isConnected).toBe(false);
  });

  it("ignores a second log-entry tap and a second export tap while the first runs", async () => {
    const pick = deferred<string | null>();
    const { screen } = await mountScreen({
      overrides: { pick_export_destination: () => pick.promise }
    });
    const entry = screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row");
    entry?.click();
    entry?.click();
    await flush();
    expect(screen.logOpen).toBe(true);
    const option = screen.querySelectorAll<HTMLButtonElement>(
      ".sb-screen-diagnostics__log-shell .sb-screen-diagnostics__export-option"
    )[0];
    option?.click();
    option?.click();
    await flush();
    expect(screen.logState).toBe("busy");
    pick.resolve(null);
    await flush();
    expect(screen.logState).toBe("choice");
  });

  it("ignores a non-string save path answer and an unexportable log", async () => {
    const { screen } = await mountScreen({
      overrides: {
        diagnostics: () =>
          diagnosticsDto({
            connectionLog: { format: "json", rideId: null, entryCount: 0, suggestedFileName: null }
          })
      }
    });
    const entry = screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row");
    entry?.click();
    await flush();
    expect(screen.logOpen).toBe(false);
    expect(entry?.disabled).toBe(true);

    const second = await mountScreen({
      overrides: { pick_export_destination: () => 7 as unknown as string }
    });
    second.screen.querySelector<HTMLButtonElement>(".sb-screen-diagnostics__log-row")?.click();
    await flush();
    second.screen
      .querySelectorAll<HTMLButtonElement>(
        ".sb-screen-diagnostics__log-shell .sb-screen-diagnostics__export-option"
      )[0]
      ?.click();
    await flush();
    expect(second.screen.logState).toBe("choice");
  });
});
